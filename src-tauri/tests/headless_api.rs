// SPDX-License-Identifier: AGPL-3.0-or-later

//! The `jura-trace-api` binary, run as a subprocess (v1.2.0 B2a stage 1).
//! Design: `docs/design/v1.2.0-headless-api-and-cli.md` section 11 (A1, A2).
//! All run with `--no-sidecar` and a temporary database, so they need no
//! frozen sidecar and never touch the user's own data.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_jura-trace-api");

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn temp_db() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("api.db").to_string_lossy().into_owned();
    (dir, db)
}

/// Start the server and return it with the first line it printed on stdout.
fn start(port: u16, db: &str) -> (Child, String) {
    let mut child = Command::new(BIN)
        .args(["--port", &port.to_string(), "--no-sidecar", "--db", db])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    (child, line.trim().to_string())
}

fn get(port: u16, path: &str, key: Option<&str>) -> (u16, String) {
    let mut req = reqwest::blocking::Client::new().get(format!("http://127.0.0.1:{port}{path}"));
    if let Some(k) = key {
        req = req.bearer_auth(k);
    }
    let resp = req.send().unwrap();
    (resp.status().as_u16(), resp.text().unwrap())
}

fn stop(mut child: Child) -> Option<i32> {
    #[cfg(unix)]
    {
        // SIGTERM, which is what a service manager or `docker stop` sends.
        unsafe { libc_kill(child.id() as i32, 15) };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < deadline {
            if let Some(status) = child.try_wait().unwrap() {
                return status.code();
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = child.kill();
        None
    }
    #[cfg(not(unix))]
    {
        let _ = child.kill();
        let _ = child.wait();
        None
    }
}

#[cfg(unix)]
extern "C" {
    #[link_name = "kill"]
    fn libc_kill(pid: i32, sig: i32) -> i32;
}

/// A2: a busy port is fatal, and the error names the port. Until v1.2.0 the
/// API logged "listening" and carried on without a server.
#[test]
fn a_taken_port_is_fatal_and_named() {
    let held = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port();
    let (_dir, db) = temp_db();
    let out = Command::new(BIN)
        .args(["--port", &port.to_string(), "--no-sidecar", "--db", &db])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "a taken port must exit 2");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&port.to_string()),
        "stderr must name the port: {stderr}"
    );
}

/// A1, as the address the server's own socket reports, and the whole path a
/// user takes: mint a key without a server, start the server, use the key,
/// stop it cleanly.
#[test]
fn serves_on_loopback_with_a_key_minted_offline() {
    let (_dir, db) = temp_db();

    let out = Command::new(BIN)
        .args(["keys", "add", "--name", "test", "--db", &db])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "keys add prints the key and nothing else: {stdout:?}"
    );
    let key = lines[0];
    assert!(
        key.starts_with("jt_") && key.len() == 67,
        "unexpected key shape: {key}"
    );

    let listed = Command::new(BIN)
        .args(["keys", "list", "--db", &db])
        .output()
        .unwrap();
    let listed = String::from_utf8(listed.stdout).unwrap();
    assert!(listed.contains("\ttest\t100\tfalse\t"), "{listed}");
    assert!(
        !listed.contains(&key[3..]),
        "keys list must never print a key"
    );

    let port = free_port();
    let (child, first) = start(port, &db);
    assert_eq!(
        first,
        format!("jura-trace-api: listening on http://127.0.0.1:{port}")
    );

    let (status, body) = get(port, "/api/v1/health", None);
    assert_eq!(status, 200);
    assert!(body.contains("\"sidecarAvailable\":false"), "{body}");

    assert_eq!(get(port, "/api/v1/stats", None).0, 401);
    let (status, body) = get(port, "/api/v1/stats", Some(key));
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("\"totalAssets\""), "{body}");

    if cfg!(unix) {
        assert_eq!(stop(child), Some(0), "SIGTERM must give a clean exit 0");
    } else {
        stop(child);
    }
}

#[test]
fn usage_errors_exit_1() {
    for args in [&["--bogus"][..], &["--port", "0"], &["keys", "add"]] {
        let out = Command::new(BIN).args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{args:?}");
    }
}

