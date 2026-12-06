// SPDX-License-Identifier: AGPL-3.0-or-later

//! The network activity list (BL-NET-001).
//!
//! Every outbound connection the app makes is recorded here, in the
//! `network_events` table, so a person can see what went over the internet:
//! when, what for, which site (host name only), what kind of thing was sent,
//! and what happened. The table is separate from the hash-chained audit log,
//! because it is pruned (90 days, 5,000 rows) and pruning would break the
//! chain.
//!
//! **What is never stored.** No full address, path, query or user info; no
//! file names, image bytes, hashes, coordinates, dates sent, keys or
//! response bodies. [`Sent`] is a code that says *what kind* of thing was
//! sent, never the thing.
//!
//! **Where it is recorded.** At the shared layers, so the desktop app, the
//! REST API and the scheduler are all covered:
//! `monitor_scheduler::Fetcher::fetch` (URL check, Watched Locations, online
//! Content Credentials), `c2pa::sign_file_how` (signing timestamp),
//! `fetch_weather_context` in `lib.rs`, the providers in `ris.rs`, and the
//! update check in `update_check.rs`. `tests::outbound_call_sites_are_reviewed`
//! fails when a source file gains an HTTP client and is not on the reviewed
//! list.
//!
//! **How it is written.** [`record`] never blocks the call it describes and
//! never takes the `AppState` lock on the caller's thread: it sends the row
//! down a channel, and one writer thread started by [`start`] locks the
//! state and inserts it. A failed write goes to the app log only.
//!
//! **`record=none`.** A check sent with `record=none` through the API keeps
//! only the time, the purpose and the host: who started it, what was sent,
//! the result, redirects, size and mode are left empty
//! ([`NetEvent::details_kept`]).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use crate::state::AppState;

/// Rows older than this are deleted at startup and on every insert.
pub const RETENTION_DAYS: i64 = 90;

/// At most this many rows are kept; the oldest go first.
pub const MAX_ROWS: i64 = 5_000;

/// Why the app connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    UpdateCheck,
    UpdateDownload,
    /// The RFC 3161 timestamp requested while signing.
    Timestamp,
    UrlCheck,
    WatchedLocation,
    /// Content Credentials a checked file points to online.
    RemoteCredentials,
    Weather,
    ReverseImageSearch,
}

impl Purpose {
    pub const ALL: [Purpose; 8] = [
        Purpose::UpdateCheck,
        Purpose::UpdateDownload,
        Purpose::Timestamp,
        Purpose::UrlCheck,
        Purpose::WatchedLocation,
        Purpose::RemoteCredentials,
        Purpose::Weather,
        Purpose::ReverseImageSearch,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Purpose::UpdateCheck => "update_check",
            Purpose::UpdateDownload => "update_download",
            Purpose::Timestamp => "timestamp",
            Purpose::UrlCheck => "url_check",
            Purpose::WatchedLocation => "watched_location",
            Purpose::RemoteCredentials => "remote_credentials",
            Purpose::Weather => "weather",
            Purpose::ReverseImageSearch => "reverse_image_search",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }
}

/// Who started the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartedBy {
    /// The person asked for it (a button, a command, an API call).
    You,
    /// The app did it on its own (a schedule, a check at launch, a fetch
    /// during a check).
    Automatic,
}

impl StartedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            StartedBy::You => "you",
            StartedBy::Automatic => "automatic",
        }
    }
}

/// What kind of thing was sent. A code; the interface puts it in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    /// App version, operating system, architecture and bundle type.
    VersionAndPlatform,
    /// An RFC 3161 request: a hash of the signature, no file content.
    SignatureHash,
    /// A plain request for an address, nothing else.
    RequestOnly,
    /// A location and a date (the weather lookup).
    LocationAndDate,
    /// A copy of the image (reverse image search).
    ImageCopy,
}

impl Sent {
    pub fn as_str(self) -> &'static str {
        match self {
            Sent::VersionAndPlatform => "version_and_platform",
            Sent::SignatureHash => "signature_hash",
            Sent::RequestOnly => "request_only",
            Sent::LocationAndDate => "location_and_date",
            Sent::ImageCopy => "image_copy",
        }
    }
}

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Failed,
    /// The address was local or private, so no request was sent (the name
    /// was looked up, nothing else).
    RefusedPrivateAddress,
    TooLarge,
    TimedOut,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Failed => "failed",
            Outcome::RefusedPrivateAddress => "refused_private_address",
            Outcome::TooLarge => "too_large",
            Outcome::TimedOut => "timed_out",
        }
    }
}

