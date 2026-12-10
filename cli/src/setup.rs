// SPDX-License-Identifier: AGPL-3.0-or-later

//! `jura auth setup`: one command that leaves a working key where `jura`
//! looks for it.
//!
//! It runs the `jura-trace-api` installed beside `jura` as
//! `jura-trace-api keys add --name <this computer>`, which adds a key to
//! the same database the desktop app uses (`jura-trace-api` finds it the
//! way the app does: JURA_DB_PATH, then the app's config.json, then the
//! default file in the app's data folder). The database is SQLite in WAL
//! mode with a 5 second busy timeout, and adding a key is one short insert,
//! so this is safe while the app is open; the app reads keys from the
//! database on every request, so the new key works at once.
//!
//! The key is read from the child's stdout through a pipe and goes straight
//! into the OS keyring. It is never printed (unless `--print-key`), logged,
//! or passed on any command line.
//!
//! Exit codes, from the published contract: 0 a key is stored (or was
//! already) whether or not the API could be reached to check it; 1 setup
//! could not finish (no `jura-trace-api`, it failed, or no keyring and no
//! `--print-key`); 3 the API answered and refused the key.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::{self, KeyringState};
use crate::exit::{Exit, Failure};

/// The options of `jura auth setup`.
pub struct Options {
    pub name: Option<String>,
    pub force: bool,
    pub print_key: bool,
    pub db: Option<PathBuf>,
}

/// What setup needs from the outside world, so each branch can be tested
/// without a keyring, a server or a `jura-trace-api`.
pub trait World {
    fn keyring(&self) -> KeyringState;
    fn store(&self, key: &str) -> Result<(), Failure>;
    /// Make a key named `name` and return it.
    fn mint(&self, name: &str, db: Option<&Path>) -> Result<String, Failure>;
    /// Ask the API whether it accepts `key`.
    fn check(&self, key: &str) -> Result<(), Failure>;
    fn api_url(&self) -> String;
    /// True when `--api-key` or JURA_API_KEY would be used before the
    /// keyring.
    fn key_overridden(&self) -> bool;
    fn default_name(&self) -> String;
}

