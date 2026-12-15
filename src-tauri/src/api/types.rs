// SPDX-License-Identifier: AGPL-3.0-or-later

//! API-specific request and response types.
//!
//! All types that appear in the OpenAPI spec derive [`utoipa::ToSchema`].

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;

use super::error::ApiError;
use crate::verify::pipeline::Record;

/// Request body for `POST /api/v1/verify/url`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct VerifyUrlRequest {
    /// The URL to download and verify.
    #[schema(example = "https://example.com/image.jpg")]
    pub url: String,
    /// Investigation mode: `"quick"`, `"standard"` (default), `"deep"`.
    #[schema(example = "standard")]
    pub mode: Option<String>,
    /// What is kept of the check: `"history"` (default) or `"none"`. May be
    /// sent as a query parameter instead; if both are sent they must agree.
    #[schema(example = "history")]
    pub record: Option<String>,
}

/// Settle the `record` parameter of the verify routes from the query string
/// and the request body (v1.3.0). `history`, the default, keeps the check in
/// Verify history as before; `none` keeps nothing of its content (see
/// [`Record::None`]). Any other value is refused, so a typing slip never
/// leaves a private check in history without warning.
pub fn resolve_record(
    query: &HashMap<String, String>,
    body: Option<String>,
) -> Result<Record, ApiError> {
    let value = match (query.get("record"), body) {
        (Some(q), Some(b)) if *q != b => {
            return Err(ApiError::invalid_parameter(format!(
                "The 'record' query parameter ('{q}') and the 'record' in the request body \
                 ('{b}') disagree. Send one, or make them match."
            )))
        }
        (_, Some(b)) => Some(b),
        (Some(q), None) => Some(q.clone()),
        (None, None) => None,
    };
    match value.as_deref() {
        None | Some("history") => Ok(Record::History),
        Some("none") => Ok(Record::None),
        Some(other) => Err(ApiError::invalid_parameter(format!(
            "Unknown record '{other}'. Use history or none, in lower case."
        ))),
    }
}

/// Wrapper applied to all successful API responses.
///
/// `degraded = true` signals that some detectors were unavailable (sidecar
/// offline or optional models not installed) and the result may be incomplete.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse<T: Serialize + 'static> {
    pub data: T,
    /// API version string, e.g. `"1.0"`.
    #[schema(example = "1.0")]
    pub api_version: String,
    /// `true` when one or more analysis services were unavailable.
    #[schema(example = false)]
    pub degraded: bool,
}

impl<T: Serialize + 'static> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            data,
            api_version: "1.0".to_string(),
            degraded: false,
        }
    }

    pub fn degraded(data: T) -> Self {
        Self {
            data,
            api_version: "1.0".to_string(),
            degraded: true,
        }
    }
}

/// Health check response.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    /// Always `"ok"` when the server is running.
    #[schema(example = "ok")]
    pub status: &'static str,
    /// Application version string.
    #[schema(example = "0.9.0")]
    pub version: &'static str,
    /// Whether the Python ML sidecar is reachable on port 8200.
    #[schema(example = true)]
    pub sidecar_available: bool,
    /// Seconds since the API server started.
    #[schema(example = 3600)]
    pub uptime_seconds: u64,
    /// Whether programs on this computer may check files without a key
    /// (v1.3.0). Off unless the user turned it on. When on, `POST
    /// /api/v1/verify` and `/api/v1/verify/batch` take a request with no
    /// `Authorization` header if it sends `X-Jura-Client`; every other
    /// route still needs a key.
    #[schema(example = false)]
    pub keyless_local: bool,
}

/// Readiness response: what the server knows about its analysis sidecar,
/// read from state the supervisor keeps, with no request to the sidecar.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReadyResponse {
    /// Always `"ready"` when the server answers.
    #[schema(example = "ready")]
    pub server: &'static str,
    /// `"starting"`, `"ready"`, `"absent"` or `"failed"`.
    #[schema(example = "ready")]
    pub sidecar: &'static str,
    /// When the sidecar entered that state, RFC 3339 UTC.
    #[schema(example = "2026-11-02T09:14:07Z")]
    pub sidecar_since: Option<String>,
    /// Loopback port the sidecar listens on.
    #[schema(example = 51873)]
    pub sidecar_port: u16,
    /// Set when there is something to explain about the state.
    pub detail: Option<String>,
    /// Same as `keylessLocal` in `GET /api/v1/health` (v1.3.0).
    #[schema(example = false)]
    pub keyless_local: bool,
}

