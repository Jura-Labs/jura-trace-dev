// SPDX-License-Identifier: AGPL-3.0-or-later
//! Network activity log (W48-17 P13, design pass item 7, BL-NET-001).
//!
//! One row for each connection the app makes to the internet: what for,
//! the site's host name, who started it, a code for what was sent, and the
//! result. Settings shows the list (Privacy and network, Network activity).
//!
//! What a row never holds: image bytes, hashes, coordinates or dates sent,
//! API keys, file names, full addresses (path, query, fragment, user info)
//! or anything that came back. The `sent` column is a code; the UI turns it
//! into a plain sentence.
//!
//! The rows live in their own table, `network_events` (schema v12), not in
//! the hash-chained audit log, because they are pruned (90 days, at most
//! 5,000 rows) and pruning would break the chain.
//!
//! Recording goes through a process-wide sink, set by the desktop app and
//! by the headless API at start. A call site never waits on it or fails
//! because of it: a failed write goes to the app log.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

/// What a connection was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NetPurpose {
    UpdateCheck,
    UpdateDownload,
    SigningTimestamp,
    UrlCheck,
    WatchedLocation,
    RemoteCredentials,
    Weather,
    ReverseImageSearch,
}

impl NetPurpose {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::UpdateCheck => "update_check",
            Self::UpdateDownload => "update_download",
            Self::SigningTimestamp => "signing_timestamp",
            Self::UrlCheck => "url_check",
            Self::WatchedLocation => "watched_location",
            Self::RemoteCredentials => "remote_credentials",
            Self::Weather => "weather",
            Self::ReverseImageSearch => "reverse_image_search",
        }
    }

    /// Every purpose, for the list filter and its validation.
    pub(crate) const ALL: [NetPurpose; 8] = [
        Self::UpdateCheck,
        Self::UpdateDownload,
        Self::SigningTimestamp,
        Self::UrlCheck,
        Self::WatchedLocation,
        Self::RemoteCredentials,
        Self::Weather,
        Self::ReverseImageSearch,
    ];
}

/// Who started the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartedBy {
    You,
    Automatic,
}

impl StartedBy {
    fn as_str(self) -> &'static str {
        match self {
            Self::You => "you",
            Self::Automatic => "automatic",
        }
    }
}

/// What was sent, as a code. Never the values themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    /// App version, operating system, architecture and bundle type.
    VersionAndPlatform,
    /// An RFC 3161 time-stamp request: a hash of the signature.
    SignatureHash,
    /// A plain request for the address; nothing about you or your files.
    RequestOnly,
    /// The photo's location and date (weather).
    LocationAndDate,
    /// A copy of the image (reverse image search).
    ImageCopy,
}

impl Sent {
    fn as_str(self) -> &'static str {
        match self {
            Self::VersionAndPlatform => "version_and_platform",
            Self::SignatureHash => "signature_hash",
            Self::RequestOnly => "request_only",
            Self::LocationAndDate => "location_and_date",
            Self::ImageCopy => "image_copy",
        }
    }
}

/// How the connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Ok,
    Failed,
    RefusedPrivateAddress,
    TooLarge,
    TimedOut,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::RefusedPrivateAddress => "refused_private_address",
            Self::TooLarge => "too_large",
            Self::TimedOut => "timed_out",
        }
    }
}

/// One connection. `host` and `hops` are host names only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NetEvent {
    pub purpose: NetPurpose,
    pub host: String,
    /// Hosts the request was redirected to, in order.
    pub hops: Vec<String>,
    pub started_by: StartedBy,
    pub sent: Sent,
    pub outcome: Outcome,
    pub bytes_in: Option<u64>,
}

impl NetEvent {
    pub(crate) fn new(
        purpose: NetPurpose,
        host: impl Into<String>,
        started_by: StartedBy,
        sent: Sent,
        outcome: Outcome,
    ) -> Self {
        Self {
            purpose,
            host: host.into(),
            hops: Vec::new(),
            started_by,
            sent,
            outcome,
            bytes_in: None,
        }
    }
}

