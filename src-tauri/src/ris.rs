// SPDX-License-Identifier: AGPL-3.0-or-later

//! Reverse image search (B3, v1.3.0): bring your own key, Google Cloud
//! Vision only.
//!
//! The person saves their own Google Cloud Vision API key in Settings. It
//! goes into the operating system's key store (macOS Keychain, Windows
//! Credential Manager, Secret Service on Linux) and nowhere else: not the
//! database, not the log, not the audit log, never back over IPC. Jura Trace
//! ships no key.
//!
//! A search sends a copy of the image to `vision.googleapis.com` under that
//! key, with location, camera serial numbers and Content Credentials
//! removed (`ris_copy`); it is never the file as it is on disk. It runs
//! only in Enhanced network mode and only after the person confirms the
//! send for that one image. The order of checks in
//! [`run_search`] is part of the design (docs/release/b3-ris-plan-2026-12.md):
//! nothing is counted against the daily cap and nothing is written to the
//! audit log until every local check has passed, and the audit entry is
//! written before the request leaves the machine.
//!
//! Results are pages where Google found the image or similar ones. They are
//! returned as plain strings for text-only display: never fetched, never
//! shown as `<img>`, and the CSP is not widened. Only `http` and `https`
//! page addresses are kept.
//!
//! TinEye support from the JTV-98 work (May 2026) is kept but unreachable:
//! it is not in [`ENABLED_PROVIDERS`] and not in the IPC contract, until its
//! smoke test is done.
//!
//! # Threat model notes (security-auditor 2026-05-03, still applies)
//! - The provider name is checked against a whitelist with exact equality
//!   before any key store call, so a crafted name cannot reach another slot.
//! - Key validation rejects empty, short, long and non-ASCII strings; the
//!   provider's own response is the authority on the rest.
//! - The key travels in a request header, never in a query string.
//! - Linux without a Secret Service daemon cannot save a key. There is no
//!   plaintext fallback.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::db::Database;
use crate::error::{AppError, RisErrorKind};
use crate::state::AppState;

/// Service name used as the `service` field in OS-native key store entries.
/// Stable identifier. DO NOT change without a migration plan; existing
/// installations would lose their saved keys.
const SERVICE_NAME: &str = "org.juralabs.trace";

/// Every provider this module knows. Guards the key store slot names.
/// Exact equality only: no contains, no fuzzy match, no case-folding.
pub const VALID_PROVIDERS: &[&str] = &["tineye", "google_vision"];

/// The providers a person can use. v1.3.0: Google Cloud Vision only.
pub const ENABLED_PROVIDERS: &[&str] = &["google_vision"];

/// The provider every v1.3.0 command uses.
pub const PROVIDER: &str = ENABLED_PROVIDERS[0];

/// Searches a day per provider. Fixed in v1.3.0 (Paul, 3 December 2026).
/// The Settings and help copy quote this number.
pub const DEFAULT_DAILY_CAP: u32 = 50;

/// Minimum acceptable key length. Google keys are 39 characters; the bound
/// catches an empty paste, a placeholder and obvious typos.
const MIN_KEY_LEN: usize = 20;

/// Maximum acceptable key length.
const MAX_KEY_LEN: usize = 512;

/// Pause enforced between two searches.
pub const COOLDOWN_SECONDS: u64 = 2;

/// HTTP request timeout.
const PROVIDER_TIMEOUT_SECONDS: u64 = 30;

/// Google Cloud Vision `images:annotate`. The key goes in the
/// `X-goog-api-key` header, never in a `?key=` query string.
const GOOGLE_VISION_URL: &str = "https://vision.googleapis.com/v1/images:annotate";

/// Largest image sent to Google Vision. Google limits a JSON request to
/// 10 MB, and base64 makes the image about a third larger, so 7 MB leaves
/// room. The help page quotes "7 MB".
pub const GOOGLE_VISION_MAX_IMAGE_BYTES: u64 = 7 * 1024 * 1024;

/// Image formats Google Cloud Vision documents as supported, as the `infer`
/// crate names them from the file's own bytes. Source:
/// <https://docs.cloud.google.com/vision/docs/supported-files> (checked
/// 3 December 2026): JPEG, PNG8, PNG24, GIF (first frame of an animation),
/// BMP, WEBP, RAW, ICO, PDF, TIFF. RAW is left out because the page does not
/// say which raw formats it means, and PDF because this search is for
/// images. HEIC and AVIF are not on the page, so they are refused.
pub const SEARCHABLE_MIME_TYPES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/tiff",
    "image/vnd.microsoft.icon",
];

/// Longest page title kept, in characters.
const MAX_TITLE_CHARS: usize = 300;

/// Build a `Ris` error.
pub fn ris_error(kind: RisErrorKind, message: impl Into<String>) -> AppError {
    AppError::Ris {
        kind,
        message: message.into(),
        retry_after_seconds: None,
    }
}

// ── Provider and key validation ───────────────────────────────────────

/// Validate the provider name against the whitelist (exact equality).
/// The error does not echo the name back.
pub fn validate_provider(provider: &str) -> Result<(), AppError> {
    if VALID_PROVIDERS.contains(&provider) {
        Ok(())
    } else {
        Err(AppError::Validation("Unknown provider".to_string()))
    }
}

/// Validate a key before it goes to the key store. Every failure is
/// `invalid_key_format`; the detail (never the key) is for the log.
pub fn validate_key(provider: &str, key: &str) -> Result<(), AppError> {
    let bad = |detail: &str| Err(ris_error(RisErrorKind::InvalidKeyFormat, detail));
    if key.trim().is_empty() {
        return bad("API key is empty");
    }
    let len = key.len();
    if len < MIN_KEY_LEN {
        return bad("API key is too short");
    }
    if len > MAX_KEY_LEN {
        return bad("API key is too long");
    }
    // Both providers use ASCII-only keys. This also closes a class of
    // paste-from-rich-text problems.
    if key.chars().any(|c| !c.is_ascii() || c.is_control()) {
        return bad("API key contains invalid characters");
    }
    if provider == "google_vision" {
        let trimmed = key.trim();
        if trimmed.ends_with(".apps.googleusercontent.com") {
            return bad("This looks like an OAuth Client ID, not an API key (AIzaSy...)");
        }
        // Google keys start with AIza today. Warn rather than refuse, in
        // case Google issues another prefix.
        if !trimmed.starts_with("AIza") {
            log::warn!("Reverse image search key does not start with AIza; it may not work");
        }
    }
    Ok(())
}

// ── Key store ─────────────────────────────────────────────────────────

fn map_keyring(e: keyring::Error) -> AppError {
    ris_error(
        RisErrorKind::KeystoreUnavailable,
        format!("key store error: {e}"),
    )
}

/// Store the key for a provider in the OS key store, replacing any earlier
/// one. Logs only the provider name. Blocking: call off the async runtime.
pub fn store_ris_key(provider: &str, key: &str) -> Result<(), AppError> {
    validate_provider(provider)?;
    validate_key(provider, key)?;
    let entry = keyring::Entry::new(SERVICE_NAME, provider).map_err(map_keyring)?;
    entry.set_password(key).map_err(map_keyring)?;
    log::info!("Reverse image search key saved for provider: {provider}");
    Ok(())
}

/// The stored key, `Ok(None)` when there is none, or `keystore_unavailable`.
/// Never exposed over IPC. Blocking: call off the async runtime.
pub fn load_ris_key(provider: &str) -> Result<Option<String>, AppError> {
    validate_provider(provider)?;
    let entry = keyring::Entry::new(SERVICE_NAME, provider).map_err(map_keyring)?;
    match entry.get_password() {
        Ok(k) => Ok(Some(k)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(map_keyring(e)),
    }
}

/// Remove the key for a provider. Idempotent: no key is not an error.
/// Blocking: call off the async runtime.
pub fn delete_ris_key(provider: &str) -> Result<(), AppError> {
    validate_provider(provider)?;
    let entry = keyring::Entry::new(SERVICE_NAME, provider).map_err(map_keyring)?;
    match entry.delete_credential() {
        Ok(()) => {
            log::info!("Reverse image search key removed for provider: {provider}");
            Ok(())
        }
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(map_keyring(e)),
    }
}

/// Whether the OS key store can be used, without reading any secret.
/// Blocking (on Linux it opens a D-Bus connection the first time).
pub fn keystore_available() -> bool {
    keyring::Entry::store_status().is_ok()
}

/// Name of the marker file in the app data directory. It says a key has
/// been saved and holds nothing else. Status reads it instead of the key.
const KEY_MARKER_FILE: &str = "ris_configured";

/// True when the "key saved" marker exists.
pub fn key_marker_present(data_dir: &Path) -> bool {
    data_dir.join(KEY_MARKER_FILE).is_file()
}

/// Write or remove the "key saved" marker. Removing a missing marker is
/// not an error.
pub fn set_key_marker(data_dir: &Path, present: bool) -> std::io::Result<()> {
    let path = data_dir.join(KEY_MARKER_FILE);
    if present {
        std::fs::create_dir_all(data_dir)?;
        std::fs::write(path, b"1\n")
    } else {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

// ── IPC types ─────────────────────────────────────────────────────────

/// `ris_get_status`, `ris_set_key` and `ris_delete_key` answer with this.
/// It says whether a key is saved and never contains it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RisStatus {
    pub enhanced: bool,
    pub keystore_available: bool,
    pub provider: String,
    pub configured: bool,
    pub calls_today: u32,
    /// Searches this calendar month, so the user can compare with
    /// Google's monthly free allowance before a bill arrives.
    pub calls_this_month: u32,
    pub daily_cap: u32,
    pub max_image_bytes: u64,
}

impl RisStatus {
    /// Build the status. It never reads the key: `configured` comes from
    /// the non-secret marker file, so showing Settings or Verify cannot
    /// raise a key store unlock prompt.
    pub fn new(
        enhanced: bool,
        keystore_available: bool,
        marker_present: bool,
        calls_today: u32,
        calls_this_month: u32,
    ) -> Self {
        Self {
            enhanced,
            keystore_available,
            provider: PROVIDER.to_string(),
            configured: keystore_available && marker_present,
            calls_today,
            calls_this_month,
            daily_cap: DEFAULT_DAILY_CAP,
            max_image_bytes: GOOGLE_VISION_MAX_IMAGE_BYTES,
        }
    }
}

/// `ris_preflight` answers with this. Nothing has been sent.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RisPreflight {
    pub image_sha256: String,
    pub size_bytes: u64,
    pub max_image_bytes: u64,
    pub file_name: String,
}

/// How a page matched.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MatchKind {
    /// The page has the same image.
    Full,
    /// The page has a cropped or altered copy.
    Partial,
    /// The page has a visually similar image.
    Similar,
}

