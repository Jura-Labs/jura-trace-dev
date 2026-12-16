// SPDX-License-Identifier: AGPL-3.0-or-later

//! Pairing a browser extension with this copy of Jura Trace (v1.3.1, WS-10c,
//! W48-17).
//!
//! The person at the computer starts pairing in the app (a Tauri command;
//! the Settings screen comes later). The app shows a short code. The
//! extension sends that code to `POST /api/v1/pair` and gets back one
//! named, revocable `check` key bound to its own origin.
//!
//! # Rules
//!
//! - A code is [`CODE_LEN`] characters from a 32-letter alphabet (40 bits),
//!   lives [`CODE_LIFETIME`], is held in memory only and works once.
//!   Starting pairing again replaces any live code.
//! - At most [`MAX_FAILURES`] wrong attempts in any [`FAILURE_WINDOW`]:
//!   after that every attempt is refused with 429 without the code being
//!   compared, so a right code sent sixth is refused too. The limit is
//!   global, not per origin, because a caller chooses its own `Origin`.
//!   Starting pairing clears the count, so wrong codes sent before cannot
//!   lock a new code. The code is not cancelled by the limit.
//! - The body must be `application/json`, so a cross-origin sender needs a
//!   preflight, which the guard refuses. Any other body type is refused as
//!   a wrong code without being counted.
//! - Pairing again from the same origin revokes that origin's earlier keys.
//! - The route accepts a request with no key only while a code is live,
//!   and only from a `moz-extension://` or `chrome-extension://` origin.
//!   With no code live, or from any other caller, it answers exactly as a
//!   path with no route does (see [`dead_route`] and the guard in
//!   [`super::local`]).
//! - The key is bound to the request's `Origin` header, never to anything
//!   in the body.
//! - Codes and keys are never logged. The code's own `Debug` prints
//!   nothing of it.
//!
//! The binding guards the origin, not the key: a program on this computer
//! can send any `Origin` it likes. The code is what stops it, and the code
//! is only shown to the person at the desktop.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    body::to_bytes,
    extract::{Request, State},
    http::{header::ORIGIN, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

use super::error::ApiError;
use crate::db::KeyScope;
use crate::AppState;

/// The pairing route, as the outer router sees it.
pub const PAIR_PATH: &str = "/api/v1/pair";

/// Characters in a code, not counting the hyphen shown in the middle.
pub const CODE_LEN: usize = 8;

/// How long a code lives.
pub const CODE_LIFETIME: Duration = Duration::from_secs(5 * 60);

/// Wrong attempts allowed in [`FAILURE_WINDOW`]; the next is refused.
pub const MAX_FAILURES: usize = 5;

/// The window the wrong attempts are counted over.
pub const FAILURE_WINDOW: Duration = Duration::from_secs(60);

/// Largest request body the route reads. A code and a short name.
const MAX_BODY: usize = 4 * 1024;

/// Longest client name kept, in characters.
const MAX_NAME_CHARS: usize = 64;

/// Requests per minute allowed to a paired key, as for any new key.
const PAIRED_RATE_LIMIT: i64 = 100;

/// Crockford base 32: digits and capitals without I, L, O and U, so a code
/// read off a screen is hard to mistype.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A live code: its characters and when it stops working.
struct LiveCode {
    code: [u8; CODE_LEN],
    expires: Instant,
}

#[derive(Default)]
struct Inner {
    live: Option<LiveCode>,
    failures: VecDeque<Instant>,
    /// Whether this lockout has been logged, so it is logged once.
    limit_logged: bool,
}

/// What [`Pairing::attempt`] decided.
#[derive(Debug, PartialEq, Eq)]
pub enum Attempt {
    /// No code is live (never started, spent, or expired).
    NotLive,
    /// Too many wrong attempts in the window; the code was not compared.
    Limited {
        retry_after_secs: u64,
        /// True for the first refusal of this lockout (the one to log).
        first: bool,
    },
    /// The code was wrong. Counted.
    Wrong,
    /// The code was right and is now spent.
    Accepted,
}

/// A code just started, for the app to show. No `Debug`, so it cannot be
/// logged by accident.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedCode {
    /// The code as shown, `XXXX-XXXX`.
    pub code: String,
    /// When it stops working (RFC 3339, UTC).
    pub expires_at: String,
    /// Seconds from now until it stops working.
    pub expires_in_seconds: u64,
}

