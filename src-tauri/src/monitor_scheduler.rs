// SPDX-License-Identifier: AGPL-3.0-or-later

//! Watched Locations scheduler for the Monitor tab.
//!
//! The person lists the addresses of images they have published. This
//! module wakes every [`POLL_CADENCE_SECS`] seconds, fetches each address
//! whose own `check_frequency` has come round, reads the file on this
//! computer and records a `monitor_events` row. It checks only the
//! addresses on the list; it is not a web search. It runs on every
//! install, and only while the app is open.
//!
//! ## What a check records
//! Each check is compared with the baseline: the latest event for that
//! address that is not an `error`, so a failed fetch never becomes the
//! baseline. The first check is the baseline and raises nothing. See
//! [`determine_event_type`] for the order of the comparisons.
//!
//! Scheduled checks do not write a `verifications` row or a `verify` audit
//! entry ([`Record::MonitorOnly`]): they stay out of Verify history and
//! Activity and keep their own record here.
//!
//! ## Network mode
//! A scheduled check is an automatic outbound connection, so it runs only
//! in [`NetworkMode::Enhanced`](crate::network_mode::NetworkMode), the
//! default since 25 April 2026. The mode and the cancellation flag are read
//! before every address, so switching to Standard stops a cycle part way
//! through. [`check_now`] is a check the person asks for, like verifying a
//! URL, and runs in either mode.
//!
//! ## Fetch
//! Image addresses only: a `text/html` answer is refused with
//! [`WEB_PAGE_REFUSAL`]. The body is streamed to a temporary file and
//! refused past [`MAX_BODY_BYTES`]. Every hop, redirects included, is
//! checked by [`crate::net_guard::check_host`] and the connection is pinned
//! to the addresses that passed. Requests carry [`USER_AGENT`].
//!
//! ## Politeness and cancellation
//! A [`INTER_URL_DELAY_SECS`]-second sleep separates consecutive checks in
//! one cycle. [`SchedulerHandle::cancel`] stops the task; a check already
//! running finishes first.

use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};

use crate::db::{Database, MonitorBaseline, MonitorEvent, MonitorUrl, MonitorWatermarkLink};
use crate::error::AppError;
use crate::net_guard::{HostCheck, Refused, UNRESOLVED_REFUSAL};
use crate::verify::pipeline::{verify_content_inner_with, Record};
use crate::{network_mode, AppState};

// ── Constants ────────────────────────────────────────────────────────────────

/// How often the scheduler wakes to check which URLs are due.
/// Individual URLs are only checked when their own `check_frequency` cadence
/// has elapsed; this constant is just the resolution of the polling loop.
const POLL_CADENCE_SECS: u64 = 60;

/// Politeness delay between consecutive URL checks within a single wake cycle.
const INTER_URL_DELAY_SECS: u64 = 1;

/// The largest file a watched address may return: 50 MB.
pub(crate) const MAX_BODY_BYTES: u64 = 50 * 1024 * 1024;

/// Redirects followed before a fetch is refused.
const MAX_REDIRECTS: usize = 5;

/// Timeout for one request and for each read of its body.
const FETCH_TIMEOUT_SECS: u64 = 30;

/// Wall-clock limit for reading a whole body, so a server that sends a
/// little at a time cannot hold a check open for long.
const DOWNLOAD_DEADLINE_SECS: u64 = 120;

/// Sent with every Watched Locations request so a site owner can see what
/// is fetching their file.
pub(crate) const USER_AGENT: &str = concat!(
    "JuraTrace/",
    env!("CARGO_PKG_VERSION"),
    " (Watched Locations)"
);

/// The verify mode for every Watched Locations check.
const CHECK_MODE: &str = "standard";

/// Recorded when a watched address answers with a web page (Paul,
/// 2 December 2026: image addresses only).
pub(crate) const WEB_PAGE_REFUSAL: &str =
    "This address is a web page. Add the address of the image itself.";

/// Recorded when a watched address returns more than [`MAX_BODY_BYTES`].
pub(crate) const TOO_LARGE: &str =
    "The file at this address is larger than 50 MB, so Jura Trace did not check it.";

const PRIVATE_ADDRESS: &str = "This address points to this computer or a private network. \
Watched Locations checks public addresses only.";

const NOT_A_WEB_ADDRESS: &str = "Enter a full web address that starts with http:// or https://.";

/// The check frequencies a watched address may have.
pub(crate) const FREQUENCIES: [&str; 3] = ["hourly", "daily", "weekly"];

/// The longest label a watched address may have, in characters.
pub(crate) const MAX_LABEL_CHARS: usize = 200;

/// Event types. The first check, and any check with nothing changed, is
/// `check_ok`.
pub(crate) const EVENT_CHECK_OK: &str = "check_ok";
pub(crate) const EVENT_C2PA_STRIPPED: &str = "c2pa_stripped";
pub(crate) const EVENT_C2PA_CHANGED: &str = "c2pa_changed";
pub(crate) const EVENT_CONTENT_CHANGED: &str = "content_changed";
pub(crate) const EVENT_ERROR: &str = "error";

// ── Public API ───────────────────────────────────────────────────────────────

/// A handle that can be used to cancel the background scheduler task.
///
/// Dropping the handle does **not** cancel the task; call [`cancel`] explicitly.
///
/// [`cancel`]: SchedulerHandle::cancel
#[derive(Clone)]
pub struct SchedulerHandle {
    cancel_flag: Arc<AtomicBool>,
}

impl SchedulerHandle {
    fn new() -> Self {
        Self {
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Signal the scheduler to stop before its next check.
    ///
    /// This is a soft cancellation: a check already running finishes first.
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }

    fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }
}

/// Spawn the Watched Locations scheduler as a background Tauri async task.
///
/// Returns a [`SchedulerHandle`] that the caller (typically `lib.rs`'s
/// `RunEvent::Exit` handler) can use to stop the task.
///
/// `data_dir` is where the network mode setting lives. In Standard mode the
/// scheduler makes no request at all.
pub fn spawn_scheduler(state: Arc<Mutex<AppState>>, data_dir: PathBuf) -> SchedulerHandle {
    let handle = SchedulerHandle::new();
    let env = CycleEnv {
        state,
        data_dir,
        handle: handle.clone(),
        fetcher: Fetcher::http(),
        mode: CHECK_MODE,
        inter_url_delay: Duration::from_secs(INTER_URL_DELAY_SECS),
        poll_cadence: Duration::from_secs(POLL_CADENCE_SECS),
    };

    tauri::async_runtime::spawn(async move {
        run_scheduler(env).await;
    });

    handle
}

/// Check one watched address now and record the event. This is a check the
/// person asks for, so it runs in Standard mode too, like verifying a URL.
pub(crate) fn check_now(state: &Mutex<AppState>, url_id: &str) -> Result<MonitorEvent, AppError> {
    let monitor_url = {
        let guard = state
            .lock()
            .map_err(|_| AppError::Internal("State lock failed".into()))?;
        guard
            .db
            .list_monitor_urls(false)?
            .into_iter()
            .find(|u| u.url_id == url_id)
    }
    .ok_or_else(|| AppError::Validation("This watched address is no longer on the list.".into()))?;
    let fetcher = Fetcher {
        by_you: true,
        ..Fetcher::http()
    };
    let mut event = check_and_record(state, &fetcher, &monitor_url, CHECK_MODE)?;
    fill_error_message(&mut event);
    Ok(event)
}

/// A new watched address after validation.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NewWatch {
    pub url: String,
    pub label: Option<String>,
    pub frequency: &'static str,
}

/// Validate what `add_monitor_url` was given: an http or https address
/// whose host is not this computer or a private network, a frequency of
/// hourly, daily or weekly (daily when none is given), and a label of at
/// most [`MAX_LABEL_CHARS`] characters (an empty label is no label).
///
/// A host that does not resolve right now is accepted. Adding a watch
/// connects to nothing; every scheduled check runs the full check in
/// [`Fetcher`], which refuses an unresolved name unless a proxy carries
/// the request. Refusing here would only stop someone adding an address
/// while offline or behind a captive portal.
///
/// This can look the host up, so call it before taking the state lock.
pub(crate) fn validate_new_watch(
    url: &str,
    label: Option<&str>,
    frequency: Option<&str>,
) -> Result<NewWatch, AppError> {
    validate_new_watch_with(url, label, frequency, crate::net_guard::check_host)
}

fn validate_new_watch_with(
    url: &str,
    label: Option<&str>,
    frequency: Option<&str>,
    host_check: fn(&str) -> HostCheck,
) -> Result<NewWatch, AppError> {
    let url = url.trim();
    let parsed =
        url::Url::parse(url).map_err(|_| AppError::Validation(NOT_A_WEB_ADDRESS.into()))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::Validation(NOT_A_WEB_ADDRESS.into()));
    }
    let host = parsed
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| AppError::Validation(NOT_A_WEB_ADDRESS.into()))?;
    if host_check(host) == HostCheck::Blocked {
        return Err(AppError::Validation(PRIVATE_ADDRESS.into()));
    }

    let frequency = match frequency.map(str::trim).filter(|f| !f.is_empty()) {
        None => "daily",
        Some(f) => FREQUENCIES
            .iter()
            .copied()
            .find(|k| *k == f)
            .ok_or_else(|| {
                AppError::Validation("Choose how often to check: hourly, daily or weekly.".into())
            })?,
    };

    let label = label.map(str::trim).filter(|l| !l.is_empty());
    if label.is_some_and(|l| l.chars().count() > MAX_LABEL_CHARS) {
        return Err(AppError::Validation(format!(
            "Keep the label to {MAX_LABEL_CHARS} characters or fewer."
        )));
    }

    Ok(NewWatch {
        url: url.to_string(),
        label: label.map(str::to_string),
        frequency,
    })
}

// ── Fetch ────────────────────────────────────────────────────────────────────

/// One HTTP answer, before anything is read from its body.
pub(crate) struct RawResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub content_length: Option<u64>,
    pub location: Option<String>,
    pub body: Box<dyn Read + Send>,
}

/// The network seam: one GET of one URL, no redirects followed, connecting
/// only to `pin` when it is not empty. Everything above it (the host check,
/// redirects, the size cap, the web page refusal) is the same in tests.
pub(crate) trait Transport: Send + Sync {
    fn get(&self, url: &url::Url, pin: &[SocketAddr]) -> Result<RawResponse, String>;
}

/// The real transport: reqwest, blocking.
struct HttpTransport {
    user_agent: &'static str,
    /// The Accept header sent.
    accept: &'static str,
    /// Timeout for the request and for each read of its body.
    timeout_secs: u64,
}

/// The formats Jura Trace checks, so an origin that negotiates content
/// sends the image rather than a page around it.
const ACCEPT: &str = "image/jpeg,image/png,image/webp,image/avif,image/tiff,image/gif,\
application/pdf;q=0.9,*/*;q=0.5";