/// One page where the provider found the image. Display as text only.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RisMatch {
    /// Host of the page, e.g. `www.bbc.co.uk`.
    pub domain: String,
    /// The page, always `http` or `https`.
    pub page_url: String,
    /// The page title as plain text (tags removed), when the provider gave one.
    pub page_title: Option<String>,
    /// The matched image on that page, `http` or `https`, when known.
    /// Text only: never fetched.
    pub image_url: Option<String>,
    pub match_kind: MatchKind,
}

/// `ris_search` answers with this. No numeric score: Google gives none for
/// a page, and a made-up one would read as a measure of authenticity.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RisSearchResult {
    pub provider: String,
    pub image_sha256: String,
    /// RFC 3339, UTC.
    pub searched_at: String,
    pub total: u32,
    pub full_count: u32,
    pub partial_count: u32,
    pub similar_count: u32,
    pub calls_today: u32,
    pub daily_cap: u32,
    pub matches: Vec<RisMatch>,
    /// Whether anything was removed from the copy that was sent (location,
    /// camera serial numbers, Content Credentials). False means the image
    /// had none of them; it never means they were sent.
    pub metadata_removed: bool,
}

// ── Cooldown ──────────────────────────────────────────────────────────

/// Time of the last search per provider. Managed Tauri state of its own.
/// A courtesy pause against double clicks, not a security boundary, so it
/// lives in memory and not in the database.
#[derive(Default)]
pub struct RisCooldowns(tauri::async_runtime::Mutex<HashMap<String, Instant>>);

impl RisCooldowns {
    /// Pass when at least [`COOLDOWN_SECONDS`] have gone since the last
    /// search for `provider`, and start a new pause. Otherwise `cooldown`
    /// with the seconds left.
    /// Returns the time this call recorded, for [`Self::clear`].
    pub async fn check_and_set(&self, provider: &str) -> Result<Instant, AppError> {
        let mut map = self.0.lock().await;
        let now = Instant::now();
        let window = Duration::from_secs(COOLDOWN_SECONDS);
        if let Some(last) = map.get(provider) {
            let elapsed = now.duration_since(*last);
            if elapsed < window {
                let left = window - elapsed;
                let secs = left.as_secs() + u64::from(left.subsec_nanos() > 0);
                return Err(AppError::Ris {
                    kind: RisErrorKind::Cooldown,
                    message: format!("cooldown, {secs} s left"),
                    retry_after_seconds: Some(secs.max(1)),
                });
            }
        }
        map.insert(provider.to_string(), now);
        Ok(now)
    }

    /// Undo the pause after a search that failed, so a retry is not held
    /// up. Removes only the time `stamp` that this search recorded, never a
    /// later search's.
    pub async fn clear(&self, provider: &str, stamp: Instant) {
        let mut map = self.0.lock().await;
        if map.get(provider) == Some(&stamp) {
            map.remove(provider);
        }
    }
}

// ── File checks ───────────────────────────────────────────────────────

/// The checked path: an existing image file. A file that is not an image
/// (a PDF, say) is `unsupported_format`; a bad or missing path keeps the
/// generic validation error.
pub fn resolve_image(file_path: &str) -> Result<PathBuf, AppError> {
    crate::on_demand_image_path(file_path).map_err(|e| {
        if !file_path.contains('\0') && Path::new(file_path).is_file() {
            ris_error(RisErrorKind::UnsupportedFormat, "not an image")
        } else {
            e
        }
    })
}

/// Size and format from the file system and the file's first bytes, before
/// the whole file is read. Returns the size.
pub fn check_size_and_format(path: &Path) -> Result<u64, AppError> {
    let size = std::fs::metadata(path)?.len();
    if size > GOOGLE_VISION_MAX_IMAGE_BYTES {
        return Err(ris_error(
            RisErrorKind::ImageTooLarge,
            format!("{size} bytes"),
        ));
    }
    if size == 0 {
        return Err(ris_error(RisErrorKind::UnsupportedFormat, "empty file"));
    }
    let mime = infer::get_from_path(path)
        .ok()
        .flatten()
        .map(|k| k.mime_type());
    match mime {
        Some(m) if SEARCHABLE_MIME_TYPES.contains(&m) => Ok(size),
        other => Err(ris_error(
            RisErrorKind::UnsupportedFormat,
            format!("format {}", other.unwrap_or("unknown")),
        )),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Read at most [`GOOGLE_VISION_MAX_IMAGE_BYTES`] + 1 bytes, so a file that
/// grew after the size check cannot make us read it whole. Blocking.
pub fn read_bounded(path: &Path) -> Result<Vec<u8>, AppError> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(GOOGLE_VISION_MAX_IMAGE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > GOOGLE_VISION_MAX_IMAGE_BYTES {
        return Err(ris_error(RisErrorKind::ImageTooLarge, "grew while read"));
    }
    Ok(bytes)
}

/// `ris_preflight`: the same path, size and format checks as a search, then
/// the image's SHA-256. Sends nothing, counts nothing, writes no audit entry.
/// Blocking: reads and hashes the file.
pub fn preflight(file_path: &str) -> Result<RisPreflight, AppError> {
    let path = resolve_image(file_path)?;
    check_size_and_format(&path)?;
    let bytes = read_bounded(&path)?;
    Ok(RisPreflight {
        image_sha256: sha256_hex(&bytes),
        size_bytes: bytes.len() as u64,
        max_image_bytes: GOOGLE_VISION_MAX_IMAGE_BYTES,
        file_name: file_name_of(&path),
    })
}

// ── Database access ───────────────────────────────────────────────────

/// Access to the database for the daily count and the audit log. The app
/// passes its shared state; tests pass a [`Database`]. Implementations must
/// not hold a lock beyond `f`, so a search never holds one across `.await`.
pub trait RisStore {
    fn with_db<R>(&self, f: impl FnOnce(&Database) -> R) -> Result<R, AppError>;
}

impl RisStore for Database {
    fn with_db<R>(&self, f: impl FnOnce(&Database) -> R) -> Result<R, AppError> {
        Ok(f(self))
    }
}

impl RisStore for Arc<Mutex<AppState>> {
    fn with_db<R>(&self, f: impl FnOnce(&Database) -> R) -> Result<R, AppError> {
        let guard = self
            .lock()
            .map_err(|_| AppError::Internal("State lock failed".into()))?;
        Ok(f(&guard.db))
    }
}

// ── Providers ─────────────────────────────────────────────────────────

/// A failed provider call. `not_sent` is true only when it is certain that
/// no byte of the image left the machine (the connection was never made).
/// A timeout after connecting, or any later failure, counts as sent.
#[derive(Debug)]
pub struct ProviderFailure {
    pub error: AppError,
    pub not_sent: bool,
}

impl ProviderFailure {
    /// A failure after the request may have gone out.
    pub fn sent(error: AppError) -> Self {
        Self {
            error,
            not_sent: false,
        }
    }
}

/// A reverse image search provider. Production uses
/// [`GoogleVisionProvider`]; tests use a mock. Construct it (and its HTTP
/// client) before the search is counted, so a construction failure costs
/// nothing.
pub trait RisProvider {
    /// Send the image and return the pages found. The caller has already
    /// run every local check, counted the search and written the audit entry.
    fn search(
        &self,
        image_bytes: &[u8],
        filename: &str,
    ) -> impl Future<Output = Result<Vec<RisMatch>, ProviderFailure>> + Send;
}

/// reqwest client for a provider. Redirects are never followed: reqwest
/// strips only Authorization, Cookie and Proxy-Authorization on a cross-host
/// redirect, so following one could carry the `X-goog-api-key` header, and
/// on a 307/308 the image itself, to another host. A 3xx comes back as a
/// response and is reported as `provider_error`.
fn build_ris_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(PROVIDER_TIMEOUT_SECONDS))
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| AppError::Internal(format!("Failed to build HTTP client: {e}")))
}