/// One outbound connection, as a call site describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetEvent {
    pub purpose: Purpose,
    /// Host name only (see [`host_of`]).
    pub host: String,
    /// Hosts of the redirects followed, in order. Hosts only.
    pub hops: Vec<String>,
    pub started_by: StartedBy,
    pub sent: Sent,
    pub outcome: Outcome,
    pub bytes_in: Option<u64>,
    /// False for a check run with `record=none`: only time, purpose and
    /// host are kept.
    pub details_kept: bool,
}

impl NetEvent {
    /// An event for `url`'s host. `url` is reduced to its host here, so a
    /// call site can pass the address it used.
    pub fn new(
        purpose: Purpose,
        url: &str,
        started_by: StartedBy,
        sent: Sent,
        outcome: Outcome,
    ) -> Self {
        Self {
            purpose,
            host: host_of(url),
            hops: Vec::new(),
            started_by,
            sent,
            outcome,
            bytes_in: None,
            details_kept: true,
        }
    }
}

/// The host of an address, lower case, with no scheme, port, path, query,
/// fragment or user info. A string that does not parse as a URL with a
/// host gives `"unknown"`: never the string itself, which could carry a
/// path or a query.
pub fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.trim_end_matches('.').to_ascii_lowercase())
        })
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// A row as written to `network_events`. `None` fields are the ones a
/// `record=none` check does not keep.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkEventRow {
    pub id: i64,
    /// UTC, RFC 3339, seconds.
    pub at: String,
    pub purpose: String,
    pub host: String,
    pub hops: Option<Vec<String>>,
    pub started_by: Option<String>,
    pub sent: Option<String>,
    pub outcome: Option<String>,
    pub bytes_in: Option<i64>,
    /// `standard` or `enhanced`, the network mode when the call was made.
    pub mode: Option<String>,
}

impl NetworkEventRow {
    /// The row for `event` at `at`, in `mode`.
    pub fn from_event(event: &NetEvent, at: String, mode: Option<&str>) -> Self {
        let keep = event.details_kept;
        Self {
            id: 0,
            at,
            purpose: event.purpose.as_str().to_string(),
            host: event.host.clone(),
            hops: (keep && !event.hops.is_empty()).then(|| event.hops.clone()),
            started_by: keep.then(|| event.started_by.as_str().to_string()),
            sent: keep.then(|| event.sent.as_str().to_string()),
            outcome: keep.then(|| event.outcome.as_str().to_string()),
            bytes_in: if keep {
                event.bytes_in.map(|b| i64::try_from(b).unwrap_or(i64::MAX))
            } else {
                None
            },
            mode: if keep { mode.map(str::to_string) } else { None },
        }
    }
}

