// SPDX-License-Identifier: AGPL-3.0-or-later

//! What `jura verify` sends: files named on the command line, the files in
//! a folder, and the files a wildcard pattern matches.
//!
//! The CLI expands patterns itself because Windows shells do not: in
//! PowerShell and cmd, `jura verify *.jpg` hands the program the text
//! `*.jpg`. On macOS and Linux the shell usually expands an unquoted pattern
//! first, and a quoted one reaches this module, so both behave the same.
//!
//! Rules:
//! - An argument that exists as a path is used as it is, even if it holds
//!   `*`, `?` or `[` (`photo[1].jpg` is a common name on Windows).
//! - A file named directly is always sent, whatever its extension: the
//!   server decides, and an unsupported file exits 5 as it always has.
//! - Files found in a folder or by a pattern are filtered to the formats
//!   Check reads (the list in `ui/src/lib/supportedFormats.ts`); the rest
//!   are counted and skipped. Hidden files and folders (names starting with
//!   a dot) are left out.
//! - A folder is read one level deep, or all the way down with
//!   `--recursive`. Entries are taken in sorted name order, one folder
//!   listing at a time, so memory does not grow with the size of the tree.
//!   A folder reached twice (through a link that loops back) is read once.
//!
//! Every result is handed to a callback as it is found, so the caller can
//! check each file before the next is looked for, and can stop the walk.

use std::collections::HashSet;
use std::ffi::OsString;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use crate::exit::{Exit, Failure};

/// The file types Check reads. Keep in step with `SUPPORTED_EXTENSIONS` in
/// `ui/src/lib/supportedFormats.ts` (a unit test compares the two).
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "tiff", "tif", "webp", "avif", "heic", "heif", "pdf", "mp4", "mov", "m4a",
];

/// For messages, as in `SUPPORTED_FORMATS_LABEL`.
pub const SUPPORTED_LABEL: &str =
    "JPEG, PNG, TIFF, WebP, HEIC, AVIF and PDF, and MP4, MOV and M4A for Content Credentials only";

/// True when the file name has an extension Check reads.
pub fn is_supported(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    match name.rfind('.') {
        Some(dot) if dot > 0 => {
            let ext = name[dot + 1..].to_ascii_lowercase();
            SUPPORTED_EXTENSIONS.contains(&ext.as_str())
        }
        _ => false,
    }
}

fn is_hidden(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

/// How patterns are read on a platform. A parameter rather than `cfg!`, so
/// the Windows rules are tested on every system.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    /// `\` separates folders (Windows). Elsewhere it is part of a name.
    pub backslash_separates: bool,
    /// Names match whatever their case (Windows file systems).
    pub ignore_case: bool,
    /// `[abc]` is a character class. Windows shells have no such thing.
    pub brackets: bool,
}

impl Rules {
    pub const UNIX: Rules = Rules {
        backslash_separates: false,
        ignore_case: false,
        brackets: true,
    };
    pub const WINDOWS: Rules = Rules {
        backslash_separates: true,
        ignore_case: true,
        brackets: false,
    };

    pub fn native() -> Rules {
        if cfg!(windows) {
            Rules::WINDOWS
        } else {
            Rules::UNIX
        }
    }

    fn is_sep(self, c: char) -> bool {
        c == '/' || (self.backslash_separates && c == '\\')
    }

    fn is_wild(self, c: char) -> bool {
        c == '*' || c == '?' || (self.brackets && c == '[')
    }
}

pub fn has_wildcard(text: &str, rules: Rules) -> bool {
    text.chars().any(|c| rules.is_wild(c))
}