/// The key as a header value marked sensitive, so reqwest and hyper keep it
/// out of their debug output.
fn key_header(key: &str) -> Result<reqwest::header::HeaderValue, AppError> {
    let mut value = reqwest::header::HeaderValue::from_str(key)
        .map_err(|_| ris_error(RisErrorKind::InvalidKeyFormat, "key is not a valid header"))?;
    value.set_sensitive(true);
    Ok(value)
}

/// Map a reqwest failure while sending. Only a connect failure proves that
/// nothing was sent. A timeout or failed request is `network`; anything
/// else is `provider_error`.
fn map_send_error(e: reqwest::Error) -> ProviderFailure {
    let not_sent = e.is_connect();
    let kind = if e.is_connect() || e.is_timeout() || e.is_request() {
        RisErrorKind::Network
    } else {
        RisErrorKind::ProviderError
    };
    ProviderFailure {
        error: ris_error(kind, format!("request failed: {}", e.without_url())),
        not_sent,
    }
}

/// Map a reqwest failure while reading the response. The image was sent.
fn map_read_error(e: reqwest::Error) -> ProviderFailure {
    let mut f = map_send_error(e);
    f.not_sent = false;
    f
}

/// Map a Google error response (HTTP status and body) to a kind. Logs only
/// the HTTP status and Google's status word, never the body.
pub fn map_google_error(http_status: u16, body: &str) -> AppError {
    let parsed: Option<serde_json::Value> = serde_json::from_str(body).ok();
    let field = |ptr: &str| -> String {
        parsed
            .as_ref()
            .and_then(|v| v.pointer(ptr))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    // Capped: it goes into the log.
    let goog_status: String = field("/error/status").chars().take(64).collect();
    let goog_message = field("/error/message").to_ascii_lowercase();
    let key_invalid_reason = parsed
        .as_ref()
        .and_then(|v| v.pointer("/error/details"))
        .and_then(|v| v.as_array())
        .is_some_and(|d| {
            d.iter()
                .any(|x| x.get("reason").and_then(|r| r.as_str()) == Some("API_KEY_INVALID"))
        });
    let kind = match http_status {
        400 if key_invalid_reason || goog_message.contains("api key not valid") => {
            RisErrorKind::KeyRejected
        }
        401 => RisErrorKind::KeyRejected,
        403 if goog_status == "RESOURCE_EXHAUSTED" => RisErrorKind::ProviderQuota,
        403 => RisErrorKind::NotAuthorised,
        429 => RisErrorKind::ProviderQuota,
        _ => RisErrorKind::ProviderError,
    };
    ris_error(
        kind,
        format!("Google Vision HTTP {http_status} {goog_status}"),
    )
}

/// Map a per-image error inside a 200 response (`responses[0].error`,
/// gRPC status codes).
fn map_google_inner_error(err: &serde_json::Value) -> AppError {
    let code = err.get("code").and_then(|c| c.as_i64()).unwrap_or(0);
    let kind = match code {
        16 => RisErrorKind::KeyRejected,
        7 => RisErrorKind::NotAuthorised,
        8 => RisErrorKind::ProviderQuota,
        _ => RisErrorKind::ProviderError,
    };
    ris_error(kind, format!("Google Vision image error, code {code}"))
}

/// An `http` or `https` URL with a host, or `None`.
fn safe_url(raw: &str) -> Option<url::Url> {
    let u = url::Url::parse(raw.trim()).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    u.host_str()?;
    Some(u)
}

/// Google's `pageTitle` carries HTML (`<b>` around matched words). Remove
/// tags, decode the common entities, collapse spaces, trim, and cap.
pub fn plain_title(raw: &str) -> Option<String> {
    // Strip complete tags only. A '<' with no closing '>' is text.
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(open) = rest.find('<') {
        match rest[open..].find('>') {
            Some(close) => {
                out.push_str(&rest[..open]);
                rest = &rest[open + close + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    let decoded = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    let collapsed = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    Some(collapsed.chars().take(MAX_TITLE_CHARS).collect())
}

fn first_safe_image(page: &serde_json::Value, field: &str) -> (bool, Option<String>) {
    let arr = page.get(field).and_then(|v| v.as_array());
    let present = arr.is_some_and(|a| !a.is_empty());
    let url = arr.and_then(|a| {
        a.iter()
            .filter_map(|m| m.get("url").and_then(|u| u.as_str()))
            .find_map(safe_url)
            .map(String::from)
    });
    (present, url)
}

/// Turn a Google Vision `WEB_DETECTION` response into matches. Pages that
/// are not `http`/`https` are dropped. A page with a full matching image is
/// `full`, else with a partial one `partial`, else `similar` with no image
/// address.
pub fn parse_google_response(body: &serde_json::Value) -> Vec<RisMatch> {
    let Some(pages) = body
        .pointer("/responses/0/webDetection/pagesWithMatchingImages")
        .and_then(|v| v.as_array())
    else {
        return Vec::new();
    };
    pages
        .iter()
        .filter_map(|page| {
            let page_url = safe_url(page.get("url")?.as_str()?)?;
            let domain = page_url.host_str()?.to_string();
            let page_title = page
                .get("pageTitle")
                .and_then(|v| v.as_str())
                .and_then(plain_title);
            let (has_full, full_url) = first_safe_image(page, "fullMatchingImages");
            let (has_partial, partial_url) = first_safe_image(page, "partialMatchingImages");
            let (match_kind, image_url) = if has_full {
                (MatchKind::Full, full_url)
            } else if has_partial {
                (MatchKind::Partial, partial_url)
            } else {
                (MatchKind::Similar, None)
            };
            Some(RisMatch {
                domain,
                page_url: page_url.to_string(),
                page_title,
                image_url,
                match_kind,
            })
        })
        .collect()
}

/// Production Google Cloud Vision provider.
pub struct GoogleVisionProvider {
    client: reqwest::Client,
    api_key: reqwest::header::HeaderValue,
}

/// The network activity row for a search (W48-17 P13): a copy of the
/// image was sent, under your own key. Host only; never the key.
fn ris_event(endpoint: &str, outcome: crate::net_log::Outcome) -> crate::net_log::NetEvent {
    crate::net_log::NetEvent::new(
        crate::net_log::NetPurpose::ReverseImageSearch,
        crate::net_log::host_only(endpoint).unwrap_or_default(),
        crate::net_log::StartedBy::You,
        crate::net_log::Sent::ImageCopy,
        outcome,
    )
}

fn ris_outcome(sent: &Result<reqwest::Response, reqwest::Error>) -> crate::net_log::Outcome {
    match sent {
        Ok(r) if r.status().is_success() => crate::net_log::Outcome::Ok,
        Err(e) if e.is_timeout() => crate::net_log::Outcome::TimedOut,
        _ => crate::net_log::Outcome::Failed,
    }
}

impl GoogleVisionProvider {
    /// Builds the HTTP client and the (sensitive) key header. Fails before
    /// anything is counted or sent.
    pub fn new(api_key: String) -> Result<Self, AppError> {
        Ok(Self {
            client: build_ris_client()?,
            api_key: key_header(&api_key)?,
        })
    }
}

impl RisProvider for GoogleVisionProvider {
    async fn search(
        &self,
        image_bytes: &[u8],
        _filename: &str,
    ) -> Result<Vec<RisMatch>, ProviderFailure> {
        use base64::{engine::general_purpose::STANDARD as B64, Engine};
        // SECURITY: never `image.source.imageUri`, which has Google fetch an
        // address we give it.
        let body = serde_json::json!({
            "requests": [{
                "image": { "content": B64.encode(image_bytes) },
                "features": [{ "type": "WEB_DETECTION", "maxResults": 50 }]
            }]
        });
        let resp = self
            .client
            .post(GOOGLE_VISION_URL)
            .header("X-goog-api-key", self.api_key.clone())
            .json(&body)
            .send()
            .await;
        crate::net_log::record(ris_event(GOOGLE_VISION_URL, ris_outcome(&resp)));
        let resp = resp.map_err(map_send_error)?;
        let status = resp.status();
        let text = resp.text().await.map_err(map_read_error)?;
        if !status.is_success() {
            // A 3xx lands here too (redirects are not followed).
            return Err(ProviderFailure::sent(map_google_error(
                status.as_u16(),
                &text,
            )));
        }
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| {
            ProviderFailure::sent(ris_error(
                RisErrorKind::ProviderError,
                format!("unreadable Google Vision response: {e}"),
            ))
        })?;
        if let Some(err) = v.pointer("/responses/0/error") {
            return Err(ProviderFailure::sent(map_google_inner_error(err)));
        }
        Ok(parse_google_response(&v))
    }
}

// ── TinEye (unreachable in v1.3.0) ────────────────────────────────────
//
// Kept from JTV-98 Stage 1 and validated against TinEye's sandbox in May
// 2026, but not in ENABLED_PROVIDERS and not in the IPC contract. Hidden
// until the smoke test against the paid API is done.

#[allow(dead_code)] // hidden until smoke test
const TINEYE_SEARCH_URL: &str = "https://api.tineye.com/rest/search/";

#[allow(dead_code)] // hidden until smoke test
pub const TINEYE_MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024;

#[allow(dead_code)] // hidden until smoke test
pub struct TineyeProvider {
    client: reqwest::Client,
    api_key: reqwest::header::HeaderValue,
}

#[allow(dead_code)] // hidden until smoke test
impl TineyeProvider {
    pub fn new(api_key: String) -> Result<Self, AppError> {
        Ok(Self {
            client: build_ris_client()?,
            api_key: key_header(&api_key)?,
        })
    }
}

/// TinEye's `results.matches[]`: each is an image on a domain with
/// backlinks. The first backlink is the page.
#[allow(dead_code)] // hidden until smoke test
fn parse_tineye_response(body: &serde_json::Value) -> Vec<RisMatch> {
    body.pointer("/results/matches")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| {
                    let backlinks = m.get("backlinks")?.as_array()?;
                    let page_url = safe_url(backlinks.first()?.get("url")?.as_str()?)?;
                    Some(RisMatch {
                        domain: page_url.host_str()?.to_string(),
                        page_url: page_url.to_string(),
                        page_title: None,
                        image_url: m
                            .get("image_url")
                            .and_then(|v| v.as_str())
                            .and_then(safe_url)
                            .map(String::from),
                        match_kind: MatchKind::Full,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

impl RisProvider for TineyeProvider {
    async fn search(
        &self,
        image_bytes: &[u8],
        filename: &str,
    ) -> Result<Vec<RisMatch>, ProviderFailure> {
        // TinEye's field is `image_upload` (confirmed against the sandbox
        // 2026-05-04). The key goes in the `x-api-key` header.
        let part =
            reqwest::multipart::Part::bytes(image_bytes.to_vec()).file_name(filename.to_string());
        let form = reqwest::multipart::Form::new().part("image_upload", part);
        let resp = self
            .client
            .post(TINEYE_SEARCH_URL)
            .header("x-api-key", self.api_key.clone())
            .multipart(form)
            .send()
            .await;
        crate::net_log::record(ris_event(TINEYE_SEARCH_URL, ris_outcome(&resp)));
        let resp = resp.map_err(map_send_error)?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let kind = match status {
                401 => RisErrorKind::KeyRejected,
                403 => RisErrorKind::NotAuthorised,
                402 | 429 => RisErrorKind::ProviderQuota,
                _ => RisErrorKind::ProviderError,
            };
            return Err(ProviderFailure::sent(ris_error(
                kind,
                format!("TinEye HTTP {status}"),
            )));
        }
        let body: serde_json::Value = resp.json().await.map_err(map_read_error)?;
        Ok(parse_tineye_response(&body))
    }
}

// ── The search ────────────────────────────────────────────────────────

/// Keep the first match for each page.
pub fn dedupe_matches(matches: Vec<RisMatch>) -> Vec<RisMatch> {
    let mut seen = std::collections::HashSet::new();
    matches
        .into_iter()
        .filter(|m| seen.insert(m.page_url.clone()))
        .collect()
}

/// What the renderer sends to `ris_search`.
pub struct SearchInput<'a> {
    pub file_path: &'a str,
    pub consent_given: bool,
    pub expected_sha256: &'a str,
}

/// Run one search. Each check must pass before the next:
///
/// 1. consent given for this image (`consent_required`)
/// 2. Enhanced network mode (`not_enhanced`)
/// 3. an existing image file
/// 4. size and format from metadata and magic bytes, before reading it
/// 5. a saved key (`no_key`, `keystore_unavailable`)
/// 6. the cooldown (`cooldown`)
/// 7. read the file (bounded, off the async runtime) and compare its
///    SHA-256 with the one the person confirmed (`file_changed`); then
///    check Enhanced mode again, since the key store may have waited on a
///    prompt, and build the provider and its HTTP client
/// 8. make the copy to send: location, camera serial numbers and Content
///    Credentials removed, pixels untouched (`ris_copy::prepare`). If that
///    fails, nothing is sent: the original is never sent in its place
///    (`metadata_not_removed`)
/// 9. count the search against today's cap (`daily_cap_reached`)
/// 10. write its `ris_search` audit entry, in the same database transaction
///     as step 9. It names the original file's SHA-256, the one the person
///     confirmed, and records the copy's as `sentSha256`
/// 11. send the copy to the provider
/// 12. drop duplicate pages
///
/// Nothing is counted or audited before step 9, and the audit entry exists
/// before any byte leaves. If the send fails in a way that proves nothing
/// left (the connection was never made), the count is refunded and a
/// `ris_search_not_sent` entry is appended: the audit log is hash chained,
/// so the first entry is never deleted. Any other failure after step 9
/// keeps the count, because the bytes may have left the machine. A failure
/// after the cooldown starts clears this search's cooldown.
pub async fn run_search<S, P, E, K, KF, MP>(
    input: SearchInput<'_>,
    is_enhanced: E,
    store: &S,
    cooldowns: &RisCooldowns,
    load_key: K,
    make_provider: MP,
) -> Result<RisSearchResult, AppError>
where
    S: RisStore,
    P: RisProvider,
    E: Fn() -> bool,
    K: FnOnce() -> KF,
    KF: Future<Output = Result<Option<String>, AppError>>,
    MP: FnOnce(String) -> Result<P, AppError>,
{
    // 1–2
    if !input.consent_given {
        return Err(ris_error(RisErrorKind::ConsentRequired, "no consent"));
    }
    if !is_enhanced() {
        return Err(ris_error(RisErrorKind::NotEnhanced, "Standard mode"));
    }
    // 3–4
    let path = resolve_image(input.file_path)?;
    check_size_and_format(&path)?;
    // 5
    let key = load_key()
        .await?
        .ok_or_else(|| ris_error(RisErrorKind::NoKey, "no key saved"))?;
    // 6
    let stamp = cooldowns.check_and_set(PROVIDER).await?;

    let outcome = search_after_cooldown(&input, path, is_enhanced, store, key, make_provider).await;
    if outcome.is_err() {
        cooldowns.clear(PROVIDER, stamp).await;
    }
    outcome
}

async fn search_after_cooldown<S, P, E, MP>(
    input: &SearchInput<'_>,
    path: PathBuf,
    is_enhanced: E,
    store: &S,
    key: String,
    make_provider: MP,
) -> Result<RisSearchResult, AppError>
where
    S: RisStore,
    P: RisProvider,
    E: Fn() -> bool,
    MP: FnOnce(String) -> Result<P, AppError>,
{
    // 7
    let file_name = file_name_of(&path);
    let (bytes, sha) = tauri::async_runtime::spawn_blocking(move || {
        read_bounded(&path).map(|b| {
            let sha = sha256_hex(&b);
            (b, sha)
        })
    })
    .await
    .map_err(|e| AppError::Internal(format!("read task failed: {e}")))??;
    let size = bytes.len() as u64;
    if sha != input.expected_sha256.trim().to_ascii_lowercase() {
        return Err(ris_error(
            RisErrorKind::FileChanged,
            "hash differs from preflight",
        ));
    }
    if !is_enhanced() {
        return Err(ris_error(RisErrorKind::NotEnhanced, "switched to Standard"));
    }
    let provider = make_provider(key)?;
    // 8: the copy to send, without location, camera serial numbers or
    // Content Credentials. Never the original as a fallback.
    let (copy, sent_sha) = tauri::async_runtime::spawn_blocking(move || {
        crate::ris_copy::prepare(&bytes).map(|c| {
            let sha = sha256_hex(&c.bytes);
            (c, sha)
        })
    })
    .await
    .map_err(|e| AppError::Internal(format!("copy task failed: {e}")))?
    .map_err(|e| ris_error(RisErrorKind::MetadataNotRemoved, e.to_string()))?;
    // 9–10: one transaction, in one lock scope that ends before any `.await`.
    // The audit row names the original file's hash; `sentSha256` is the copy.
    let details = serde_json::json!({
        "provider": PROVIDER,
        "sizeBytes": size,
        "sentSha256": sent_sha,
        "metadataRemoved": copy.metadata_removed,
    })
    .to_string();
    let (calls_today, day) = store
        .with_db(|db| db.record_ris_search(PROVIDER, DEFAULT_DAILY_CAP, &sha, &details))??
        .ok_or_else(|| ris_error(RisErrorKind::DailyCapReached, "daily cap"))?;
    // 11
    let found = match provider.search(&copy.bytes, &file_name).await {
        Ok(found) => found,
        Err(failure) => {
            if failure.not_sent {
                let refunded = store
                    .with_db(|db| db.refund_ris_search(PROVIDER, &day, &sha, &details))
                    .and_then(|r| r.map_err(AppError::from));
                if let Err(e) = refunded {
                    log::warn!("ris_search: refund after a failed connection not written: {e:?}");
                }
            }
            return Err(failure.error);
        }
    };
    // 12
    let matches = dedupe_matches(found);
    let count = |k: MatchKind| matches.iter().filter(|m| m.match_kind == k).count() as u32;
    Ok(RisSearchResult {
        provider: PROVIDER.to_string(),
        image_sha256: sha,
        searched_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        total: matches.len() as u32,
        full_count: count(MatchKind::Full),
        partial_count: count(MatchKind::Partial),
        similar_count: count(MatchKind::Similar),
        calls_today,
        daily_cap: DEFAULT_DAILY_CAP,
        matches,
        metadata_removed: copy.metadata_removed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_row_says_an_image_copy_went_to_the_provider_host() {
        let ev = ris_event(GOOGLE_VISION_URL, crate::net_log::Outcome::Ok);
        assert_eq!(ev.host, "vision.googleapis.com");
        assert_eq!(ev.purpose, crate::net_log::NetPurpose::ReverseImageSearch);
        assert_eq!(ev.sent, crate::net_log::Sent::ImageCopy);
        assert_eq!(
            ris_event(TINEYE_SEARCH_URL, crate::net_log::Outcome::Failed).host,
            "api.tineye.com"
        );
    }

    fn kind_of(err: &AppError) -> Option<RisErrorKind> {
        match err {
            AppError::Ris { kind, .. } => Some(*kind),
            _ => None,
        }
    }

    // ── Provider whitelist ──────────────────────────────────────────

    #[test]
    fn validate_provider_accepts_whitelist() {
        assert!(validate_provider("tineye").is_ok());
        assert!(validate_provider("google_vision").is_ok());
    }

    #[test]
    fn validate_provider_rejects_unknown() {
        for bad in &[
            "",
            "TinEye",
            "tineye ",
            " tineye",
            "googlevision",
            "tineye/../evil",
            "../tineye",
            "tineye\0",
            "facebook",
        ] {
            let err = validate_provider(bad).unwrap_err();
            assert!(matches!(err, AppError::Validation(_)));
            if !bad.is_empty() {
                assert!(
                    !err.to_string().contains(bad),
                    "error string should not echo provider name: {bad:?}",
                );
            }
        }
    }

    // ── Key validation ──────────────────────────────────────────────

    fn invalid(provider: &str, key: &str) -> bool {
        validate_key(provider, key)
            .err()
            .is_some_and(|e| kind_of(&e) == Some(RisErrorKind::InvalidKeyFormat))
    }

    #[test]
    fn validate_key_rejects_empty() {
        assert!(invalid("tineye", ""));
        assert!(invalid("tineye", "   "));
        assert!(invalid("tineye", "\t\n"));
    }

    #[test]
    fn validate_key_rejects_short() {
        assert!(invalid("tineye", "abc"));
        assert!(invalid("tineye", &"x".repeat(MIN_KEY_LEN - 1)));
    }

    #[test]
    fn validate_key_accepts_minimum_length() {
        assert!(validate_key("tineye", &"x".repeat(MIN_KEY_LEN)).is_ok());
    }

    #[test]
    fn validate_key_rejects_too_long() {
        assert!(invalid("tineye", &"x".repeat(MAX_KEY_LEN + 1)));
    }

    #[test]
    fn validate_key_rejects_non_ascii() {
        assert!(invalid("tineye", "nötalongenough_keysuffix_padding"));
    }

    #[test]
    fn validate_key_rejects_control_chars() {
        let key = format!("ABCDEF1234567890ABCDEF1234567890{}", '\x07');
        assert!(invalid("tineye", &key));
    }

    #[test]
    fn validate_key_accepts_typical_format() {
        assert!(validate_key("tineye", &"a".repeat(40)).is_ok());
        let google_like = format!("AIza{}", "B".repeat(35));
        assert!(validate_key("google_vision", &google_like).is_ok());
    }

    #[test]
    fn validate_key_rejects_oauth_client_id_for_google_vision() {
        let oauth_client_id =
            "958769449147-71a80094kgsv3gfpppbt0hejinj0f6mj.apps.googleusercontent.com";
        let err = validate_key("google_vision", oauth_client_id).unwrap_err();
        assert_eq!(kind_of(&err), Some(RisErrorKind::InvalidKeyFormat));
        match err {
            AppError::Ris { message, .. } => assert!(message.contains("OAuth Client ID")),
            _ => unreachable!(),
        }
        // The serialised error never carries the pasted value.
        assert!(!serde_json::to_string(
            &validate_key("google_vision", oauth_client_id).unwrap_err()
        )
        .unwrap()
        .contains("958769449147"));
    }

    #[test]
    fn validate_key_oauth_client_id_only_rejected_for_google() {
        let oauth_client_id =
            "958769449147-71a80094kgsv3gfpppbt0hejinj0f6mj.apps.googleusercontent.com";
        assert!(validate_key("tineye", oauth_client_id).is_ok());
    }

    // ── Constants ───────────────────────────────────────────────────

    #[test]
    fn whitelist_does_not_grow_silently() {
        assert_eq!(VALID_PROVIDERS, &["tineye", "google_vision"]);
        // v1.3.0 offers Google Vision only. TinEye stays hidden.
        assert_eq!(ENABLED_PROVIDERS, &["google_vision"]);
        assert_eq!(PROVIDER, "google_vision");
        assert!(ENABLED_PROVIDERS.contains(&PROVIDER));
    }

    #[test]
    fn cap_constants_consistent_with_design_memo() {
        // Quoted in Settings and the help pages.
        assert_eq!(DEFAULT_DAILY_CAP, 50);
        assert_eq!(COOLDOWN_SECONDS, 2);
    }

    #[test]
    fn google_vision_constants_match_documented_limits() {
        // Google: 10 MB JSON body; the image is capped at 7 MB.
        assert_eq!(GOOGLE_VISION_MAX_IMAGE_BYTES, 7 * 1024 * 1024);
        assert_eq!(
            GOOGLE_VISION_URL,
            "https://vision.googleapis.com/v1/images:annotate"
        );
    }

    const _: () = {
        assert!(TINEYE_MAX_IMAGE_BYTES > 1_000_000);
        assert!(TINEYE_MAX_IMAGE_BYTES < 100 * 1024 * 1024);
        assert!(GOOGLE_VISION_MAX_IMAGE_BYTES < TINEYE_MAX_IMAGE_BYTES);
    };

    #[test]
    fn whitelist_has_no_heic_avif_raw_or_pdf() {
        for m in [
            "image/heif",
            "image/avif",
            "image/x-canon-cr2",
            "application/pdf",
        ] {
            assert!(!SEARCHABLE_MIME_TYPES.contains(&m), "{m}");
        }
        assert_eq!(SEARCHABLE_MIME_TYPES.len(), 7);
    }

    // ── Keychain round trip (needs a real key store) ────────────────
    //
    // Run locally with: cargo test ris::tests::keychain -- --ignored

    #[test]
    #[ignore = "requires-os-keychain"]
    fn keychain_round_trip() {
        let test_key = "x".repeat(40);
        let provider = "tineye";
        let _ = delete_ris_key(provider);

        store_ris_key(provider, &test_key).expect("store should succeed");
        let loaded = load_ris_key(provider)
            .expect("load should succeed")
            .expect("key should be present");
        assert_eq!(loaded, test_key);

        delete_ris_key(provider).expect("delete should succeed");
        assert!(load_ris_key(provider).unwrap().is_none());
        // Deleting again is not an error.
        delete_ris_key(provider).expect("second delete should succeed");
    }

    // ── Cooldown ────────────────────────────────────────────────────

    #[tokio::test]
    async fn cooldown_blocks_second_call_within_window() {
        let c = RisCooldowns::default();
        c.check_and_set("google_vision").await.unwrap();
        let err = c.check_and_set("google_vision").await.unwrap_err();
        match err {
            AppError::Ris {
                kind,
                retry_after_seconds,
                ..
            } => {
                assert_eq!(kind, RisErrorKind::Cooldown);
                let s = retry_after_seconds.unwrap();
                assert!((1..=COOLDOWN_SECONDS).contains(&s));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[tokio::test]
    async fn cooldown_independent_per_provider() {
        let c = RisCooldowns::default();
        c.check_and_set("tineye").await.unwrap();
        c.check_and_set("google_vision").await.unwrap();
    }

    #[tokio::test]
    async fn clear_cooldown_unblocks_immediate_retry() {
        let c = RisCooldowns::default();
        let stamp = c.check_and_set("google_vision").await.unwrap();
        c.clear("google_vision", stamp).await;
        c.check_and_set("google_vision").await.unwrap();
    }

    #[tokio::test]
    async fn clear_cooldown_leaves_a_later_searchs_stamp() {
        let c = RisCooldowns::default();
        let old = c.check_and_set("google_vision").await.unwrap();
        // A later search's stamp replaces it (as after the window passed).
        let newer = Instant::now() + Duration::from_millis(1);
        c.0.lock().await.insert("google_vision".into(), newer);
        c.clear("google_vision", old).await;
        assert_eq!(c.0.lock().await.get("google_vision"), Some(&newer));
    }

    // ── Wire shape ──────────────────────────────────────────────────

    #[test]
    fn ipc_types_serialise_to_contract_names() {
        let status = RisStatus::new(true, true, true, 3, 12);
        let v = serde_json::to_value(&status).unwrap();
        let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        let mut want = vec![
            "enhanced",
            "keystoreAvailable",
            "provider",
            "configured",
            "callsToday",
            "callsThisMonth",
            "dailyCap",
            "maxImageBytes",
        ];
        want.sort();
        let mut got = keys.clone();
        got.sort();
        assert_eq!(got, want);
        assert_eq!(v["provider"], "google_vision");
        assert_eq!(v["configured"], true);
        assert_eq!(v["dailyCap"], 50);

        // A marker without a usable key store is not "configured".
        let unavailable = RisStatus::new(false, false, true, 0, 0);
        assert!(!unavailable.keystore_available && !unavailable.configured);
        assert!(!RisStatus::new(true, true, false, 0, 0).configured);

        let pre = RisPreflight {
            image_sha256: "ab".into(),
            size_bytes: 1,
            max_image_bytes: 2,
            file_name: "a.jpg".into(),
        };
        let v = serde_json::to_value(&pre).unwrap();
        for k in ["imageSha256", "sizeBytes", "maxImageBytes", "fileName"] {
            assert!(v.get(k).is_some(), "{k}");
        }

        let m = RisMatch {
            domain: "example.com".into(),
            page_url: "https://example.com/p".into(),
            page_title: None,
            image_url: None,
            match_kind: MatchKind::Similar,
        };
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["pageUrl"], "https://example.com/p");
        assert!(v.get("pageTitle").unwrap().is_null());
        assert!(v.get("imageUrl").unwrap().is_null());
        assert_eq!(v["matchKind"], "similar");
        assert!(v.get("score").is_none());

        let r = RisSearchResult {
            provider: PROVIDER.into(),
            image_sha256: "ab".into(),
            searched_at: "2026-12-03T10:00:00Z".into(),
            total: 1,
            full_count: 0,
            partial_count: 0,
            similar_count: 1,
            calls_today: 1,
            daily_cap: 50,
            matches: vec![m],
            metadata_removed: true,
        };
        let v = serde_json::to_value(&r).unwrap();
        for k in [
            "provider",
            "imageSha256",
            "searchedAt",
            "total",
            "fullCount",
            "partialCount",
            "similarCount",
            "callsToday",
            "dailyCap",
            "matches",
            "metadataRemoved",
        ] {
            assert!(v.get(k).is_some(), "{k}");
        }
        assert_eq!(v.as_object().unwrap().len(), 11);
    }

    // ── Google parsing ──────────────────────────────────────────────

    fn google_fixture() -> serde_json::Value {
        serde_json::json!({
            "responses": [{
                "webDetection": {
                    "pagesWithMatchingImages": [
                        {
                            "url": "https://news.example.org/story",
                            "pageTitle": "Flood in <b>Valencia</b> &amp; after  ",
                            "fullMatchingImages": [
                                { "url": "javascript:alert(1)" },
                                { "url": "https://cdn.example.org/a.jpg" }
                            ]
                        },
                        {
                            "url": "http://blog.example.net/post",
                            "partialMatchingImages": [{ "url": "https://img.example.net/b.jpg" }]
                        },
                        {
                            "url": "https://forum.example.com/t/1",
                            "pageTitle": "<b></b>"
                        },
                        { "url": "javascript:alert(1)", "pageTitle": "bad" },
                        { "url": "file:///etc/passwd" },
                        { "url": "ftp://example.com/x" },
                        { "url": "https://news.example.org/story" }
                    ],
                    "visuallySimilarImages": [{ "url": "https://x.example/c.jpg" }]
                }
            }]
        })
    }

    #[test]
    fn google_parser_keeps_http_pages_with_titles_and_kinds() {
        let got = parse_google_response(&google_fixture());
        // Three bad schemes are dropped; the duplicate stays until dedupe.
        assert_eq!(got.len(), 4);

        assert_eq!(got[0].domain, "news.example.org");
        assert_eq!(
            got[0].page_title.as_deref(),
            Some("Flood in Valencia & after")
        );
        assert_eq!(got[0].match_kind, MatchKind::Full);
        assert_eq!(
            got[0].image_url.as_deref(),
            Some("https://cdn.example.org/a.jpg")
        );

        assert_eq!(got[1].page_url, "http://blog.example.net/post");
        assert_eq!(got[1].match_kind, MatchKind::Partial);
        assert_eq!(got[1].page_title, None);

        assert_eq!(got[2].match_kind, MatchKind::Similar);
        // No image address: never the page address as a stand-in.
        assert_eq!(got[2].image_url, None);
        assert_eq!(got[2].page_title, None);

        let deduped = dedupe_matches(got);
        assert_eq!(deduped.len(), 3);
    }

    #[test]
    fn google_parser_handles_empty_and_missing() {
        assert!(parse_google_response(&serde_json::json!({})).is_empty());
        assert!(parse_google_response(&serde_json::json!({"responses":[{}]})).is_empty());
    }

    #[test]
    fn plain_title_strips_and_caps() {
        assert_eq!(plain_title("  <i>a</i>   b "), Some("a b".into()));
        assert_eq!(plain_title("<b> </b>"), None);
        assert_eq!(
            plain_title(&"x".repeat(1000)).unwrap().chars().count(),
            MAX_TITLE_CHARS
        );
    }

    #[test]
    fn google_errors_map_to_kinds() {
        let k = |status: u16, body: &str| kind_of(&map_google_error(status, body)).unwrap();
        let bad_key = r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key.","status":"INVALID_ARGUMENT","details":[{"reason":"API_KEY_INVALID"}]}}"#;
        assert_eq!(k(400, bad_key), RisErrorKind::KeyRejected);
        assert_eq!(
            k(
                400,
                r#"{"error":{"message":"Request contains an invalid argument.","status":"INVALID_ARGUMENT"}}"#
            ),
            RisErrorKind::ProviderError
        );
        assert_eq!(k(401, ""), RisErrorKind::KeyRejected);
        assert_eq!(
            k(403, r#"{"error":{"status":"RESOURCE_EXHAUSTED"}}"#),
            RisErrorKind::ProviderQuota
        );
        assert_eq!(
            k(
                403,
                r#"{"error":{"status":"PERMISSION_DENIED","message":"Cloud Vision API has not been used in project 123"}}"#
            ),
            RisErrorKind::NotAuthorised
        );
        assert_eq!(k(429, "not json"), RisErrorKind::ProviderQuota);
        assert_eq!(k(500, ""), RisErrorKind::ProviderError);
        assert_eq!(k(503, "<html>"), RisErrorKind::ProviderError);
        // The log detail carries the status word only, not Google's message.
        match map_google_error(
            403,
            r#"{"error":{"status":"PERMISSION_DENIED","message":"project 123"}}"#,
        ) {
            AppError::Ris { message, .. } => assert!(!message.contains("123")),
            _ => unreachable!(),
        }
    }

    #[test]
    fn google_inner_error_maps_to_kinds() {
        let k = |code: i64| {
            kind_of(&map_google_inner_error(
                &serde_json::json!({"code": code, "message": "m"}),
            ))
            .unwrap()
        };
        assert_eq!(k(3), RisErrorKind::ProviderError);
        assert_eq!(k(8), RisErrorKind::ProviderQuota);
        assert_eq!(k(7), RisErrorKind::NotAuthorised);
        assert_eq!(k(16), RisErrorKind::KeyRejected);
    }

    #[test]
    fn tineye_parser_uses_new_shape() {
        let body = serde_json::json!({
            "results": { "matches": [
                { "domain": "a.example", "image_url": "https://a.example/i.jpg", "score": 90.0,
                  "backlinks": [{ "url": "https://a.example/page" }] },
                { "domain": "b.example", "image_url": "data:x",
                  "backlinks": [{ "url": "javascript:x" }] }
            ]}
        });
        let got = parse_tineye_response(&body);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].page_url, "https://a.example/page");
        assert_eq!(got[0].image_url.as_deref(), Some("https://a.example/i.jpg"));
    }

    #[test]
    fn dedupe_matches_keeps_first_of_duplicates() {
        let m = |url: &str, kind: MatchKind| RisMatch {
            domain: "example.com".into(),
            page_url: url.into(),
            page_title: None,
            image_url: None,
            match_kind: kind,
        };
        let out = dedupe_matches(vec![
            m("https://a.example/page", MatchKind::Full),
            m("https://b.example/page", MatchKind::Partial),
            m("https://a.example/page", MatchKind::Similar),
            m("https://c.example/page", MatchKind::Similar),
        ]);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].match_kind, MatchKind::Full);
        assert!(dedupe_matches(Vec::new()).is_empty());
    }

    // ── Gate order, with a mock provider ────────────────────────────

    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockProvider<'a> {
        calls: &'a AtomicUsize,
        sent: &'a std::sync::Mutex<Vec<u8>>,
        result: Outcome,
    }

    type Outcome = fn() -> Result<Vec<RisMatch>, ProviderFailure>;

    impl RisProvider for MockProvider<'_> {
        async fn search(&self, b: &[u8], _f: &str) -> Result<Vec<RisMatch>, ProviderFailure> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            *self.sent.lock().unwrap() = b.to_vec();
            (self.result)()
        }
    }

    fn two_pages() -> Result<Vec<RisMatch>, ProviderFailure> {
        Ok(parse_google_response(&google_fixture()))
    }

    /// Timed out after connecting: the bytes may have gone.
    fn provider_down() -> Result<Vec<RisMatch>, ProviderFailure> {
        Err(ProviderFailure::sent(ris_error(
            RisErrorKind::Network,
            "timeout",
        )))
    }

    /// The connection was never made: nothing left.
    fn never_connected() -> Result<Vec<RisMatch>, ProviderFailure> {
        Err(ProviderFailure {
            error: ris_error(RisErrorKind::Network, "connect refused"),
            not_sent: true,
        })
    }

    /// A tiny valid PNG.
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0,
        0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0A, 0x49, 0x44,
        0x41, 0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0,
        0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    struct Rig {
        _dir: tempfile::TempDir,
        db: Database,
        png: String,
        png_sha: String,
        big: String,
        text: String,
        jpeg: String,
        jpeg_sha: String,
        cooldowns: RisCooldowns,
        provider_calls: AtomicUsize,
        sent: std::sync::Mutex<Vec<u8>>,
        key_loads: AtomicUsize,
    }

    impl Rig {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let db = Database::open(&dir.path().join("t.db")).unwrap();
            let png = dir.path().join("a.png");
            std::fs::write(&png, PNG).unwrap();
            let big = dir.path().join("big.png");
            let mut big_bytes = PNG.to_vec();
            big_bytes.resize(GOOGLE_VISION_MAX_IMAGE_BYTES as usize + 1, 0);
            std::fs::write(&big, big_bytes).unwrap();
            let text = dir.path().join("notes.txt");
            std::fs::write(&text, "plain text, not an image").unwrap();
            let jpeg = dir.path().join("signed.jpg");
            let jpeg_bytes = crate::ris_copy::tests::signed_jpeg_with_gps();
            std::fs::write(&jpeg, &jpeg_bytes).unwrap();
            let s = |p: PathBuf| p.to_string_lossy().into_owned();
            Self {
                jpeg: s(jpeg),
                jpeg_sha: sha256_hex(&jpeg_bytes),
                png_sha: sha256_hex(PNG),
                png: s(png),
                big: s(big),
                text: s(text),
                db,
                _dir: dir,
                cooldowns: RisCooldowns::default(),
                provider_calls: AtomicUsize::new(0),
                sent: std::sync::Mutex::new(Vec::new()),
                key_loads: AtomicUsize::new(0),
            }
        }

        async fn search(
            &self,
            path: &str,
            consent: bool,
            enhanced: bool,
            sha: &str,
            key: Option<&str>,
            result: Outcome,
        ) -> Result<RisSearchResult, AppError> {
            self.search_with(path, consent, move || enhanced, sha, key, result)
                .await
        }

        async fn search_with(
            &self,
            path: &str,
            consent: bool,
            enhanced: impl Fn() -> bool,
            sha: &str,
            key: Option<&str>,
            result: Outcome,
        ) -> Result<RisSearchResult, AppError> {
            let key = key.map(String::from);
            run_search(
                SearchInput {
                    file_path: path,
                    consent_given: consent,
                    expected_sha256: sha,
                },
                enhanced,
                &self.db,
                &self.cooldowns,
                || {
                    self.key_loads.fetch_add(1, Ordering::SeqCst);
                    async move { Ok(key) }
                },
                |_k| {
                    Ok(MockProvider {
                        calls: &self.provider_calls,
                        sent: &self.sent,
                        result,
                    })
                },
            )
            .await
        }

        fn audit_rows(&self) -> usize {
            self.db
                .get_audit_log(100, Some("ris_search"))
                .unwrap()
                .len()
        }

        /// No count, no audit entry, nothing sent.
        fn assert_nothing_happened(&self) {
            assert_eq!(self.audit_rows(), 0);
            assert_eq!(self.db.ris_calls_today(PROVIDER).unwrap(), 0);
            assert_eq!(self.provider_calls.load(Ordering::SeqCst), 0);
        }
    }

    const KEY: Option<&str> = Some("AIzaFAKEFAKEFAKEFAKEFAKEFAKEFAKEFAKE");

    async fn expect_kind(r: Result<RisSearchResult, AppError>, kind: RisErrorKind) {
        let err = r.expect_err("search should be refused");
        assert_eq!(kind_of(&err), Some(kind), "got {err:?}");
    }

    #[tokio::test]
    async fn gate_no_consent_comes_first() {
        let r = Rig::new();
        // Also Standard mode, too large and no key: consent is reported.
        expect_kind(
            r.search(&r.big, false, false, "x", None, two_pages).await,
            RisErrorKind::ConsentRequired,
        )
        .await;
        r.assert_nothing_happened();
        assert_eq!(r.key_loads.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn gate_standard_mode_before_file_checks() {
        let r = Rig::new();
        expect_kind(
            r.search(&r.big, true, false, "x", KEY, two_pages).await,
            RisErrorKind::NotEnhanced,
        )
        .await;
        r.assert_nothing_happened();
        assert_eq!(r.key_loads.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn gate_too_large_before_key() {
        let r = Rig::new();
        expect_kind(
            r.search(&r.big, true, true, "x", None, two_pages).await,
            RisErrorKind::ImageTooLarge,
        )
        .await;
        r.assert_nothing_happened();
        assert_eq!(r.key_loads.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn gate_not_an_image() {
        let r = Rig::new();
        expect_kind(
            r.search(&r.text, true, true, "x", KEY, two_pages).await,
            RisErrorKind::UnsupportedFormat,
        )
        .await;
        r.assert_nothing_happened();
        // A missing file keeps the generic validation error.
        let err = r
            .search("/nonexistent/a.png", true, true, "x", KEY, two_pages)
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));
        r.assert_nothing_happened();
    }

    #[tokio::test]
    async fn gate_no_key() {
        let r = Rig::new();
        expect_kind(
            r.search(&r.png, true, true, &r.png_sha, None, two_pages)
                .await,
            RisErrorKind::NoKey,
        )
        .await;
        r.assert_nothing_happened();
    }

    #[tokio::test]
    async fn gate_hash_mismatch_writes_nothing_and_clears_cooldown() {
        let r = Rig::new();
        expect_kind(
            r.search(&r.png, true, true, &"0".repeat(64), KEY, two_pages)
                .await,
            RisErrorKind::FileChanged,
        )
        .await;
        r.assert_nothing_happened();
        // The cooldown was cleared, so the corrected retry runs at once.
        r.search(&r.png, true, true, &r.png_sha, KEY, two_pages)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn sends_a_copy_without_location_serial_or_credentials() {
        use crate::ris_copy::tests::{decoded, has_gps_or_serial, has_manifest};
        let r = Rig::new();
        let original = std::fs::read(&r.jpeg).unwrap();
        assert!(has_gps_or_serial(&original) && has_manifest(&original));
        let res = r
            .search(&r.jpeg, true, true, &r.jpeg_sha, KEY, two_pages)
            .await
            .unwrap();
        let sent = r.sent.lock().unwrap().clone();
        assert!(!has_gps_or_serial(&sent), "GPS or serial sent");
        assert!(!has_manifest(&sent), "Content Credentials sent");
        assert_eq!(decoded(&sent), decoded(&original), "pixels changed");
        // The file on disk is untouched.
        assert_eq!(std::fs::read(&r.jpeg).unwrap(), original);

        // Consent and the audit row match the original; the copy's hash is
        // recorded beside it, and differs.
        let sent_sha = sha256_hex(&sent);
        assert_ne!(sent_sha, r.jpeg_sha);
        assert_eq!(res.image_sha256, r.jpeg_sha);
        let audit = r.db.get_audit_log(10, Some("ris_search")).unwrap();
        assert_eq!(audit[0].target_id, r.jpeg_sha);
        let details: serde_json::Value =
            serde_json::from_str(audit[0].details.as_deref().unwrap()).unwrap();
        assert_eq!(details["sentSha256"], sent_sha);
        assert_eq!(details["metadataRemoved"], true);
        assert_eq!(details["sizeBytes"], original.len());
    }

    #[tokio::test]
    async fn the_copys_hash_does_not_stand_in_for_consent() {
        // Confirming the hash of the copy, not the file, is a changed file.
        let r = Rig::new();
        let copy = crate::ris_copy::prepare(&std::fs::read(&r.jpeg).unwrap()).unwrap();
        expect_kind(
            r.search(
                &r.jpeg,
                true,
                true,
                &sha256_hex(&copy.bytes),
                KEY,
                two_pages,
            )
            .await,
            RisErrorKind::FileChanged,
        )
        .await;
        r.assert_nothing_happened();
    }

    #[tokio::test]
    async fn a_copy_that_cannot_be_made_is_not_sent() {
        let r = Rig::new();
        // A JPEG whose segments cannot be walked to the picture data.
        let mut bad = std::fs::read(&r.jpeg).unwrap();
        bad.truncate(40);
        let path = r._dir.path().join("cut.jpg");
        std::fs::write(&path, &bad).unwrap();
        let path = path.to_string_lossy().into_owned();
        expect_kind(
            r.search(&path, true, true, &sha256_hex(&bad), KEY, two_pages)
                .await,
            RisErrorKind::MetadataNotRemoved,
        )
        .await;
        r.assert_nothing_happened();
        assert!(r.sent.lock().unwrap().is_empty());
        // The cooldown was cleared.
        r.search(&r.png, true, true, &r.png_sha, KEY, two_pages)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn gate_daily_cap_writes_no_audit() {
        let r = Rig::new();
        for _ in 0..DEFAULT_DAILY_CAP {
            r.db.record_ris_search(PROVIDER, DEFAULT_DAILY_CAP, "x", "{}")
                .unwrap();
        }
        expect_kind(
            r.search(&r.png, true, true, &r.png_sha, KEY, two_pages)
                .await,
            RisErrorKind::DailyCapReached,
        )
        .await;
        // The prefill wrote one entry per search; the refused one adds none.
        assert_eq!(r.audit_rows(), DEFAULT_DAILY_CAP as usize);
        assert_eq!(r.provider_calls.load(Ordering::SeqCst), 0);
        assert_eq!(r.db.ris_calls_today(PROVIDER).unwrap(), DEFAULT_DAILY_CAP);
    }

    #[tokio::test]
    async fn search_counts_audits_then_sends() {
        let r = Rig::new();
        let res = r
            .search(
                &r.png,
                true,
                true,
                &r.png_sha.to_uppercase(),
                KEY,
                two_pages,
            )
            .await
            .unwrap();
        assert_eq!(r.provider_calls.load(Ordering::SeqCst), 1);
        assert_eq!(res.calls_today, 1);
        assert_eq!(res.daily_cap, 50);
        assert_eq!(res.image_sha256, r.png_sha);
        assert_eq!(res.total, 3);
        assert_eq!(res.matches.len(), 3);
        assert_eq!(
            (res.full_count, res.partial_count, res.similar_count),
            (1, 1, 1)
        );

        let audit = r.db.get_audit_log(10, Some("ris_search")).unwrap();
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0].target_type, "image_sha256");
        assert_eq!(audit[0].target_id, r.png_sha);
        let details: serde_json::Value =
            serde_json::from_str(audit[0].details.as_deref().unwrap()).unwrap();
        assert_eq!(details["provider"], "google_vision");
        assert_eq!(details["sizeBytes"], PNG.len());
        assert_eq!(details["sentSha256"], r.png_sha, "nothing to remove");
        assert_eq!(details["metadataRemoved"], false);
        // Neither the key nor the path reaches the audit log.
        assert!(!audit[0].details.as_deref().unwrap().contains("AIza"));
        assert!(!audit[0].details.as_deref().unwrap().contains("a.png"));

        // An immediate second search meets the cooldown, before any count.
        expect_kind(
            r.search(&r.png, true, true, &r.png_sha, KEY, two_pages)
                .await,
            RisErrorKind::Cooldown,
        )
        .await;
        assert_eq!(r.db.ris_calls_today(PROVIDER).unwrap(), 1);
        assert_eq!(r.audit_rows(), 1);
    }

    #[tokio::test]
    async fn provider_failure_keeps_count_and_clears_cooldown() {
        let r = Rig::new();
        expect_kind(
            r.search(&r.png, true, true, &r.png_sha, KEY, provider_down)
                .await,
            RisErrorKind::Network,
        )
        .await;
        // The bytes may have left: the count and the audit entry stay.
        assert_eq!(r.db.ris_calls_today(PROVIDER).unwrap(), 1);
        assert_eq!(r.audit_rows(), 1);
        // The cooldown was cleared.
        r.search(&r.png, true, true, &r.png_sha, KEY, two_pages)
            .await
            .unwrap();
    }

    #[test]
    fn preflight_hashes_without_counting() {
        let r = Rig::new();
        let p = preflight(&r.png).unwrap();
        assert_eq!(p.image_sha256, r.png_sha);
        assert_eq!(p.size_bytes, PNG.len() as u64);
        assert_eq!(p.max_image_bytes, GOOGLE_VISION_MAX_IMAGE_BYTES);
        assert_eq!(p.file_name, "a.png");
        assert_eq!(
            kind_of(&preflight(&r.big).unwrap_err()),
            Some(RisErrorKind::ImageTooLarge)
        );
        assert_eq!(
            kind_of(&preflight(&r.text).unwrap_err()),
            Some(RisErrorKind::UnsupportedFormat)
        );
        r.assert_nothing_happened();
    }

    #[tokio::test]
    async fn connect_failure_refunds_and_appends_not_sent() {
        let r = Rig::new();
        expect_kind(
            r.search(&r.png, true, true, &r.png_sha, KEY, never_connected)
                .await,
            RisErrorKind::Network,
        )
        .await;
        assert_eq!(r.db.ris_calls_today(PROVIDER).unwrap(), 0);
        // The hash-chained entry stays; a second entry says it was not sent.
        assert_eq!(r.audit_rows(), 1);
        let not_sent = r.db.get_audit_log(10, Some("ris_search_not_sent")).unwrap();
        assert_eq!(not_sent.len(), 1);
        assert_eq!(not_sent[0].target_id, r.png_sha);
        assert!(r.db.verify_audit_chain().unwrap());
        // Cooldown cleared.
        r.search(&r.png, true, true, &r.png_sha, KEY, two_pages)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn switching_to_standard_during_the_search_stops_it() {
        let r = Rig::new();
        let checks = AtomicUsize::new(0);
        // Enhanced at the first check, Standard at the re-check.
        let enhanced = || checks.fetch_add(1, Ordering::SeqCst) == 0;
        expect_kind(
            r.search_with(&r.png, true, enhanced, &r.png_sha, KEY, two_pages)
                .await,
            RisErrorKind::NotEnhanced,
        )
        .await;
        assert_eq!(checks.load(Ordering::SeqCst), 2);
        r.assert_nothing_happened();
    }

    #[tokio::test]
    async fn provider_construction_failure_costs_nothing() {
        let r = Rig::new();
        let err = run_search(
            SearchInput {
                file_path: &r.png,
                consent_given: true,
                expected_sha256: &r.png_sha,
            },
            || true,
            &r.db,
            &r.cooldowns,
            || async { Ok(KEY.map(String::from)) },
            |_k| -> Result<MockProvider<'_>, AppError> {
                Err(AppError::Internal("client build failed".into()))
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::Internal(_)));
        r.assert_nothing_happened();
    }

    #[test]
    fn read_bounded_refuses_a_file_over_the_cap() {
        let r = Rig::new();
        assert_eq!(read_bounded(Path::new(&r.png)).unwrap(), PNG);
        assert_eq!(
            kind_of(&read_bounded(Path::new(&r.big)).unwrap_err()),
            Some(RisErrorKind::ImageTooLarge)
        );
    }

    #[test]
    fn key_header_is_sensitive() {
        let h = key_header("AIzaFAKEFAKEFAKEFAKEFAKE").unwrap();
        assert!(h.is_sensitive());
        assert!(!format!("{h:?}").contains("FAKE"));
        assert_eq!(
            kind_of(&key_header("bad\nkey").unwrap_err()),
            Some(RisErrorKind::InvalidKeyFormat)
        );
    }

    #[test]
    fn redirects_and_odd_statuses_are_provider_errors() {
        for status in [301, 302, 307, 308] {
            assert_eq!(
                kind_of(&map_google_error(status, "")),
                Some(RisErrorKind::ProviderError)
            );
        }
        // Google's status word is capped before it reaches the log.
        let long = format!(r#"{{"error":{{"status":"{}"}}}}"#, "X".repeat(500));
        match map_google_error(500, &long) {
            AppError::Ris { message, .. } => assert!(message.len() < 100),
            _ => unreachable!(),
        }
    }

    #[test]
    fn plain_title_keeps_text_after_an_unclosed_tag() {
        assert_eq!(plain_title("a < b and c"), Some("a < b and c".into()));
        assert_eq!(plain_title("<b>x</b> < y"), Some("x < y".into()));
    }

    #[test]
    fn key_marker_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("app");
        assert!(!key_marker_present(&d));
        set_key_marker(&d, true).unwrap();
        assert!(key_marker_present(&d));
        set_key_marker(&d, false).unwrap();
        assert!(!key_marker_present(&d));
        // Removing a missing marker is fine.
        set_key_marker(&d, false).unwrap();
    }
}
