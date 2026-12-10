// SPDX-License-Identifier: AGPL-3.0-or-later

//! `jura verify` with folders and wildcard patterns, from the real binary
//! against a stub API. Patterns are passed as literal text, with no shell in
//! between, which is what PowerShell and cmd do on Windows.

mod common;

use std::path::Path;
use std::process::Output;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use common::{code, jura_cmd, refused_port, stderr, stdout, stub, Seen, KEY};

fn result(band: &str) -> String {
    json!({
        "data": {
            "overallTrust": 0.31, "mode": "deep", "contentType": "image",
            "verdict": { "band": band, "score": 0.31, "ceilingApplied": null,
                         "bandBoundaries": { "trusted": 0.7, "uncertain": 0.4 } },
            "detectorsRun": ["c2pa"], "inputSha256": "abc",
            "provenance": { "engineVersion": "1.3.0" }
        },
        "apiVersion": "1.0",
        "degraded": false
    })
    .to_string()
}

fn server(band: &'static str) -> (String, Arc<Mutex<Vec<Seen>>>) {
    stub(move |s, _| match s.path.as_str() {
        "/api/v1/verify" => (200, result(band)),
        _ => (404, r#"{"code":"NotFound","message":"no"}"#.into()),
    })
}

/// The file names the stub received, in order.
fn sent(seen: &Arc<Mutex<Vec<Seen>>>) -> Vec<String> {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|s| s.path == "/api/v1/verify")
        .filter_map(|s| {
            s.body
                .split("filename=\"")
                .nth(1)
                .and_then(|r| r.split('"').next())
                .map(str::to_string)
        })
        .collect()
}

fn touch(root: &Path, names: &[&str]) {
    for n in names {
        let p = root.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"\xff\xd8\xff\xe0 not really a jpeg").unwrap();
    }
}

fn case() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    touch(
        d.path(),
        &[
            "photos/b.jpg",
            "photos/a.PNG",
            "photos/notes.txt",
            "photos/.DS_Store",
            "photos/sub/c.jpg",
            "photos/sub/deeper/d.pdf",
        ],
    );
    d
}

fn run(base: &str, cwd: &Path, args: &[&str]) -> Output {
    let home = tempfile::tempdir().unwrap();
    jura_cmd(base, home.path())
        .env("JURA_API_KEY", KEY)
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("run jura")
}

#[test]
fn a_folder_is_read_one_level_deep_in_sorted_order() {
    let (base, seen) = server("trusted");
    let d = case();
    let out = run(&base, d.path(), &["verify", "photos", "--format", "ndjson"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(sent(&seen), ["a.PNG", "b.jpg"]);
    let lines: Vec<Value> = stdout(&out)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0]["input"].as_str().unwrap().ends_with("a.PNG"));
    assert_eq!(lines[0]["exit"], 0);
    let err = stderr(&out);
    assert!(err.contains("2 files sent: 2 done, 0 failed"), "{err}");
    assert!(err.contains("Skipped 1 file"), "{err}");
    assert!(err.contains("1 subfolder was not opened"), "{err}");
}

#[test]
fn recursive_reads_every_subfolder() {
    let (base, seen) = server("trusted");
    let d = case();
    let out = run(&base, d.path(), &["verify", "photos", "--recursive"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(sent(&seen), ["a.PNG", "b.jpg", "c.jpg", "d.pdf"]);
}

#[test]
fn a_pattern_is_expanded_by_jura_as_powershell_needs() {
    let (base, seen) = server("trusted");
    let d = case();
    let photos = d.path().join("photos");
    let out = run(&base, &photos, &["verify", "*.jpg"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(sent(&seen), ["b.jpg"]);

    let out = run(&base, &photos, &["verify", "*"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stderr(&out).contains("Skipped 1 file"), "{}", stderr(&out));
}

#[test]
fn a_pattern_with_no_match_exits_4_with_its_own_line() {
    let (base, seen) = server("trusted");
    let d = case();
    let out = run(
        &base,
        d.path(),
        &["verify", "photos/*.gif", "--format", "ndjson"],
    );
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert!(sent(&seen).is_empty());
    let line: Value = serde_json::from_str(stdout(&out).trim()).unwrap();
    assert_eq!(line["input"], "photos/*.gif");
    assert_eq!(line["exit"], 4);
    assert!(line["error"]["message"]
        .as_str()
        .unwrap()
        .contains("no files match"));
}

#[test]
fn mixed_results_take_the_first_failure_then_20_then_0() {
    let d = case();
    // Every file meets --fail-on: 20.
    let (base, _) = server("untrusted");
    let out = run(
        &base,
        d.path(),
        &["verify", "photos", "--fail-on", "untrusted"],
    );
    assert_eq!(code(&out), 20, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("(2 met --fail-on)"),
        "{}",
        stderr(&out)
    );
    // A folder with nothing to check beside it: the failure (4) outranks 20,
    // and the other files are still checked.
    std::fs::create_dir_all(d.path().join("empty")).unwrap();
    let (base, seen) = server("untrusted");
    let out = run(
        &base,
        d.path(),
        &["verify", "empty", "photos", "--fail-on", "untrusted"],
    );
    assert_eq!(code(&out), 4, "{}", stderr(&out));
    assert_eq!(sent(&seen).len(), 2);
}

#[test]
fn an_unreachable_server_stops_the_run() {
    let d = case();
    let base = format!("http://127.0.0.1:{}", refused_port());
    let out = run(&base, d.path(), &["verify", "photos", "--recursive"]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("1 file sent"), "{err}");
    assert!(err.contains("Stopped early"), "{err}");
}

#[test]
fn the_rate_limit_is_waited_out() {
    let (base, seen) = stub(|s, n| {
        match (s.path.as_str(), n) {
        ("/api/v1/verify", 1) => (
            429,
            r#"{"code":"RateLimitExceeded","message":"Rate limit of 100 requests per minute exceeded. Retry after 1 seconds."}"#
                .into(),
        ),
        ("/api/v1/verify", _) => (200, result("trusted")),
        _ => (404, "{}".into()),
    }
    });
    let d = case();
    let out = run(&base, d.path(), &["verify", "photos/b.jpg"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(sent(&seen), ["b.jpg", "b.jpg"]);
    assert!(stderr(&out).contains("rate limit"), "{}", stderr(&out));
}

#[cfg(windows)]
#[test]
fn windows_patterns_use_backslashes_and_ignore_case() {
    let (base, seen) = server("trusted");
    let d = case();
    let out = run(&base, d.path(), &["verify", r"photos\*.JPG"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(sent(&seen), ["b.jpg"]);
}
