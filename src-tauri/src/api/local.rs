// SPDX-License-Identifier: AGPL-3.0-or-later

//! Who may call the local REST API, beyond the Host check in [`super::host`]
//! (v1.3.0, W48-17).
//!
//! # Browser guard (always on)
//!
//! The API binds to 127.0.0.1, but a web page open in the user's browser can
//! still send requests to it. A file upload sent by a form needs no CORS
//! preflight, so CORS alone never stopped a page from *sending* one. It
//! stopped the page reading the answer, and no more. Every current browser marks such a
//! request with an `Origin` header, and most also with `Sec-Fetch-Site`.
//! Programs (the `jura` CLI, curl, Python `requests`) send neither.
//!
//! So a request is refused with 403 when:
//! - it carries an `Origin` that is not this server's own origin and not in
//!   the configured allow list (empty by default; `null` is never allowed);
//! - it carries a `Sec-Fetch-Site` other than `none` (typed into the address
//!   bar) or `same-origin`, unless its Origin is in the allow list.
//!
//! "This server's own origin" is `http://` and the request's Host. The Host
//! check has already limited that to a loopback name, so a same-origin
//! request comes from a page this server served itself, which is the
//! Swagger UI at `/swagger-ui/`.
//!
//! # Paired browser extensions (v1.3.1)
//!
//! An `Origin` with a browser extension scheme (`moz-extension://`,
//! `chrome-extension://`) is never taken from the environment allow list.
//! It is accepted only when the request carries the check key bound to that
//! exact origin at pairing (`api_keys.bound_origin`), and only on
//! `POST /verify`, `POST /verify/batch` and `GET /ready`. Anything else
//! from an extension origin is refused here, before the key check, the
//! keyless gate, CORS or any handler, so no route outside the key check
//! (health, the OpenAPI document, preflights) is reachable from one either.
//! A matched request skips the `Sec-Fetch-Site` rule, as an allowed origin
//! always has: the key already had to match.
//!
//! One exemption: `POST /api/v1/pair` with no key, from a well-formed
//! extension origin, while a pairing code is live (see [`super::pairing`]).
//! With no code live it gets the same refusal as any other route.
//!
//! Which `Origin` and `Sec-Fetch-Site` a real extension background sends
//! has not been captured from real browsers yet. This follows the
//! discovery note's assumption (the extension's own scheme and ID).
//!
//! # Keyless local access (off by default)
//!
//! When the user turns it on (desktop Settings, or `jura-trace-api
//! --no-key-local`), a request with no `Authorization` header may use the
//! checking routes in [`is_keyless_route`]. Everything else still needs a
//! key. A keyless request is refused if it looks like it came from a
//! browser (an `Origin` or `Sec-Fetch-Site` header), and it must carry an
//! `X-Jura-Client` header, which no web page can add without a preflight
//! that the guard above refuses. A keyless check is never saved to History.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{
        header::{AUTHORIZATION, HOST, ORIGIN},
        HeaderMap, Method, StatusCode,
    },
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::error::ApiError;
use crate::db::{ApiKeyRecord, KeyScope};
use crate::verify::pipeline::Record;
use crate::AppState;

/// State for [`guard_browser_requests`]: the access settings, and the app
/// state for looking up the key a paired extension presents.
pub type GuardState = (LocalAccess, Arc<std::sync::Mutex<AppState>>);

/// The header a keyless caller must send. Any non-empty value; the `jura`
/// CLI sends `jura/<version>`. Logged, so a person reading the log can tell
/// which program made a keyless check.
pub const CLIENT_HEADER: &str = "x-jura-client";

/// Environment variable with extra browser origins the API accepts,
/// separated by commas. Empty by default.
pub const ALLOW_ORIGINS_ENV: &str = "JURA_API_ALLOW_ORIGINS";

