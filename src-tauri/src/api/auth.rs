// SPDX-License-Identifier: AGPL-3.0-or-later

//! API key authentication middleware for the local REST API.
//!
//! Extracts the `Authorization: Bearer jt_<key>` header, SHA-256 hashes the
//! raw key, and validates it against the `api_keys` table. Returns 401 when the
//! key is missing, malformed, unknown or revoked, with a `reason` that says
//! which (see [`AuthFailure`]).
//!
//! Routes that bypass auth: `GET /api/v1/health`, `GET /api/v1/ready` and
//! `GET /openapi.json`.

use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::Response,
};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

use crate::AppState;

use super::error::{ApiError, AuthFailure};
use super::rate_limit::AuthenticatedKey;

/// Tauri v2 state extractor alias used inside middleware.
type SharedState = Arc<Mutex<AppState>>;

/// Middleware: validate `Authorization: Bearer jt_<key>` on every request
/// except health and OpenAPI endpoints.
///
/// On success the validated [`AuthenticatedKey`] is inserted into request
/// extensions so the downstream rate-limit middleware can read it without
/// re-querying the database.
pub async fn require_api_key(
    State(state): State<SharedState>,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let path = request.uri().path().to_string();

    // Routes that do not require authentication.
    // The middleware is on the inner (nested) router, so the path is stripped
    // of the `/api` prefix by axum — use `/v1/health` not `/api/v1/health`.
    if path == "/v1/health"
        || path == "/api/v1/health"
        || path == "/v1/ready"
        || path == "/api/v1/ready"
        || path == "/openapi.json"
        || path.starts_with("/swagger-ui")
    {
        return Ok(next.run(request).await);
    }

    // A checking route that `local::keyless_gate` let through without a key,
    // because the user turned keyless local access on (v1.3.0).
    if request
        .extensions()
        .get::<super::local::Keyless>()
        .is_some()
    {
        return Ok(next.run(request).await);
    }

    // Extract the raw key from the Authorization header.
    let raw_key = extract_bearer_key(request.headers()).map_err(ApiError::unauthorized)?;

    // Hash the raw key for lookup.
    let key_hash = hash_key(&raw_key);

    // Validate against the database and retrieve the key record. A refused
    // key is looked up once more, revoked rows included, only to word the
    // refusal.
    let lookup = tokio::task::spawn_blocking({
        let key_hash = key_hash.clone();
        move || {
            let guard = state
                .lock()
                .map_err(|_| ApiError::internal("State lock poisoned"))?;
            let record = guard
                .db
                .verify_api_key(&key_hash)
                .map_err(|_| ApiError::internal("Database error during key check"))?;
            if record.is_some() {
                return Ok((record, None));
            }
            let revoked = guard
                .db
                .api_key_revoked(&key_hash)
                .map_err(|_| ApiError::internal("Database error during key check"))?;
            let failure = if revoked == Some(true) {
                AuthFailure::RevokedKey
            } else {
                AuthFailure::UnknownKey
            };
            Ok::<_, ApiError>((None, Some(failure)))
        }
    })
    .await
    .map_err(|_| ApiError::internal("Auth task join error"))??;

    match lookup {
        (Some(record), _) => {
            // Inject the key identity into extensions for the rate limiter.
            request.extensions_mut().insert(AuthenticatedKey {
                key_id: record.key_id,
                key_hash,
            });
            Ok(next.run(request).await)
        }
        (None, failure) => Err(ApiError::unauthorized(
            failure.unwrap_or(AuthFailure::UnknownKey),
        )),
    }
}

/// Extract the raw key value from `Authorization: Bearer jt_<value>`.
///
/// No header is [`AuthFailure::MissingKey`]; a header that is not text, not
/// `Bearer `, or has nothing after `jt_` is [`AuthFailure::MalformedKey`].
fn extract_bearer_key(headers: &axum::http::HeaderMap) -> Result<String, AuthFailure> {
    let value = headers
        .get(AUTHORIZATION)
        .ok_or(AuthFailure::MissingKey)?
        .to_str()
        .map_err(|_| AuthFailure::MalformedKey)?;

    let key = value
        .strip_prefix("Bearer ")
        .and_then(|token| token.strip_prefix("jt_"))
        .ok_or(AuthFailure::MalformedKey)?;

    if key.is_empty() {
        return Err(AuthFailure::MalformedKey);
    }

    Ok(key.to_string())
}

/// A new API key: the key as a caller sends it (`jt_` and 64 hex
/// characters, 256 bits), and the hash to store for it. The one place keys
/// are made, for the REST route, `jura-trace-api keys add` and the app's
/// Settings panel.
///
/// The hash is of the part after `jt_`, because that is what
/// [`require_api_key`] hashes from a request. Until v1.2.0 the Settings
/// panel hashed the whole key, prefix included, so a key made there could
/// never authenticate; the panel was hidden, so nobody met it.
pub fn new_key() -> (String, String) {
    let raw = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let hash = hash_key(&raw);
    (format!("jt_{raw}"), hash)
}

/// SHA-256 hash a raw key string, returning a lowercase hex string.
pub fn hash_key(raw_key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_key.as_bytes());
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key made by `new_key` is accepted by the check a request goes
    /// through: the hash stored is the hash of what the header yields.
    #[test]
    fn a_new_key_matches_what_a_request_is_checked_against() {
        use axum::http::HeaderMap;
        let (key, stored) = new_key();
        assert!(key.starts_with("jt_") && key.len() == 67, "{key}");
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, format!("Bearer {key}").parse().unwrap());
        let sent = extract_bearer_key(&headers).unwrap();
        assert_eq!(hash_key(&sent), stored);
        // And two keys differ.
        assert_ne!(new_key().0, key);
    }

    #[test]
    fn hash_key_is_deterministic() {
        let h1 = hash_key("test-key-123");
        let h2 = hash_key("test-key-123");
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 64); // SHA-256 hex = 64 chars
    }

    #[test]
    fn extract_bearer_key_valid() {
        use axum::http::HeaderMap;
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, "Bearer jt_abc123".parse().unwrap());
        assert_eq!(extract_bearer_key(&headers), Ok("abc123".to_string()));
    }

    #[test]
    fn extract_bearer_key_missing() {
        use axum::http::HeaderMap;
        let headers = HeaderMap::new();
        assert_eq!(extract_bearer_key(&headers), Err(AuthFailure::MissingKey));
    }

    #[test]
    fn extract_bearer_key_wrong_prefix() {
        use axum::http::HeaderMap;
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, "Bearer sk_something".parse().unwrap());
        assert_eq!(extract_bearer_key(&headers), Err(AuthFailure::MalformedKey));
        headers.insert(AUTHORIZATION, "jt_abc123".parse().unwrap());
        assert_eq!(extract_bearer_key(&headers), Err(AuthFailure::MalformedKey));
    }

    #[test]
    fn extract_bearer_key_empty_value() {
        use axum::http::HeaderMap;
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, "Bearer jt_".parse().unwrap());
        assert_eq!(extract_bearer_key(&headers), Err(AuthFailure::MalformedKey));
    }
}
