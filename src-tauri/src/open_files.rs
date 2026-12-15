// SPDX-License-Identifier: AGPL-3.0-or-later

//! Files the operating system hands to the app (v1.3.1, W48-17 WS-09a).
//!
//! Three routes bring a file here, and all three end in the same queue:
//!
//! - **Cold start.** The app is started with file paths on its command
//!   line (`jura-trace --check <path>` or bare paths).
//! - **Second launch.** The app is already running and is started again.
//!   `tauri-plugin-single-instance` stops the second copy and passes its
//!   command line and working directory to [`hand_off`] in the running one.
//! - **macOS open event.** Finder and `open -a` deliver files as
//!   `RunEvent::Opened` with `file://` URLs, cold or warm.
//!
//! The queue only ever holds paths of existing regular files. The page reads
//! it with [`take_opened_files`], which empties it, so a path is handled once.
//! The event [`OPEN_FILES_EVENT`] carries no data: it only tells the page to
//! read the queue. Nothing here reads, copies or re-encodes a file; the Check
//! pipeline reads it in place, exactly as it does a dropped file.
//!
//! The only thing a command line can ask for is a Check of local files.
//! There is no other verb, no web address and no `jura-trace://` link: an
//! argument that looks like a web address is refused, and every other flag is
//! ignored. Whether the file type is supported is decided by the page with
//! `isSupportedFile`, the one list the picker and drag and drop already use.

use serde::Serialize;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// Event that tells the page the queue has something in it. No payload.
pub const OPEN_FILES_EVENT: &str = "open-files:queued";

/// The most paths taken from one hand-off. A larger selection is cut here and
/// the rest is reported, so a stray glob cannot queue thousands of checks.
pub const MAX_PATHS_PER_HANDOFF: usize = 100;

/// Why a path from the operating system was not queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RefusalReason {
    /// Nothing at that path, or the path could not be read as text.
    Missing,
    /// The path is a folder or another kind of entry, not a regular file.
    NotAFile,
    /// A web address or another link. Only local files are accepted.
    WebAddress,
    /// More than [`MAX_PATHS_PER_HANDOFF`] paths at once.
    TooMany,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefusedOpen {
    /// File name only (or the argument as given), for the message.
    pub name: String,
    pub reason: RefusalReason,
}

/// What the page receives: paths to check, and what was refused and why.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedFiles {
    pub paths: Vec<String>,
    pub refused: Vec<RefusedOpen>,
}

impl OpenedFiles {
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty() && self.refused.is_empty()
    }

    fn append(&mut self, mut other: OpenedFiles) {
        self.paths.append(&mut other.paths);
        self.refused.append(&mut other.refused);
    }
}

/// Paths waiting for the page. Managed before setup, because a macOS open
/// event can arrive before the window has loaded.
#[derive(Default)]
pub struct PendingOpens(Mutex<OpenedFiles>);

impl PendingOpens {
    pub fn push(&self, opened: OpenedFiles) {
        if opened.is_empty() {
            return;
        }
        match self.0.lock() {
            Ok(mut guard) => guard.append(opened),
            Err(poisoned) => poisoned.into_inner().append(opened),
        }
    }

    pub fn take(&self) -> OpenedFiles {
        match self.0.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(poisoned) => std::mem::take(&mut *poisoned.into_inner()),
        }
    }
}

/// A command line or open event reduced to candidate paths, before any
/// file system check.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Candidates {
    pub paths: Vec<PathBuf>,
    pub refused: Vec<RefusedOpen>,
}