/// The current time in the column's format.
pub fn now_string() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// The cut-off for [`RETENTION_DAYS`], in the column's format.
pub fn retention_cutoff(now: chrono::DateTime<chrono::Utc>) -> String {
    (now - chrono::Duration::days(RETENTION_DAYS))
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

// ── The sink ─────────────────────────────────────────────────────────────

struct Sink {
    tx: Sender<NetworkEventRow>,
    /// Where `network_mode.json` lives, for the `mode` column.
    mode_dir: Option<PathBuf>,
}

/// The process-wide sink. A `Mutex<Option<_>>` rather than a `OnceLock`, so
/// a second [`start`] (the integration tests start several servers in one
/// process) replaces the first and its writer thread ends.
static SINK: Mutex<Option<Sink>> = Mutex::new(None);

/// Start the writer for `state`'s database. `mode_dir` is the directory
/// holding `network_mode.json` (`AppState::network_mode_dir`). Called from
/// the desktop setup in `lib.rs` and from `headless::run`.
pub fn start(state: Arc<Mutex<AppState>>, mode_dir: Option<PathBuf>) {
    let (tx, rx) = std::sync::mpsc::channel::<NetworkEventRow>();
    let spawned = std::thread::Builder::new()
        .name("network-activity".into())
        .spawn(move || {
            for row in rx {
                let Ok(app) = state.lock() else {
                    log::warn!("Network activity: state lock failed, row not kept");
                    continue;
                };
                if let Err(e) = app.db.insert_network_event(&row) {
                    log::warn!("Network activity: could not write a row: {e}");
                }
            }
        });
    if let Err(e) = spawned {
        log::error!("Network activity: could not start the writer: {e}");
        return;
    }
    let mut sink = SINK.lock().unwrap_or_else(|p| p.into_inner());
    *sink = Some(Sink { tx, mode_dir });
}

/// Record one outbound connection. Never blocks on the database and never
/// fails the call it describes.
pub fn record(event: NetEvent) {
    #[cfg(test)]
    if test_sink::capture(&event) {
        return;
    }
    let sink = SINK.lock().unwrap_or_else(|p| p.into_inner());
    let Some(sink) = sink.as_ref() else {
        log::debug!(
            "Network activity: no sink, {} to {} not kept",
            event.purpose.as_str(),
            event.host
        );
        return;
    };
    let mode = sink.mode_dir.as_deref().map(|d| {
        if crate::network_mode::is_enhanced(d) {
            "enhanced"
        } else {
            "standard"
        }
    });
    let row = NetworkEventRow::from_event(&event, now_string(), mode);
    if sink.tx.send(row).is_err() {
        log::warn!("Network activity: the writer has stopped, row not kept");
    }
}

/// The thread-local sink for unit tests: while [`test_sink::start`] is in
/// effect on a thread, [`record`] on that thread appends here and nothing
/// else.
#[cfg(test)]
pub(crate) mod test_sink {
    use super::NetEvent;
    use std::cell::RefCell;

    thread_local! {
        static EVENTS: RefCell<Option<Vec<NetEvent>>> = const { RefCell::new(None) };
    }

    /// Capture this thread's events from now on, dropping any captured.
    pub(crate) fn start() {
        EVENTS.with(|e| *e.borrow_mut() = Some(Vec::new()));
    }

    /// The events captured on this thread since [`start`].
    pub(crate) fn events() -> Vec<NetEvent> {
        EVENTS.with(|e| e.borrow().clone().unwrap_or_default())
    }

    pub(super) fn capture(event: &NetEvent) -> bool {
        EVENTS.with(|e| match e.borrow_mut().as_mut() {
            Some(v) => {
                v.push(event.clone());
                true
            }
            None => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_of_keeps_the_host_only() {
        assert_eq!(
            host_of("https://user:pw@Example.COM:8443/a/b.jpg?lat=51.5&lon=-0.1#frag"),
            "example.com"
        );
        assert_eq!(
            host_of("http://timestamp.digicert.com"),
            "timestamp.digicert.com"
        );
        assert_eq!(host_of("https://example.org./x"), "example.org");
        assert_eq!(host_of("/Users/someone/secret.jpg"), "unknown");
        assert_eq!(host_of("not a url ?q=1"), "unknown");
        assert_eq!(host_of("file:///etc/passwd"), "unknown");
    }

    #[test]
    fn purpose_strings_round_trip() {
        for p in Purpose::ALL {
            assert_eq!(Purpose::parse(p.as_str()), Some(p));
        }
        assert_eq!(Purpose::parse("telemetry"), None);
    }

    #[test]
    fn unrecorded_event_keeps_time_purpose_and_host_only() {
        let mut ev = NetEvent::new(
            Purpose::RemoteCredentials,
            "https://manifests.example/abc.c2pa?id=1",
            StartedBy::Automatic,
            Sent::RequestOnly,
            Outcome::Ok,
        );
        ev.hops = vec!["cdn.example".into()];
        ev.bytes_in = Some(1234);
        ev.details_kept = false;
        let row = NetworkEventRow::from_event(&ev, "2026-12-06T10:00:00Z".into(), Some("enhanced"));
        assert_eq!(row.purpose, "remote_credentials");
        assert_eq!(row.host, "manifests.example");
        assert_eq!(row.at, "2026-12-06T10:00:00Z");
        assert_eq!(row.hops, None);
        assert_eq!(row.started_by, None);
        assert_eq!(row.sent, None);
        assert_eq!(row.outcome, None);
        assert_eq!(row.bytes_in, None);
        assert_eq!(row.mode, None);
    }

    #[test]
    fn kept_event_has_every_field() {
        let mut ev = NetEvent::new(
            Purpose::UrlCheck,
            "https://example.com/p.jpg",
            StartedBy::You,
            Sent::RequestOnly,
            Outcome::Ok,
        );
        ev.hops = vec!["cdn.example.com".into()];
        ev.bytes_in = Some(10);
        let row = NetworkEventRow::from_event(&ev, "t".into(), Some("standard"));
        assert_eq!(row.hops, Some(vec!["cdn.example.com".to_string()]));
        assert_eq!(row.started_by.as_deref(), Some("you"));
        assert_eq!(row.sent.as_deref(), Some("request_only"));
        assert_eq!(row.outcome.as_deref(), Some("ok"));
        assert_eq!(row.bytes_in, Some(10));
        assert_eq!(row.mode.as_deref(), Some("standard"));
    }

    fn test_state() -> (Arc<Mutex<AppState>>, tempfile::TempDir) {
        use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8};
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let state = AppState {
            db: crate::db::Database::open(&db_path).unwrap(),
            sidecar: crate::sidecar::SidecarClient::new("http://127.0.0.1:9", ""),
            db_path: db_path.to_string_lossy().to_string(),
            network_mode_dir: None,
            licence_tier: crate::LicenceTier::Community,
            sidecar_process: None,
            classifier_model_hash: None,
            univfd_probe_model_hash: None,
            scheduler_handle: None,
            last_heatmap_session: None,
            last_sidecar_request_ts: Arc::new(AtomicU64::new(0)),
            power_saver_mode: false,
            respawn_in_progress: Arc::new(AtomicBool::new(false)),
            sidecar_port: 9,
            sidecar_startup_status: Arc::new(AtomicU8::new(0)),
            sidecar_startup_started_at: Arc::new(AtomicU64::new(0)),
            sidecar_status_since: Arc::new(AtomicU64::new(0)),
        };
        (Arc::new(Mutex::new(state)), dir)
    }

    /// The real path: [`start`], then [`record`] from a thread with no test
    /// sink, while that thread holds the state lock (as a caller might).
    /// The writer waits for the lock instead of the caller, so nothing
    /// hangs, and the row arrives once the lock is let go. Then the Tauri
    /// commands' bodies list, filter and clear it.
    #[test]
    fn writer_thread_stores_rows_and_commands_list_and_clear_them() {
        let (state, dir) = test_state();
        std::fs::write(
            dir.path().join("network_mode.json"),
            r#"{"mode":"standard"}"#,
        )
        .unwrap();
        start(state.clone(), Some(dir.path().to_path_buf()));
        {
            let _held = state.lock().unwrap();
            let st = state.clone();
            std::thread::spawn(move || {
                let _ = &st;
                record(NetEvent::new(
                    Purpose::UrlCheck,
                    "https://example.com/a.jpg?k=v",
                    StartedBy::You,
                    Sent::RequestOnly,
                    Outcome::Ok,
                ));
            })
            .join()
            .unwrap();
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let rows = loop {
            let rows = crate::list_network_events_in(&state, None, None, None).unwrap();
            if rows.iter().any(|r| r.host == "example.com") || std::time::Instant::now() > deadline
            {
                break rows;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let row = rows
            .iter()
            .find(|r| r.host == "example.com")
            .expect("row written by the writer thread");
        assert_eq!(row.purpose, "url_check");
        assert_eq!(row.mode.as_deref(), Some("standard"));
        assert_eq!(row.outcome.as_deref(), Some("ok"));

        assert!(
            crate::list_network_events_in(&state, None, None, Some("weather"))
                .unwrap()
                .is_empty()
        );
        assert!(crate::list_network_events_in(&state, None, None, Some("telemetry")).is_err());
        assert!(crate::clear_network_events_in(&state).unwrap() >= 1);
        assert!(
            crate::list_network_events_in(&state, None, None, Some("url_check"))
                .unwrap()
                .is_empty()
        );
        // The clearing itself is in the audit log, with the count only.
        let audit = state
            .lock()
            .unwrap()
            .db
            .get_audit_log(10, Some("clear_network_activity"))
            .unwrap();
        assert!(audit.iter().any(|e| e.action == "clear_network_activity"));
    }

    #[test]
    fn test_sink_captures_on_this_thread_only() {
        test_sink::start();
        record(NetEvent::new(
            Purpose::Weather,
            "https://archive-api.open-meteo.com/v1/archive?latitude=1",
            StartedBy::You,
            Sent::LocationAndDate,
            Outcome::Failed,
        ));
        let got = test_sink::events();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].host, "archive-api.open-meteo.com");
        std::thread::spawn(|| assert!(test_sink::events().is_empty()))
            .join()
            .unwrap();
    }
}