/// Split a pattern into the folder to start from (everything before the
/// first part with a wildcard) and the parts left to match.
/// `C:\Photos\2026\*.jpg` gives `C:\Photos\2026` and `["*.jpg"]`.
pub fn split_pattern(pattern: &str, rules: Rules) -> (String, Vec<String>) {
    let Some(first_wild) = pattern.char_indices().find(|(_, c)| rules.is_wild(*c)) else {
        return (pattern.to_string(), Vec::new());
    };
    let cut = pattern[..first_wild.0]
        .char_indices()
        .rfind(|(_, c)| rules.is_sep(*c))
        .map(|(i, _)| i);
    let (base, rest) = match cut {
        None => (String::new(), pattern),
        // A pattern at the root (`/*.jpg`) starts from the root itself.
        Some(0) => (pattern[..1].to_string(), &pattern[1..]),
        Some(i) => {
            let base = &pattern[..i];
            // `C:\*.jpg`: the drive's root, not the drive's current folder.
            let base = if base.len() == 2 && base.ends_with(':') {
                &pattern[..=i]
            } else {
                base
            };
            (base.to_string(), &pattern[i + 1..])
        }
    };
    let parts = rest
        .split(|c| rules.is_sep(c))
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    (base, parts)
}

/// Match one name against one part of a pattern: `*` is any run of
/// characters, `?` is one character, `[abc]`, `[a-z]` and `[!a]` are
/// classes where the rules allow them.
pub fn wildcard_match(pattern: &str, name: &str, rules: Rules) -> bool {
    let fold = |s: &str| -> Vec<char> {
        if rules.ignore_case {
            s.chars().flat_map(char::to_lowercase).collect()
        } else {
            s.chars().collect()
        }
    };
    matches(&fold(pattern), &fold(name), rules)
}