/// The pairing state shared by the router and the app. Cheap to clone;
/// every clone sees the same code. The default has no code live.
#[derive(Clone, Default)]
pub struct Pairing {
    inner: Arc<Mutex<Inner>>,
}

impl std::fmt::Debug for Pairing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the code.
        f.debug_struct("Pairing")
            .field("live", &self.is_live())
            .finish()
    }
}

impl Pairing {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Start pairing with the standard lifetime. Replaces any live code.
    pub fn start(&self) -> StartedCode {
        self.start_with_lifetime(CODE_LIFETIME)
    }

    /// Start pairing with a given lifetime, never longer than
    /// [`CODE_LIFETIME`]. The app uses [`Self::start`]; this exists so tests
    /// can make a code that has already expired.
    pub fn start_with_lifetime(&self, lifetime: Duration) -> StartedCode {
        let lifetime = lifetime.min(CODE_LIFETIME);
        let code = new_code();
        let now = Instant::now();
        {
            let mut inner = self.lock();
            inner.live = Some(LiveCode {
                code,
                expires: now + lifetime,
            });
            // Only the person at the desktop can start pairing, so a fresh
            // code gets a fresh count: someone sending wrong codes cannot
            // keep every new code locked. 40 bits make the extra guesses
            // harmless.
            inner.failures.clear();
            inner.limit_logged = false;
        }
        log::info!(
            "API: pairing started; a code is live for {} seconds",
            lifetime.as_secs()
        );
        let expires_at = chrono::Utc::now()
            + chrono::Duration::from_std(lifetime).unwrap_or(chrono::Duration::zero());
        StartedCode {
            code: display_code(&code),
            expires_at: expires_at.to_rfc3339(),
            expires_in_seconds: lifetime.as_secs(),
        }
    }

    /// End pairing: no code is live afterwards.
    pub fn cancel(&self) {
        self.lock().live = None;
    }

    /// Whether a code is live now.
    pub fn is_live(&self) -> bool {
        self.is_live_at(Instant::now())
    }

    fn is_live_at(&self, now: Instant) -> bool {
        let mut inner = self.lock();
        drop_expired(&mut inner, now);
        inner.live.is_some()
    }

    /// Try a code the caller sent. Compared and, when right, spent in one
    /// critical section, so two right answers sent at once make one key.
    pub fn attempt(&self, sent: &str) -> Attempt {
        self.attempt_at(sent, Instant::now())
    }

    fn attempt_at(&self, sent: &str, now: Instant) -> Attempt {
        let mut inner = self.lock();
        drop_expired(&mut inner, now);
        let Some(code) = inner.live.as_ref().map(|l| l.code) else {
            return Attempt::NotLive;
        };
        while inner
            .failures
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= FAILURE_WINDOW)
        {
            inner.failures.pop_front();
        }
        if inner.failures.len() >= MAX_FAILURES {
            let oldest = inner.failures.front().copied().unwrap_or(now);
            let wait = FAILURE_WINDOW.saturating_sub(now.saturating_duration_since(oldest));
            let first = !inner.limit_logged;
            inner.limit_logged = true;
            return Attempt::Limited {
                retry_after_secs: wait.as_secs().max(1),
                first,
            };
        }
        inner.limit_logged = false;
        if codes_match(&code, sent) {
            inner.live = None;
            inner.failures.clear();
            Attempt::Accepted
        } else {
            inner.failures.push_back(now);
            Attempt::Wrong
        }
    }
}

fn drop_expired(inner: &mut Inner, now: Instant) {
    if inner.live.as_ref().is_some_and(|l| now >= l.expires) {
        inner.live = None;
    }
}