/// Shared, live settings for who may call the API. Cloned into the router
/// and, in the desktop app, into Tauri managed state so the Settings switch
/// takes effect without a restart.
#[derive(Clone, Debug, Default)]
pub struct LocalAccess {
    keyless: Arc<AtomicBool>,
    allowed_origins: Arc<Vec<String>>,
    /// Pairing a browser extension (v1.3.1). No code is live by default,
    /// and only the desktop app starts one.
    pairing: super::pairing::Pairing,
}

impl LocalAccess {
    /// `allowed_origins` must already be normalised by [`normalise_origin`].
    pub fn new(keyless: bool, allowed_origins: Vec<String>) -> Self {
        Self {
            keyless: Arc::new(AtomicBool::new(keyless)),
            allowed_origins: Arc::new(allowed_origins),
            pairing: super::pairing::Pairing::default(),
        }
    }

    /// The pairing state, shared by every clone.
    pub fn pairing(&self) -> &super::pairing::Pairing {
        &self.pairing
    }

    /// Whether keyless local access is on.
    pub fn keyless(&self) -> bool {
        self.keyless.load(Ordering::Relaxed)
    }

    /// Turn keyless local access on or off for every later request.
    pub fn set_keyless(&self, on: bool) {
        self.keyless.store(on, Ordering::Relaxed);
        log::info!(
            "API: keyless local access is now {}",
            if on { "on" } else { "off" }
        );
    }

    /// The configured browser origins, normalised.
    pub fn allowed_origins(&self) -> &[String] {
        &self.allowed_origins
    }

    fn origin_allowed(&self, origin: &str) -> bool {
        normalise_origin(origin)
            .map(|o| self.allowed_origins.contains(&o))
            .unwrap_or(false)
    }
}

/// `scheme://host[:port]` in lower case with no trailing slash, or an error
/// that says what is wrong. `null`, paths and wildcards are refused.
pub fn normalise_origin(raw: &str) -> Result<String, String> {
    let o = raw.trim().trim_end_matches('/').to_ascii_lowercase();
    let rest = o
        .strip_prefix("http://")
        .or_else(|| o.strip_prefix("https://"))
        .ok_or_else(|| {
            format!("{raw:?} is not an origin: it must start with http:// or https://")
        })?;
    if rest.is_empty()
        || rest.contains(['/', '?', '#', '*', '@', ' '])
        || rest.starts_with(':')
        || rest.ends_with(':')
    {
        return Err(format!(
            "{raw:?} is not an origin: use scheme://host or scheme://host:port, with no path"
        ));
    }
    Ok(o)
}

/// The origins named in [`ALLOW_ORIGINS_ENV`]. A value that is not an
/// origin is skipped with a warning.
pub fn origins_from_env() -> Vec<String> {
    let Ok(raw) = std::env::var(ALLOW_ORIGINS_ENV) else {
        return Vec::new();
    };
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| match normalise_origin(s) {
            Ok(o) => Some(o),
            Err(e) => {
                log::warn!("{ALLOW_ORIGINS_ENV}: {e}; ignored");
                None
            }
        })
        .collect()
}

/// Marker in request extensions: this request was let through without a
/// key by [`keyless_gate`].
#[derive(Clone, Copy, Debug)]
pub struct Keyless;

/// The routes a keyless request may use: checking a file or a batch of
/// files. Not `/verify/url` (it makes this computer fetch an address on
/// the internet, which no network setting turns off), not signing, keys,
/// stats or fingerprints. `/health` and `/ready` need no key anyway.
///
/// The path is as the nested router sees it (`/v1/...`); the `/api/v1/...`
/// form is accepted too, as in [`super::auth`].
pub fn is_keyless_route(method: &Method, path: &str) -> bool {
    let path = path.strip_prefix("/api").unwrap_or(path);
    method == Method::POST && matches!(path, "/v1/verify" | "/v1/verify/batch")
}