impl Transport for HttpTransport {
    fn get(&self, url: &url::Url, pin: &[SocketAddr]) -> Result<RawResponse, String> {
        let mut builder = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(self.timeout_secs))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(self.user_agent);
        if let (false, Some(host)) = (pin.is_empty(), url.host_str()) {
            builder = builder.resolve_to_addrs(host, pin);
        }
        let client = builder.build().map_err(|e| {
            log::error!("Fetch: could not build HTTP client: {e}");
            "Jura Trace could not start the download.".to_string()
        })?;
        let mut log_url = url.clone();
        log_url.set_query(None);
        log_url.set_fragment(None);
        let resp = client
            .get(url.clone())
            .header(reqwest::header::ACCEPT, self.accept)
            .send()
            .map_err(|e| {
                log::warn!("Fetch: request to {log_url} failed: {e}");
                "Could not reach this address.".to_string()
            })?;
        let header = |name: reqwest::header::HeaderName| {
            resp.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        Ok(RawResponse {
            status: resp.status().as_u16(),
            content_type: header(reqwest::header::CONTENT_TYPE),
            content_length: resp.content_length(),
            location: header(reqwest::header::LOCATION),
            body: Box::new(resp),
        })
    }
}

/// A downloaded file, deleted when this is dropped.
#[derive(Debug)]
pub(crate) struct Fetched {
    _dir: tempfile::TempDir,
    pub path: PathBuf,
    pub http_status: u16,
}

/// What a download is for, which sets its limits and wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FetchPurpose {
    /// A Watched Locations check.
    WatchedLocation,
    /// A URL the person pastes into Verify, or sends to `/api/v1/verify/url`
    /// (v1.3.0 A10).
    UrlCheck,
    /// The Content Credentials a checked file points to online, fetched in
    /// Enhanced mode only (v1.3.0 C3).
    RemoteManifest,
}

/// The URL check's size cap: the upload route's limit (200 MB).
pub(crate) const URL_CHECK_MAX_BYTES: u64 = crate::MAX_IMPORT_FILE_SIZE_BYTES;

/// The URL check's answer to a web page.
pub(crate) const URL_CHECK_WEB_PAGE: &str = "That link is a web page, not an image. Open the \
image itself (right-click it and copy the image address) and paste that address instead.";

/// The URL check's answer to a file over [`URL_CHECK_MAX_BYTES`].
pub(crate) const URL_CHECK_TOO_LARGE: &str =
    "The file at this address is larger than 200 MB, so Jura Trace did not check it.";

/// The URL check's answer to a local or private address.
pub(crate) const URL_CHECK_PRIVATE: &str =
    "URL targets a local or private address. Jura Trace checks public addresses only.";

/// Cap on a remote manifest (v1.3.0 C3). Manifests are usually a few
/// kilobytes; a large thumbnail and a long ingredient chain stay well
/// under this.
pub(crate) const REMOTE_MANIFEST_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// Timeout for the remote manifest request and each read of its body.
const REMOTE_MANIFEST_TIMEOUT_SECS: u64 = 10;

/// Redirects followed for a remote manifest.
const REMOTE_MANIFEST_MAX_REDIRECTS: usize = 2;

/// Wall-clock limit for reading a whole remote manifest.
const REMOTE_MANIFEST_DEADLINE_SECS: u64 = 20;

/// Remote manifest answers. They go to the log; the result says only that
/// the online credentials could not be fetched.
const REMOTE_MANIFEST_WEB_PAGE: &str = "The online Content Credentials address sent a web page.";
const REMOTE_MANIFEST_TOO_LARGE: &str =
    "The online Content Credentials are larger than Jura Trace reads.";
const REMOTE_MANIFEST_PRIVATE: &str =
    "The online Content Credentials address is a local or private address.";

impl FetchPurpose {
    fn web_page(self) -> &'static str {
        match self {
            Self::WatchedLocation => WEB_PAGE_REFUSAL,
            Self::UrlCheck => URL_CHECK_WEB_PAGE,
            Self::RemoteManifest => REMOTE_MANIFEST_WEB_PAGE,
        }
    }

    fn too_large(self) -> &'static str {
        match self {
            Self::WatchedLocation => TOO_LARGE,
            Self::UrlCheck => URL_CHECK_TOO_LARGE,
            Self::RemoteManifest => REMOTE_MANIFEST_TOO_LARGE,
        }
    }

    fn private_address(self) -> &'static str {
        match self {
            Self::WatchedLocation => PRIVATE_ADDRESS,
            Self::UrlCheck => URL_CHECK_PRIVATE,
            Self::RemoteManifest => REMOTE_MANIFEST_PRIVATE,
        }
    }

    /// Redirects followed before the fetch is refused. Fewer for a remote
    /// manifest, because the verify gate is held while it is fetched.
    fn max_redirects(self) -> usize {
        match self {
            Self::WatchedLocation | Self::UrlCheck => MAX_REDIRECTS,
            Self::RemoteManifest => REMOTE_MANIFEST_MAX_REDIRECTS,
        }
    }

    /// The network activity log's purpose code (W48-17 P13).
    fn net_purpose(self) -> crate::net_log::NetPurpose {
        match self {
            Self::WatchedLocation => crate::net_log::NetPurpose::WatchedLocation,
            Self::UrlCheck => crate::net_log::NetPurpose::UrlCheck,
            Self::RemoteManifest => crate::net_log::NetPurpose::RemoteCredentials,
        }
    }

    /// Who starts it: a URL check is yours; Watched Locations run on their
    /// schedule and online credentials are fetched during a check.
    fn started_by(self) -> crate::net_log::StartedBy {
        match self {
            Self::UrlCheck => crate::net_log::StartedBy::You,
            Self::WatchedLocation | Self::RemoteManifest => crate::net_log::StartedBy::Automatic,
        }
    }

    /// Wall-clock limit for reading a whole body.
    fn deadline_secs(self) -> u64 {
        match self {
            Self::WatchedLocation | Self::UrlCheck => DOWNLOAD_DEADLINE_SECS,
            Self::RemoteManifest => REMOTE_MANIFEST_DEADLINE_SECS,
        }
    }
}

/// Fetches an address: host checks on every hop, each hop pinned to the
/// addresses that passed, redirects followed by hand, the web page refusal
/// and the size cap. Used by Watched Locations and by the URL check.
#[derive(Clone)]
pub(crate) struct Fetcher {
    transport: Arc<dyn Transport>,
    host_check: fn(&str) -> HostCheck,
    /// Whether a proxy that resolves names will carry a request for this
    /// URL. Asked only when the host did not resolve here.
    proxy_check: fn(&url::Url) -> bool,
    max_bytes: u64,
    purpose: FetchPurpose,
    /// The person asked for this fetch (Watched Locations "Check now").
    /// Listed as theirs in network activity, not as automatic.
    by_you: bool,
}

impl Fetcher {
    fn http() -> Self {
        Self {
            transport: Arc::new(HttpTransport {
                user_agent: USER_AGENT,
                accept: ACCEPT,
                timeout_secs: FETCH_TIMEOUT_SECS,
            }),
            host_check: crate::net_guard::check_host,
            proxy_check: crate::net_guard::proxy_resolves,
            max_bytes: MAX_BODY_BYTES,
            purpose: FetchPurpose::WatchedLocation,
            by_you: false,
        }
    }

    /// The fetcher for the URL check (v1.3.0 A10).
    pub(crate) fn url_check() -> Self {
        Self {
            transport: Arc::new(HttpTransport {
                user_agent: concat!(
                    "JuraTrace/",
                    env!("CARGO_PKG_VERSION"),
                    " (+https://juralabs.org)"
                ),
                accept: ACCEPT,
                timeout_secs: FETCH_TIMEOUT_SECS,
            }),
            host_check: crate::net_guard::check_host,
            proxy_check: crate::net_guard::proxy_resolves,
            max_bytes: URL_CHECK_MAX_BYTES,
            purpose: FetchPurpose::UrlCheck,
            by_you: false,
        }
    }

    /// The fetcher for a remote manifest (v1.3.0 C3): the same host checks,
    /// pinning and hand-followed redirects as the URL check, a small cap
    /// and short time limits. The caller fetches only in Enhanced mode.
    pub(crate) fn remote_manifest() -> Self {
        Self {
            transport: Arc::new(HttpTransport {
                user_agent: concat!(
                    "JuraTrace/",
                    env!("CARGO_PKG_VERSION"),
                    " (+https://juralabs.org)"
                ),
                accept: "application/c2pa,application/octet-stream;q=0.9,*/*;q=0.5",
                timeout_secs: REMOTE_MANIFEST_TIMEOUT_SECS,
            }),
            host_check: crate::net_guard::check_host,
            proxy_check: crate::net_guard::proxy_resolves,
            max_bytes: REMOTE_MANIFEST_MAX_BYTES,
            purpose: FetchPurpose::RemoteManifest,
            by_you: false,
        }
    }

    /// A fetcher over a given transport and host check, for tests.
    #[cfg(test)]
    pub(crate) fn with_transport(
        transport: Arc<dyn Transport>,
        host_check: fn(&str) -> HostCheck,
        max_bytes: u64,
        purpose: FetchPurpose,
    ) -> Self {
        Self {
            transport,
            host_check,
            proxy_check: |_| false,
            max_bytes,
            purpose,
            by_you: false,
        }
    }

    /// The same fetcher, told that a proxy will carry its requests.
    #[cfg(test)]
    pub(crate) fn behind_proxy(mut self) -> Self {
        self.proxy_check = |_| true;
        self
    }

    pub(crate) fn fetch(&self, url: &str) -> Result<Fetched, String> {
        // Network activity log (W48-17 P13): one row per fetch, with every
        // host it reached, on every way out. Host names only.
        let mut hosts: Vec<String> = Vec::new();
        let result = self.fetch_hops(url, &mut hosts);
        if let Some((first, rest)) = hosts.split_first() {
            let outcome = match &result {
                Ok(_) => crate::net_log::Outcome::Ok,
                Err(e) if e == self.purpose.private_address() => {
                    crate::net_log::Outcome::RefusedPrivateAddress
                }
                Err(e) if e == self.purpose.too_large() => crate::net_log::Outcome::TooLarge,
                Err(e) if e.contains("took too long") => crate::net_log::Outcome::TimedOut,
                Err(_) => crate::net_log::Outcome::Failed,
            };
            let mut ev = crate::net_log::NetEvent::new(
                self.purpose.net_purpose(),
                first.clone(),
                if self.by_you {
                    crate::net_log::StartedBy::You
                } else {
                    self.purpose.started_by()
                },
                crate::net_log::Sent::RequestOnly,
                outcome,
            );
            ev.hops = rest.to_vec();
            ev.bytes_in = result
                .as_ref()
                .ok()
                .and_then(|f| std::fs::metadata(&f.path).ok())
                .map(|m| m.len());
            crate::net_log::record(ev);
        }
        result
    }

