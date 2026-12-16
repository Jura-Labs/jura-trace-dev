// SPDX-License-Identifier: AGPL-3.0-or-later

//! API error type that maps internal [`AppError`] variants to HTTP status codes.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

use crate::error::AppError;

/// JSON body returned on every error response.
///
/// ```json
/// { "code": "NotFound", "message": "No resource found at this path", "request_id": null }
/// ```
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    /// Machine-readable error code (stable across releases).
    pub code: &'static str,
    /// Human-readable error message.
    pub message: String,
    /// Optional request identifier for log correlation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// Why a 401 was given: `missing_key`, `malformed_key`, `unknown_key`
    /// or `revoked_key`. Present on 401 answers only (from v1.3.0); `code`
    /// stays `Unauthorized` for all four.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    /// Rate-limit metadata included in 429 responses. Boxed, with the headers
    /// below, to keep the error small enough to return by value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_info: Option<Box<RateLimitInfo>>,
    #[serde(skip)]
    pub status: StatusCode,
    /// Rate-limit headers to attach to the response (skipped from JSON).
    #[serde(skip)]
    pub rate_limit_headers: Option<Box<RateLimitHeaders>>,
}

/// Why a request was refused with 401.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthFailure {
    /// No `Authorization` header.
    MissingKey,
    /// A header that is not `Bearer jt_<key>`.
    MalformedKey,
    /// A well-formed key this database has never stored.
    UnknownKey,
    /// A key that was revoked.
    RevokedKey,
}

/// Where a new key comes from, for the 401 messages.
const MAKE_A_KEY: &str = "Make a key in the Jura Trace app (Settings, API keys) \
     or with `jura-trace-api keys add --name <label>`.";

impl AuthFailure {
    /// The stable `reason` value in the JSON body.
    pub fn code(self) -> &'static str {
        match self {
            AuthFailure::MissingKey => "missing_key",
            AuthFailure::MalformedKey => "malformed_key",
            AuthFailure::UnknownKey => "unknown_key",
            AuthFailure::RevokedKey => "revoked_key",
        }
    }

    pub fn message(self) -> String {
        match self {
            AuthFailure::MissingKey => format!(
                "No API key was sent. Send an Authorization: Bearer jt_<key> header. {MAKE_A_KEY}"
            ),
            AuthFailure::MalformedKey => {
                "The Authorization header is not in the form Bearer jt_<key>. \
                 Jura Trace keys start with jt_."
                    .to_string()
            }
            AuthFailure::UnknownKey => format!(
                "This API key is not known to this Jura Trace database. It may have been \
                 made for another database (jura-trace-api --db or --ephemeral). {MAKE_A_KEY}"
            ),
            AuthFailure::RevokedKey => {
                format!("This API key has been revoked. {MAKE_A_KEY}")
            }
        }
    }
}

/// Rate limit metadata embedded in 429 JSON bodies.
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitInfo {
    pub limit: u64,
    pub remaining: u64,
    pub reset_seconds: u64,
}