/// Whether a request carries a header that a browser adds to a request
/// from a page and a program does not: `Origin` or `Sec-Fetch-Site`. Not
/// the other `Sec-Fetch-*` headers: Node's built-in `fetch` sends
/// `Sec-Fetch-Mode: cors` from a script. A page's form post without either
/// header is caught by the `X-Jura-Client` rule instead.
fn from_a_browser(headers: &HeaderMap) -> bool {
    headers.contains_key(ORIGIN) || headers.contains_key("sec-fetch-site")
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<Result<&'a str, ()>> {
    headers.get(name).map(|v| v.to_str().map_err(|_| ()))
}

fn refuse(code: &'static str, message: &'static str) -> Response {
    ApiError::new(StatusCode::FORBIDDEN, code, message).into_response()
}

/// The refusal for a request from a browser extension origin. Shared with
/// the pairing route, so a code that expires between the guard and the
/// handler gets the same answer the guard gives.
pub fn refuse_extension() -> Response {
    refuse(
        "OriginNotAllowed",
        "This browser extension is not paired with this copy of Jura Trace, or it asked for \
         something a paired extension may not do.",
    )
}

/// The requests a paired extension may make: checking a file or a batch
/// (as for any check key), and asking whether the engine is ready. Exact
/// method and path; the `/api` prefix as the outer router sees it is
/// accepted, as in [`super::auth::scope_allows`].
pub fn is_paired_route(method: &Method, path: &str) -> bool {
    super::auth::scope_allows(KeyScope::Check, method, path)
        || (method == Method::GET && path.strip_prefix("/api").unwrap_or(path) == "/v1/ready")
}

/// Whether `key` is the key bound to the extension origin `origin` (already
/// normalised): a check key whose bound origin is exactly `origin`. A full
/// key, an unbound check key, a key bound elsewhere, a scope this build
/// does not know, or no key at all: false.
pub fn key_is_bound_to(key: Option<&ApiKeyRecord>, origin: &str) -> bool {
    key.is_some_and(|k| k.scope == KeyScope::Check && k.bound_origin.as_deref() == Some(origin))
}

/// What the paired-origin rule needs from a request whose `Origin` has an
/// extension scheme: the normalised origin and the hash of the key sent.
/// `None` (refuse) when the route is not a paired route, the origin is not
/// well formed or no key is sent. Synchronous, so nothing borrowed from the
/// request is held while the key is looked up.
fn paired_lookup(origin: &str, request: &Request) -> Option<(String, String)> {
    if !is_paired_route(request.method(), request.uri().path()) {
        return None;
    }
    let origin = crate::db::normalise_extension_origin(origin).ok()?;
    let raw = super::auth::extract_bearer_key(request.headers()).ok()?;
    Some((origin, super::auth::hash_key(&raw)))
}

/// True only when the non-revoked key with this hash is the check key bound
/// to `origin`.
async fn key_hash_is_bound_to(
    app: Arc<std::sync::Mutex<AppState>>,
    origin: String,
    hash: String,
) -> bool {
    let key = tokio::task::spawn_blocking(move || {
        let guard = app.lock().ok()?;
        guard.db.verify_api_key(&hash).ok().flatten()
    })
    .await
    .ok()
    .flatten();
    key_is_bound_to(key.as_ref(), &origin)
}