/// A new code from the operating system's random source (through
/// `uuid::Uuid::new_v4`, which reads `getrandom`). Each character takes one
/// random byte modulo 32, which is uniform because 256 is a multiple of 32.
/// Bytes 6 and 8 of a version 4 UUID carry fixed version and variant bits,
/// so they are skipped.
fn new_code() -> [u8; CODE_LEN] {
    let bytes = uuid::Uuid::new_v4().into_bytes();
    let mut out = [0u8; CODE_LEN];
    for (slot, b) in out.iter_mut().zip(
        bytes
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != 6 && *i != 8)
            .map(|(_, b)| *b),
    ) {
        *slot = ALPHABET[(b % 32) as usize];
    }
    out
}

fn display_code(code: &[u8; CODE_LEN]) -> String {
    let s = String::from_utf8_lossy(code);
    format!("{}-{}", &s[..CODE_LEN / 2], &s[CODE_LEN / 2..])
}

/// What a person types, made comparable: hyphens and spaces dropped, upper
/// case, and the Crockford look-alikes read as digits (O as 0, I and L as 1).
fn normalise_sent(sent: &str) -> Vec<u8> {
    sent.chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .map(|c| if c.is_ascii() { c as u8 } else { 0 })
        .collect()
}

/// Constant time over the code's length: every byte is compared whatever
/// the first mismatch.
fn codes_match(code: &[u8; CODE_LEN], sent: &str) -> bool {
    let sent = normalise_sent(sent);
    if sent.len() != CODE_LEN {
        return false;
    }
    code.iter()
        .zip(sent.iter())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Whether a request is one the guard may let through to the pairing
/// handler without a key: exactly `POST /api/v1/pair`, no `Authorization`
/// header, a well-formed extension origin, and a code live now.
pub fn guard_exempts(pairing: &Pairing, request: &Request, origin: &str) -> bool {
    request.method() == Method::POST
        && request.uri().path() == PAIR_PATH
        && !request
            .headers()
            .contains_key(axum::http::header::AUTHORIZATION)
        && crate::db::normalise_extension_origin(origin).is_ok()
        && pairing.is_live()
}

/// What a path with no route answers: 404 with an empty body, as axum's
/// default fallback gives it. The tests compare the two byte for byte.
pub fn dead_route() -> Response {
    StatusCode::NOT_FOUND.into_response()
}

/// The body the extension sends.
#[derive(Deserialize)]
struct PairRequest {
    code: String,
    /// A name for the list of paired clients, such as "Firefox on the
    /// office laptop". Optional; capped and cleaned.
    #[serde(default)]
    name: Option<String>,
}

/// The answer to a right code.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PairResponse {
    /// The key, shown once. `jt_` and 64 hex characters.
    key: String,
    key_id: String,
    name: String,
    scope: &'static str,
    bound_origin: String,
    rate_limit: i64,
}

/// The name stored for a paired client: the one sent, cleaned and capped,
/// or one made from the extension's scheme.
fn client_name(sent: Option<&str>, origin: &str) -> String {
    let cleaned: String = sent
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect::<String>()
        .trim()
        .to_owned();
    if !cleaned.is_empty() {
        return cleaned;
    }
    if origin.starts_with("moz-extension://") {
        "Firefox extension".to_owned()
    } else {
        "Browser extension".to_owned()
    }
}