/// HTTP headers to attach to 429 responses.
#[derive(Debug, Clone)]
pub struct RateLimitHeaders {
    pub limit: u64,
    pub remaining: u64,
    pub reset_seconds: u64,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            request_id: None,
            reason: None,
            rate_limit_info: None,
            rate_limit_headers: None,
            status,
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "NotFound", message)
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "BadRequest", message)
    }

    /// An image over the pixel limit or a PDF over the size limit (v1.3.1).
    /// Status 400, as before; the code is new.
    pub fn file_too_large(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "FileTooLarge", message)
    }

    /// A required multipart field was not sent.
    pub fn missing_field(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "MissingField", message)
    }

    /// The uploaded file had no bytes.
    pub fn empty_file() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "EmptyFile",
            "Uploaded file is empty",
        )
    }

    /// A parameter was understood but its value cannot be used.
    pub fn invalid_parameter(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "InvalidParameter", message)
    }

    /// A parameter that older documentation described and the server has
    /// never implemented. Refused rather than ignored, so the caller learns
    /// on the first request and not through a wrong answer.
    pub fn unsupported_parameter(name: &str) -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "UnsupportedParameter",
            format!("The '{name}' parameter is not implemented. Remove it and retry."),
        )
    }

    /// The content is not something the verification pipeline analyses.
    pub fn unsupported_format(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "UnsupportedFormat",
            message,
        )
    }

    pub fn payload_too_large() -> Self {
        Self::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "PayloadTooLarge",
            "The request body is larger than the 200 MB limit.",
        )
    }

    /// HTTP 413 for a paired client (a key bound to a browser extension),
    /// whose limit is 50 MB (v1.3.1).
    pub fn paired_payload_too_large() -> Self {
        Self::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "PayloadTooLarge",
            "The request body is larger than the 50 MB limit for a paired browser extension.",
        )
    }

    /// Map a multipart read failure: over the size limit is its own code,
    /// anything else is a malformed request.
    pub fn from_multipart(context: &str, e: axum::extract::multipart::MultipartError) -> Self {
        if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Self::payload_too_large()
        } else {
            Self::bad_request(format!("{context}: {e}"))
        }
    }

    /// HTTP 401 with code `Unauthorized`, a `reason` and a message that
    /// says what to do. Until v1.3.0 all four causes had one message.
    pub fn unauthorized(reason: AuthFailure) -> Self {
        let mut e = Self::new(StatusCode::UNAUTHORIZED, "Unauthorized", reason.message());
        e.reason = Some(reason.code());
        e
    }

    /// HTTP 403 with code `OutOfScope`: the key is valid but its scope does
    /// not cover this route (v1.3.1).
    pub fn out_of_scope(scope: crate::db::KeyScope) -> Self {
        let message = match scope {
            crate::db::KeyScope::Unrecognised => {
                "This API key has a scope this version of Jura Trace does not know, so it \
                 cannot be used here. Make a new key in this version."
            }
            _ => {
                "This API key can only check files (POST /api/v1/verify and \
                 /api/v1/verify/batch). Use a key with full scope for this request."
            }
        };
        Self::new(StatusCode::FORBIDDEN, "OutOfScope", message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "Internal", message)
    }

    pub fn service_unavailable(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ServiceUnavailable",
            message,
        )
    }

    /// Build a 429 Too Many Requests error with rate-limit metadata.
    pub fn rate_limited(limit: u64, remaining: u64, reset_seconds: u64) -> Self {
        let info = RateLimitInfo {
            limit,
            remaining,
            reset_seconds,
        };
        let headers = RateLimitHeaders {
            limit,
            remaining,
            reset_seconds,
        };
        Self {
            code: "RateLimitExceeded",
            message: format!(
                "Rate limit of {limit} requests per minute exceeded. \
                 Retry after {reset_seconds} seconds."
            ),
            request_id: None,
            reason: None,
            rate_limit_info: Some(Box::new(info)),
            rate_limit_headers: Some(Box::new(headers)),
            status: StatusCode::TOO_MANY_REQUESTS,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status;
        // Attach rate-limit headers when present.
        if let Some(ref rl) = self.rate_limit_headers {
            let limit_str = rl.limit.to_string();
            let remaining_str = rl.remaining.to_string();
            let reset_str = rl.reset_seconds.to_string();
            let retry_str = rl.reset_seconds.to_string();
            return (
                status,
                [
                    ("X-RateLimit-Limit", limit_str.as_str()),
                    ("X-RateLimit-Remaining", remaining_str.as_str()),
                    ("X-RateLimit-Reset", reset_str.as_str()),
                    ("Retry-After", retry_str.as_str()),
                ],
                Json(self),
            )
                .into_response();
        }
        (status, Json(self)).into_response()
    }
}

impl From<AppError> for ApiError {
    fn from(err: AppError) -> Self {
        match &err {
            AppError::Validation(msg) => {
                // Validation messages are constructed by our own code and safe to surface.
                Self::bad_request(msg.clone())
            }
            // Still 400 (older clients match on the status); the code lets a
            // client tell "too large" from a malformed request.
            AppError::TooLarge(msg) => Self::file_too_large(msg.clone()),
            AppError::FileSystem(_) => Self::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "FileSystem",
                "File operation failed",
            ),
            AppError::Database(_) => Self::internal("Database operation failed"),
            AppError::Sidecar(_) => Self::service_unavailable("Analysis service unavailable"),
            AppError::C2pa(_) => Self::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "C2pa",
                "Content credential operation failed",
            ),
            AppError::Internal(_) => Self::internal("An internal error occurred"),
            // Reverse image search has no REST route in v1.3.0. Should one
            // reach here, a provider failure is a bad gateway and every
            // other kind is a refused request.
            AppError::Ris { kind, .. } => {
                use crate::error::RisErrorKind as K;
                match kind {
                    K::KeyRejected
                    | K::NotAuthorised
                    | K::ProviderQuota
                    | K::Network
                    | K::ProviderError => Self::new(StatusCode::BAD_GATEWAY, "Ris", kind.summary()),
                    _ => Self::bad_request(kind.summary()),
                }
            }
        }
    }
}

#[cfg(test)]
mod too_large_tests {
    use super::*;

    /// Both refusals (an image over the pixel limit, a PDF over the size
    /// limit) keep status 400 and carry their own code and message (v1.3.1).
    #[test]
    fn too_large_is_400_with_its_own_code_and_the_same_message() {
        let msg = "This PDF is larger than 200 MB, so Jura Trace did not open it.";
        let api = ApiError::from(AppError::TooLarge(msg.to_string()));
        assert_eq!(api.status, StatusCode::BAD_REQUEST);
        assert_eq!(api.code, "FileTooLarge");
        assert_eq!(api.message, msg);
        // A plain validation refusal is unchanged.
        let plain = ApiError::from(AppError::Validation("x".into()));
        assert_eq!(plain.code, "BadRequest");
    }
}