/// Middleware, on every route: refuse requests a web page sent, and
/// requests from a browser extension that is not paired with the key it
/// presents.
pub async fn guard_browser_requests(
    State((access, app)): State<GuardState>,
    request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    let origin = match header_str(headers, ORIGIN.as_str()) {
        None => None,
        Some(Ok(o)) => Some(o),
        Some(Err(())) => {
            log::warn!("API: refused a request with an unreadable Origin header");
            return refuse(
                "OriginNotAllowed",
                "This API does not take requests from web pages.",
            );
        }
    };

    // A browser extension: its own paired key, a paired route, or nothing.
    if let Some(o) = origin.filter(|o| crate::db::is_extension_scheme(o)) {
        // The single exemption (v1.3.1): the pairing route, with no key,
        // while a code is live. With no code live this falls through to the
        // refusal below, exactly as for a path with no route.
        if super::pairing::guard_exempts(access.pairing(), &request, o) {
            return next.run(request).await;
        }
        let o = o.to_owned();
        let allowed = match paired_lookup(&o, &request) {
            Some((origin, hash)) => key_hash_is_bound_to(app.clone(), origin, hash).await,
            None => false,
        };
        if allowed {
            return next.run(request).await;
        }
        log::warn!(
            "API: refused {} {} from the extension origin {o:?}: not paired with the key sent, \
             or not a route a paired extension may use",
            request.method(),
            request.uri().path()
        );
        return refuse_extension();
    }
    let allowed = origin.is_some_and(|o| access.origin_allowed(o));

    if let (Some(o), false) = (origin, allowed) {
        let host = headers
            .get(HOST)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .or_else(|| request.uri().authority().map(|a| a.as_str().to_owned()));
        let same_origin = host.is_some_and(|h| o.eq_ignore_ascii_case(&format!("http://{h}")));
        if !same_origin {
            log::warn!("API: refused a request from the web origin {o:?}");
            return refuse(
                "OriginNotAllowed",
                "This API does not take requests from web pages. Programs on this computer \
                 send no Origin header; a browser always does.",
            );
        }
    }

    if !allowed {
        if let Some(site) = header_str(headers, "sec-fetch-site") {
            let site = site.unwrap_or("");
            if !matches!(site, "none" | "same-origin") {
                log::warn!("API: refused a request with Sec-Fetch-Site {site:?}");
                return refuse(
                    "CrossSiteRequest",
                    "This API does not take requests sent by other web sites.",
                );
            }
        }
    }

    next.run(request).await
}

/// Middleware on the `/api` routes, in front of the key check: let a
/// keyless request through to a checking route when keyless access is on.
/// Anything it does not let through goes on to the key check, which
/// answers 401 as before.
pub async fn keyless_gate(
    State(access): State<LocalAccess>,
    mut request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    if !access.keyless()
        || headers.contains_key(AUTHORIZATION)
        || !is_keyless_route(request.method(), request.uri().path())
        || from_a_browser(headers)
    {
        return next.run(request).await;
    }
    let client = match header_str(headers, CLIENT_HEADER) {
        Some(Ok(c)) if !c.trim().is_empty() => c.trim(),
        _ => {
            return refuse(
                "ClientHeaderRequired",
                "Without an API key, send an X-Jura-Client header that names your program, \
                 for example X-Jura-Client: my-script. Web pages cannot add this header, \
                 which is how this API tells them apart from programs.",
            )
        }
    };
    // Never the file: the method, the route and the program's own name.
    let client: String = client
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    // The nested router has stripped `/api`; log the path the caller sent.
    let path = request
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map(|u| u.path().to_owned())
        .unwrap_or_else(|| request.uri().path().to_owned());
    log::info!(
        "API: keyless request {} {path} from {client:?}",
        request.method()
    );
    request.extensions_mut().insert(Keyless);
    next.run(request).await
}

/// Who is asking, for [`resolve_record_for`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// A key that is not bound to an extension: History by default.
    Key,
    /// A key bound to a browser extension (v1.3.1): never saved; asking
    /// for `history` is refused.
    PairedKey,
    /// No key (keyless local access): never saved.
    Keyless,
}

impl Caller {
    /// From the request extensions the key check and keyless gate leave.
    pub fn of(keyless: bool, key: Option<&super::rate_limit::AuthenticatedKey>) -> Self {
        match (keyless, key) {
            (true, _) => Caller::Keyless,
            (false, Some(k)) if k.paired => Caller::PairedKey,
            _ => Caller::Key,
        }
    }
}