/// The host name of an address, lower case, and nothing else: no scheme,
/// port, path, query, fragment or user info. `None` when there is no host.
pub(crate) fn host_only(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    url.host_str()
        .map(|h| {
            h.trim_matches(|c| c == '[' || c == ']')
                .to_ascii_lowercase()
        })
        .filter(|h| !h.is_empty())
}

/// Where rows go.
pub(crate) trait NetLog: Send + Sync {
    fn record(&self, event: &NetEvent);
}

static SINK: RwLock<Option<Arc<dyn NetLog>>> = RwLock::new(None);

#[cfg(test)]
thread_local! {
    static TEST_SINK: std::cell::RefCell<Option<Arc<dyn NetLog>>> =
        const { std::cell::RefCell::new(None) };
}

/// Set (or replace, when the database moves) the process-wide sink.
pub(crate) fn set_sink(sink: Arc<dyn NetLog>) {
    match SINK.write() {
        Ok(mut s) => *s = Some(sink),
        Err(poisoned) => *poisoned.into_inner() = Some(sink),
    }
}

/// Record one connection. Never fails and never blocks the caller on an
/// error: problems go to the app log.
pub(crate) fn record(event: NetEvent) {
    #[cfg(test)]
    {
        let used = TEST_SINK.with(|s| {
            if let Some(sink) = s.borrow().as_ref() {
                sink.record(&event);
                true
            } else {
                false
            }
        });
        if used {
            return;
        }
    }
    let sink = match SINK.read() {
        Ok(s) => s.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };
    if let Some(sink) = sink {
        sink.record(&event);
    }
}

/// A test sink that keeps rows in memory, for this thread only.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct MemoryNetLog {
    pub rows: std::sync::Mutex<Vec<NetEvent>>,
}

#[cfg(test)]
impl NetLog for MemoryNetLog {
    fn record(&self, event: &NetEvent) {
        self.rows.lock().unwrap().push(event.clone());
    }
}

/// Install a memory sink for this thread and return it.
#[cfg(test)]
pub(crate) fn capture() -> Arc<MemoryNetLog> {
    let sink = Arc::new(MemoryNetLog::default());
    let dyn_sink: Arc<dyn NetLog> = sink.clone();
    TEST_SINK.with(|s| *s.borrow_mut() = Some(dyn_sink));
    sink
}

/// Keep rows for this many days.
pub(crate) const RETENTION_DAYS: i64 = 90;
/// Keep at most this many rows.
pub(crate) const MAX_ROWS: i64 = 5_000;

/// Insert one row on an open connection, then prune.
pub(crate) fn insert(
    conn: &rusqlite::Connection,
    event: &NetEvent,
    mode: &str,
    at: chrono::DateTime<chrono::Utc>,
) -> rusqlite::Result<()> {
    let hops = if event.hops.is_empty() {
        None
    } else {
        Some(serde_json::to_string(&event.hops).unwrap_or_else(|_| "[]".to_string()))
    };
    conn.execute(
        "INSERT INTO network_events
            (at, purpose, host, hops, started_by, sent, outcome, bytes_in, mode)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            event.purpose.as_str(),
            event.host,
            hops,
            event.started_by.as_str(),
            event.sent.as_str(),
            event.outcome.as_str(),
            event.bytes_in.map(|b| b as i64),
            mode,
        ],
    )?;
    prune(conn, at)
}

/// Delete rows older than [`RETENTION_DAYS`] and all but the newest
/// [`MAX_ROWS`].
pub(crate) fn prune(
    conn: &rusqlite::Connection,
    now: chrono::DateTime<chrono::Utc>,
) -> rusqlite::Result<()> {
    let cutoff = (now - chrono::Duration::days(RETENTION_DAYS))
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    conn.execute("DELETE FROM network_events WHERE at < ?1", [cutoff])?;
    conn.execute(
        "DELETE FROM network_events WHERE id NOT IN
            (SELECT id FROM network_events ORDER BY id DESC LIMIT ?1)",
        [MAX_ROWS],
    )?;
    Ok(())
}