    fn fetch_hops(&self, url: &str, hosts: &mut Vec<String>) -> Result<Fetched, String> {
        let mut current = url::Url::parse(url).map_err(|_| NOT_A_WEB_ADDRESS.to_string())?;
        let max_redirects = self.purpose.max_redirects();
        for hop in 0..=max_redirects {
            if !matches!(current.scheme(), "http" | "https") {
                return Err(NOT_A_WEB_ADDRESS.to_string());
            }
            let host = current
                .host_str()
                .ok_or_else(|| NOT_A_WEB_ADDRESS.to_string())?;
            if let Some(h) = crate::net_log::host_only(current.as_str()) {
                hosts.push(h);
            }
            let pin = match crate::net_guard::pin_for((self.host_check)(host), || {
                (self.proxy_check)(&current)
            }) {
                Ok(pin) => pin,
                Err(Refused::Private) => return Err(self.purpose.private_address().to_string()),
                Err(Refused::Unresolved) => {
                    log::warn!("Fetch refused: {host} did not resolve and no proxy applies");
                    return Err(UNRESOLVED_REFUSAL.to_string());
                }
            };
            let resp = self.transport.get(&current, &pin)?;
            if (300..400).contains(&resp.status) {
                if hop == max_redirects {
                    break;
                }
                let location = resp
                    .location
                    .ok_or_else(|| "This address redirected without saying where.".to_string())?;
                current = current.join(&location).map_err(|_| {
                    "This address redirected to an address that is not valid.".to_string()
                })?;
                continue;
            }
            return self.read(resp);
        }
        Err("This address redirected too many times.".to_string())
    }

    fn read(&self, resp: RawResponse) -> Result<Fetched, String> {
        if !(200..300).contains(&resp.status) {
            return Err(format!("The server answered with status {}.", resp.status));
        }
        if is_web_page(resp.content_type.as_deref()) {
            return Err(self.purpose.web_page().to_string());
        }
        if resp.content_length.is_some_and(|n| n > self.max_bytes) {
            return Err(self.purpose.too_large().to_string());
        }

        let dir = tempfile::tempdir().map_err(|e| {
            log::error!("Watched Locations: temp dir: {e}");
            "Jura Trace could not save the download.".to_string()
        })?;
        let path = dir.path().join(format!(
            "watched.{}",
            extension_for(resp.content_type.as_deref())
        ));
        let file = std::fs::File::create(&path).map_err(|e| {
            log::error!("Watched Locations: temp file: {e}");
            "Jura Trace could not save the download.".to_string()
        })?;
        let mut out = std::io::BufWriter::new(file);
        // Read one byte past the cap, so a body without a Content-Length
        // that runs over is caught without reading the rest of it.
        let deadline =
            std::time::Instant::now() + Duration::from_secs(self.purpose.deadline_secs());
        let mut body = DeadlineReader {
            inner: resp.body,
            deadline,
        }
        .take(self.max_bytes + 1);
        let written = std::io::copy(&mut body, &mut out).map_err(|e| {
            log::warn!("Watched Locations: body read failed: {e}");
            if e.kind() == std::io::ErrorKind::TimedOut {
                "The download took too long, so Jura Trace stopped it.".to_string()
            } else {
                "The download did not finish.".to_string()
            }
        })?;
        if written > self.max_bytes {
            return Err(self.purpose.too_large().to_string());
        }
        out.flush()
            .map_err(|_| "Jura Trace could not save the download.".to_string())?;
        Ok(Fetched {
            _dir: dir,
            path,
            http_status: resp.status,
        })
    }
}

/// A reader that fails once its deadline has passed.
struct DeadlineReader {
    inner: Box<dyn Read + Send>,
    deadline: std::time::Instant,
}

impl Read for DeadlineReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if std::time::Instant::now() > self.deadline {
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "download deadline passed",
            ));
        }
        self.inner.read(buf)
    }
}

/// True for a web page: `text/html` or XHTML, with or without parameters.
fn is_web_page(content_type: Option<&str>) -> bool {
    content_type.is_some_and(|ct| {
        let essence = ct.split(';').next().unwrap_or("").trim();
        essence.eq_ignore_ascii_case("text/html")
            || essence.eq_ignore_ascii_case("application/xhtml+xml")
    })
}

/// The temp file's extension, from the Content-Type only. The verify
/// pipeline reads magic bytes first, so an unknown type is still read.
fn extension_for(content_type: Option<&str>) -> &'static str {
    let ct = content_type.unwrap_or("").to_ascii_lowercase();
    match ct.split(';').next().unwrap_or("").trim() {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/avif" => "avif",
        "image/gif" => "gif",
        "image/tiff" => "tiff",
        "image/heic" | "image/heif" => "heic",
        "application/pdf" => "pdf",
        _ => "bin",
    }
}

// ── One check ────────────────────────────────────────────────────────────────

/// What a check found, in the terms events are compared in.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Snapshot {
    pub content_hash: Option<String>,
    /// `None` no Content Credentials, `Some(false)` present but not valid,
    /// `Some(true)` valid.
    pub c2pa_valid: Option<bool>,
    /// A digest of the active manifest's claim generator, title, signing
    /// time and signer, so a file signed again reads as changed
    /// credentials. `None` with no manifest, and in events recorded
    /// before B4, which then compare by validity alone.
    pub credentials_id: Option<String>,
}

impl Snapshot {
    fn from_baseline(b: MonitorBaseline) -> Self {
        let credentials_id = detail_value(b.detail_json.as_deref())
            .and_then(|v| v.get(DETAIL_CREDENTIALS_ID)?.as_str().map(str::to_string));
        Self {
            content_hash: b.content_hash,
            c2pa_valid: b.c2pa_valid,
            credentials_id,
        }
    }
}

/// The identity of a manifest for comparing two checks.
fn credentials_id(manifest: &crate::c2pa::ManifestInfo) -> String {
    let fields = serde_json::json!([
        manifest.claim_generator,
        manifest.title,
        manifest.signed_at,
        manifest.signed_by,
        manifest.signed_by_issuer,
    ]);
    format!("{:x}", Sha256::digest(fields.to_string().as_bytes()))
}

/// Choose the event type by comparing this check with the baseline.
///
/// 1. No baseline: this is the first check that reached the file. It is
///    the baseline and raises nothing (`check_ok`).
/// 2. `c2pa_stripped`: valid Content Credentials at the baseline, none now.
///    Removing a manifest also changes the file's hash, which is why the
///    credentials are compared before the hash.
/// 3. `c2pa_changed`: the credentials are present on one side only, their
///    validity changed (valid to not valid included), or they are a
///    different manifest.
/// 4. `content_changed`: same credentials, different bytes.
/// 5. `check_ok`: nothing changed.
pub(crate) fn determine_event_type(now: &Snapshot, baseline: Option<&Snapshot>) -> &'static str {
    let Some(prev) = baseline else {
        return EVENT_CHECK_OK;
    };
    match (prev.c2pa_valid, now.c2pa_valid) {
        (Some(true), None) => return EVENT_C2PA_STRIPPED,
        (p, n) if p != n => return EVENT_C2PA_CHANGED,
        _ => {}
    }
    if let (Some(p), Some(n)) = (&prev.credentials_id, &now.credentials_id) {
        if p != n {
            return EVENT_C2PA_CHANGED;
        }
    }
    match (&prev.content_hash, &now.content_hash) {
        (Some(p), Some(n)) if p != n => EVENT_CONTENT_CHANGED,
        (Some(_), None) => EVENT_CONTENT_CHANGED,
        _ => EVENT_CHECK_OK,
    }
}

/// Fetch one watched address, read the file, compare it with the baseline
/// and record the event. Never holds the state lock while fetching or
/// verifying (the pipeline takes the lock itself).
pub(crate) fn check_and_record(
    state: &Mutex<AppState>,
    fetcher: &Fetcher,
    monitor_url: &MonitorUrl,
    mode: &str,
) -> Result<MonitorEvent, AppError> {
    let url_id = monitor_url.url_id.as_str();
    let outcome = fetcher.fetch(&monitor_url.url).and_then(|fetched| {
        let path = fetched.path.to_string_lossy().to_string();
        verify_content_inner_with(&path, "url", Some(mode), state, Record::MonitorOnly, None)
            .map(|result| (result, fetched.http_status))
            .map_err(|e| {
                log::warn!("Watched Locations: could not read the file for {url_id}: {e:?}");
                format!("Jura Trace could not read the file at this address. {e}")
            })
    });

    let guard = state
        .lock()
        .map_err(|_| AppError::Internal("State lock failed".into()))?;
    let db = &guard.db;

    let (result, http_status) = match outcome {
        Ok(ok) => ok,
        Err(message) => {
            let detail = serde_json::json!({ "error": truncate_chars(&message, 500) }).to_string();
            let event = db.insert_monitor_event(
                url_id,
                EVENT_ERROR,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(&detail),
            )?;
            db.mark_monitor_url_error(url_id)?;
            log::info!("Watched Locations: {url_id} error: {message}");
            return Ok(event);
        }
    };

    let now = Snapshot {
        content_hash: result.input_sha256.clone(),
        c2pa_valid: result.c2pa_valid,
        credentials_id: result.c2pa_manifest.as_ref().map(credentials_id),
    };
    let baseline = db
        .get_monitor_baseline(url_id)?
        .map(Snapshot::from_baseline);
    let event_type = determine_event_type(&now, baseline.as_ref());
    let (watermark_uuid, watermark_confidence, watermark_match) =
        watermark_monitor_fields(result.watermark_check.as_ref());
    let detail = event_detail(
        now.credentials_id.as_deref(),
        result.watermark_check.as_ref(),
    );

    let mut event = db.insert_monitor_event(
        url_id,
        event_type,
        now.content_hash.as_deref(),
        now.c2pa_valid,
        watermark_uuid.as_deref(),
        watermark_confidence,
        Some(i32::from(http_status)),
        None,
        detail.as_deref(),
    )?;
    db.update_monitor_url_last_checked(
        url_id,
        event_type,
        now.content_hash.as_deref(),
        now.c2pa_valid,
        watermark_match,
    )?;
    log::info!(
        "Watched Locations: {url_id} event_type={event_type}, c2pa={:?}",
        now.c2pa_valid
    );
    resolve_watermark_links(db, std::slice::from_mut(&mut event));
    Ok(event)
}