/// True for an argument that names a web address or another URL scheme
/// (`https://`, `file:`, `jura-trace://`, `mailto:`). A Windows drive path
/// such as `C:\photo.jpg` or `C:photo.jpg` has a one-letter "scheme" and is
/// not a URL.
fn looks_like_url(arg: &str) -> bool {
    if arg.contains("://") {
        return true;
    }
    match arg.split_once(':') {
        Some((scheme, _)) if scheme.len() >= 2 => {
            let mut chars = scheme.chars();
            chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        }
        _ => false,
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn push_candidate(out: &mut Candidates, arg: OsString, cwd: &Path) {
    let lossy = arg.to_string_lossy();
    if lossy.is_empty() {
        return;
    }
    if looks_like_url(&lossy) {
        out.refused.push(RefusedOpen {
            name: lossy.into_owned(),
            reason: RefusalReason::WebAddress,
        });
        return;
    }
    let path = PathBuf::from(arg);
    // A relative path is relative to the launching process, which for a
    // second launch is the forwarded working directory, not ours. No
    // canonicalize: on Windows it adds a `\\?\` prefix the rest of the app
    // does not expect, and the file is read where it is.
    let path = if path.is_absolute() {
        path
    } else {
        cwd.join(path)
    };
    out.paths.push(path);
}

/// Read a full command line (`argv[0]` first) into candidate paths.
///
/// Accepted: `--check <path>`, `--check=<path>`, bare paths, and anything
/// after `--`. Ignored: every other argument starting with `-`, including the
/// `-psn_…` serial macOS adds to some launches. Pure: no file system access.
pub fn candidates_from_args<I, S>(args: I, cwd: &Path) -> Candidates
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let mut out = Candidates::default();
    let mut iter = args.into_iter().map(Into::into).skip(1);
    let mut after_double_dash = false;
    while let Some(arg) = iter.next() {
        if after_double_dash {
            push_candidate(&mut out, arg, cwd);
            continue;
        }
        let text = arg.to_string_lossy();
        if text == "--" {
            after_double_dash = true;
        } else if text == "--check" {
            if let Some(path) = iter.next() {
                push_candidate(&mut out, path, cwd);
            }
        } else if let Some(rest) = text.strip_prefix("--check=") {
            push_candidate(&mut out, OsString::from(rest), cwd);
        } else if text.starts_with('-') {
            // Unknown flag: ignored, never acted on.
        } else {
            push_candidate(&mut out, arg, cwd);
        }
    }
    out
}

/// Read macOS open-event URLs into candidate paths. Only `file` URLs that
/// convert to a local path are kept. Only macOS has open events; the
/// function stays on every platform so its tests run everywhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn candidates_from_urls(urls: &[tauri::Url]) -> Candidates {
    let mut out = Candidates::default();
    for url in urls {
        match (url.scheme(), url.to_file_path()) {
            ("file", Ok(path)) => out.paths.push(path),
            _ => out.refused.push(RefusedOpen {
                name: format!("{}:", url.scheme()),
                reason: RefusalReason::WebAddress,
            }),
        }
    }
    out
}

/// Keep candidates that are existing regular files (following links), up to
/// [`MAX_PATHS_PER_HANDOFF`]. Reads metadata only, never file contents.
pub fn check_candidates(candidates: Candidates) -> OpenedFiles {
    let mut opened = OpenedFiles {
        paths: Vec::new(),
        refused: candidates.refused,
    };
    let total = candidates.paths.len();
    for path in candidates.paths.into_iter().take(MAX_PATHS_PER_HANDOFF) {
        let name = display_name(&path);
        let reason = match std::fs::metadata(&path) {
            Err(_) => Some(RefusalReason::Missing),
            Ok(meta) if !meta.is_file() => Some(RefusalReason::NotAFile),
            Ok(_) => None,
        };
        match (reason, path.to_str()) {
            (None, Some(text)) => opened.paths.push(text.to_owned()),
            (None, None) => opened.refused.push(RefusedOpen {
                name,
                reason: RefusalReason::Missing,
            }),
            (Some(reason), _) => opened.refused.push(RefusedOpen { name, reason }),
        }
    }
    if total > MAX_PATHS_PER_HANDOFF {
        opened.refused.push(RefusedOpen {
            name: format!("{}", total - MAX_PATHS_PER_HANDOFF),
            reason: RefusalReason::TooMany,
        });
    }
    opened
}

/// Bring the main window forward: out of the Dock or taskbar, shown, focused.
pub fn bring_forward<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Queue what arrived and tell the page. The window comes forward either way:
/// a second launch with no files is someone looking for the app.
pub fn deliver<R: Runtime>(app: &AppHandle<R>, opened: OpenedFiles) {
    if !opened.is_empty() {
        log::info!(
            "Files handed to the app: {} queued, {} refused",
            opened.paths.len(),
            opened.refused.len()
        );
        if let Some(pending) = app.try_state::<PendingOpens>() {
            pending.push(opened);
        }
        let _ = app.emit(OPEN_FILES_EVENT, ());
    }
    bring_forward(app);
}

/// The single-instance callback: a second launch's command line and working
/// directory, received by the running copy.
pub fn hand_off<R: Runtime>(app: &AppHandle<R>, args: Vec<String>, cwd: String) {
    let opened = check_candidates(candidates_from_args(args, Path::new(&cwd)));
    deliver(app, opened);
}