/// Run setup. `out` is stdout, `err` is stderr. Messages for the person go
/// to `out`, except with `--print-key`, where `out` carries the key alone.
pub fn run(
    opts: &Options,
    world: &dyn World,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Exit, Failure> {
    let name = match &opts.name {
        Some(n) if n.trim().is_empty() => {
            return Err(Failure::new(Exit::Usage, "--name cannot be empty"))
        }
        Some(n) => n.trim().to_string(),
        None => world.default_name(),
    };
    let url = world.api_url();
    // With --print-key, stdout carries the key and nothing else.
    let mut t = Talk {
        out,
        err,
        to_err: opts.print_key,
    };

    // Look before making anything: every key made and then thrown away is
    // an active key nobody holds.
    let state = world.keyring();
    let replaced = match &state {
        KeyringState::Stored(existing) if !opts.force => {
            t.say(&format!(
                "A key is already stored in the OS keyring ({}). Nothing was changed.",
                config::mask(existing)
            ));
            if world.key_overridden() {
                t.say(OVERRIDE_NOTE);
            }
            return Ok(match world.check(existing) {
                Ok(()) => {
                    t.say(&format!("Jura Trace at {url} accepts it."));
                    Exit::Success
                }
                Err(f) if f.exit == Exit::Auth => {
                    t.say(&format!(
                        "Jura Trace at {url} did not accept it. To make a new key and \
                         replace the stored one, run `jura auth setup --force`."
                    ));
                    Exit::Auth
                }
                Err(f) => {
                    t.say(&not_checked(&url, &f));
                    Exit::Success
                }
            });
        }
        KeyringState::Stored(existing) => Some(config::mask(existing)),
        KeyringState::Unavailable(why) if !opts.print_key => {
            return Err(Failure::new(
                Exit::Usage,
                format!(
                    "the OS keyring is not available here ({why}), so no key was made.\n\
                     Where there is no keyring, give jura the key in the JURA_API_KEY \
                     environment variable for this terminal session:\n  \
                     bash or zsh:  export JURA_API_KEY=\"$(jura auth setup --print-key)\"\n  \
                     PowerShell:   $env:JURA_API_KEY = (jura auth setup --print-key)"
                ),
            ));
        }
        _ => None,
    };

    let key = world.mint(&name, opts.db.as_deref())?;
    if opts.print_key {
        t.key(&key);
    }

    match &state {
        KeyringState::Unavailable(why) => {
            t.note(&format!(
                "Made a key named \"{name}\" and printed it. The OS keyring is not \
                 available here ({why}), so it was not stored. Give it to jura in \
                 JURA_API_KEY."
            ));
        }
        _ => {
            if let Err(f) = world.store(&key) {
                let printed = if opts.print_key {
                    " It was printed above; give it to jura in JURA_API_KEY."
                } else {
                    " Revoke it in the app (Settings, API Keys), then run \
                     `jura auth setup --print-key` and give the key to jura in JURA_API_KEY."
                };
                return Err(Failure::new(
                    Exit::Usage,
                    format!(
                        "a key named \"{name}\" was made but could not be stored: {f}.{printed}"
                    ),
                ));
            }
            t.say(&format!(
                "Stored a new key named \"{name}\" in the OS keyring."
            ));
            if let Some(old) = replaced {
                t.say(&format!(
                    "The key it replaces ({old}) is still active. If nothing else uses \
                     it, revoke it in the app under Settings, API Keys."
                ));
            }
            if world.key_overridden() {
                t.say(OVERRIDE_NOTE);
            }
        }
    }

    Ok(match world.check(&key) {
        Ok(()) => {
            t.say(&format!(
                "Jura Trace at {url} accepts it. Try: jura verify <file or folder>"
            ));
            Exit::Success
        }
        Err(f) if f.exit == Exit::Auth => {
            t.say(&format!(
                "Jura Trace at {url} did not accept the new key. The program answering \
                 there may use a different database, for example a jura-trace-api started \
                 with --db or --ephemeral. Use the Jura Trace app or a jura-trace-api with \
                 no --db, or run `jura auth setup --force --db <that database>`."
            ));
            Exit::Auth
        }
        Err(f) => {
            t.say(&not_checked(&url, &f));
            Exit::Success
        }
    })
}

/// Where setup's words go.
struct Talk<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    /// True with --print-key: stdout is for the key alone.
    to_err: bool,
}

impl Talk<'_> {
    fn say(&mut self, text: &str) {
        let w: &mut dyn Write = if self.to_err {
            &mut *self.err
        } else {
            &mut *self.out
        };
        let _ = writeln!(w, "{text}");
    }
    fn note(&mut self, text: &str) {
        let _ = writeln!(self.err, "{text}");
    }
    fn key(&mut self, key: &str) {
        let _ = writeln!(self.out, "{key}");
    }
}

const OVERRIDE_NOTE: &str = "Note: a key is also set with --api-key or JURA_API_KEY, and \
     jura uses that one before the keyring. Unset it to use the stored key.";

fn not_checked(url: &str, f: &Failure) -> String {
    if f.exit == Exit::Unreachable {
        format!(
            "Nothing is answering at {url} yet, so the key was not checked. Open the \
             Jura Trace app, or start `jura-trace-api`, then run `jura auth status`."
        )
    } else {
        format!("The key could not be checked: {f}. Run `jura auth status` later.")
    }
}

// ── The real world ──────────────────────────────────────────────────────────

/// The OS keyring, a real `jura-trace-api`, and the API at `api_url`.
pub struct System {
    pub api_url: String,
    pub overridden: bool,
}

