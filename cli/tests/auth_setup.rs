// SPDX-License-Identifier: AGPL-3.0-or-later

//! `jura auth setup` from the real binary, with a stand-in `jura-trace-api`
//! (a shell script, or a .cmd file on Windows, named by JURA_TRACE_API), a
//! stub API, and home and data folders in a temporary directory. The OS
//! keyring stays off (JURA_NO_KEYRING), so these tests cover the no-keyring
//! route; the keyring branches are unit tests in src/setup.rs. The real
//! jura-trace-api is exercised by scripts/ci/cli-against-server.sh.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::{code, jura_cmd, refused_port, stderr, stdout, stub, KEY};

/// What the stand-in does: print a key, fail, or print something that is
/// not a key.
#[derive(Clone, Copy)]
enum Fake {
    Key,
    Fail,
    Garbage,
}

/// Write the stand-in into `dir`. It records its arguments in `args.txt`.
fn fake_server_program(dir: &Path, mode: Fake) -> PathBuf {
    let args = dir.join("args.txt");
    if cfg!(windows) {
        let path = dir.join("fake-api.cmd");
        let body = match mode {
            Fake::Key => format!("echo {KEY}\r\necho Created key 1>&2\r\n"),
            Fake::Fail => "echo cannot open the database 1>&2\r\nexit /b 2\r\n".to_string(),
            Fake::Garbage => "echo SECRETVALUE is not a key\r\n".to_string(),
        };
        std::fs::write(
            &path,
            format!("@echo off\r\necho %* > \"{}\"\r\n{body}", args.display()),
        )
        .unwrap();
        path
    } else {
        let path = dir.join("fake-api");
        let body = match mode {
            Fake::Key => format!("echo {KEY}\necho 'Created key' >&2\n"),
            Fake::Fail => "echo 'cannot open the database' >&2\nexit 2\n".to_string(),
            Fake::Garbage => "echo 'SECRETVALUE is not a key'\n".to_string(),
        };
        std::fs::write(
            &path,
            format!("#!/bin/sh\necho \"$*\" > '{}'\n{body}", args.display()),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }
}

/// A stub API that accepts KEY on /api/v1/stats, or refuses every key.
fn api(accept: bool) -> String {
    stub(move |s, _| {
        let ok = accept && s.auth.as_deref() == Some(&format!("Bearer {KEY}"));
        match (s.path.as_str(), ok) {
            ("/api/v1/stats", true) => (200, r#"{"data":{}}"#.into()),
            _ => (
                401,
                r#"{"code":"Unauthorized","message":"Valid API key required."}"#.into(),
            ),
        }
    })
    .0
}

fn setup(base: &str, home: &Path, program: &Path, extra: &[&str]) -> Output {
    let mut cmd = jura_cmd(base, home);
    cmd.env("JURA_TRACE_API", program)
        .args(["auth", "setup", "--name", "test-box"])
        .args(extra);
    cmd.output().expect("run jura")
}

fn recorded_args(home: &Path) -> Option<String> {
    std::fs::read_to_string(home.join("args.txt"))
        .ok()
        .map(|s| s.trim().to_string())
}

#[test]
fn with_no_keyring_nothing_is_made_unless_print_key() {
    let home = tempfile::tempdir().unwrap();
    let program = fake_server_program(home.path(), Fake::Key);
    let out = setup(&api(true), home.path(), &program, &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("JURA_API_KEY"), "{}", stderr(&out));
    assert!(stderr(&out).contains("--print-key"), "{}", stderr(&out));
    assert_eq!(recorded_args(home.path()), None, "no key may be made");
    assert!(!stdout(&out).contains("jt_") && !stderr(&out).contains(&KEY[3..]));
}

#[test]
fn print_key_puts_the_key_alone_on_stdout_and_checks_it() {
    let home = tempfile::tempdir().unwrap();
    let program = fake_server_program(home.path(), Fake::Key);
    let out = setup(&api(true), home.path(), &program, &["--print-key"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(stdout(&out).trim(), KEY);
    assert_eq!(stdout(&out).lines().count(), 1);
    let err = stderr(&out);
    assert!(err.contains("\"test-box\""), "{err}");
    assert!(err.contains("accepts it"), "{err}");
    assert!(!err.contains(&KEY[3..]), "the key went to stderr: {err}");
    // The key was read from the child's stdout, never passed to it.
    let args = recorded_args(home.path()).expect("the stand-in ran");
    assert_eq!(args, "keys add --name test-box");
}

#[test]
fn db_is_passed_through() {
    let home = tempfile::tempdir().unwrap();
    let program = fake_server_program(home.path(), Fake::Key);
    let db = home.path().join("server.db");
    let out = setup(
        &api(true),
        home.path(),
        &program,
        &["--print-key", "--db", db.to_str().unwrap()],
    );
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let args = recorded_args(home.path()).unwrap();
    assert!(args.starts_with("keys add --name test-box --db"), "{args}");
    assert!(args.contains("server.db"), "{args}");
}

#[test]
fn a_refused_key_exits_3() {
    let home = tempfile::tempdir().unwrap();
    let program = fake_server_program(home.path(), Fake::Key);
    let out = setup(&api(false), home.path(), &program, &["--print-key"]);
    assert_eq!(code(&out), 3, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("different database"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn an_api_that_is_not_running_still_exits_0_and_says_how_to_start_it() {
    let home = tempfile::tempdir().unwrap();
    let program = fake_server_program(home.path(), Fake::Key);
    let base = format!("http://127.0.0.1:{}", refused_port());
    let out = setup(&base, home.path(), &program, &["--print-key"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(stdout(&out).trim(), KEY);
    assert!(
        stderr(&out).contains("Open the Jura Trace app"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_failing_server_program_exits_1_with_its_reason() {
    let home = tempfile::tempdir().unwrap();
    let program = fake_server_program(home.path(), Fake::Fail);
    let out = setup(&api(true), home.path(), &program, &["--print-key"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("cannot open the database"),
        "{}",
        stderr(&out)
    );
    assert!(stdout(&out).is_empty());
}

#[test]
fn output_that_is_not_a_key_is_never_echoed() {
    let home = tempfile::tempdir().unwrap();
    let program = fake_server_program(home.path(), Fake::Garbage);
    let out = setup(&api(true), home.path(), &program, &["--print-key"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("did not print a key"));
    assert!(!stderr(&out).contains("SECRETVALUE"));
    assert!(!stdout(&out).contains("SECRETVALUE"));
}

#[test]
fn a_missing_server_program_is_reported() {
    let home = tempfile::tempdir().unwrap();
    let out = setup(
        &api(true),
        home.path(),
        &home.path().join("no-such-program"),
        &["--print-key"],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("JURA_TRACE_API"), "{}", stderr(&out));
}

#[test]
fn the_help_describes_setup() {
    let home = tempfile::tempdir().unwrap();
    let out = jura_cmd("http://127.0.0.1:1", home.path())
        .args(["auth", "setup", "--help"])
        .output()
        .unwrap();
    assert_eq!(code(&out), 0);
    let help = stdout(&out);
    for flag in ["--name", "--force", "--print-key", "--db"] {
        assert!(help.contains(flag), "{flag} missing from:\n{help}");
    }
}
