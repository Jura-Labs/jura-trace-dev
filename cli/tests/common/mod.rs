// SPDX-License-Identifier: AGPL-3.0-or-later

//! A small stub of the API for the folder and `auth setup` tests, and a way
//! to run `jura` with a clean environment. `exit_codes.rs` keeps its own,
//! larger stub.

#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

pub const KEY: &str = "jt_0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// One request as the stub saw it.
#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    pub path: String,
    pub auth: Option<String>,
    pub body: String,
}

pub type Reply = (u16, String);

/// A stub on a free port. Returns its base URL and the requests it got.
pub fn stub(
    handler: impl Fn(&Seen, usize) -> Reply + Send + Sync + 'static,
) -> (String, Arc<Mutex<Vec<Seen>>>) {
    let listener = listener();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let handler = Arc::new(handler);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let log = Arc::clone(&log);
            let handler = Arc::clone(&handler);
            std::thread::spawn(move || serve(stream, &*handler, &log));
        }
    });
    (base, seen)
}

fn serve(
    mut stream: TcpStream,
    handler: &(dyn Fn(&Seen, usize) -> Reply + Send + Sync),
    log: &Mutex<Vec<Seen>>,
) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let (mut len, mut chunked, mut auth) = (0usize, false, None);
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
            break;
        }
        let lower = h.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            len = v.trim().parse().unwrap_or(0);
        }
        if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            chunked = true;
        }
        if lower.starts_with("authorization:") {
            auth = Some(h["authorization:".len()..].trim().to_string());
        }
    }
    let mut body = Vec::new();
    if chunked {
        loop {
            let mut size = String::new();
            if reader.read_line(&mut size).unwrap_or(0) == 0 {
                break;
            }
            let n = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
            let mut chunk = vec![0; n + 2];
            if reader.read_exact(&mut chunk).is_err() || n == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..n]);
        }
    } else {
        body.resize(len, 0);
        let _ = reader.read_exact(&mut body);
    }
    let seen = Seen {
        method,
        path,
        auth,
        body: String::from_utf8_lossy(&body).into_owned(),
    };
    let n = {
        let mut l = log.lock().unwrap();
        l.push(seen.clone());
        l.len()
    };
    let (status, payload) = handler(&seen, n);
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
}

/// Ports handed out by `refused_port`. No stub ever listens on one: a
/// freed port can be handed to a stub in a parallel test, which then
/// answers (seen on CI for PR #210; see exit_codes.rs).
static REFUSED: Mutex<Vec<u16>> = Mutex::new(Vec::new());

/// A port with nothing listening on it.
pub fn refused_port() -> u16 {
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    REFUSED.lock().unwrap().push(port);
    port
}

/// A listener on a free port that is not one of `refused_port`'s.
fn listener() -> TcpListener {
    loop {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        if !REFUSED.lock().unwrap().contains(&port) {
            return l;
        }
    }
}

/// `jura` with no inherited key, address or keyring, and its home and data
/// folders pointed at `home`, so nothing can reach the real app data.
pub fn jura_cmd(base: &str, home: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_jura"));
    cmd.env_remove("JURA_API_KEY")
        .env_remove("JURA_TRACE_API")
        .env_remove("JURA_DB_PATH")
        .env("JURA_NO_KEYRING", "1")
        .env("JURA_API_URL", base)
        .env("HOME", home)
        .env("XDG_DATA_HOME", home.join("xdg"))
        .env("APPDATA", home.join("appdata"))
        .env("LOCALAPPDATA", home.join("localappdata"));
    cmd
}

pub fn code(out: &Output) -> i32 {
    out.status.code().expect("exited with a code")
}

pub fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}