impl World for System {
    fn keyring(&self) -> KeyringState {
        config::keyring_state()
    }

    fn store(&self, key: &str) -> Result<(), Failure> {
        config::keyring_set(key)
    }

    fn mint(&self, name: &str, db: Option<&Path>) -> Result<String, Failure> {
        let bin = locate(
            std::env::current_exe().ok(),
            &|v| std::env::var_os(v),
            cfg!(windows),
        )?;
        mint_with(&bin, name, db)
    }

    fn check(&self, key: &str) -> Result<(), Failure> {
        let client = crate::client::Client::new(
            &self.api_url,
            Some(key.to_string()),
            Some(std::time::Duration::from_secs(15)),
        )?;
        client.get("/api/v1/stats").map(|_| ())
    }

    fn api_url(&self) -> String {
        self.api_url.clone()
    }

    fn key_overridden(&self) -> bool {
        self.overridden
    }

    fn default_name(&self) -> String {
        hostname()
    }
}

/// Run `jura-trace-api keys add` and read the key from its stdout. The
/// child's stderr is kept and shown only if it fails.
pub fn mint_with(bin: &Path, name: &str, db: Option<&Path>) -> Result<String, Failure> {
    let mut cmd = Command::new(bin);
    cmd.args(["keys", "add", "--name"]).arg(name);
    if let Some(db) = db {
        cmd.arg("--db").arg(db);
    }
    let output = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| Failure::new(Exit::Usage, format!("could not run {}: {e}", bin.display())))?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        let why = why.trim();
        return Err(Failure::new(
            Exit::Usage,
            if why.is_empty() {
                format!("{} could not make a key ({})", bin.display(), output.status)
            } else {
                format!("{} could not make a key: {why}", bin.display())
            },
        ));
    }
    // The first line is the key. Never echo stdout in an error: if it holds
    // a key in an unexpected shape, that would print it.
    let stdout = String::from_utf8_lossy(&output.stdout);
    let key = stdout.lines().next().unwrap_or("").trim().to_string();
    if config::check_key_shape(&key).is_err() || key.len() < 20 {
        return Err(Failure::new(
            Exit::Usage,
            format!(
                "{} did not print a key. Is it the jura-trace-api from a Jura Trace install?",
                bin.display()
            ),
        ));
    }
    Ok(key)
}

/// The file name of the server program on this system.
fn program(windows: bool) -> &'static str {
    if windows {
        "jura-trace-api.exe"
    } else {
        "jura-trace-api"
    }
}