/// Handler for every method on [`PAIR_PATH`]. Registered outside the key
/// check and the per-key rate limiter.
pub async fn pair(
    State((pairing, app)): State<(Pairing, Arc<Mutex<AppState>>)>,
    request: Request,
) -> Response {
    let origin = request
        .headers()
        .get(ORIGIN)
        .and_then(|v| v.to_str().ok())
        .and_then(|o| crate::db::normalise_extension_origin(o).ok());
    // Only an extension origin with no key, by POST. Anything else is a
    // path with no route; the guard has already refused web origins.
    let Some(origin) = origin.filter(|_| {
        request.method() == Method::POST
            && !request
                .headers()
                .contains_key(axum::http::header::AUTHORIZATION)
    }) else {
        return dead_route();
    };
    // The code may have expired or been spent since the guard looked.
    // Answer as the guard would have.
    if !pairing.is_live() {
        return super::local::refuse_extension();
    }

    // JSON only, so a cross-origin caller needs a preflight (which the
    // guard refuses) and cannot send a blind text/plain post. Refused like
    // a wrong code, but not counted, so it cannot lock pairing.
    let is_json = request
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"));
    if !is_json {
        return wrong_code();
    }

    // An unreadable or oversized body is a wrong attempt like any other.
    let body = to_bytes(request.into_body(), MAX_BODY)
        .await
        .unwrap_or_default();
    let parsed: Option<PairRequest> = serde_json::from_slice(&body).ok();
    let sent_code = parsed.as_ref().map(|p| p.code.as_str()).unwrap_or("");

    match pairing.attempt(sent_code) {
        Attempt::NotLive => super::local::refuse_extension(),
        Attempt::Limited {
            retry_after_secs,
            first,
        } => {
            if first {
                log::warn!(
                    "API: pairing locked for {retry_after_secs} seconds: too many wrong codes \
                     in the last minute (logged once per lockout)"
                );
            }
            let mut resp = ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "TooManyAttempts",
                format!(
                    "Too many wrong pairing codes. Wait {retry_after_secs} seconds, then type \
                     the code shown in Jura Trace again."
                ),
            )
            .into_response();
            if let Ok(v) = HeaderValue::from_str(&retry_after_secs.to_string()) {
                resp.headers_mut().insert("retry-after", v);
            }
            resp
        }
        Attempt::Wrong => {
            log::warn!("API: wrong pairing code from the extension origin {origin:?}");
            wrong_code()
        }
        Attempt::Accepted => {
            let name = client_name(parsed.as_ref().and_then(|p| p.name.as_deref()), &origin);
            make_key(app, name, origin).await
        }
    }
}

/// The answer to a wrong code (and to a body that is not JSON).
fn wrong_code() -> Response {
    ApiError::new(
        StatusCode::FORBIDDEN,
        "PairingCodeWrong",
        "That pairing code is not right. Type the code shown in Jura Trace.",
    )
    .into_response()
}