/// --ephemeral: a fresh database and data folder, a key printed once, and
/// nothing left behind after a clean stop.
#[test]
fn ephemeral_session_leaves_nothing_behind() {
    let port = free_port();
    let mut child = Command::new(BIN)
        .args(["--port", &port.to_string(), "--no-sidecar", "--ephemeral"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut key_line = String::new();
    out.read_line(&mut key_line).unwrap();
    let key = key_line
        .trim()
        .strip_prefix("jura-trace-api: ephemeral key ")
        .unwrap_or_else(|| panic!("first line should carry the key: {key_line:?}"))
        .to_string();
    let mut listening = String::new();
    out.read_line(&mut listening).unwrap();
    assert!(
        listening.contains(&format!("127.0.0.1:{port}")),
        "{listening}"
    );

    // Where the session lives, from stderr.
    let mut err = BufReader::new(child.stderr.take().unwrap());
    let mut folder = None;
    for _ in 0..50 {
        let mut line = String::new();
        if err.read_line(&mut line).unwrap() == 0 {
            break;
        }
        if let Some(rest) = line.split("ephemeral session in ").nth(1) {
            folder = Some(std::path::PathBuf::from(
                rest.split(". It is deleted").next().unwrap(),
            ));
            break;
        }
    }
    let folder = folder.expect("stderr names the session folder");
    assert!(
        folder.join("jura_trace.db").is_file(),
        "{}",
        folder.display()
    );
    assert!(folder.join("network_mode.json").is_file());

    // The printed key works, and nothing else does.
    let (status, body) = get(port, "/api/v1/stats", Some(&key));
    assert_eq!(status, 200, "{body}");
    assert_eq!(get(port, "/api/v1/stats", None).0, 401);

    if cfg!(unix) {
        assert_eq!(stop(child), Some(0));
        assert!(!folder.exists(), "{} was left behind", folder.display());
    } else {
        // A killed process on Windows does not run the cleanup; covered on Unix.
        stop(child);
    }
}

#[test]
fn ephemeral_and_db_together_is_a_usage_error() {
    let out = Command::new(BIN)
        .args(["--ephemeral", "--db", "/tmp/x.db", "--no-sidecar"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--ephemeral"));
}

/// Start the server with extra arguments and environment, keeping what it
/// writes to stderr. Returns the child, its first stdout line and a handle
/// that yields stderr once the server has stopped.
fn start_with(
    port: u16,
    db: &str,
    pre: &[&str],
    env: &[(&str, &str)],
) -> (Child, String, std::thread::JoinHandle<String>) {
    let mut cmd = Command::new(BIN);
    cmd.args(pre)
        .args(["--port", &port.to_string(), "--no-sidecar", "--db", db])
        .env_remove("JURA_API_NO_KEY_LOCAL")
        .env_remove("JURA_API_ALLOW_ORIGINS")
        .env_remove("RUST_LOG")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    let mut err = child.stderr.take().unwrap();
    let stderr = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut err, &mut s);
        s
    });
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    (child, line.trim().to_string(), stderr)
}

/// A tiny PNG for an upload: 1×1, solid.
fn tiny_png() -> Vec<u8> {
    vec![
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2,
        0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 8, 215, 99, 248, 207, 192, 0, 0,
        3, 1, 1, 0, 201, 254, 146, 239, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ]
}

fn post_verify(port: u16, path: &str, headers: &[(&str, &str)]) -> u16 {
    let form = reqwest::blocking::multipart::Form::new()
        .text("mode", "quick")
        .part(
            "file",
            reqwest::blocking::multipart::Part::bytes(tiny_png())
                .file_name("t.png")
                .mime_str("image/png")
                .unwrap(),
        );
    let mut req = reqwest::blocking::Client::new()
        .post(format!("http://127.0.0.1:{port}{path}"))
        .multipart(form);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    req.send().unwrap().status().as_u16()
}

/// Keyless local access (v1.3.0) is off unless asked for, and says so
/// loudly when it is on. Checked through the flag and the environment.
#[test]
fn keyless_local_access_is_off_by_default_and_announced_when_on() {
    let (_dir, db) = temp_db();
    let client = [("X-Jura-Client", "headless-test")];

    // Off: a check without a key is 401.
    let port = free_port();
    let (child, _, stderr) = start_with(port, &db, &[], &[]);
    let (_, health) = get(port, "/api/v1/health", None);
    assert!(health.contains("\"keylessLocal\":false"), "{health}");
    assert_eq!(post_verify(port, "/api/v1/verify", &client), 401);
    stop(child);
    assert!(!stderr.join().unwrap().contains("KEYLESS"));

    for (pre, env) in [
        (vec!["serve", "--no-key-local"], vec![]),
        (vec![], vec![("JURA_API_NO_KEY_LOCAL", "1")]),
    ] {
        let port = free_port();
        let (child, first, stderr) = start_with(port, &db, &pre, &env);
        assert_eq!(
            first,
            format!("jura-trace-api: listening on http://127.0.0.1:{port}")
        );
        let (_, health) = get(port, "/api/v1/health", None);
        assert!(health.contains("\"keylessLocal\":true"), "{health}");
        assert_eq!(post_verify(port, "/api/v1/verify", &client), 200);
        // Signing and stats still need a key; so does a browser.
        assert_eq!(post_verify(port, "/api/v1/protect/sign", &client), 401);
        assert_eq!(get(port, "/api/v1/stats", None).0, 401);
        assert_eq!(
            post_verify(
                port,
                "/api/v1/verify",
                &[
                    ("X-Jura-Client", "x"),
                    ("Origin", "https://attacker.example")
                ]
            ),
            403
        );
        stop(child);
        let stderr = stderr.join().unwrap();
        assert!(
            stderr.contains("KEYLESS LOCAL ACCESS IS ON")
                && stderr.contains("other user account on this computer"),
            "{pre:?} {env:?}: {stderr}"
        );
        assert!(
            stderr.contains("keyless request POST /api/v1/verify from \"headless-test\""),
            "each keyless request is logged: {stderr}"
        );
    }
}

/// The `jura` CLI against the real server with keyless local access on: no
/// key anywhere, and the check still runs. Compiled with the `cli` feature,
/// which builds `jura` (`cargo test --features api,cli --test headless_api`).
#[cfg(feature = "cli")]
#[test]
fn the_cli_checks_a_file_without_a_key_when_the_server_allows_it() {
    let jura = env!("CARGO_BIN_EXE_jura");
    let (dir, db) = temp_db();
    let photo = std::path::Path::new(&dir.path()).join("t.png");
    std::fs::write(&photo, tiny_png()).unwrap();
    let run = |port: u16| {
        Command::new(jura)
            .env_remove("JURA_API_KEY")
            .env("JURA_NO_KEYRING", "1")
            .env("JURA_API_URL", format!("http://127.0.0.1:{port}"))
            .args(["verify", "--mode", "quick", photo.to_str().unwrap()])
            .output()
            .unwrap()
    };

    let port = free_port();
    let (child, _, _) = start_with(port, &db, &["--no-key-local"], &[]);
    let out = run(port);
    stop(child);
    let code = out.status.code();
    assert!(
        matches!(code, Some(0) | Some(20)),
        "jura exited {code:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Off: the CLI stops at the missing key (exit 3) as before.
    let port = free_port();
    let (child, _, _) = start_with(port, &db, &[], &[]);
    let out = run(port);
    stop(child);
    assert_eq!(out.status.code(), Some(3));
}

/// The headless server has no way to start pairing, so `/api/v1/pair` is
/// always a path with no route: the same status, headers and body as one,
/// from a program and from an extension origin, for every method (v1.3.1).
#[test]
fn the_pairing_route_is_dead_without_the_app() {
    let (_dir, db) = temp_db();
    let port = free_port();
    let (child, _) = start(port, &db);
    let client = reqwest::blocking::Client::new();
    let seen = |path: &str, method: &str, origin: Option<&str>| {
        let mut req = client
            .request(
                method.parse().unwrap(),
                format!("http://127.0.0.1:{port}{path}"),
            )
            .body(r#"{"code":"ABCD-EFGH"}"#)
            .header("Content-Type", "application/json");
        if let Some(o) = origin {
            req = req.header("Origin", o);
        }
        let resp = req.send().unwrap();
        let mut headers: Vec<(String, String)> = resp
            .headers()
            .iter()
            .filter(|(k, _)| k.as_str() != "date")
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
            .collect();
        headers.sort();
        (
            resp.status().as_u16(),
            headers,
            resp.bytes().unwrap().to_vec(),
        )
    };
    for origin in [
        None,
        Some("moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90"),
        Some("chrome-extension://abcdefghijklmnopabcdefghijklmnop"),
        Some("http://attacker.example"),
    ] {
        for method in ["POST", "GET", "PUT", "DELETE", "OPTIONS"] {
            assert_eq!(
                seen("/api/v1/pair", method, origin),
                seen("/api/v1/no-such-route", method, origin),
                "{method} {origin:?}"
            );
        }
    }
    let _ = stop(child);
}