/// At most `max` characters of `s`, cut on a character boundary.
fn truncate_chars(s: &str, max: usize) -> &str {
    match s.char_indices().nth(max) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

// ── Core loop ────────────────────────────────────────────────────────────────

/// Everything a poll cycle needs. Tests build one with an in-memory fetch.
pub(crate) struct CycleEnv {
    state: Arc<Mutex<AppState>>,
    data_dir: PathBuf,
    handle: SchedulerHandle,
    fetcher: Fetcher,
    mode: &'static str,
    inter_url_delay: Duration,
    poll_cadence: Duration,
}

/// Main scheduler loop. Runs until the handle is cancelled.
async fn run_scheduler(env: CycleEnv) {
    log::info!(
        "Watched Locations scheduler: started (cadence {}s).",
        env.poll_cadence.as_secs()
    );
    loop {
        if env.handle.is_cancelled() {
            log::info!("Watched Locations scheduler: cancelled, shutting down.");
            return;
        }

        // Sleep first: on app start there is nothing urgent.
        tokio::time::sleep(env.poll_cadence).await;

        run_poll_cycle(&env).await;
    }
}

/// Whether the next check may start: not cancelled, and Enhanced mode.
fn may_check(env: &CycleEnv) -> bool {
    if env.handle.is_cancelled() {
        log::info!("Watched Locations scheduler: cancelled, stopping this cycle.");
        return false;
    }
    if !network_mode::is_enhanced(&env.data_dir) {
        log::debug!(
            "Watched Locations scheduler: network mode is Standard, so no address is checked."
        );
        return false;
    }
    true
}

/// One wake: list enabled addresses, and check each one that is due, with
/// a politeness delay between checks. The mode and the cancellation flag
/// are read before every address. Returns how many were checked.
async fn run_poll_cycle(env: &CycleEnv) -> u32 {
    let urls = match env.state.lock() {
        Ok(guard) => match guard.db.list_monitor_urls(true) {
            Ok(v) => v,
            Err(e) => {
                log::warn!("Watched Locations scheduler: failed to list addresses: {e}");
                return 0;
            }
        },
        Err(e) => {
            log::warn!("Watched Locations scheduler: state lock error during poll: {e}");
            return 0;
        }
    };

    let now = Utc::now();
    let mut checked_count = 0u32;

    for monitor_url in urls {
        // The latest event of any type sets the timing, so an address that
        // keeps failing is retried on its schedule, not every minute.
        let last_at = latest_event_at(&env.state, &monitor_url.url_id);
        if !is_due(last_at, &monitor_url.check_frequency, now) {
            continue;
        }

        if checked_count > 0 && !env.inter_url_delay.is_zero() {
            tokio::time::sleep(env.inter_url_delay).await;
        }
        if !may_check(env) {
            break;
        }

        log::info!(
            "Watched Locations scheduler: checking {} (frequency: {})",
            monitor_url.url,
            monitor_url.check_frequency
        );

        let state = env.state.clone();
        let fetcher = env.fetcher.clone();
        let mode = env.mode;
        let url_id = monitor_url.url_id.clone();
        let joined = tokio::task::spawn_blocking(move || {
            check_and_record(&state, &fetcher, &monitor_url, mode)
        })
        .await;
        match joined {
            Ok(Ok(_)) => {}
            Ok(Err(e)) => log::warn!("Watched Locations scheduler: {url_id} not recorded: {e:?}"),
            Err(join_err) => {
                log::error!("Watched Locations scheduler: check panicked for {url_id}: {join_err}");
                if let Ok(guard) = env.state.lock() {
                    let detail = serde_json::json!({ "error": "Internal error" }).to_string();
                    let _ = guard.db.insert_monitor_event(
                        &url_id,
                        EVENT_ERROR,
                        None,
                        None,
                        None,
                        None,
                        None,
                        None,
                        Some(&detail),
                    );
                    let _ = guard.db.mark_monitor_url_error(&url_id);
                }
            }
        }
        checked_count += 1;
    }

    if checked_count > 0 {
        log::info!(
            "Watched Locations scheduler: cycle complete, {checked_count} address(es) checked."
        );
    }
    checked_count
}

fn latest_event_at(state: &Mutex<AppState>, url_id: &str) -> Option<DateTime<Utc>> {
    let event = match state.lock() {
        Ok(guard) => guard
            .db
            .get_latest_monitor_event(url_id)
            .unwrap_or_else(|e| {
                log::warn!(
                    "Watched Locations scheduler: could not fetch latest event for {url_id}: {e}"
                );
                None
            }),
        Err(e) => {
            log::warn!("Watched Locations scheduler: state lock error for event lookup: {e}");
            None
        }
    };
    event
        .and_then(|ev| DateTime::parse_from_rfc3339(&ev.checked_at).ok())
        .map(|dt| dt.with_timezone(&Utc))
}

/// The monitor event's watermark columns from a verify result: the mark ID
/// only when it matched, no confidence (TrustMark gives none), and a match
/// flag that is true only for a match. A notMatched read is `false`, the
/// same as no mark, so it can never raise anything; notRun is unknown.
/// Event types do not look at these columns at all.
fn watermark_monitor_fields(
    check: Option<&crate::watermark::WatermarkCheck>,
) -> (Option<String>, Option<f64>, Option<bool>) {
    use crate::watermark::WatermarkState;
    match check.map(|c| (c.state, c)) {
        Some((WatermarkState::Matched, c)) => (c.mark_id.clone(), None, Some(true)),
        Some((WatermarkState::NotMatched | WatermarkState::NoMark, _)) => (None, None, Some(false)),
        Some((WatermarkState::NotRun, _)) | None => (None, None, None),
    }
}

/// `detail_json` key: the manifest digest compared between checks.
const DETAIL_CREDENTIALS_ID: &str = "credentials_id";
/// `detail_json` key: `true` when a matched watermark matches a soft
/// binding in the file's own Content Credentials. Written only for a match.
const DETAIL_WATERMARK_IN_MANIFEST: &str = "watermark_in_manifest";

fn detail_value(detail: Option<&str>) -> Option<serde_json::Value> {
    detail.and_then(|d| serde_json::from_str(d).ok())
}

/// The `detail_json` for a check that reached the file: the credentials
/// digest and, for a matched watermark only, whether the match came from
/// the file's own Content Credentials. One object, so neither field ever
/// replaces the other. `None` when there is nothing to keep.
fn event_detail(
    credentials_id: Option<&str>,
    check: Option<&crate::watermark::WatermarkCheck>,
) -> Option<String> {
    use crate::watermark::WatermarkState;
    let mut detail = serde_json::Map::new();
    if let Some(id) = credentials_id {
        detail.insert(DETAIL_CREDENTIALS_ID.into(), id.into());
    }
    if let Some(c) = check.filter(|c| c.state == WatermarkState::Matched) {
        detail.insert(DETAIL_WATERMARK_IN_MANIFEST.into(), c.in_manifest.into());
    }
    (!detail.is_empty()).then(|| serde_json::Value::Object(detail).to_string())
}

/// What a stored event's watermark links to, for the screen. Only an event
/// whose mark matched has a mark ID, so notMatched, noMark and notRun give
/// nothing. A register entry this computer still holds comes first; with
/// none (never made here, or deleted since), a match with the file's own
/// Content Credentials. A link never changes the event type.
fn watermark_link_for(
    event: &MonitorEvent,
    lookup: impl FnOnce(&str) -> Option<crate::db::WatermarkRegisterEntry>,
) -> Option<MonitorWatermarkLink> {
    let mark_id = event.watermark_uuid.as_deref()?;
    if let Some(entry) = lookup(mark_id).filter(|e| e.mark_id == mark_id) {
        let link = crate::watermark::RegisterLink::from_entry(&entry);
        return Some(MonitorWatermarkLink::Register {
            file_name: link.file_name,
            marked_at: link.marked_at,
            signed: link.signed_at.is_some(),
        });
    }
    let in_manifest = detail_value(event.detail_json.as_deref())
        .and_then(|v| v.get(DETAIL_WATERMARK_IN_MANIFEST)?.as_bool())
        .unwrap_or(false);
    in_manifest.then_some(MonitorWatermarkLink::InManifest { in_manifest: true })
}

/// Fill in `watermark_link` on events read from the database, from this
/// computer's watermark register as it is now. A failed lookup is logged
/// and leaves the link out.
pub(crate) fn resolve_watermark_links(db: &Database, events: &mut [MonitorEvent]) {
    for event in events.iter_mut() {
        event.watermark_link = watermark_link_for(event, |id| {
            db.get_watermark_entry(id)
                .map_err(|e| log::warn!("Watched Locations: register lookup failed: {e}"))
                .ok()
                .flatten()
        });
    }
}

/// The events for one watched address, newest first, as the screen gets
/// them: the mark ID stays behind and a matched watermark carries its link.
pub(crate) fn events_for_ui(
    db: &Database,
    url_id: &str,
    limit: u32,
) -> Result<Vec<MonitorEvent>, AppError> {
    let mut events = db.get_monitor_events(url_id, limit)?;
    resolve_watermark_links(db, &mut events);
    events.iter_mut().for_each(fill_error_message);
    Ok(events)
}

/// Copy the reason an `error` check failed (the `error` field of its
/// `detail_json`, written by `check_and_record`) to `error_message`, so the
/// screen can say why, for example that the address is a web page. Leaves
/// every other event alone.
pub(crate) fn fill_error_message(event: &mut MonitorEvent) {
    if event.event_type != EVENT_ERROR {
        return;
    }
    event.error_message = detail_value(event.detail_json.as_deref())
        .and_then(|v| v.get("error")?.as_str().map(str::to_string));
}

// ── Pure helpers (testable without I/O) ──────────────────────────────────────

/// Return `true` if a URL is due for a check given the timestamp of its most
/// recent event and its configured `check_frequency`.
///
/// If `last_event_at` is `None` the URL has never been checked and is always
/// considered due.
pub fn is_due(last_event_at: Option<DateTime<Utc>>, frequency: &str, now: DateTime<Utc>) -> bool {
    match last_event_at {
        None => true, // Never checked — always due.
        Some(last) => {
            let elapsed = now.signed_duration_since(last);
            match frequency {
                "hourly" => elapsed >= chrono::Duration::hours(1),
                "daily" => elapsed >= chrono::Duration::days(1),
                "weekly" => elapsed >= chrono::Duration::weeks(1),
                other => {
                    log::warn!(
                        "Monitor scheduler: unknown check_frequency {other:?} — treating as daily"
                    );
                    elapsed >= chrono::Duration::days(1)
                }
            }
        }
    }
}

/// Return the UTC timestamp at which the next check is due.
///
/// Returns `now` when `last_event_at` is `None` (i.e. due immediately).
///
/// This function is part of the public API surface for future UI use (e.g.
/// displaying "next check at …" in the Monitor tab) even though it is not yet
/// called from non-test code.
#[allow(dead_code)]
pub fn next_due_after(last_event_at: Option<DateTime<Utc>>, frequency: &str) -> DateTime<Utc> {
    match last_event_at {
        None => Utc::now(),
        Some(last) => match frequency {
            "hourly" => last + chrono::Duration::hours(1),
            "daily" => last + chrono::Duration::days(1),
            "weekly" => last + chrono::Duration::weeks(1),
            _ => last + chrono::Duration::days(1),
        },
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn utc(year: i32, month: u32, day: u32, hour: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, hour, min, 0)
            .unwrap()
    }

    // ── is_due ────────────────────────────────────────────────────────────────

    #[test]
    fn is_due_never_checked_always_true() {
        let now = utc(2026, 4, 7, 12, 0);
        assert!(is_due(None, "daily", now));
        assert!(is_due(None, "hourly", now));
        assert!(is_due(None, "weekly", now));
    }

    #[test]
    fn is_due_hourly_not_elapsed() {
        let last = utc(2026, 4, 7, 12, 0);
        let now = utc(2026, 4, 7, 12, 30); // only 30 min later
        assert!(!is_due(Some(last), "hourly", now));
    }

    #[test]
    fn is_due_hourly_just_elapsed() {
        let last = utc(2026, 4, 7, 12, 0);
        let now = utc(2026, 4, 7, 13, 0); // exactly 1 hour later
        assert!(is_due(Some(last), "hourly", now));
    }

    #[test]
    fn is_due_daily_not_elapsed() {
        let last = utc(2026, 4, 7, 12, 0);
        let now = utc(2026, 4, 7, 23, 59); // under 24 h
        assert!(!is_due(Some(last), "daily", now));
    }

    #[test]
    fn is_due_daily_just_elapsed() {
        let last = utc(2026, 4, 7, 12, 0);
        let now = utc(2026, 4, 8, 12, 0); // exactly 24 h later
        assert!(is_due(Some(last), "daily", now));
    }

    #[test]
    fn is_due_weekly_not_elapsed() {
        let last = utc(2026, 4, 1, 0, 0);
        let now = utc(2026, 4, 6, 23, 59); // under 7 days
        assert!(!is_due(Some(last), "weekly", now));
    }

    #[test]
    fn is_due_weekly_just_elapsed() {
        let last = utc(2026, 4, 1, 0, 0);
        let now = utc(2026, 4, 8, 0, 0); // exactly 7 days later
        assert!(is_due(Some(last), "weekly", now));
    }

    #[test]
    fn is_due_unknown_frequency_falls_back_to_daily() {
        let last = utc(2026, 4, 7, 0, 0);
        let now_under = utc(2026, 4, 7, 23, 59);
        let now_over = utc(2026, 4, 8, 0, 0);
        assert!(!is_due(Some(last), "monthly", now_under));
        assert!(is_due(Some(last), "monthly", now_over));
    }

    // ── next_due_after ────────────────────────────────────────────────────────

    #[test]
    fn next_due_after_never_checked_is_now() {
        // next_due_after(None, _) should be approximately Utc::now().
        // We just check it is in the very recent past or present — not a future
        // time — since we cannot freeze time in a pure unit test.
        let result = next_due_after(None, "daily");
        let diff = Utc::now().signed_duration_since(result);
        // Should be within 1 second either way.
        assert!(diff.num_seconds().abs() < 2);
    }

    #[test]
    fn next_due_after_hourly() {
        let last = utc(2026, 4, 7, 10, 0);
        let expected = utc(2026, 4, 7, 11, 0);
        assert_eq!(next_due_after(Some(last), "hourly"), expected);
    }

    #[test]
    fn next_due_after_daily() {
        let last = utc(2026, 4, 7, 10, 0);
        let expected = utc(2026, 4, 8, 10, 0);
        assert_eq!(next_due_after(Some(last), "daily"), expected);
    }

    #[test]
    fn next_due_after_weekly() {
        let last = utc(2026, 4, 1, 8, 0);
        let expected = utc(2026, 4, 8, 8, 0);
        assert_eq!(next_due_after(Some(last), "weekly"), expected);
    }

    // ── Scheduler decision logic (pure, no I/O) ───────────────────────────────

    /// Simulate the decision the scheduler makes when choosing which URLs to
    /// check in a single poll cycle, without any network or database I/O.
    #[test]
    fn scheduler_selects_only_due_urls() {
        let now = utc(2026, 4, 7, 12, 0);

        struct FakeUrl {
            id: &'static str,
            frequency: &'static str,
            last_checked: Option<DateTime<Utc>>,
        }

        let urls = [
            FakeUrl {
                id: "url-1",
                frequency: "hourly",
                last_checked: Some(utc(2026, 4, 7, 11, 30)), // 30 min ago — not due
            },
            FakeUrl {
                id: "url-2",
                frequency: "hourly",
                last_checked: Some(utc(2026, 4, 7, 10, 59)), // 61 min ago — due
            },
            FakeUrl {
                id: "url-3",
                frequency: "daily",
                last_checked: None, // never checked — always due
            },
            FakeUrl {
                id: "url-4",
                frequency: "weekly",
                last_checked: Some(utc(2026, 4, 1, 12, 0)), // exactly 6 days ago — not due
            },
            FakeUrl {
                id: "url-5",
                frequency: "weekly",
                last_checked: Some(utc(2026, 3, 31, 12, 0)), // 7 days ago — due
            },
        ];

        let due: Vec<&str> = urls
            .iter()
            .filter(|u| is_due(u.last_checked, u.frequency, now))
            .map(|u| u.id)
            .collect();

        assert_eq!(due, vec!["url-2", "url-3", "url-5"]);
    }

    // ── watermark_monitor_fields ─────────────────────────────────────────────

    #[test]
    fn watermark_columns_name_a_mark_only_when_it_matched() {
        use crate::watermark::{check_mark, NotRunReason, WatermarkCheck};
        let id = "0123456789abcdef";
        let bits = format!("{:061b}", u64::from_str_radix(id, 16).unwrap());
        let read = |candidate: Option<&str>| {
            Ok(crate::sidecar::TrustmarkReadResult {
                models_available: true,
                candidate: candidate.map(str::to_string),
                bits_corrected: Some(0),
            })
        };
        let entry = crate::db::WatermarkRegisterEntry {
            mark_id: id.into(),
            asset_id: "a1".into(),
            source_sha256: "s".into(),
            marked_sha256: "m".into(),
            marked_path: "/x/photo_wm.jpg".into(),
            algorithm: crate::watermark::SOFT_BINDING_ALG.into(),
            created_at: "2026-12-02T10:00:00Z".into(),
            credentials_json: None,
            signed_at: None,
        };

        let matched = check_mark(read(Some(&bits)), None, |_| Some(entry.clone()));
        assert_eq!(
            watermark_monitor_fields(Some(&matched)),
            (Some(id.to_string()), None, Some(true))
        );
        let not_matched = check_mark(read(Some(&bits)), None, |_| None);
        assert_eq!(
            watermark_monitor_fields(Some(&not_matched)),
            (None, None, Some(false))
        );
        let no_mark = check_mark(read(None), None, |_| None);
        assert_eq!(
            watermark_monitor_fields(Some(&no_mark)),
            (None, None, Some(false))
        );
        let not_run = WatermarkCheck::not_run(NotRunReason::SidecarUnavailable);
        assert_eq!(watermark_monitor_fields(Some(&not_run)), (None, None, None));
        assert_eq!(watermark_monitor_fields(None), (None, None, None));
    }

    // ── Watermark links for the screen (B4 part 2) ───────────────────────────

    const MARK: &str = "0123456789abcdef";

    fn register_entry(signed: bool) -> crate::db::WatermarkRegisterEntry {
        crate::db::WatermarkRegisterEntry {
            mark_id: MARK.into(),
            asset_id: "a1".into(),
            source_sha256: "s".into(),
            marked_sha256: "m".into(),
            marked_path: r"C:\Users\someone\Pictures\harbour_wm.jpg".into(),
            algorithm: crate::watermark::SOFT_BINDING_ALG.into(),
            created_at: "2026-12-02T10:00:00Z".into(),
            credentials_json: signed.then(|| "{}".to_string()),
            signed_at: signed.then(|| "2026-12-02T10:05:00Z".to_string()),
        }
    }

    fn check_of(
        state: crate::watermark::WatermarkState,
        in_manifest: bool,
    ) -> crate::watermark::WatermarkCheck {
        use crate::watermark::{NotRunReason, WatermarkCheck, WatermarkState};
        match state {
            WatermarkState::NotRun => WatermarkCheck::not_run(NotRunReason::ModelsUnavailable),
            WatermarkState::Matched => WatermarkCheck {
                state,
                algorithm: crate::watermark::SOFT_BINDING_ALG.into(),
                in_manifest,
                register: None,
                mark_id: Some(MARK.into()),
                bits_corrected: Some(0),
                not_run_reason: None,
            },
            _ => WatermarkCheck {
                state,
                algorithm: crate::watermark::SOFT_BINDING_ALG.into(),
                in_manifest: false,
                register: None,
                mark_id: None,
                bits_corrected: None,
                not_run_reason: None,
            },
        }
    }

    /// Record an event the way `check_and_record` does once the file has
    /// been read, then read it back the way `get_monitor_events` does.
    fn record_and_read(
        db: &Database,
        check: &crate::watermark::WatermarkCheck,
        credentials_id: Option<&str>,
    ) -> MonitorEvent {
        let url_id = db
            .add_monitor_url("https://example.com/a.jpg", None, None, "daily")
            .unwrap()
            .url_id;
        let (uuid, confidence, _) = watermark_monitor_fields(Some(check));
        let detail = event_detail(credentials_id, Some(check));
        db.insert_monitor_event(
            &url_id,
            EVENT_CHECK_OK,
            Some("h"),
            Some(true),
            uuid.as_deref(),
            confidence,
            Some(200),
            None,
            detail.as_deref(),
        )
        .unwrap();
        let mut events = events_for_ui(db, &url_id, 50).unwrap();
        assert_eq!(events.len(), 1);
        events.remove(0)
    }

    fn temp_db() -> (Database, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("t.db")).unwrap();
        (db, dir)
    }

    #[test]
    fn matched_with_register_entry_gives_watermark_link() {
        use crate::watermark::WatermarkState;
        for signed in [true, false] {
            let (db, _dir) = temp_db();
            db.register_watermark(&register_entry(false), None).unwrap();
            if signed {
                db.attach_watermark_credentials(MARK, "{}").unwrap();
            }
            let event = record_and_read(&db, &check_of(WatermarkState::Matched, false), None);
            let Some(MonitorWatermarkLink::Register {
                file_name,
                marked_at,
                signed: got_signed,
            }) = event.watermark_link.clone()
            else {
                panic!("expected a register link, got {:?}", event.watermark_link);
            };
            assert_eq!(file_name, "harbour_wm.jpg");
            assert_eq!(marked_at, "2026-12-02T10:00:00Z");
            assert_eq!(got_signed, signed);
            // A match never changes the event type.
            assert_eq!(event.event_type, EVENT_CHECK_OK);

            let json = serde_json::to_string(&event).unwrap();
            assert!(
                json.contains(r#""watermarkLink":{"fileName":"harbour_wm.jpg""#),
                "{json}"
            );
            assert!(json.contains(&format!(r#""signed":{signed}"#)), "{json}");
            assert!(!json.contains(MARK), "{json}");
            assert!(!json.contains("someone"), "{json}");
        }
    }

    #[test]
    fn register_entry_wins_when_both_match() {
        use crate::watermark::WatermarkState;
        let (db, _dir) = temp_db();
        db.register_watermark(&register_entry(false), None).unwrap();
        let event = record_and_read(&db, &check_of(WatermarkState::Matched, true), None);
        assert!(matches!(
            event.watermark_link,
            Some(MonitorWatermarkLink::Register { .. })
        ));
    }

    #[test]
    fn matched_via_manifest_gives_in_manifest() {
        use crate::watermark::WatermarkState;
        let (db, _dir) = temp_db();
        let event = record_and_read(&db, &check_of(WatermarkState::Matched, true), None);
        assert_eq!(
            event.watermark_link,
            Some(MonitorWatermarkLink::InManifest { in_manifest: true })
        );
        let json = serde_json::to_string(&event).unwrap();
        assert!(
            json.contains(r#""watermarkLink":{"inManifest":true}"#),
            "{json}"
        );
        assert!(!json.contains(MARK), "{json}");
    }

    #[test]
    fn deleted_register_entry_without_manifest_match_gives_nothing() {
        use crate::watermark::WatermarkState;
        // Matched against the register when checked; the entry is gone now.
        let (db, _dir) = temp_db();
        let event = record_and_read(&db, &check_of(WatermarkState::Matched, false), None);
        assert_eq!(event.watermark_link, None);
        let json = serde_json::to_string(&event).unwrap();
        assert!(!json.contains("watermarkLink"), "{json}");
        assert!(!json.contains(MARK), "{json}");
    }

    #[test]
    fn unmatched_absent_or_unrun_marks_give_no_field() {
        use crate::watermark::WatermarkState;
        for state in [
            WatermarkState::NotMatched,
            WatermarkState::NoMark,
            WatermarkState::NotRun,
        ] {
            let (db, _dir) = temp_db();
            // A register entry with the same ID must not turn these into links.
            db.register_watermark(&register_entry(true), None).unwrap();
            let event = record_and_read(&db, &check_of(state, false), Some("cred1"));
            assert_eq!(event.watermark_link, None, "{state:?}");
            assert_eq!(event.watermark_uuid, None, "{state:?}");
            assert_eq!(
                event.detail_json.as_deref(),
                Some(r#"{"credentials_id":"cred1"}"#),
                "{state:?}"
            );
            let json = serde_json::to_string(&event).unwrap();
            assert!(!json.contains("watermarkLink"), "{state:?}: {json}");
            assert!(!json.contains("inManifest"), "{state:?}: {json}");
            assert!(!json.contains(MARK), "{state:?}: {json}");
        }
    }

    #[test]
    fn serialised_event_never_carries_the_mark_id() {
        use crate::watermark::WatermarkState;
        let (db, _dir) = temp_db();
        db.register_watermark(&register_entry(true), None).unwrap();
        let event = record_and_read(&db, &check_of(WatermarkState::Matched, true), Some("c"));
        // The ID is kept in the database ...
        assert_eq!(event.watermark_uuid.as_deref(), Some(MARK));
        // ... and never reaches the webview, under any key.
        let json = serde_json::to_string(&event).unwrap();
        assert!(!json.contains(MARK), "{json}");
        assert!(!json.contains("watermarkUuid"), "{json}");
        assert!(!json.contains("detailJson"), "{json}");
    }

    #[test]
    fn credentials_id_survives_alongside_the_watermark_detail() {
        use crate::watermark::WatermarkState;
        let (db, _dir) = temp_db();
        let event = record_and_read(&db, &check_of(WatermarkState::Matched, true), Some("cred1"));
        let detail: serde_json::Value =
            serde_json::from_str(event.detail_json.as_deref().unwrap()).unwrap();
        assert_eq!(detail[DETAIL_CREDENTIALS_ID], "cred1");
        assert_eq!(detail[DETAIL_WATERMARK_IN_MANIFEST], true);
        // The baseline still reads the credentials ID from the merged detail.
        let baseline = Snapshot::from_baseline(MonitorBaseline {
            content_hash: Some("h".into()),
            c2pa_valid: Some(true),
            detail_json: event.detail_json.clone(),
        });
        assert_eq!(baseline.credentials_id.as_deref(), Some("cred1"));

        assert_eq!(event_detail(None, None), None);
        assert_eq!(
            event_detail(None, Some(&check_of(WatermarkState::Matched, false))).as_deref(),
            Some(r#"{"watermark_in_manifest":false}"#)
        );
    }

    // ── determine_event_type ──────────────────────────────────────────────────

    fn snap(hash: Option<&str>, c2pa: Option<bool>, creds: Option<&str>) -> Snapshot {
        Snapshot {
            content_hash: hash.map(str::to_string),
            c2pa_valid: c2pa,
            credentials_id: creds.map(str::to_string),
        }
    }

    #[test]
    fn first_check_is_not_an_alert() {
        // No baseline: whatever the file holds, the first check is the baseline.
        for now in [
            snap(Some("abc"), None, None),
            snap(Some("abc"), Some(true), Some("m1")),
            snap(Some("abc"), Some(false), Some("m1")),
        ] {
            assert_eq!(determine_event_type(&now, None), EVENT_CHECK_OK);
        }
    }

    #[test]
    fn event_type_content_changed() {
        assert_eq!(
            determine_event_type(
                &snap(Some("new"), Some(true), Some("m1")),
                Some(&snap(Some("old"), Some(true), Some("m1")))
            ),
            EVENT_CONTENT_CHANGED
        );
        // No credentials either side, different bytes.
        assert_eq!(
            determine_event_type(
                &snap(Some("new"), None, None),
                Some(&snap(Some("old"), None, None))
            ),
            EVENT_CONTENT_CHANGED
        );
    }

    #[test]
    fn strip_with_changed_hash_is_c2pa_stripped() {
        // Removing a manifest changes the bytes too. The credentials are
        // compared first, so this is a strip, not a content change.
        assert_eq!(
            determine_event_type(
                &snap(Some("after"), None, None),
                Some(&snap(Some("before"), Some(true), Some("m1")))
            ),
            EVENT_C2PA_STRIPPED
        );
    }

    #[test]
    fn event_type_c2pa_changed() {
        // Valid to not valid: the credentials are still there, so changed.
        assert_eq!(
            determine_event_type(
                &snap(Some("b"), Some(false), Some("m1")),
                Some(&snap(Some("a"), Some(true), Some("m1")))
            ),
            EVENT_C2PA_CHANGED
        );
        // Not valid to valid.
        assert_eq!(
            determine_event_type(
                &snap(Some("a"), Some(true), Some("m1")),
                Some(&snap(Some("a"), Some(false), Some("m1")))
            ),
            EVENT_C2PA_CHANGED
        );
        // Credentials added where there were none.
        assert_eq!(
            determine_event_type(
                &snap(Some("b"), Some(true), Some("m1")),
                Some(&snap(Some("a"), None, None))
            ),
            EVENT_C2PA_CHANGED
        );
        // Signed again: both valid, a different manifest.
        assert_eq!(
            determine_event_type(
                &snap(Some("b"), Some(true), Some("m2")),
                Some(&snap(Some("a"), Some(true), Some("m1")))
            ),
            EVENT_C2PA_CHANGED
        );
        // A baseline from before B4 has no credentials ID: compare validity
        // only, so a different hash is a content change.
        assert_eq!(
            determine_event_type(
                &snap(Some("b"), Some(true), Some("m2")),
                Some(&snap(Some("a"), Some(true), None))
            ),
            EVENT_CONTENT_CHANGED
        );
    }

    #[test]
    fn event_type_check_ok_no_changes() {
        assert_eq!(
            determine_event_type(
                &snap(Some("same"), Some(true), Some("m1")),
                Some(&snap(Some("same"), Some(true), Some("m1")))
            ),
            EVENT_CHECK_OK
        );
    }

    #[test]
    fn credentials_id_reads_the_stored_detail() {
        let b = MonitorBaseline {
            content_hash: Some("h".into()),
            c2pa_valid: Some(true),
            detail_json: Some(r#"{"credentials_id":"m1"}"#.into()),
        };
        assert_eq!(
            Snapshot::from_baseline(b),
            snap(Some("h"), Some(true), Some("m1"))
        );
        let old = MonitorBaseline {
            content_hash: None,
            c2pa_valid: None,
            detail_json: Some("not json".into()),
        };
        assert_eq!(Snapshot::from_baseline(old), snap(None, None, None));
    }

    #[test]
    fn truncate_chars_cuts_on_a_character_boundary() {
        assert_eq!(truncate_chars("ééé", 2), "éé");
        assert_eq!(truncate_chars("ab", 5), "ab");
    }

    // ── add_monitor_url validation ───────────────────────────────────────────

    fn public(_: &str) -> HostCheck {
        HostCheck::Public(Vec::new())
    }

    /// Adding connects to nothing, and every check refuses an unresolved
    /// name with no proxy, so a name that does not resolve now is kept.
    #[test]
    fn add_accepts_a_name_that_does_not_resolve_now() {
        let ok = validate_new_watch_with("https://offline.example/a.jpg", None, None, |_| {
            HostCheck::Unresolved
        })
        .unwrap();
        assert_eq!(ok.url, "https://offline.example/a.jpg");
    }

    #[test]
    fn add_rejects_file_scheme_and_private_ip() {
        for url in [
            "file:///etc/passwd",
            "ftp://example.org/a.jpg",
            "javascript:alert(1)",
            "not a url",
            "http://127.0.0.1/a.png",
            "http://localhost/a.png",
            "http://10.0.0.5/a.png",
            "https://192.168.1.1/a.png",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/a.png",
        ] {
            let err = validate_new_watch(url, None, None).expect_err(url);
            assert!(matches!(err, AppError::Validation(_)), "{url}: {err:?}");
        }
        let ok =
            validate_new_watch_with(" https://example.org/a.jpg ", None, None, public).unwrap();
        assert_eq!(
            ok,
            NewWatch {
                url: "https://example.org/a.jpg".into(),
                label: None,
                frequency: "daily",
            }
        );
    }

    #[test]
    fn add_rejects_bad_frequency() {
        let url = "https://example.org/a.jpg";
        for f in ["monthly", "Daily", "1h"] {
            assert!(matches!(
                validate_new_watch_with(url, None, Some(f), public),
                Err(AppError::Validation(_))
            ));
        }
        for f in FREQUENCIES {
            assert_eq!(
                validate_new_watch_with(url, None, Some(f), public)
                    .unwrap()
                    .frequency,
                f
            );
        }
        assert_eq!(
            validate_new_watch_with(url, None, Some(""), public)
                .unwrap()
                .frequency,
            "daily"
        );

        // Label: at most 200 characters, counted as characters, not bytes.
        let ok = "é".repeat(MAX_LABEL_CHARS);
        assert_eq!(
            validate_new_watch_with(url, Some(&ok), None, public)
                .unwrap()
                .label,
            Some(ok)
        );
        let long = "a".repeat(MAX_LABEL_CHARS + 1);
        assert!(matches!(
            validate_new_watch_with(url, Some(&long), None, public),
            Err(AppError::Validation(_))
        ));
        assert_eq!(
            validate_new_watch_with(url, Some("  "), None, public)
                .unwrap()
                .label,
            None
        );
    }

    /// v1.3.0 C3: the remote manifest fetcher has its own small cap and
    /// short limits, and the same host check as the URL check.
    #[test]
    fn remote_manifest_fetcher_is_small_and_quick() {
        let f = Fetcher::remote_manifest();
        assert_eq!(f.purpose, FetchPurpose::RemoteManifest);
        assert_eq!(f.max_bytes, REMOTE_MANIFEST_MAX_BYTES);
        const { assert!(REMOTE_MANIFEST_MAX_BYTES <= 8 * 1024 * 1024) };
        const { assert!(REMOTE_MANIFEST_TIMEOUT_SECS <= FETCH_TIMEOUT_SECS) };
        assert!(FetchPurpose::RemoteManifest.deadline_secs() < DOWNLOAD_DEADLINE_SECS);
        assert!(FetchPurpose::RemoteManifest.max_redirects() < MAX_REDIRECTS);
        assert_eq!(
            (f.host_check)("localhost"),
            HostCheck::Blocked,
            "local addresses are refused"
        );
    }

    // ── Fetch and cycle, against a fake transport ────────────────────────────

    struct FnTransport<F>(F);

    impl<F> Transport for FnTransport<F>
    where
        F: Fn(&url::Url) -> Result<RawResponse, String> + Send + Sync,
    {
        fn get(&self, url: &url::Url, _pin: &[SocketAddr]) -> Result<RawResponse, String> {
            (self.0)(url)
        }
    }

    fn fake_fetcher<F>(f: F, max_bytes: u64) -> Fetcher
    where
        F: Fn(&url::Url) -> Result<RawResponse, String> + Send + Sync + 'static,
    {
        Fetcher {
            transport: Arc::new(FnTransport(f)),
            host_check: public,
            proxy_check: |_| false,
            max_bytes,
            purpose: FetchPurpose::WatchedLocation,
            by_you: false,
        }
    }

    fn response(
        status: u16,
        content_type: &str,
        body: Vec<u8>,
        length: Option<u64>,
    ) -> RawResponse {
        RawResponse {
            status,
            content_type: Some(content_type.to_string()),
            content_length: length,
            location: None,
            body: Box::new(std::io::Cursor::new(body)),
        }
    }

    // ── Network activity log (W48-17 P13) ────────────────────────────────

    #[test]
    fn a_fetch_records_one_row_with_every_host_it_reached() {
        let sink = crate::net_log::capture();
        let fetcher = fake_fetcher(
            |u: &url::Url| {
                if u.host_str() == Some("first.example") {
                    Ok(RawResponse {
                        status: 302,
                        content_type: None,
                        content_length: None,
                        location: Some("https://cdn.example.net/b.png?sig=abc".into()),
                        body: Box::new(std::io::empty()),
                    })
                } else {
                    Ok(response(200, "image/png", png(1), None))
                }
            },
            MAX_BODY_BYTES,
        );
        fetcher
            .fetch("https://user:pw@First.Example/a.png?token=secret#x")
            .unwrap();
        let rows = sink.rows.lock().unwrap();
        assert_eq!(rows.len(), 1);
        let ev = &rows[0];
        assert_eq!(ev.purpose, crate::net_log::NetPurpose::WatchedLocation);
        assert_eq!(ev.host, "first.example");
        assert_eq!(ev.hops, vec!["cdn.example.net".to_string()]);
        assert_eq!(ev.outcome, crate::net_log::Outcome::Ok);
        assert!(ev.bytes_in.unwrap() > 0);
        let all = format!("{ev:?}");
        assert!(!all.contains("secret") && !all.contains("pw") && !all.contains("sig=abc"));
    }

    #[test]
    fn a_refused_or_failed_fetch_is_recorded_too() {
        let sink = crate::net_log::capture();
        let mut blocked = fake_fetcher(|_: &url::Url| unreachable!(), MAX_BODY_BYTES);
        blocked.host_check = |_| HostCheck::Blocked;
        blocked.purpose = FetchPurpose::UrlCheck;
        assert!(blocked.fetch("http://intranet.example/a.png").is_err());

        let failing = fake_fetcher(
            |_: &url::Url| Err("Could not reach this address.".into()),
            MAX_BODY_BYTES,
        );
        assert!(failing.fetch("https://down.example/a.png").is_err());

        let big = fake_fetcher(
            |_: &url::Url| Ok(response(200, "image/png", vec![0; 10], Some(10_000))),
            100,
        );
        assert!(big.fetch("https://big.example/a.png").is_err());

        // Check now is the person's own fetch, not an automatic one.
        let mut asked = fake_fetcher(
            |_: &url::Url| Err("Could not reach this address.".into()),
            MAX_BODY_BYTES,
        );
        asked.by_you = true;
        assert!(asked.fetch("https://asked.example/a.png").is_err());

        // Not a web address: nothing was reached, so no row.
        assert!(failing.fetch("not a url").is_err());

        let rows = sink.rows.lock().unwrap();
        let got: Vec<_> = rows
            .iter()
            .map(|e| (e.host.as_str(), e.outcome, e.started_by))
            .collect();
        use crate::net_log::{Outcome, StartedBy};
        assert_eq!(
            got,
            vec![
                (
                    "intranet.example",
                    Outcome::RefusedPrivateAddress,
                    StartedBy::You
                ),
                ("down.example", Outcome::Failed, StartedBy::Automatic),
                ("big.example", Outcome::TooLarge, StartedBy::Automatic),
                ("asked.example", Outcome::Failed, StartedBy::You),
            ]
        );
    }

    fn png(shade: u8) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(32, 32, image::Rgb([shade, 90, 160]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    /// A throwaway state: a temp database and a sidecar address nothing
    /// listens on. Community tier, as every install is.
    fn test_state() -> (Arc<Mutex<AppState>>, tempfile::TempDir) {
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
            last_sidecar_request_ts: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            power_saver_mode: false,
            respawn_in_progress: Arc::new(AtomicBool::new(false)),
            sidecar_port: 9,
            sidecar_startup_status: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            sidecar_startup_started_at: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            sidecar_status_since: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        };
        (Arc::new(Mutex::new(state)), dir)
    }

    fn add_url(state: &Mutex<AppState>, url: &str) -> MonitorUrl {
        state
            .lock()
            .unwrap()
            .db
            .add_monitor_url(url, None, None, "daily")
            .unwrap()
    }

    fn events(state: &Mutex<AppState>, url_id: &str) -> Vec<MonitorEvent> {
        state
            .lock()
            .unwrap()
            .db
            .get_monitor_events(url_id, 50)
            .unwrap()
    }

    fn error_detail(state: &Mutex<AppState>, event: &MonitorEvent) -> String {
        let detail = state
            .lock()
            .unwrap()
            .db
            .get_monitor_event_detail(&event.event_id)
            .unwrap()
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(&detail).unwrap();
        v["error"].as_str().unwrap().to_string()
    }

    fn cycle_env(state: Arc<Mutex<AppState>>, data_dir: PathBuf, fetcher: Fetcher) -> CycleEnv {
        CycleEnv {
            state,
            data_dir,
            handle: SchedulerHandle::new(),
            fetcher,
            mode: "quick",
            inter_url_delay: Duration::ZERO,
            poll_cadence: Duration::from_millis(5),
        }
    }

    #[tokio::test]
    async fn scheduler_runs_on_community() {
        let (state, dir) = tokio::task::spawn_blocking(test_state).await.unwrap();
        assert_eq!(
            state.lock().unwrap().licence_tier,
            crate::LicenceTier::Community
        );
        network_mode::set_network_mode(dir.path(), network_mode::NetworkMode::Enhanced).unwrap();
        let watched = add_url(&state, "https://example.org/photo.png");

        let fetcher = fake_fetcher(
            |_| Ok(response(200, "image/png", png(10), None)),
            MAX_BODY_BYTES,
        );
        // The whole loop, as spawned at start-up, with a short cadence.
        let env = cycle_env(state.clone(), dir.path().to_path_buf(), fetcher);
        let handle = env.handle.clone();
        let task = tokio::spawn(run_scheduler(env));
        let mut evs = Vec::new();
        for _ in 0..500 {
            tokio::time::sleep(Duration::from_millis(10)).await;
            evs = events(&state, &watched.url_id);
            if !evs.is_empty() {
                break;
            }
        }
        handle.cancel();
        tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .expect("the scheduler stops when cancelled")
            .unwrap();

        // Due daily, so one check however many times the loop woke.
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].event_type, EVENT_CHECK_OK);
        assert_eq!(evs[0].http_status, Some(200));
        assert!(evs[0].content_hash.is_some());
        std::mem::forget(dir);
    }

    #[tokio::test]
    async fn standard_mode_flip_stops_mid_cycle() {
        let (state, dir) = tokio::task::spawn_blocking(test_state).await.unwrap();
        let data_dir = dir.path().to_path_buf();
        network_mode::set_network_mode(&data_dir, network_mode::NetworkMode::Enhanced).unwrap();
        let a = add_url(&state, "https://example.org/a.png");
        let b = add_url(&state, "https://example.org/b.png");

        // The person switches to Standard while the first address is fetched.
        let flip_dir = data_dir.clone();
        let fetcher = fake_fetcher(
            move |_| {
                network_mode::set_network_mode(&flip_dir, network_mode::NetworkMode::Standard)
                    .unwrap();
                Ok(response(200, "image/png", png(10), None))
            },
            MAX_BODY_BYTES,
        );
        let env = cycle_env(state.clone(), data_dir, fetcher);
        assert_eq!(run_poll_cycle(&env).await, 1);

        let counts = [
            events(&state, &a.url_id).len(),
            events(&state, &b.url_id).len(),
        ];
        assert_eq!(counts.iter().sum::<usize>(), 1, "{counts:?}");
        // And a cycle that starts in Standard checks nothing.
        assert_eq!(run_poll_cycle(&env).await, 0);
        std::mem::forget(dir);
    }

    #[tokio::test]
    async fn cancel_stops_mid_cycle() {
        let (state, dir) = tokio::task::spawn_blocking(test_state).await.unwrap();
        add_url(&state, "https://example.org/a.png");
        add_url(&state, "https://example.org/b.png");
        let handle = SchedulerHandle::new();
        let h = handle.clone();
        let fetcher = fake_fetcher(
            move |_| {
                h.cancel();
                Ok(response(200, "image/png", png(10), None))
            },
            MAX_BODY_BYTES,
        );
        let mut env = cycle_env(state.clone(), dir.path().to_path_buf(), fetcher);
        env.handle = handle;
        assert_eq!(run_poll_cycle(&env).await, 1);
        std::mem::forget(dir);
    }

    #[test]
    fn error_does_not_reset_baseline() {
        let (state, _dir) = test_state();
        let watched = add_url(&state, "https://example.org/photo.png");
        let call = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c = call.clone();
        let fetcher = fake_fetcher(
            move |_| match c.fetch_add(1, Ordering::SeqCst) {
                0 => Ok(response(200, "image/png", png(10), None)),
                1 => Ok(response(503, "text/plain", Vec::new(), None)),
                _ => Ok(response(200, "image/png", png(200), None)),
            },
            MAX_BODY_BYTES,
        );

        let first = check_and_record(&state, &fetcher, &watched, "quick").unwrap();
        assert_eq!(first.event_type, EVENT_CHECK_OK);
        let failed = check_and_record(&state, &fetcher, &watched, "quick").unwrap();
        assert_eq!(failed.event_type, EVENT_ERROR);
        assert_eq!(
            error_detail(&state, &failed),
            "The server answered with status 503."
        );
        // The error kept the summary row's last good hash.
        let row = state.lock().unwrap().db.list_monitor_urls(false).unwrap();
        assert_eq!(row[0].last_status.as_deref(), Some(EVENT_ERROR));
        assert_eq!(row[0].last_content_hash, first.content_hash);

        // Compared with the first check, not with the error.
        let third = check_and_record(&state, &fetcher, &watched, "quick").unwrap();
        assert_eq!(third.event_type, EVENT_CONTENT_CHANGED);
    }

    #[test]
    fn stripped_signed_sample_is_c2pa_stripped() {
        // The signed sample, then a file with no credentials at the same
        // address: different bytes and no manifest.
        let dir = env!("CARGO_MANIFEST_DIR");
        let signed = std::fs::read(format!("{dir}/samples/jura-trace-signed.jpg")).unwrap();
        let unsigned = std::fs::read(format!("{dir}/samples/camera-photo.jpg")).unwrap();
        let (state, _tmp) = test_state();
        let watched = add_url(&state, "https://example.org/photo.jpg");
        let call = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c = call.clone();
        let fetcher = fake_fetcher(
            move |_| {
                let body = if c.fetch_add(1, Ordering::SeqCst) == 0 {
                    signed.clone()
                } else {
                    unsigned.clone()
                };
                Ok(response(200, "image/jpeg", body, None))
            },
            MAX_BODY_BYTES,
        );

        let first = check_and_record(&state, &fetcher, &watched, "quick").unwrap();
        assert_eq!(
            first.event_type, EVENT_CHECK_OK,
            "a signed first check is no alert"
        );
        assert_eq!(first.c2pa_valid, Some(true));
        let second = check_and_record(&state, &fetcher, &watched, "quick").unwrap();
        assert_ne!(first.content_hash, second.content_hash);
        assert_eq!(second.event_type, EVENT_C2PA_STRIPPED);
    }

    #[test]
    fn oversize_body_rejected() {
        let cap = 1024u64;
        let body = vec![0u8; cap as usize + 1];

        // Declared too large: refused before reading.
        let b = body.clone();
        let declared = fake_fetcher(
            move |_| Ok(response(200, "image/jpeg", b.clone(), Some(cap + 1))),
            cap,
        );
        assert_eq!(
            declared.fetch("https://example.org/a.jpg").err().as_deref(),
            Some(TOO_LARGE)
        );

        // No Content-Length: refused while streaming.
        let b = body.clone();
        let streamed = fake_fetcher(
            move |_| Ok(response(200, "image/jpeg", b.clone(), None)),
            cap,
        );
        assert_eq!(
            streamed.fetch("https://example.org/a.jpg").err().as_deref(),
            Some(TOO_LARGE)
        );

        // Exactly at the cap is read.
        let at_cap = fake_fetcher(
            |_| Ok(response(200, "image/jpeg", vec![0u8; 1024], None)),
            cap,
        );
        assert!(at_cap.fetch("https://example.org/a.jpg").is_ok());

        // Recorded as an error event with that text.
        let (state, _dir) = test_state();
        let watched = add_url(&state, "https://example.org/a.jpg");
        let ev = check_and_record(&state, &streamed, &watched, "quick").unwrap();
        assert_eq!(ev.event_type, EVENT_ERROR);
        assert_eq!(error_detail(&state, &ev), TOO_LARGE);
        assert_eq!(MAX_BODY_BYTES, 50 * 1024 * 1024);
    }

    #[test]
    fn html_response_rejected() {
        let (state, _dir) = test_state();
        let watched = add_url(&state, "https://example.org/article");
        for ct in [
            "text/html",
            "text/html; charset=utf-8",
            "TEXT/HTML",
            "application/xhtml+xml",
        ] {
            let ct = ct.to_string();
            let fetcher = fake_fetcher(
                move |_| Ok(response(200, &ct, b"<html></html>".to_vec(), None)),
                MAX_BODY_BYTES,
            );
            let ev = check_and_record(&state, &fetcher, &watched, "quick").unwrap();
            assert_eq!(ev.event_type, EVENT_ERROR);
            assert_eq!(error_detail(&state, &ev), WEB_PAGE_REFUSAL);
        }
    }

    #[test]
    fn web_page_refusal_reaches_the_screen() {
        let (state, _dir) = test_state();
        let watched = add_url(&state, "https://example.org/article");
        let fetcher = fake_fetcher(
            move |_| Ok(response(200, "text/html", b"<html></html>".to_vec(), None)),
            MAX_BODY_BYTES,
        );
        let mut ev = check_and_record(&state, &fetcher, &watched, "quick").unwrap();
        fill_error_message(&mut ev);
        assert_eq!(ev.error_message.as_deref(), Some(WEB_PAGE_REFUSAL));

        let guard = state.lock().unwrap();
        let events = events_for_ui(&guard.db, &watched.url_id, 10).unwrap();
        assert_eq!(events[0].error_message.as_deref(), Some(WEB_PAGE_REFUSAL));
        let json = serde_json::to_value(&events[0]).unwrap();
        assert_eq!(json["errorMessage"], WEB_PAGE_REFUSAL);
    }

    #[test]
    fn only_error_events_carry_an_error_message() {
        let mut ev = MonitorEvent {
            event_id: "e".into(),
            url_id: "u".into(),
            event_type: EVENT_CHECK_OK.into(),
            checked_at: "2026-12-02T00:00:00Z".into(),
            content_hash: None,
            c2pa_valid: None,
            watermark_uuid: None,
            watermark_confidence: None,
            http_status: None,
            response_time_ms: None,
            case_status: "new".into(),
            case_notes: None,
            case_updated_at: None,
            detail_json: Some(r#"{"error":"not this"}"#.into()),
            watermark_link: None,
            error_message: None,
        };
        fill_error_message(&mut ev);
        assert!(ev.error_message.is_none());
        let json = serde_json::to_value(&ev).unwrap();
        assert!(json.get("errorMessage").is_none());
    }

    #[test]
    fn redirects_are_followed_and_each_hop_is_checked() {
        fn redirect(to: &str) -> RawResponse {
            RawResponse {
                status: 302,
                content_type: None,
                content_length: None,
                location: Some(to.to_string()),
                body: Box::new(std::io::empty()),
            }
        }
        let to_private = Fetcher {
            transport: Arc::new(FnTransport(move |_: &url::Url| {
                Ok(redirect("http://10.0.0.1/a.png"))
            })),
            host_check: crate::net_guard::check_host,
            proxy_check: crate::net_guard::proxy_resolves,
            max_bytes: MAX_BODY_BYTES,
            purpose: FetchPurpose::WatchedLocation,
            by_you: false,
        };
        // The first host is a literal public address, so no lookup is made.
        assert_eq!(
            to_private.fetch("http://8.8.8.8/a.png").err().as_deref(),
            Some(PRIVATE_ADDRESS)
        );

        let relative = fake_fetcher(
            |u| {
                if u.path() == "/final.png" {
                    Ok(response(200, "image/png", png(1), None))
                } else {
                    Ok(redirect("/final.png"))
                }
            },
            MAX_BODY_BYTES,
        );
        assert!(relative.fetch("https://example.org/start").is_ok());

        let looping = fake_fetcher(move |_| Ok(redirect("/again")), MAX_BODY_BYTES);
        assert_eq!(
            looping.fetch("https://example.org/start").err().as_deref(),
            Some("This address redirected too many times.")
        );
    }

    #[test]
    fn user_agent_names_watched_locations() {
        assert_eq!(
            USER_AGENT,
            format!(
                "JuraTrace/{} (Watched Locations)",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn scheduled_check_writes_no_verification_row() {
        let (state, dir) = test_state();
        let watched = add_url(&state, "https://example.org/photo.png");
        let fetcher = fake_fetcher(
            |_| Ok(response(200, "image/png", png(10), None)),
            MAX_BODY_BYTES,
        );

        let ev = check_and_record(&state, &fetcher, &watched, "quick").unwrap();
        assert_eq!(
            ev.event_type, EVENT_CHECK_OK,
            "the check must reach the file"
        );
        {
            let guard = state.lock().unwrap();
            assert_eq!(guard.db.get_trust_distribution().unwrap().total, 0);
            assert!(guard
                .db
                .get_audit_log(100, Some("verify"))
                .unwrap()
                .is_empty());
        }

        // A verification a person asks for still writes both, so the
        // counts above can see a row when there is one.
        let path = dir.path().join("asked.png");
        std::fs::write(&path, png(10)).unwrap();
        crate::verify_content_inner(&path.to_string_lossy(), "file", Some("quick"), &state)
            .unwrap();
        let guard = state.lock().unwrap();
        assert_eq!(guard.db.get_trust_distribution().unwrap().total, 1);
        assert_eq!(
            guard.db.get_audit_log(100, Some("verify")).unwrap().len(),
            1
        );
    }
}