/// Store a check key bound to `origin` and return it once. Keys bound to
/// the same origin before are revoked: pairing again replaces the pairing.
async fn make_key(app: Arc<Mutex<AppState>>, name: String, origin: String) -> Response {
    let (raw_key, key_hash) = super::auth::new_key();
    let key_id = uuid::Uuid::new_v4().to_string();
    let stored = tokio::task::spawn_blocking({
        let (key_id, name, origin) = (key_id.clone(), name.clone(), origin.clone());
        move || {
            let guard = app.lock().map_err(|_| "State lock poisoned".to_owned())?;
            guard.db.create_paired_api_key(
                &key_id,
                &name,
                &key_hash,
                PAIRED_RATE_LIMIT,
                &origin,
            )?;
            let earlier: Vec<String> = guard
                .db
                .list_api_keys()
                .map_err(|e| format!("Could not list keys: {e}"))?
                .into_iter()
                .filter(|k| {
                    !k.revoked
                        && k.key_id != key_id
                        && k.bound_origin.as_deref() == Some(origin.as_str())
                })
                .map(|k| k.key_id)
                .collect();
            for id in &earlier {
                guard
                    .db
                    .revoke_api_key(id)
                    .map_err(|e| format!("Could not revoke an earlier key: {e}"))?;
            }
            Ok::<usize, String>(earlier.len())
        }
    })
    .await;
    match stored {
        Ok(Ok(replaced)) => {
            log::info!(
                "API: paired the extension origin {origin:?} as key id {key_id}; \
                 {replaced} earlier key(s) for that origin revoked"
            );
            let mut resp = (
                StatusCode::CREATED,
                Json(PairResponse {
                    key: raw_key,
                    key_id,
                    name,
                    scope: KeyScope::Check.as_str(),
                    bound_origin: origin,
                    rate_limit: PAIRED_RATE_LIMIT,
                }),
            )
                .into_response();
            resp.headers_mut().insert(
                axum::http::header::CACHE_CONTROL,
                HeaderValue::from_static("no-store"),
            );
            resp
        }
        Ok(Err(e)) => {
            // The database's own message: no code or key is in it.
            log::error!("API: pairing code accepted but the key could not be stored: {e}");
            ApiError::internal("The key could not be stored. Start pairing again in Jura Trace.")
                .into_response()
        }
        Err(e) => {
            log::error!("API: pairing code accepted but the key task failed: {e}");
            ApiError::internal("The key could not be stored. Start pairing again in Jura Trace.")
                .into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code_of(p: &Pairing) -> String {
        let inner = p.lock();
        String::from_utf8(inner.live.as_ref().unwrap().code.to_vec()).unwrap()
    }

    #[test]
    fn a_code_is_eight_characters_from_the_alphabet() {
        let p = Pairing::default();
        let started = p.start();
        assert_eq!(started.code.len(), CODE_LEN + 1);
        assert_eq!(started.code.as_bytes()[4], b'-');
        assert_eq!(started.expires_in_seconds, CODE_LIFETIME.as_secs());
        let raw = code_of(&p);
        assert!(raw.bytes().all(|b| ALPHABET.contains(&b)), "{raw}");
        assert_eq!(started.code.replace('-', ""), raw);
    }

    #[test]
    fn codes_differ() {
        let a: std::collections::HashSet<_> = (0..200).map(|_| new_code()).collect();
        assert!(a.len() > 195);
    }

    #[test]
    fn debug_never_shows_the_code() {
        let p = Pairing::default();
        let shown = p.start().code;
        let dbg = format!("{p:?}");
        assert!(!dbg.contains(&shown.replace('-', "")), "{dbg}");
        assert!(!dbg.contains(&shown[..4]), "{dbg}");
        assert_eq!(dbg, "Pairing { live: true }");
    }

    #[test]
    fn the_right_code_works_once() {
        let p = Pairing::default();
        p.start();
        let code = code_of(&p);
        assert_eq!(p.attempt(&code), Attempt::Accepted);
        assert!(!p.is_live());
        assert_eq!(p.attempt(&code), Attempt::NotLive);
    }

    #[test]
    fn the_code_is_read_as_a_person_types_it() {
        let p = Pairing::default();
        p.start();
        let code = code_of(&p);
        let typed = format!(
            " {}-{} ",
            code[..4].to_ascii_lowercase(),
            code[4..].to_ascii_lowercase()
        );
        assert_eq!(p.attempt(&typed), Attempt::Accepted);
        // Look-alikes.
        let inner = Inner {
            live: Some(LiveCode {
                code: *b"01AB01CD",
                expires: Instant::now() + CODE_LIFETIME,
            }),
            failures: VecDeque::new(),
            limit_logged: false,
        };
        let p = Pairing {
            inner: Arc::new(Mutex::new(inner)),
        };
        assert_eq!(p.attempt("oiab-olcd"), Attempt::Accepted);
    }

    #[test]
    fn near_misses_are_wrong() {
        let p = Pairing::default();
        p.start();
        let code = code_of(&p);
        let mut flipped = code.clone().into_bytes();
        flipped[7] = if flipped[7] == b'Z' { b'Y' } else { b'Z' };
        for bad in [
            String::new(),
            code[..7].to_owned(),
            format!("{code}0"),
            String::from_utf8(flipped).unwrap(),
            format!("{}é", &code[..7]),
        ] {
            assert_eq!(p.attempt(&bad), Attempt::Wrong, "{bad:?}");
            // Reset the counter so the limit does not mask a result.
            p.lock().failures.clear();
        }
        assert!(p.is_live());
    }

    #[test]
    fn an_expired_code_is_not_live() {
        let p = Pairing::default();
        p.start();
        let code = code_of(&p);
        let later = Instant::now() + CODE_LIFETIME + Duration::from_millis(1);
        assert!(!p.is_live_at(later));
        assert_eq!(p.attempt_at(&code, later), Attempt::NotLive);
        // A zero lifetime is expired at once.
        p.start_with_lifetime(Duration::ZERO);
        assert!(!p.is_live());
        // Never longer than the standard life.
        let started = p.start_with_lifetime(Duration::from_secs(86_400));
        assert_eq!(started.expires_in_seconds, CODE_LIFETIME.as_secs());
    }

    #[test]
    fn a_new_start_replaces_the_live_code() {
        let p = Pairing::default();
        p.start();
        let first = code_of(&p);
        p.start();
        let second = code_of(&p);
        if first != second {
            assert_eq!(p.attempt(&first), Attempt::Wrong);
        }
        assert_eq!(p.attempt(&second), Attempt::Accepted);
    }

    #[test]
    fn cancel_ends_pairing() {
        let p = Pairing::default();
        p.start();
        let code = code_of(&p);
        p.cancel();
        assert_eq!(p.attempt(&code), Attempt::NotLive);
    }

    #[test]
    fn the_sixth_wrong_code_in_a_minute_is_refused_and_the_right_one_too() {
        let p = Pairing::default();
        p.start();
        let code = code_of(&p);
        let t0 = Instant::now();
        for i in 0..MAX_FAILURES {
            assert_eq!(
                p.attempt_at("WRONGXXX", t0 + Duration::from_secs(i as u64)),
                Attempt::Wrong,
                "attempt {i}"
            );
        }
        let at = t0 + Duration::from_secs(10);
        assert!(matches!(
            p.attempt_at("WRONGXXX", at),
            Attempt::Limited { first: true, .. }
        ));
        // The right code is not even compared while the limit holds.
        assert!(matches!(
            p.attempt_at(&code, at),
            Attempt::Limited {
                retry_after_secs: 50,
                first: false
            }
        ));
        // Refused attempts are not counted, so the window rolls on: a minute
        // after the first wrong code, one attempt is free again.
        let after = t0 + FAILURE_WINDOW;
        assert_eq!(p.attempt_at(&code, after), Attempt::Accepted);
    }

    #[test]
    fn a_new_code_starts_with_a_fresh_count() {
        let p = Pairing::default();
        p.start();
        let t0 = Instant::now();
        for _ in 0..MAX_FAILURES {
            assert_eq!(p.attempt_at("WRONGXXX", t0), Attempt::Wrong);
        }
        assert!(matches!(
            p.attempt_at("WRONGXXX", t0),
            Attempt::Limited { first: true, .. }
        ));
        // Only the person at the desktop can start pairing, so a lockout
        // before start() does not touch the new code.
        p.start();
        let code = code_of(&p);
        assert_eq!(p.attempt_at(&code, t0), Attempt::Accepted);
    }

    #[test]
    fn a_lockout_is_reported_once() {
        let p = Pairing::default();
        p.start();
        let t0 = Instant::now();
        for _ in 0..MAX_FAILURES {
            p.attempt_at("WRONGXXX", t0);
        }
        let firsts: Vec<bool> = (0..4)
            .map(|_| match p.attempt_at("WRONGXXX", t0) {
                Attempt::Limited { first, .. } => first,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(firsts, [true, false, false, false]);
        // After the window, a new lockout is reported again.
        let t1 = t0 + FAILURE_WINDOW;
        for _ in 0..MAX_FAILURES {
            assert_eq!(p.attempt_at("WRONGXXX", t1), Attempt::Wrong);
        }
        assert!(matches!(
            p.attempt_at("WRONGXXX", t1),
            Attempt::Limited { first: true, .. }
        ));
    }

    #[test]
    fn client_names_are_cleaned() {
        let fx = "moz-extension://abc";
        let cr = "chrome-extension://abc";
        assert_eq!(client_name(None, fx), "Firefox extension");
        assert_eq!(client_name(Some("   "), cr), "Browser extension");
        assert_eq!(
            client_name(Some(" Office\nlaptop\u{7} "), fx),
            "Officelaptop"
        );
        assert_eq!(
            client_name(Some(&"x".repeat(500)), fx).chars().count(),
            MAX_NAME_CHARS
        );
    }
}