/// The sink used by the desktop app and the headless API: a short-lived
/// connection of its own to the app database for each row, so a call site
/// never waits on the app state's lock. Rows are rare (one per connection
/// the app makes), so opening a connection each time costs little.
pub(crate) struct DbNetLog {
    db_path: PathBuf,
    /// The directory holding `network_mode.json`; `None` when unknown.
    mode_dir: Option<PathBuf>,
}

impl DbNetLog {
    pub(crate) fn new(db_path: PathBuf, mode_dir: Option<PathBuf>) -> Self {
        Self { db_path, mode_dir }
    }

    fn mode(&self) -> &'static str {
        match &self.mode_dir {
            Some(dir) if crate::network_mode::is_enhanced(dir) => "enhanced",
            Some(_) => "standard",
            None => "unknown",
        }
    }
}

impl NetLog for DbNetLog {
    fn record(&self, event: &NetEvent) {
        let result = rusqlite::Connection::open(&self.db_path).and_then(|conn| {
            conn.busy_timeout(std::time::Duration::from_secs(2))?;
            insert(&conn, event, self.mode(), chrono::Utc::now())
        });
        if let Err(e) = result {
            log::warn!(
                "Network activity: could not record a {} row: {e}",
                event.purpose.as_str()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> rusqlite::Connection {
        let c = rusqlite::Connection::open_in_memory().unwrap();
        c.execute_batch(crate::db::NETWORK_EVENTS_SCHEMA).unwrap();
        c
    }

    #[test]
    fn host_only_drops_everything_but_the_host() {
        assert_eq!(
            host_only("https://user:secret@Example.ORG:8443/a/b.jpg?key=AIza123&lat=55.6#frag"),
            Some("example.org".to_string())
        );
        assert_eq!(host_only("http://[::1]:80/x"), Some("::1".to_string()));
        assert_eq!(host_only("not a url"), None);
        assert_eq!(host_only("file:///etc/passwd"), None);
    }

    #[test]
    fn a_row_holds_only_codes_and_the_host() {
        let c = conn();
        let mut ev = NetEvent::new(
            NetPurpose::Weather,
            host_only(
                "https://archive-api.open-meteo.com/v1/archive?latitude=55.67&longitude=12.56",
            )
            .unwrap(),
            StartedBy::You,
            Sent::LocationAndDate,
            Outcome::Ok,
        );
        ev.hops = vec!["cdn.example.net".into()];
        let now = chrono::Utc::now();
        insert(&c, &ev, "enhanced", now).unwrap();
        let row: (
            String,
            String,
            Option<String>,
            String,
            String,
            String,
            String,
        ) = c
            .query_row(
                "SELECT purpose, host, hops, started_by, sent, outcome, mode FROM network_events",
                [],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(row.0, "weather");
        assert_eq!(row.1, "archive-api.open-meteo.com");
        assert_eq!(row.2.as_deref(), Some("[\"cdn.example.net\"]"));
        assert_eq!(row.3, "you");
        assert_eq!(row.4, "location_and_date");
        assert_eq!(row.5, "ok");
        assert_eq!(row.6, "enhanced");
        // Nothing anywhere in the row carries the coordinates.
        let all: String = c
            .query_row(
                "SELECT at || purpose || host || coalesce(hops,'') || started_by || sent || outcome || mode FROM network_events",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!all.contains("55.67") && !all.contains("12.56"));
    }

    #[test]
    fn prunes_by_age_and_by_count() {
        let c = conn();
        let now = chrono::Utc::now();
        let ev = NetEvent::new(
            NetPurpose::UrlCheck,
            "example.org",
            StartedBy::You,
            Sent::RequestOnly,
            Outcome::Ok,
        );
        insert(
            &c,
            &ev,
            "standard",
            now - chrono::Duration::days(RETENTION_DAYS + 1),
        )
        .unwrap();
        // The old row is pruned when the next one goes in.
        insert(&c, &ev, "standard", now).unwrap();
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM network_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);

        for _ in 0..(MAX_ROWS + 10) {
            c.execute(
                "INSERT INTO network_events (at, purpose, host, started_by, sent, outcome, mode)
                 VALUES (?1, 'url_check', 'example.org', 'you', 'request_only', 'ok', 'standard')",
                [now.to_rfc3339()],
            )
            .unwrap();
        }
        prune(&c, now).unwrap();
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM network_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, MAX_ROWS);
    }

    #[test]
    fn the_test_sink_captures_rows_on_this_thread() {
        let sink = capture();
        record(NetEvent::new(
            NetPurpose::UpdateCheck,
            "juralabs.org",
            StartedBy::Automatic,
            Sent::VersionAndPlatform,
            Outcome::Ok,
        ));
        assert_eq!(sink.rows.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_db_sink_writes_to_the_app_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let db = crate::db::Database::open(&path).unwrap();
        let sink = DbNetLog::new(path, Some(dir.path().to_path_buf()));
        sink.record(&NetEvent::new(
            NetPurpose::SigningTimestamp,
            "timestamp.digicert.com",
            StartedBy::You,
            Sent::SignatureHash,
            Outcome::Ok,
        ));
        let rows = db.list_network_events(10, 0, None).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].host, "timestamp.digicert.com");
        // No network_mode.json reads as Enhanced, the default.
        assert_eq!(rows[0].mode, "enhanced");
        db.clear_network_events().unwrap();
        assert!(db.list_network_events(10, 0, None).unwrap().is_empty());
    }
}

/// Completeness guard (W48-17 P13). Every file that can open a connection
/// to the internet has been reviewed and records a row. This reads the
/// source, so it cannot see calls made inside dependencies; it pins the
/// Cargo features and the web view's permissions for those instead.
#[cfg(test)]
mod net_log_guard {
    use std::path::{Path, PathBuf};