/// Settle `record` for a request: as [`super::types::resolve_record`] for a
/// request with a key. A paired key's check is never saved to History in
/// this version: the default is `none`, and asking for `history` is refused
/// 403 `HistoryNotAllowed`. Whether a paired client's checks are kept is
/// for the person at the desktop to decide, so it will be a setting made
/// in the app for that pairing and stored on the key row, never something
/// the client asks for. Without a key the check is never saved either: the
/// default becomes `none`, and asking for `history` is refused 403
/// `KeyRequired`.
pub fn resolve_record_for(
    caller: Caller,
    query: &std::collections::HashMap<String, String>,
    body: Option<String>,
) -> Result<Record, ApiError> {
    let asked_for_history = query.get("record").map(String::as_str) == Some("history")
        || body.as_deref() == Some("history");
    let record = super::types::resolve_record(query, body)?;
    match caller {
        Caller::Key => return Ok(record),
        Caller::PairedKey if asked_for_history => {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "HistoryNotAllowed",
                "A paired browser extension cannot save a check to History. Send record=none \
                 or leave record out.",
            ))
        }
        Caller::PairedKey => return Ok(Record::None),
        Caller::Keyless => {}
    }
    if asked_for_history {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "KeyRequired",
            "Saving a check to History needs an API key. Without a key, send record=none \
             or leave record out.",
        ));
    }
    Ok(Record::None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyless_routes_are_the_checking_routes() {
        for p in [
            "/v1/verify",
            "/v1/verify/batch",
            "/api/v1/verify",
            "/api/v1/verify/batch",
        ] {
            assert!(is_keyless_route(&Method::POST, p), "{p}");
        }
        for p in [
            "/v1/verify/url",
            "/v1/protect/sign",
            "/v1/protect/fingerprint",
            "/v1/protect/watermark/embed",
            "/v1/auth/keys",
            "/v1/auth/keys/abc",
            "/v1/stats",
            "/v1/verify/",
            "/v1/verify/batch/x",
        ] {
            assert!(!is_keyless_route(&Method::POST, p), "{p}");
        }
        assert!(!is_keyless_route(&Method::GET, "/v1/verify"));
        assert!(!is_keyless_route(&Method::DELETE, "/v1/verify"));
    }

    #[test]
    fn origins_are_normalised_or_refused() {
        assert_eq!(
            normalise_origin("HTTP://Example.org:3000/").unwrap(),
            "http://example.org:3000"
        );
        assert_eq!(
            normalise_origin("https://tool.example").unwrap(),
            "https://tool.example"
        );
        for bad in [
            "null",
            "*",
            "example.org",
            "http://",
            "http://example.org/path",
            "http://*.example.org",
            "file://x",
            "http://user@example.org",
            // v1.3.1: extension origins never come from the allow list.
            "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90",
            "chrome-extension://abcdefghijklmnopabcdefghijklmnop",
        ] {
            assert!(normalise_origin(bad).is_err(), "{bad}");
        }
    }

    fn key(scope: KeyScope, bound: Option<&str>) -> ApiKeyRecord {
        ApiKeyRecord {
            key_id: "k".into(),
            name: "n".into(),
            key_hash: "h".into(),
            rate_limit: 100,
            revoked: false,
            created_at: String::new(),
            scope,
            bound_origin: bound.map(str::to_owned),
            client_name: None,
        }
    }

    #[test]
    fn only_the_check_key_bound_to_the_origin_matches() {
        let fx = "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90";
        let other = "chrome-extension://abcdefghijklmnopabcdefghijklmnop";
        assert!(key_is_bound_to(Some(&key(KeyScope::Check, Some(fx))), fx));
        assert!(!key_is_bound_to(None, fx));
        assert!(!key_is_bound_to(Some(&key(KeyScope::Check, None)), fx));
        assert!(!key_is_bound_to(
            Some(&key(KeyScope::Check, Some(other))),
            fx
        ));
        assert!(!key_is_bound_to(Some(&key(KeyScope::Full, Some(fx))), fx));
        assert!(!key_is_bound_to(Some(&key(KeyScope::Full, None)), fx));
        assert!(!key_is_bound_to(
            Some(&key(KeyScope::Unrecognised, Some(fx))),
            fx
        ));
        // Exact: a prefix or a longer value is not the bound origin.
        assert!(!key_is_bound_to(
            Some(&key(KeyScope::Check, Some(fx))),
            &fx[..fx.len() - 1]
        ));
        assert!(!key_is_bound_to(
            Some(&key(KeyScope::Check, Some(fx))),
            &format!("{fx}0")
        ));
    }

    #[test]
    fn paired_routes_are_checking_and_ready_only() {
        for p in ["/api/v1/verify", "/api/v1/verify/batch", "/v1/verify"] {
            assert!(is_paired_route(&Method::POST, p), "{p}");
        }
        assert!(is_paired_route(&Method::GET, "/api/v1/ready"));
        assert!(is_paired_route(&Method::GET, "/v1/ready"));
        for (m, p) in [
            (Method::GET, "/api/v1/health"),
            (Method::POST, "/api/v1/ready"),
            (Method::GET, "/api/v1/ready/"),
            (Method::GET, "/api/v1/verify"),
            (Method::OPTIONS, "/api/v1/verify"),
            (Method::POST, "/api/v1/verify/url"),
            (Method::POST, "/api/v1/protect/sign"),
            (Method::GET, "/api/v1/stats"),
            (Method::POST, "/api/v1/auth/keys"),
            (Method::GET, "/openapi.json"),
            (Method::GET, "/swagger-ui/"),
        ] {
            assert!(!is_paired_route(&m, p), "{m} {p}");
        }
    }

    #[test]
    fn browser_headers_are_recognised() {
        let mut h = HeaderMap::new();
        assert!(!from_a_browser(&h));
        // Node's fetch sends this from a script.
        h.insert("sec-fetch-mode", "cors".parse().unwrap());
        assert!(!from_a_browser(&h));
        h.insert("sec-fetch-site", "none".parse().unwrap());
        assert!(from_a_browser(&h));
        let mut h = HeaderMap::new();
        h.insert(ORIGIN, "http://127.0.0.1:8300".parse().unwrap());
        assert!(from_a_browser(&h));
    }

    #[test]
    fn a_paired_key_is_never_saved_to_history() {
        use std::collections::HashMap;
        let none = HashMap::new();
        assert!(matches!(
            resolve_record_for(Caller::PairedKey, &none, None),
            Ok(Record::None)
        ));
        assert!(matches!(
            resolve_record_for(Caller::PairedKey, &none, Some("none".into())),
            Ok(Record::None)
        ));
        let err = resolve_record_for(Caller::PairedKey, &none, Some("history".into())).unwrap_err();
        assert_eq!(err.code, "HistoryNotAllowed");
        assert_eq!(err.status, StatusCode::FORBIDDEN);
        let q: HashMap<String, String> = [("record".into(), "history".into())].into();
        assert_eq!(
            resolve_record_for(Caller::PairedKey, &q, None)
                .unwrap_err()
                .code,
            "HistoryNotAllowed"
        );
        assert_eq!(
            resolve_record_for(Caller::PairedKey, &none, Some("all".into()))
                .unwrap_err()
                .code,
            "InvalidParameter"
        );
    }

    #[test]
    fn keyless_checks_are_never_saved_to_history() {
        use std::collections::HashMap;
        let none = HashMap::new();
        assert!(matches!(
            resolve_record_for(Caller::Keyless, &none, None),
            Ok(Record::None)
        ));
        assert!(matches!(
            resolve_record_for(Caller::Keyless, &none, Some("none".into())),
            Ok(Record::None)
        ));
        let err = resolve_record_for(Caller::Keyless, &none, Some("history".into())).unwrap_err();
        assert_eq!(err.code, "KeyRequired");
        let q: HashMap<String, String> = [("record".into(), "history".into())].into();
        assert!(resolve_record_for(Caller::Keyless, &q, None).is_err());
        // With a key, unchanged.
        assert!(matches!(
            resolve_record_for(Caller::Key, &none, None),
            Ok(Record::History)
        ));
        // A bad value is still a 400, keyless or not.
        assert_eq!(
            resolve_record_for(Caller::Keyless, &none, Some("all".into()))
                .unwrap_err()
                .code,
            "InvalidParameter"
        );
    }
}