/// Request body for `POST /api/v1/auth/keys`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateKeyRequest {
    /// Human-readable label for this API key (e.g. `"CI pipeline"`, `"n8n workflow"`).
    #[schema(example = "CI pipeline")]
    pub name: String,
    /// Requests per minute limit. Defaults to 100.
    #[schema(example = 100)]
    pub rate_limit: Option<i64>,
    /// What the key may do (v1.3.1): `full` (the default) for every route,
    /// or `check` for `POST /api/v1/verify` and `/api/v1/verify/batch`
    /// only. Any other value is refused 400 `InvalidParameter`. A server
    /// older than v1.3.1 ignores this field and makes a full key, so read
    /// `scope` in the response.
    #[schema(example = "check")]
    pub scope: Option<String>,
}

/// Response for a newly created API key.
///
/// The `key` field contains the raw key prefixed with `jt_`. It is returned
/// exactly once — it cannot be retrieved again after this call.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateKeyResponse {
    #[schema(example = "550e8400-e29b-41d4-a716-446655440000")]
    pub key_id: String,
    /// Raw key including `jt_` prefix. Store securely — shown once only.
    #[schema(example = "jt_abc123def456...")]
    pub key: String,
    #[schema(example = "CI pipeline")]
    pub name: String,
    #[schema(example = 100)]
    pub rate_limit: i64,
    #[schema(example = "2026-03-29T12:00:00Z")]
    pub created_at: String,
    /// `full` or `check` (v1.3.1).
    #[schema(example = "check")]
    pub scope: String,
}

/// Database statistics summary.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatsResponse {
    #[schema(example = 42)]
    pub total_assets: u64,
    #[schema(example = 18)]
    pub total_verifications: u64,
    #[schema(example = 38)]
    pub total_fingerprints: u64,
    #[schema(example = 12)]
    pub c2pa_signed_count: u64,
}

/// Single result within a batch verification response.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BatchVerifyItem {
    /// Original filename from the multipart upload.
    #[schema(example = "photo.jpg")]
    pub filename: String,
    /// `true` if this file was analysed successfully.
    pub success: bool,
    /// The verification result (present when `success = true`).
    /// Typed as Value in the OpenAPI spec; actual shape is VerificationResult.
    #[schema(value_type = Object)]
    pub result: Option<serde_json::Value>,
    /// Error message (present when `success = false`).
    pub error: Option<String>,
    /// Whether the result is degraded (sidecar offline).
    #[schema(example = false)]
    pub degraded: bool,
}

/// Response for `POST /api/v1/verify/batch`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BatchVerifyResponse {
    /// Per-file results in the same order as the uploaded files.
    pub items: Vec<BatchVerifyItem>,
    /// Total files processed.
    #[schema(example = 3)]
    pub total: usize,
    /// Number that succeeded.
    #[schema(example = 2)]
    pub succeeded: usize,
    /// Number that failed.
    #[schema(example = 1)]
    pub failed: usize,
}

/// Fingerprint result for a single hash algorithm.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FingerprintEntry {
    /// Algorithm name: `"aHash"`, `"dHash"`, or `"pHash"`.
    #[schema(example = "pHash")]
    pub algorithm: String,
    /// 64-bit hash as a 16-character hex string.
    #[schema(example = "f0e0c0a080604020")]
    pub hash_hex: String,
}

/// Response for `POST /api/v1/protect/fingerprint`.
#[derive(Debug, Serialize, ToSchema)]
pub struct FingerprintResponse {
    pub hashes: Vec<FingerprintEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn record_defaults_to_history_and_accepts_none() {
        assert_eq!(resolve_record(&q(&[]), None).unwrap(), Record::History);
        assert_eq!(
            resolve_record(&q(&[("record", "history")]), None).unwrap(),
            Record::History
        );
        assert_eq!(
            resolve_record(&q(&[("record", "none")]), None).unwrap(),
            Record::None
        );
        assert_eq!(
            resolve_record(&q(&[]), Some("none".into())).unwrap(),
            Record::None
        );
    }

    #[test]
    fn an_unknown_or_conflicting_record_is_refused() {
        for bad in ["None", "off", "", "false"] {
            let err = resolve_record(&q(&[("record", bad)]), None).unwrap_err();
            assert_eq!(err.status, axum::http::StatusCode::BAD_REQUEST, "{bad}");
        }
        let err = resolve_record(&q(&[("record", "none")]), Some("history".into())).unwrap_err();
        assert_eq!(err.status, axum::http::StatusCode::BAD_REQUEST);
    }
}