/// Where to look for `jura-trace-api`, in order: JURA_TRACE_API if set;
/// beside `jura` (as run, then with links resolved, for a `jura` linked into
/// /usr/local/bin); the folders the installers use; then PATH.
pub fn candidates(
    exe: Option<PathBuf>,
    var: &dyn Fn(&str) -> Option<OsString>,
    windows: bool,
) -> Vec<PathBuf> {
    let name = program(windows);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(exe) = exe {
        if let Some(d) = exe.parent() {
            dirs.push(d.to_path_buf());
        }
        if let Ok(real) = std::fs::canonicalize(&exe) {
            if let Some(d) = real.parent() {
                dirs.push(d.to_path_buf());
            }
        }
    }
    if windows {
        // setup.exe and the .msi install for the current user
        // (tauri.conf.json installMode "currentUser").
        if let Some(d) = var("LOCALAPPDATA") {
            dirs.push(PathBuf::from(d).join("Jura Trace"));
        }
        if let Some(d) = var("ProgramFiles") {
            dirs.push(PathBuf::from(d).join("Jura Trace"));
        }
    } else if cfg!(target_os = "macos") {
        dirs.push(PathBuf::from("/Applications/Jura Trace.app/Contents/MacOS"));
        if let Some(h) = var("HOME") {
            dirs.push(PathBuf::from(h).join("Applications/Jura Trace.app/Contents/MacOS"));
        }
    } else {
        // The .deb.
        dirs.push(PathBuf::from("/usr/bin"));
    }
    if let Some(path) = var("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs {
        let p = d.join(name);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Find `jura-trace-api`.
pub fn locate(
    exe: Option<PathBuf>,
    var: &dyn Fn(&str) -> Option<OsString>,
    windows: bool,
) -> Result<PathBuf, Failure> {
    if let Some(p) = var("JURA_TRACE_API").filter(|p| !p.is_empty()) {
        let p = PathBuf::from(p);
        return if p.is_file() {
            Ok(p)
        } else {
            Err(Failure::new(
                Exit::Usage,
                format!(
                    "JURA_TRACE_API is set to {}, which is not a file",
                    p.display()
                ),
            ))
        };
    }
    let list = candidates(exe, var, windows);
    if let Some(found) = list.iter().find(|p| p.is_file()) {
        return Ok(found.clone());
    }
    Err(Failure::new(
        Exit::Usage,
        format!(
            "could not find {}. It is installed beside jura by every Jura Trace \
             installer; install the app, or set JURA_TRACE_API to its path. Without \
             it, make a key in the app (Settings, API Keys) and store it with \
             `jura auth set-key -`.",
            program(windows)
        ),
    ))
}

/// This computer's name, for the key's label: what Settings, API Keys
/// shows, so a person can tell which computer a key belongs to.
pub fn hostname() -> String {
    let from_env = ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.trim().is_empty()));
    let raw = from_env.or_else(|| {
        Command::new("hostname")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    });
    let name = raw.unwrap_or_default();
    let name = name.trim();
    let name = name.strip_suffix(".local").unwrap_or(name);
    if name.is_empty() {
        "jura".to_string()
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const NEW: &str = "jt_00000000000000000000000000000000000000000000000000000000000000aa";
    const OLD: &str = "jt_11111111111111111111111111111111111111111111111111111111111111bb";

    struct Fake {
        state: KeyringState,
        store_fails: bool,
        check: fn(&str) -> Result<(), Failure>,
        overridden: bool,
        minted: RefCell<Vec<String>>,
        stored: RefCell<Vec<String>>,
    }

    impl Fake {
        fn new(state: KeyringState) -> Self {
            Self {
                state,
                store_fails: false,
                check: |_| Ok(()),
                overridden: false,
                minted: RefCell::new(Vec::new()),
                stored: RefCell::new(Vec::new()),
            }
        }
    }

    impl World for Fake {
        fn keyring(&self) -> KeyringState {
            self.state.clone()
        }
        fn store(&self, key: &str) -> Result<(), Failure> {
            if self.store_fails {
                return Err(Failure::new(Exit::Usage, "locked"));
            }
            self.stored.borrow_mut().push(key.to_string());
            Ok(())
        }
        fn mint(&self, name: &str, _db: Option<&Path>) -> Result<String, Failure> {
            self.minted.borrow_mut().push(name.to_string());
            Ok(NEW.to_string())
        }
        fn check(&self, key: &str) -> Result<(), Failure> {
            (self.check)(key)
        }
        fn api_url(&self) -> String {
            "http://127.0.0.1:8300".into()
        }
        fn key_overridden(&self) -> bool {
            self.overridden
        }
        fn default_name(&self) -> String {
            "test-box".into()
        }
    }

    fn opts() -> Options {
        Options {
            name: None,
            force: false,
            print_key: false,
            db: None,
        }
    }

    fn go(o: &Options, w: &Fake) -> (Result<Exit, Failure>, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let r = run(o, w, &mut out, &mut err);
        (
            r,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn no_key_shown(texts: &[&str]) {
        for t in texts {
            assert!(!t.contains(&NEW[3..20]), "the key was shown: {t}");
        }
    }

    #[test]
    fn makes_stores_and_checks_a_key() {
        let w = Fake::new(KeyringState::Empty);
        let (r, out, err) = go(&opts(), &w);
        assert_eq!(r.unwrap(), Exit::Success);
        assert_eq!(*w.minted.borrow(), ["test-box"]);
        assert_eq!(*w.stored.borrow(), [NEW]);
        assert!(out.contains("Stored a new key named \"test-box\""), "{out}");
        assert!(out.contains("accepts it"), "{out}");
        no_key_shown(&[&out, &err]);
    }

    #[test]
    fn a_stored_key_is_left_alone_without_force() {
        let mut w = Fake::new(KeyringState::Stored(OLD.into()));
        let (r, out, _) = go(&opts(), &w);
        assert_eq!(r.unwrap(), Exit::Success);
        assert!(w.minted.borrow().is_empty(), "no key may be made");
        assert!(out.contains("already stored"), "{out}");
        // And says so when the server refuses it.
        w.check = |_| Err(Failure::new(Exit::Auth, "no"));
        let (r, out, _) = go(&opts(), &w);
        assert_eq!(r.unwrap(), Exit::Auth);
        assert!(out.contains("--force"), "{out}");
        assert!(w.minted.borrow().is_empty());
    }

    #[test]
    fn force_replaces_the_stored_key_and_names_the_old_one() {
        let w = Fake::new(KeyringState::Stored(OLD.into()));
        let o = Options {
            force: true,
            name: Some(" laptop ".into()),
            ..opts()
        };
        let (r, out, _) = go(&o, &w);
        assert_eq!(r.unwrap(), Exit::Success);
        assert_eq!(*w.minted.borrow(), ["laptop"]);
        assert_eq!(*w.stored.borrow(), [NEW]);
        assert!(out.contains(&config::mask(OLD)), "{out}");
        assert!(out.contains("still active"), "{out}");
    }

    #[test]
    fn no_keyring_makes_nothing_without_print_key() {
        let w = Fake::new(KeyringState::Unavailable("no D-Bus".into()));
        let (r, out, err) = go(&opts(), &w);
        let f = r.unwrap_err();
        assert_eq!(f.exit, Exit::Usage);
        assert!(f.message.contains("JURA_API_KEY"), "{}", f.message);
        assert!(f.message.contains("no D-Bus"));
        assert!(w.minted.borrow().is_empty());
        assert!(out.is_empty() && err.is_empty());
    }

    #[test]
    fn print_key_puts_the_key_alone_on_stdout() {
        let w = Fake::new(KeyringState::Unavailable("no D-Bus".into()));
        let o = Options {
            print_key: true,
            ..opts()
        };
        let (r, out, err) = go(&o, &w);
        assert_eq!(r.unwrap(), Exit::Success);
        assert_eq!(out, format!("{NEW}\n"));
        assert!(err.contains("not stored"), "{err}");
        assert!(w.stored.borrow().is_empty());
        no_key_shown(&[&err]);
    }

    #[test]
    fn an_unreachable_api_still_leaves_the_key_stored() {
        let mut w = Fake::new(KeyringState::Empty);
        w.check = |_| Err(Failure::new(Exit::Unreachable, "refused"));
        let (r, out, _) = go(&opts(), &w);
        assert_eq!(r.unwrap(), Exit::Success);
        assert_eq!(*w.stored.borrow(), [NEW]);
        assert!(out.contains("Open the Jura Trace app"), "{out}");
    }

    #[test]
    fn a_refused_new_key_exits_3_and_suggests_a_different_database() {
        let mut w = Fake::new(KeyringState::Empty);
        w.check = |_| Err(Failure::new(Exit::Auth, "no"));
        let (r, out, _) = go(&opts(), &w);
        assert_eq!(r.unwrap(), Exit::Auth);
        assert!(out.contains("different database"), "{out}");
    }

    #[test]
    fn a_failed_store_names_the_key_to_revoke_without_showing_it() {
        let mut w = Fake::new(KeyringState::Empty);
        w.store_fails = true;
        let (r, out, err) = go(&opts(), &w);
        let f = r.unwrap_err();
        assert_eq!(f.exit, Exit::Usage);
        assert!(f.message.contains("\"test-box\""), "{}", f.message);
        assert!(f.message.contains("Revoke"), "{}", f.message);
        no_key_shown(&[&out, &err, &f.message]);
    }

    #[test]
    fn warns_when_an_environment_key_would_win() {
        let mut w = Fake::new(KeyringState::Empty);
        w.overridden = true;
        let (_, out, _) = go(&opts(), &w);
        assert!(out.contains("JURA_API_KEY"), "{out}");
    }

    #[test]
    fn an_empty_name_is_a_usage_error() {
        let w = Fake::new(KeyringState::Empty);
        let o = Options {
            name: Some("  ".into()),
            ..opts()
        };
        assert_eq!(go(&o, &w).0.unwrap_err().exit, Exit::Usage);
        assert!(w.minted.borrow().is_empty());
    }

    #[test]
    fn looks_beside_jura_first_then_install_folders_then_path() {
        let d = tempfile::tempdir().unwrap();
        let beside = d.path().join("app");
        let on_path = d.path().join("bin");
        std::fs::create_dir_all(&beside).unwrap();
        std::fs::create_dir_all(&on_path).unwrap();
        let path_var = std::env::join_paths([&on_path]).unwrap();
        let var = |v: &str| match v {
            "PATH" => Some(path_var.clone()),
            "LOCALAPPDATA" => Some(OsString::from(d.path().join("local"))),
            _ => None,
        };
        let list = candidates(Some(beside.join("jura")), &var, true);
        assert_eq!(list[0], beside.join("jura-trace-api.exe"));
        let local = list
            .iter()
            .position(|p| p == &d.path().join("local/Jura Trace/jura-trace-api.exe"))
            .expect("the Windows install folder");
        let path = list
            .iter()
            .position(|p| p == &on_path.join("jura-trace-api.exe"))
            .expect("PATH");
        assert!(local < path);

        // Found on PATH when it is nowhere else. The Windows layout, whose
        // install folders come from the variables above, so a copy
        // installed on the machine running the test cannot be found first.
        let name = program(true);
        std::fs::write(on_path.join(name), b"").unwrap();
        let found = locate(Some(beside.join("jura")), &var, true).unwrap();
        assert_eq!(found, on_path.join(name));
        // And beside jura before PATH.
        std::fs::write(beside.join(name), b"").unwrap();
        let found = locate(Some(beside.join("jura")), &var, true).unwrap();
        assert_eq!(found, beside.join(name));
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_jura_finds_the_server_beside_its_target() {
        // The quickstart links jura into /usr/local/bin on macOS.
        let d = tempfile::tempdir().unwrap();
        let app = d.path().join("MacOS");
        let bin = d.path().join("bin");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(app.join("jura"), b"").unwrap();
        std::fs::write(app.join("jura-trace-api"), b"").unwrap();
        std::os::unix::fs::symlink(app.join("jura"), bin.join("jura")).unwrap();
        let found = locate(Some(bin.join("jura")), &|_| None, false).unwrap();
        assert_eq!(
            std::fs::canonicalize(found).unwrap(),
            std::fs::canonicalize(app.join("jura-trace-api")).unwrap()
        );
    }

    #[test]
    fn a_missing_override_is_reported() {
        let var = |v: &str| (v == "JURA_TRACE_API").then(|| OsString::from("/nowhere/x"));
        let f = locate(None, &var, false).unwrap_err();
        assert_eq!(f.exit, Exit::Usage);
        assert!(f.message.contains("JURA_TRACE_API"));
    }

    #[test]
    fn the_hostname_is_never_empty() {
        assert!(!hostname().is_empty());
    }
}