    /// Files that build an HTTP client, and why each is allowed.
    /// `true`: connects to the internet, so it must call `net_log::record`.
    /// `false`: talks to this computer only (the sidecar or the local API).
    const REVIEWED_CLIENTS: &[(&str, bool)] = &[
        ("lib.rs", true),                 // weather; also the sidecar probe on 127.0.0.1
        ("monitor_scheduler.rs", true), // Fetcher: URL check, Watched Locations, online credentials
        ("ris.rs", true),               // reverse image search
        ("headless.rs", false),         // probes the local REST API on 127.0.0.1
        ("sidecar.rs", false),          // the analysis sidecar on 127.0.0.1
        ("sidecar_supervisor.rs", false), // the analysis sidecar on 127.0.0.1
    ];

    /// Files with an outbound URL constant, and the file that records it.
    const REVIEWED_URL_CONSTS: &[&str] = &[
        "c2pa.rs", // TSA_URL (recorded in sign_file_how); IPTC_DST is a vocabulary name, not fetched
        "ris.rs",  // GOOGLE_VISION_URL, TINEYE_SEARCH_URL
        "verify/pipeline.rs", // a test address only
        "verify/ai_labels.rs", // XMP namespace names (TC260, IPTC), not fetched
    ];

    /// HTTP client crates that would bypass the reviewed call sites.
    const OTHER_HTTP_CRATES: &[&str] = &[
        "ureq",
        "hyper",
        "isahc",
        "surf",
        "curl",
        "attohttpc",
        "awc",
        "minreq",
        "http-req",
        "reqwless",
        "async-h1",
        "hyper-util",
    ];

    fn src_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
    }

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                rust_files(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }

    fn rel(p: &Path) -> String {
        p.strip_prefix(src_dir())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    }