fn matches(p: &[char], n: &[char], rules: Rules) -> bool {
    // Iterative, with one backtrack point for the latest `*`: linear in
    // practice and no recursion on long names.
    let (mut pi, mut ni) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ni < n.len() {
        if pi < p.len() {
            match p[pi] {
                '*' => {
                    star = Some((pi, ni));
                    pi += 1;
                    continue;
                }
                '?' => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                '[' if rules.brackets => {
                    if let Some((hit, next)) = class(p, pi, n[ni]) {
                        if hit {
                            pi = next;
                            ni += 1;
                            continue;
                        }
                    } else if n[ni] == '[' {
                        // No closing bracket: a literal `[`.
                        pi += 1;
                        ni += 1;
                        continue;
                    }
                }
                c if c == n[ni] => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                _ => {}
            }
        }
        match star {
            Some((sp, sn)) => {
                pi = sp + 1;
                ni = sn + 1;
                star = Some((sp, sn + 1));
            }
            None => return false,
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

/// A `[...]` class starting at `p[at]`: whether `c` is in it, and the index
/// after it. None when there is no closing bracket.
fn class(p: &[char], at: usize, c: char) -> Option<(bool, usize)> {
    let mut i = at + 1;
    let negate = matches!(p.get(i), Some('!') | Some('^'));
    if negate {
        i += 1;
    }
    let start = i;
    let mut hit = false;
    while i < p.len() {
        if p[i] == ']' && i > start {
            return Some((hit != negate, i + 1));
        }
        if i + 2 < p.len() && p[i + 1] == '-' && p[i + 2] != ']' {
            if p[i] <= c && c <= p[i + 2] {
                hit = true;
            }
            i += 3;
        } else {
            if p[i] == c {
                hit = true;
            }
            i += 1;
        }
    }
    None
}

/// One thing found while expanding the arguments. `verify` counts the
/// skipped files and subfolders; the paths are there for the tests.
#[derive(Debug)]
#[allow(dead_code)]
pub enum Found {
    /// A file to send.
    Check(PathBuf),
    /// A file in a folder or matched by a pattern that Check does not read.
    Skipped(PathBuf),
    /// A folder that was not opened because `--recursive` was not given.
    Subfolder(PathBuf),
    /// An argument or folder that produced nothing, or could not be read.
    Problem(String, Failure),
    /// Something the person should know, for stderr.
    Note(String),
}

fn canonical(dir: &Path) -> PathBuf {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// Walks the arguments and reports each [`Found`] to `visit` as it goes.
pub struct Expander<F: FnMut(Found) -> ControlFlow<()>> {
    recursive: bool,
    rules: Rules,
    visit: F,
    /// Folders already read for this argument, by canonical path, so a
    /// loop is read once.
    seen: HashSet<PathBuf>,
    /// Folders already searched by a `**` in this argument.
    seen_deep: HashSet<PathBuf>,
    /// Files sent from the argument being expanded.
    sent: usize,
    /// True once any argument was a folder or a pattern.
    pub expanded: bool,
}

impl<F: FnMut(Found) -> ControlFlow<()>> Expander<F> {
    pub fn new(recursive: bool, rules: Rules, visit: F) -> Self {
        Self {
            recursive,
            rules,
            visit,
            seen: HashSet::new(),
            seen_deep: HashSet::new(),
            sent: 0,
            expanded: false,
        }
    }

    fn emit(&mut self, found: Found) -> ControlFlow<()> {
        if matches!(found, Found::Check(_)) {
            self.sent += 1;
        }
        (self.visit)(found)
    }

    /// Expand every argument in order.
    pub fn run(&mut self, args: &[PathBuf]) -> ControlFlow<()> {
        for arg in args {
            self.arg(arg)?;
        }
        ControlFlow::Continue(())
    }

    fn arg(&mut self, arg: &Path) -> ControlFlow<()> {
        // Each argument stands alone: a folder named twice is read twice,
        // as it would be if the shell had expanded it.
        self.seen.clear();
        self.seen_deep.clear();
        if let Ok(meta) = std::fs::metadata(arg) {
            if meta.is_dir() {
                self.expanded = true;
                self.sent = 0;
                self.folder(arg)?;
                if self.sent == 0 {
                    let label = arg.display().to_string();
                    let why = if self.recursive {
                        format!(
                            "no files Check reads ({SUPPORTED_LABEL}) in this folder or below it"
                        )
                    } else {
                        format!("no files Check reads ({SUPPORTED_LABEL}) in this folder; add --recursive to look in its subfolders")
                    };
                    return self.emit(Found::Problem(
                        label.clone(),
                        Failure::new(Exit::File, format!("{label}: {why}")),
                    ));
                }
                return ControlFlow::Continue(());
            }
            return self.emit(Found::Check(arg.to_path_buf()));
        }
        let text = arg.to_string_lossy();
        if has_wildcard(&text, self.rules) {
            self.expanded = true;
            self.sent = 0;
            let mut matched = false;
            let (base, parts) = split_pattern(&text, self.rules);
            self.pattern(Path::new(&base), &parts, &mut matched)?;
            if self.sent == 0 {
                let label = text.into_owned();
                let why = if matched {
                    format!("nothing that matches is a file Check reads ({SUPPORTED_LABEL})")
                } else {
                    "no files match this pattern".to_string()
                };
                return self.emit(Found::Problem(
                    label.clone(),
                    Failure::new(Exit::File, format!("{label}: {why}")),
                ));
            }
            return ControlFlow::Continue(());
        }
        // Missing: sent anyway, so the usual "no such file" failure (exit 4)
        // is reported for it in its place.
        self.emit(Found::Check(arg.to_path_buf()))
    }

    /// One folder's entries, sorted by name. Hidden entries are left out.
    fn listing(&mut self, dir: &Path) -> Result<Vec<(OsString, bool)>, Failure> {
        let read_from = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let entries = std::fs::read_dir(read_from).map_err(|e| {
            Failure::new(
                Exit::File,
                format!("{}: cannot read this folder: {e}", read_from.display()),
            )
        })?;
        let mut out: Vec<(OsString, bool)> = entries
            .flatten()
            .filter(|e| !is_hidden(&e.file_name()))
            .map(|e| {
                // metadata() follows links, so a link to a folder is a folder.
                let is_dir = std::fs::metadata(e.path()).is_ok_and(|m| m.is_dir());
                (e.file_name(), is_dir)
            })
            .collect();
        out.sort();
        Ok(out)
    }

    /// False if this folder was read before (a link that loops back).
    fn first_visit(&mut self, dir: &Path) -> bool {
        self.seen.insert(canonical(dir))
    }

    fn folder(&mut self, dir: &Path) -> ControlFlow<()> {
        if !self.first_visit(dir) {
            return self.emit(Found::Note(format!(
                "{}: already read through another path (a folder link loops back), so not read again",
                dir.display()
            )));
        }
        let entries = match self.listing(dir) {
            Ok(e) => e,
            Err(f) => return self.emit(Found::Problem(dir.display().to_string(), f)),
        };
        for (name, is_dir) in entries {
            let path = dir.join(&name);
            if is_dir {
                if self.recursive {
                    self.folder(&path)?;
                } else {
                    self.emit(Found::Subfolder(path))?;
                }
            } else if is_supported(&path) {
                self.emit(Found::Check(path))?;
            } else {
                self.emit(Found::Skipped(path))?;
            }
        }
        ControlFlow::Continue(())
    }

    /// Match `parts` below `dir`. `**` matches any number of folders.
    fn pattern(&mut self, dir: &Path, parts: &[String], matched: &mut bool) -> ControlFlow<()> {
        let Some((part, rest)) = parts.split_first() else {
            // The whole pattern matched this path.
            *matched = true;
            return match std::fs::metadata(dir) {
                Ok(m) if m.is_dir() => self.folder(dir),
                _ if is_supported(dir) => self.emit(Found::Check(dir.to_path_buf())),
                _ => self.emit(Found::Skipped(dir.to_path_buf())),
            };
        };
        if part == "**" {
            if !self.seen_deep.insert(canonical(dir)) {
                return ControlFlow::Continue(());
            }
            // Zero folders here, then each subfolder with `**` still to match.
            self.pattern(dir, rest, matched)?;
            let Ok(entries) = self.listing(dir) else {
                return ControlFlow::Continue(());
            };
            for (name, is_dir) in entries {
                if is_dir {
                    self.pattern(&dir.join(name), parts, matched)?;
                }
            }
            return ControlFlow::Continue(());
        }
        if !has_wildcard(part, self.rules) {
            let next = dir.join(part);
            if std::fs::symlink_metadata(&next).is_ok() {
                return self.pattern(&next, rest, matched);
            }
            return ControlFlow::Continue(());
        }
        let Ok(entries) = self.listing(dir) else {
            return ControlFlow::Continue(());
        };
        for (name, is_dir) in entries {
            if !rest.is_empty() && !is_dir {
                continue;
            }
            if wildcard_match(part, &name.to_string_lossy(), self.rules) {
                self.pattern(&dir.join(name), rest, matched)?;
            }
        }
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"x").unwrap();
    }

    /// Run the expander and return what it found, as short strings with
    /// paths relative to `root` and `/` as the separator.
    fn expand(root: &Path, args: &[&str], recursive: bool, rules: Rules) -> Vec<String> {
        let mut out = Vec::new();
        let rel = |p: &Path| {
            p.strip_prefix(root)
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/")
        };
        let args: Vec<PathBuf> = args.iter().map(|a| root.join(a)).collect();
        let mut ex = Expander::new(recursive, rules, |f| {
            out.push(match f {
                Found::Check(p) => format!("check {}", rel(&p)),
                Found::Skipped(p) => format!("skip {}", rel(&p)),
                Found::Subfolder(p) => format!("subfolder {}", rel(&p)),
                Found::Problem(_, f) => format!("problem {}", f.exit.code()),
                Found::Note(_) => "note".to_string(),
            });
            ControlFlow::Continue(())
        });
        let _ = ex.run(&args);
        out
    }

    fn tree() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        for f in [
            "b.jpg",
            "a.PNG",
            "c.txt",
            ".hidden.jpg",
            "notes",
            "sub/d.pdf",
            "sub/e.heic",
            "sub/deeper/f.webp",
            ".git/g.jpg",
        ] {
            touch(&r.join(f));
        }
        d
    }

    #[test]
    fn the_list_matches_the_app() {
        // Both cli/ and src-tauri/ (which builds this file too) sit beside ui/.
        let ts = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/lib/supportedFormats.ts"),
        )
        .expect("ui/src/lib/supportedFormats.ts");
        let block = ts
            .split("SUPPORTED_EXTENSIONS = [")
            .nth(1)
            .and_then(|s| s.split(']').next())
            .expect("the SUPPORTED_EXTENSIONS array");
        let mut theirs: Vec<String> = block
            .split(',')
            .map(|s| s.trim().trim_matches('\'').trim_matches('"').to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let mut ours: Vec<String> = SUPPORTED_EXTENSIONS.iter().map(|s| s.to_string()).collect();
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs);
        assert!(ts.contains(&format!("'{SUPPORTED_LABEL}'")));
    }

    #[test]
    fn supported_is_by_extension_and_any_case() {
        for yes in [
            "a.jpg", "A.JPEG", "x/y.Png", "s.tif", "d.pdf", "p.heif", "c.MP4", "c.mov", "n.m4a",
        ] {
            assert!(is_supported(Path::new(yes)), "{yes}");
        }
        for no in [
            "a.txt",
            "jpg",
            ".jpg",
            "a.jpg.bak",
            "a.",
            "a.mkv",
            "a.wav",
            "a.dng",
        ] {
            assert!(!is_supported(Path::new(no)), "{no}");
        }
    }

    #[test]
    fn a_folder_is_read_one_level_in_sorted_order() {
        let d = tree();
        assert_eq!(
            expand(d.path(), &[""], false, Rules::native()),
            [
                "check a.PNG",
                "check b.jpg",
                "skip c.txt",
                "skip notes",
                "subfolder sub",
            ]
        );
    }

    #[test]
    fn recursive_goes_all_the_way_down_and_leaves_hidden_folders_out() {
        let d = tree();
        assert_eq!(
            expand(d.path(), &[""], true, Rules::native()),
            [
                "check a.PNG",
                "check b.jpg",
                "skip c.txt",
                "skip notes",
                "check sub/d.pdf",
                "check sub/deeper/f.webp",
                "check sub/e.heic",
            ]
        );
    }

    #[test]
    fn a_folder_with_nothing_to_check_is_a_file_problem() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("empty/readme.txt"));
        assert_eq!(
            expand(d.path(), &["empty"], false, Rules::native()),
            ["skip empty/readme.txt", "problem 4"]
        );
    }

    #[test]
    fn a_named_file_is_sent_whatever_its_type() {
        let d = tree();
        assert_eq!(
            expand(d.path(), &["c.txt", "missing.jpg"], false, Rules::native()),
            ["check c.txt", "check missing.jpg"]
        );
    }

    #[test]
    fn a_pattern_is_expanded_and_filtered() {
        let d = tree();
        assert_eq!(
            expand(d.path(), &["*"], false, Rules::native()),
            [
                "check a.PNG",
                "check b.jpg",
                "skip c.txt",
                "skip notes",
                "check sub/d.pdf",
                "subfolder sub/deeper",
                "check sub/e.heic",
            ]
        );
        assert_eq!(
            expand(d.path(), &["sub/*.pdf"], false, Rules::native()),
            ["check sub/d.pdf"]
        );
        assert_eq!(
            expand(d.path(), &["**/*.webp"], false, Rules::native()),
            ["check sub/deeper/f.webp"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_bracket_class_is_a_pattern_on_unix() {
        let d = tree();
        assert_eq!(
            expand(d.path(), &["[ab].*"], false, Rules::UNIX),
            ["check a.PNG", "check b.jpg"]
        );
    }

    #[test]
    fn a_pattern_that_matches_nothing_is_a_file_problem() {
        let d = tree();
        assert_eq!(
            expand(d.path(), &["*.gif"], false, Rules::native()),
            ["problem 4"]
        );
        assert_eq!(
            expand(d.path(), &["*.txt"], false, Rules::native()),
            ["skip c.txt", "problem 4"]
        );
    }

    #[test]
    fn a_name_that_exists_is_not_read_as_a_pattern() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("photo[1].jpg"));
        touch(&d.path().join("photo1.jpg"));
        assert_eq!(
            expand(d.path(), &["photo[1].jpg"], false, Rules::UNIX),
            ["check photo[1].jpg"]
        );
    }

    #[test]
    fn windows_rules_ignore_case_and_have_no_brackets() {
        assert!(wildcard_match("*.JPG", "img_0001.jpg", Rules::WINDOWS));
        assert!(!wildcard_match("*.JPG", "img_0001.jpg", Rules::UNIX));
        assert!(wildcard_match(
            "IMG_????.jpg",
            "IMG_0001.jpg",
            Rules::WINDOWS
        ));
        assert!(!wildcard_match(
            "IMG_????.jpg",
            "IMG_001.jpg",
            Rules::WINDOWS
        ));
        // `[` is an ordinary character in a Windows pattern.
        assert!(wildcard_match(
            "photo[1]*.jpg",
            "photo[1] copy.jpg",
            Rules::WINDOWS
        ));
        assert!(!has_wildcard("photo[1].jpg", Rules::WINDOWS));
        assert!(has_wildcard("photo[1].jpg", Rules::UNIX));
        assert!(wildcard_match("photo[0-9].jpg", "photo7.jpg", Rules::UNIX));
        assert!(wildcard_match("photo[!0-9].jpg", "photoX.jpg", Rules::UNIX));
        assert!(wildcard_match("a*b*c", "aXXbYYbZc", Rules::UNIX));
        assert!(!wildcard_match("a*b*c", "aXXbYYbZ", Rules::UNIX));
    }

    #[test]
    fn windows_patterns_split_on_either_slash() {
        assert_eq!(
            split_pattern(r"C:\Users\me\Pictures\*.jpg", Rules::WINDOWS),
            (
                r"C:\Users\me\Pictures".to_string(),
                vec!["*.jpg".to_string()]
            )
        );
        assert_eq!(
            split_pattern(r"C:\*.jpg", Rules::WINDOWS),
            (r"C:\".to_string(), vec!["*.jpg".to_string()])
        );
        assert_eq!(
            split_pattern(r"case\2026/*\*.png", Rules::WINDOWS),
            (
                r"case\2026".to_string(),
                vec!["*".to_string(), "*.png".to_string()]
            )
        );
        assert_eq!(
            split_pattern("*.jpg", Rules::WINDOWS),
            (String::new(), vec!["*.jpg".to_string()])
        );
        // On Unix a backslash is part of a name.
        assert_eq!(
            split_pattern(r"/tmp/a\b/*.jpg", Rules::UNIX),
            (r"/tmp/a\b".to_string(), vec!["*.jpg".to_string()])
        );
        assert_eq!(
            split_pattern("/*.jpg", Rules::UNIX),
            ("/".to_string(), vec!["*.jpg".to_string()])
        );
    }

    #[test]
    fn windows_rules_on_a_real_folder() {
        // Case-insensitive matching against real names, on any system.
        let d = tree();
        let pattern = format!("{}{}*.JPG", d.path().display(), std::path::MAIN_SEPARATOR);
        let mut found = Vec::new();
        let mut ex = Expander::new(false, Rules::WINDOWS, |f| {
            if let Found::Check(p) = f {
                found.push(p.file_name().unwrap().to_string_lossy().into_owned());
            }
            ControlFlow::Continue(())
        });
        let _ = ex.run(&[PathBuf::from(pattern)]);
        assert_eq!(found, ["b.jpg"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_link_that_loops_back_is_read_once() {
        let d = tree();
        std::os::unix::fs::symlink(d.path(), d.path().join("sub/loop")).unwrap();
        let found = expand(d.path(), &[""], true, Rules::UNIX);
        assert_eq!(found.iter().filter(|f| *f == "check b.jpg").count(), 1);
        assert!(found.contains(&"note".to_string()), "{found:?}");
        // And through a pattern with **.
        let found = expand(d.path(), &["**/*.webp"], false, Rules::UNIX);
        assert_eq!(found, ["check sub/deeper/f.webp"]);
    }

    #[test]
    fn the_callback_can_stop_the_walk() {
        let d = tree();
        let mut n = 0;
        let mut ex = Expander::new(true, Rules::native(), |f| {
            if matches!(f, Found::Check(_)) {
                n += 1;
                return ControlFlow::Break(());
            }
            ControlFlow::Continue(())
        });
        assert!(ex.run(&[d.path().to_path_buf()]).is_break());
        assert_eq!(n, 1);
    }
}