/// The paths given to this process when it started. Queued during setup; the
/// page reads them when it loads.
pub fn from_own_command_line() -> OpenedFiles {
    let cwd = std::env::current_dir().unwrap_or_default();
    check_candidates(candidates_from_args(std::env::args_os(), &cwd))
}

/// Hand the page everything queued so far, and empty the queue.
#[tauri::command]
pub fn take_opened_files(pending: tauri::State<'_, PendingOpens>) -> OpenedFiles {
    pending.take()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn argv(rest: &[&str]) -> Vec<String> {
        std::iter::once("jura-trace")
            .chain(rest.iter().copied())
            .map(String::from)
            .collect()
    }

    fn paths(c: &Candidates) -> Vec<PathBuf> {
        c.paths.clone()
    }

    #[test]
    fn check_flag_and_bare_paths_are_read() {
        let cwd = Path::new("/home/a");
        let c = candidates_from_args(argv(&["--check", "/p/one.jpg", "/p/two.png"]), cwd);
        assert_eq!(
            paths(&c),
            vec![PathBuf::from("/p/one.jpg"), PathBuf::from("/p/two.png")]
        );
        let c = candidates_from_args(argv(&["--check=/p/three.webp"]), cwd);
        assert_eq!(paths(&c), vec![PathBuf::from("/p/three.webp")]);
        assert!(c.refused.is_empty());
    }

    #[test]
    fn argv0_and_no_arguments_queue_nothing() {
        let c = candidates_from_args(argv(&[]), Path::new("/"));
        assert_eq!(c, Candidates::default());
        // `--check` with nothing after it is not an error and queues nothing.
        let c = candidates_from_args(argv(&["--check"]), Path::new("/"));
        assert_eq!(c, Candidates::default());
    }

    #[test]
    fn a_path_with_spaces_and_quotes_is_one_path() {
        // The shell or the OS has already split the command line; a quoted
        // path arrives as one argument and must stay one path.
        let c = candidates_from_args(
            argv(&["--check", "/Users/a/My Photos/it's \"here\".jpg"]),
            Path::new("/"),
        );
        assert_eq!(
            paths(&c),
            vec![PathBuf::from("/Users/a/My Photos/it's \"here\".jpg")]
        );
    }

    #[test]
    fn relative_paths_join_the_launching_directory() {
        let c = candidates_from_args(
            argv(&["photo.jpg", "--check", "sub/two.png"]),
            Path::new("/work"),
        );
        assert_eq!(
            paths(&c),
            vec![
                PathBuf::from("/work/photo.jpg"),
                PathBuf::from("/work/sub/two.png")
            ]
        );
    }

    #[test]
    fn unknown_flags_and_the_macos_serial_are_ignored() {
        let c = candidates_from_args(
            argv(&[
                "-psn_0_12345",
                "--sign",
                "--delete-all",
                "--protect=/x.jpg",
                "-v",
            ]),
            Path::new("/"),
        );
        assert_eq!(c, Candidates::default());
    }

    #[test]
    fn nothing_but_a_check_of_local_files_can_come_from_arguments() {
        // Whatever the command line says, the only output is a list of local
        // paths for Check, plus refusals. There is no other action to take.
        let c = candidates_from_args(
            argv(&[
                "--sign",
                "/a.jpg",
                "--export",
                "--url",
                "https://example.org/x.jpg",
                "jura-trace://open?check=1",
                "file:///etc/passwd",
                "mailto:a@b.c",
            ]),
            Path::new("/"),
        );
        // `/a.jpg` after an unknown flag is still only a candidate for Check.
        assert_eq!(paths(&c), vec![PathBuf::from("/a.jpg")]);
        assert_eq!(c.refused.len(), 4);
        assert!(c
            .refused
            .iter()
            .all(|r| r.reason == RefusalReason::WebAddress));
    }

    #[test]
    fn windows_drive_paths_are_not_web_addresses() {
        assert!(!looks_like_url(r"C:\Users\a\photo.jpg"));
        assert!(!looks_like_url("C:photo.jpg"));
        assert!(!looks_like_url("/Users/a/photo: copy.jpg"));
        assert!(!looks_like_url("photo 12:30.jpg"));
        assert!(looks_like_url("https://example.org/a.jpg"));
        assert!(looks_like_url("file:///tmp/a.jpg"));
        assert!(looks_like_url("jura-trace://pair"));
        assert!(looks_like_url("data:image/png;base64,AAAA"));
    }

    #[test]
    fn everything_after_double_dash_is_a_path() {
        let c = candidates_from_args(argv(&["--", "--check", "-odd.jpg"]), Path::new("/w"));
        assert_eq!(
            paths(&c),
            vec![PathBuf::from("/w/--check"), PathBuf::from("/w/-odd.jpg")]
        );
    }

    #[test]
    fn missing_files_folders_and_files_are_told_apart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("photo one.jpg");
        fs::write(&file, b"not really a jpeg").unwrap();
        let folder = dir.path().join("a folder.jpg");
        fs::create_dir(&folder).unwrap();
        let missing = dir.path().join("gone.jpg");

        let opened = check_candidates(Candidates {
            paths: vec![file.clone(), folder, missing],
            refused: vec![],
        });
        assert_eq!(opened.paths, vec![file.to_str().unwrap().to_owned()]);
        assert_eq!(
            opened.refused,
            vec![
                RefusedOpen {
                    name: "a folder.jpg".into(),
                    reason: RefusalReason::NotAFile
                },
                RefusedOpen {
                    name: "gone.jpg".into(),
                    reason: RefusalReason::Missing
                },
            ]
        );
    }

    #[test]
    fn an_unsupported_type_is_passed_on_for_the_page_to_refuse() {
        // The type gate is `isSupportedFile` in the page, the one list the
        // picker and drag and drop use. Rust only checks that a file exists.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.txt");
        fs::write(&file, b"text").unwrap();
        let opened = check_candidates(candidates_from_args(
            vec![OsString::from("jura-trace"), file.clone().into_os_string()],
            dir.path(),
        ));
        assert_eq!(opened.paths, vec![file.to_str().unwrap().to_owned()]);
    }

    #[test]
    fn twenty_files_are_all_queued_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut args = vec![OsString::from("jura-trace")];
        let mut expected = Vec::new();
        for i in 0..20 {
            let f = dir.path().join(format!("img {i:02}.jpg"));
            fs::write(&f, b"x").unwrap();
            expected.push(f.to_str().unwrap().to_owned());
            args.push(f.into_os_string());
        }
        let opened = check_candidates(candidates_from_args(args, dir.path()));
        assert_eq!(opened.paths, expected);
        assert!(opened.refused.is_empty());
    }

    #[test]
    fn more_than_the_limit_is_cut_and_reported() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.jpg");
        fs::write(&f, b"x").unwrap();
        let candidates = Candidates {
            paths: vec![f; MAX_PATHS_PER_HANDOFF + 5],
            refused: vec![],
        };
        let opened = check_candidates(candidates);
        assert_eq!(opened.paths.len(), MAX_PATHS_PER_HANDOFF);
        assert_eq!(
            opened.refused,
            vec![RefusedOpen {
                name: "5".into(),
                reason: RefusalReason::TooMany
            }]
        );
    }

    #[test]
    fn open_event_urls_keep_only_local_files() {
        // Built from a real absolute path so the test holds on Windows too,
        // where a file URL needs a drive letter.
        let local = std::env::temp_dir().join("My Photos").join("one.jpg");
        let urls = vec![
            tauri::Url::from_file_path(&local).unwrap(),
            tauri::Url::parse("https://example.org/two.jpg").unwrap(),
            tauri::Url::parse("jura-trace://open").unwrap(),
        ];
        let c = candidates_from_urls(&urls);
        assert_eq!(paths(&c), vec![local]);
        assert_eq!(c.refused.len(), 2);
        assert!(c
            .refused
            .iter()
            .all(|r| r.reason == RefusalReason::WebAddress));
    }

    #[test]
    fn the_queue_hands_each_path_over_once() {
        let pending = PendingOpens::default();
        pending.push(OpenedFiles {
            paths: vec!["/a.jpg".into()],
            refused: vec![],
        });
        pending.push(OpenedFiles::default());
        pending.push(OpenedFiles {
            paths: vec!["/b.jpg".into()],
            refused: vec![],
        });
        assert_eq!(
            pending.take().paths,
            vec!["/a.jpg".to_owned(), "/b.jpg".to_owned()]
        );
        assert!(pending.take().is_empty());
    }

    #[test]
    fn the_page_sees_camel_case_fields() {
        let json = serde_json::to_value(OpenedFiles {
            paths: vec!["/a.jpg".into()],
            refused: vec![RefusedOpen {
                name: "b".into(),
                reason: RefusalReason::NotAFile,
            }],
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"paths": ["/a.jpg"], "refused": [{"name": "b", "reason": "notAFile"}]})
        );
    }
}