    #[test]
    fn every_http_client_is_in_a_reviewed_file() {
        let mut files = Vec::new();
        rust_files(&src_dir(), &mut files);
        let builds_client = |t: &str| {
            [
                "reqwest::Client::builder(",
                "reqwest::Client::new(",
                "reqwest::blocking::Client::builder(",
                "reqwest::blocking::Client::new(",
                "ClientBuilder::new(",
                "reqwest::get(",
                "reqwest::blocking::get(",
            ]
            .iter()
            .any(|p| t.contains(p))
        };
        for f in files {
            let name = rel(&f);
            if name == "net_log.rs" {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            if !builds_client(&text) {
                continue;
            }
            let reviewed = REVIEWED_CLIENTS.iter().find(|(n, _)| *n == name);
            let Some((_, outbound)) = reviewed else {
                panic!(
                    "{name} builds an HTTP client but is not in the reviewed list. \
                     If it connects to the internet, record a network activity row \
                     (net_log::record) and add it to REVIEWED_CLIENTS."
                );
            };
            if *outbound {
                assert!(
                    text.contains("net_log::record"),
                    "{name} connects to the internet but records no network activity row"
                );
            }
        }
    }

    #[test]
    fn every_outbound_url_constant_is_reviewed() {
        let mut files = Vec::new();
        rust_files(&src_dir(), &mut files);
        let url_const = |t: &str| {
            t.lines().any(|l| {
                let l = l.trim_start();
                let l = l.strip_prefix("pub ").unwrap_or(l);
                let l = l.strip_prefix("pub(crate) ").unwrap_or(l);
                l.starts_with("const ")
                    && (l.contains(": &str = \"https://") || l.contains(": &str = \"http://"))
            })
        };
        for f in files {
            let name = rel(&f);
            let text = std::fs::read_to_string(&f).unwrap();
            if url_const(&text) {
                assert!(
                    REVIEWED_URL_CONSTS.contains(&name.as_str()),
                    "{name} names an outbound address in a constant but is not reviewed"
                );
            }
        }
    }

    #[test]
    fn cargo_adds_no_network_feature_or_http_crate() {
        let cargo =
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
                .unwrap();
        // Dependency lines start with the crate name and an equals sign.
        for line in cargo.lines() {
            let name = line.split('=').next().unwrap_or("").trim();
            // One exception: hyper-util's proxy matcher only, so net_guard
            // reads the proxy settings exactly as reqwest does. It must
            // carry no client feature, and only net_guard may use it.
            if name == "hyper-util"
                && line.contains(r#"features = ["client-proxy", "client-proxy-system"]"#)
            {
                continue;
            }
            assert!(
                !OTHER_HTTP_CRATES.contains(&name),
                "{name} is an HTTP client crate; outbound calls must go through reviewed sites"
            );
        }
        let c2pa: Vec<&str> = cargo
            .lines()
            .filter(|l| l.trim_start().starts_with("c2pa ") || l.trim_start().starts_with("c2pa="))
            .collect();
        assert_eq!(c2pa.len(), 1, "one c2pa dependency line");
        let features = c2pa[0]
            .split("features")
            .nth(1)
            .unwrap_or("")
            .split(']')
            .next()
            .unwrap_or("");
        let listed: Vec<&str> = features
            .split('"')
            .filter(|f| {
                !f.trim().is_empty() && !f.contains('[') && !f.contains(',') && !f.contains('=')
            })
            .collect();
        assert_eq!(
            listed,
            vec!["file_io", "pdf"],
            "c2pa features changed; a new one may fetch remote manifests or OCSP"
        );
    }

    /// hyper-util is a dependency only for its proxy matcher. Nothing may
    /// use it to connect.
    #[test]
    fn hyper_util_is_used_only_for_the_proxy_matcher() {
        let mut files = Vec::new();
        rust_files(&src_dir(), &mut files);
        for f in files {
            let name = rel(&f);
            if name == "net_log.rs" {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            for line in text.lines().filter(|l| l.contains("hyper_util::")) {
                assert!(
                    name == "net_guard.rs"
                        && line.trim() == "use hyper_util::client::proxy::matcher::Matcher;",
                    "{name} uses hyper_util beyond the proxy matcher: {line}"
                );
            }
        }
    }

    #[test]
    fn the_web_view_cannot_call_the_updater() {
        let caps = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities/default.json"),
        )
        .unwrap();
        assert!(
            !caps.contains("\"updater:"),
            "the update check runs in Rust so it is listed; the web view must not call the plugin"
        );
    }
}
