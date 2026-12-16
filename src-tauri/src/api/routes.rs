// SPDX-License-Identifier: AGPL-3.0-or-later

//! Axum route handlers for the local REST API (port 8300).
//!
//! All handlers are async and run on the tokio executor shared with Tauri.
//! Blocking work (rusqlite queries, CPU-bound verification) is dispatched via
//! `tokio::task::spawn_blocking` so the async executor is never stalled.

use axum::{
    body::Bytes,
    extract::{Extension, Multipart, Path as AxumPath, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::io::AsyncWriteExt;

use crate::{fingerprint, AppState};

use super::{
    error::ApiError,
    local::{resolve_record_for, Caller, Keyless, LocalAccess},
    types::{
        ApiResponse, CreateKeyRequest, CreateKeyResponse, FingerprintEntry, FingerprintResponse,
        HealthResponse, ReadyResponse, StatsResponse, VerifyUrlRequest,
    },
};

// Re-export to allow utoipa path resolution from mod.rs
#[allow(unused_imports)]
use super::types;

/// Application start time — used for uptime calculation.
static START_TIME: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// Initialise the start-time clock. Called once from `start_server`.
pub fn init_start_time() {
    START_TIME.get_or_init(Instant::now);
}

type SharedState = Arc<Mutex<AppState>>;

// ── Health ───────────────────────────────────────────────────────────────────

/// `GET /api/v1/health` — server liveness and capability probe.
///
/// No authentication required.
#[utoipa::path(
    get,
    path = "/api/v1/health",
    tag = "System",
    operation_id = "health",
    summary = "Health check",
    description = "Returns server status and sidecar availability. No auth required.",
    security(()),
    responses(
        (status = 200, description = "Server is running", body = HealthResponse)
    )
)]
pub async fn health(
    State(state): State<SharedState>,
    Extension(access): Extension<LocalAccess>,
) -> Json<HealthResponse> {
    // The live probe below makes up to two HTTP attempts with a 10 s timeout
    // each. It used to run with the AppState lock held, so every other user
    // of the lock waited behind it, and during startup (sidecar not yet
    // listening) each call took 4.5 to 6 s on Windows (BL-PERF-001). Now the
    // client is cloned out of the lock first, and while the startup probe
    // still reports Connecting the answer is false without touching the
    // network: the sidecar is not ready by that probe's own definition.
    let sidecar_available = tokio::task::spawn_blocking(move || {
        let (client, startup) = match state.lock() {
            Ok(g) => (
                g.sidecar.clone(),
                g.sidecar_startup_status
                    .load(std::sync::atomic::Ordering::Relaxed),
            ),
            Err(_) => return false,
        };
        if startup == crate::state::SidecarStartupStatus::Connecting.to_u8() {
            return false;
        }
        client.is_available()
    })
    .await
    .unwrap_or(false);

    let uptime = START_TIME.get().map(|t| t.elapsed().as_secs()).unwrap_or(0);

    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        sidecar_available,
        uptime_seconds: uptime,
        keyless_local: access.keyless(),
    })
}

/// `GET /api/v1/ready` — what the server knows about its sidecar, cheaply.
///
/// `GET /api/v1/health` probes the sidecar over HTTP on every call, with a
/// 10 second timeout, so polling it queues. This reads state the supervisor
/// already keeps: it is updated when the sidecar becomes ready and when its
/// process exits, so a dead sidecar reports `failed`, not a stale `ready`.
///
/// No authentication required.
#[utoipa::path(
    get,
    path = "/api/v1/ready",
    tag = "System",
    operation_id = "ready",
    summary = "Readiness",
    description = "Reports whether the analysis sidecar is starting, ready, absent or failed, \
                   from cached supervisor state. Cheap enough to poll. No auth required.",
    security(()),
    responses(
        (status = 200, description = "Server is running; see `sidecar` for the engine", body = ReadyResponse)
    )
)]
pub async fn ready(
    State(state): State<SharedState>,
    Extension(access): Extension<LocalAccess>,
) -> Json<ApiResponse<ReadyResponse>> {
    use crate::sidecar_supervisor::{decode, SidecarState};
    use std::sync::atomic::Ordering;

    let (sidecar_state, since, port, power_saver_idle) = match state.lock() {
        Ok(g) => {
            let cached = decode(g.sidecar_startup_status.load(Ordering::Relaxed));
            match g.sidecar_process.as_ref() {
                // The desktop app holds its supervisor here.
                Some(sup) => (sup.state(), sup.since(), g.sidecar_port, false),
                // The desktop's power saver stops an idle sidecar and takes
                // the supervisor with it; the next verification starts a
                // new one. The cached status still says ready, so it is not
                // used.
                None if g.power_saver_mode && cached == SidecarState::Ready => {
                    (SidecarState::Absent, 0, g.sidecar_port, true)
                }
                // The headless binary: its supervisor writes these.
                None => (
                    cached,
                    g.sidecar_status_since.load(Ordering::Relaxed),
                    g.sidecar_port,
                    false,
                ),
            }
        }
        Err(_) => (SidecarState::Failed, 0, 0, false),
    };

    let (sidecar, detail) = match sidecar_state {
        SidecarState::Ready => ("ready", None),
        SidecarState::Starting => (
            "starting",
            Some("The analysis engine is starting. Verifications run with reduced detectors until it is ready."),
        ),
        SidecarState::Absent if power_saver_idle => (
            "absent",
            Some("Power saver stopped the idle analysis engine. It starts again on the next verification."),
        ),
        SidecarState::Absent => (
            "absent",
            Some("No analysis engine is running. Verifications run with reduced detectors."),
        ),
        SidecarState::Failed => (
            "failed",
            Some("The analysis engine stopped. Verifications run with reduced detectors until the server is restarted."),
        ),
    };
    let sidecar_since = (since > 0)
        .then(|| chrono::DateTime::from_timestamp(since as i64, 0))
        .flatten()
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));

    let data = ReadyResponse {
        server: "ready",
        sidecar,
        sidecar_since,
        sidecar_port: port,
        detail: detail.map(str::to_string),
        keyless_local: access.keyless(),
    };
    Json(if sidecar_state == SidecarState::Ready {
        ApiResponse::ok(data)
    } else {
        ApiResponse::degraded(data)
    })
}

// ── Verify ───────────────────────────────────────────────────────────────────

/// Query parameters older documentation described and nothing implements.
const UNIMPLEMENTED_PARAMS: [&str; 2] = ["mime_type", "concurrency"];

/// Refuse the parameters in [`UNIMPLEMENTED_PARAMS`]. Other unknown query
/// parameters are ignored, so an additive change cannot break a client.
fn reject_unimplemented(query: &HashMap<String, String>) -> Result<(), ApiError> {
    match UNIMPLEMENTED_PARAMS
        .iter()
        .find(|p| query.contains_key(**p))
    {
        Some(name) => Err(ApiError::unsupported_parameter(name)),
        None => Ok(()),
    }
}

/// The modes the pipeline knows, with the two synonyms it has always taken.
const MODES: [&str; 5] = ["quick", "fast", "standard", "deep", "archival"];

/// Settle the mode from the query string and the request body. Either may
/// carry it; if both do they must agree. A value the pipeline does not know
/// is refused: left alone, the pipeline runs `standard` for it, so a caller
/// who wrote `Deep` got a different analysis and no warning.
fn resolve_mode(
    query: &HashMap<String, String>,
    body: Option<String>,
    default: Option<&str>,
) -> Result<Option<String>, ApiError> {
    let mode = match (query.get("mode"), body) {
        (Some(q), Some(b)) if *q != b => {
            return Err(ApiError::invalid_parameter(format!(
                "The 'mode' query parameter ('{q}') and the 'mode' in the request body ('{b}') \
                 disagree. Send one, or make them match."
            )))
        }
        (_, Some(b)) => Some(b),
        (Some(q), None) => Some(q.clone()),
        (None, None) => default.map(str::to_string),
    };
    match mode {
        Some(m) if !MODES.contains(&m.as_str()) => Err(ApiError::invalid_parameter(format!(
            "Unknown mode '{m}'. Use quick, standard or deep, in lower case."
        ))),
        mode => Ok(mode),
    }
}

/// Refuse content the pipeline has no analysis for, by the same detection
/// the pipeline uses. Without this an unrecognised upload came back as a
/// 200 with a trust score that no detector stood behind.
/// The URL route runs the same check on what it downloads (v1.3.0 A10).
fn ensure_supported(path: &std::path::Path) -> Result<(), ApiError> {
    match crate::verify::pipeline::unsupported_format_reason(path) {
        Some(reason) => Err(ApiError::unsupported_format(reason)),
        None => Ok(()),
    }
}

/// `POST /api/v1/verify` — multipart file upload → full verification pipeline.
///
/// The multipart form must contain a field named `file` with the binary
/// content of the media file.  An optional `mode`, as a text field or a
/// query parameter, controls the investigation depth: `quick`, `standard`,
/// `deep` (default).
#[utoipa::path(
    post,
    path = "/api/v1/verify",
    tag = "Verify",
    operation_id = "verifyFile",
    summary = "Verify a file",
    description = "Upload a file (image, video, audio, PDF) for full verification.",
    request_body(
        content_type = "multipart/form-data",
        description = "Multipart form with 'file' (binary) and optional 'mode' (string) fields"
    ),
    params(
        ("mode" = Option<String>, Query, description = "quick, standard or deep. Default deep. \
            May be sent as a form field instead; if both are sent they must agree."),
        ("record" = Option<String>, Query, description = "history (default) or none. With none \
            the check is not written to Verify history; the audit log keeps one line with no \
            file details. May be sent as a form field instead; if both are sent they must agree. \
            A key paired with a browser extension (v1.3.1) defaults to none and is \
            refused 403 HistoryNotAllowed if it asks for history. \
            A request without a key (keyless local access, v1.3.0) defaults to none and is \
            refused 403 KeyRequired if it asks for history.")
    ),
    responses(
        (status = 200, description = "Verification result"),
        (status = 400, description = "MissingField, EmptyFile, InvalidParameter, UnsupportedParameter, FileTooLarge or BadRequest"),
        (status = 401, description = "Unauthorized"),
        (status = 413, description = "PayloadTooLarge"),
        (status = 422, description = "UnsupportedFormat"),
        (status = 429, description = "Rate limit exceeded"),
    )
)]
pub async fn verify_file(
    State(state): State<SharedState>,
    keyless: Option<Extension<Keyless>>,
    key: Option<Extension<super::rate_limit::AuthenticatedKey>>,
    Query(query): Query<HashMap<String, String>>,
    mut multipart: Multipart,
) -> Result<Json<ApiResponse<crate::VerificationResult>>, ApiError> {
    let caller = Caller::of(keyless.is_some(), key.as_ref().map(|k| &k.0));
    reject_unimplemented(&query)?;
    // A bad `record` in the query is refused before the upload is read.
    resolve_record_for(caller, &query, None)?;

    // Stream the upload directly to a tempfile — avoids holding the full file
    // in memory and eliminates the previous `bytes.clone()` that caused a 2×
    // peak (up to ~400 MB for a 200 MB upload). The temp file is created
    // *with* the correct extension up-front (sniffed from the first chunk),
    // eliminating the prior keep+rename TOCTOU window.
    let mut tmp_file: Option<tempfile::NamedTempFile> = None;
    // Default mode is "deep" so the REST API exercises the full 10-detector
    // automatic pipeline that matches the user-facing claim ("13 forensic
    // detectors: 10 automatic + 3 on-demand"). Standard mode runs a reduced
    // 5-detector subset and is available via explicit `mode=standard` form
    // field. Per smoke-test report 2026-06-01.
    let mut form_mode: Option<String> = None;
    let mut form_record: Option<String> = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::from_multipart("Invalid multipart data", e))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                // Read the first chunk synchronously so we can sniff the
                // extension before opening the temp file. This bounds the
                // first-chunk allocation to a single multipart frame
                // (typically 8–64 KiB) — no whole-body buffering.
                let first = field
                    .chunk()
                    .await
                    .map_err(|e| ApiError::from_multipart("Failed to read file chunk", e))?
                    .ok_or_else(ApiError::empty_file)?;
                if first.is_empty() {
                    return Err(ApiError::empty_file());
                }
                let ext = infer_extension(&first);

                // Create the temp file *with* the correct suffix from the
                // start. No post-hoc rename, no TOCTOU window.
                let tmp = tempfile::Builder::new()
                    .suffix(&format!(".{ext}"))
                    .tempfile()
                    .map_err(|e| ApiError::internal(format!("Failed to create temp file: {e}")))?;
                let tmp_tokio =
                    tokio::fs::File::from_std(tmp.as_file().try_clone().map_err(|e| {
                        ApiError::internal(format!("Failed to dup temp file handle: {e}"))
                    })?);
                let mut writer = tokio::io::BufWriter::new(tmp_tokio);

                writer.write_all(&first).await.map_err(|e| {
                    ApiError::internal(format!("Failed to write chunk to temp file: {e}"))
                })?;
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|e| ApiError::from_multipart("Failed to read file chunk", e))?
                {
                    writer.write_all(&chunk).await.map_err(|e| {
                        ApiError::internal(format!("Failed to write chunk to temp file: {e}"))
                    })?;
                }
                writer
                    .flush()
                    .await
                    .map_err(|e| ApiError::internal(format!("Failed to flush temp file: {e}")))?;
                drop(writer);
                tmp_file = Some(tmp);
            }
            "mode" => {
                let text = field.text().await.map_err(|e| {
                    ApiError::bad_request(format!("Failed to read mode field: {e}"))
                })?;
                form_mode = Some(text);
            }
            "record" => {
                let text = field.text().await.map_err(|e| {
                    ApiError::bad_request(format!("Failed to read record field: {e}"))
                })?;
                form_record = Some(text);
            }
            _ => {} // ignore unknown fields
        }
    }

    let tmp = tmp_file.ok_or_else(|| ApiError::missing_field("Missing 'file' field"))?;
    let mode = resolve_mode(&query, form_mode, Some("deep"))?;
    let record = resolve_record_for(caller, &query, form_record)?;
    ensure_supported(tmp.path())?;

    let mode_clone = mode.clone();
    let result = tokio::task::spawn_blocking(move || {
        let path = tmp.path().to_path_buf();
        let result = crate::verify::pipeline::verify_content_inner_with(
            &path.to_string_lossy(),
            "upload",
            mode_clone.as_deref(),
            &state,
            record,
            None,
        );
        // `tmp` drops here, auto-deleting the file (NamedTempFile invariant).
        drop(tmp);
        result
    })
    .await
    .map_err(|_| ApiError::internal("Verification task panicked"))?
    .map_err(ApiError::from)?;

    // One rule for every route: `VerificationResult::is_degraded` (A5).
    Ok(Json(if result.is_degraded() {
        ApiResponse::degraded(result)
    } else {
        ApiResponse::ok(result)
    }))
}

/// `POST /api/v1/verify/url` — download a URL and verify its content.
#[utoipa::path(
    post,
    path = "/api/v1/verify/url",
    tag = "Verify",
    operation_id = "verifyUrl",
    summary = "Verify a URL",
    description = "Download and verify the content at a public URL.",
    request_body(content = VerifyUrlRequest, content_type = "application/json"),
    params(
        ("mode" = Option<String>, Query, description = "quick, standard or deep. Default standard. \
            May be sent in the body instead; if both are sent they must agree."),
        ("record" = Option<String>, Query, description = "history (default) or none. With none \
            the check is not written to Verify history; the audit log keeps one line with no \
            file details. May be sent in the body instead; if both are sent they must agree.")
    ),
    responses(
        (status = 200, description = "Verification result"),
        (status = 400, description = "Invalid or unsafe URL"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "OutOfScope: not open to a check key"),
        (status = 429, description = "Rate limit exceeded"),
    )
)]
pub async fn verify_url(
    State(state): State<SharedState>,
    Query(query): Query<HashMap<String, String>>,
    Json(body): Json<VerifyUrlRequest>,
) -> Result<Json<ApiResponse<crate::VerificationResult>>, ApiError> {
    reject_unimplemented(&query)?;
    let mode = resolve_mode(&query, body.mode.clone(), None)?;
    let record = types::resolve_record(&query, body.record.clone())?;
    let url = body.url.clone();

    // Download, then the same format check as an upload (422 for a format
    // the pipeline does not analyse), then verify (v1.3.0 A10).
    let result = tokio::task::spawn_blocking(move || {
        let download = crate::verify::pipeline::download_for_url_check(&url)?;
        ensure_supported(&download.path)?;
        let name = crate::verify::pipeline::url_display_name(&url);
        crate::verify::pipeline::verify_content_inner_with(
            &download.path.to_string_lossy(),
            "url",
            mode.as_deref(),
            &state,
            record,
            name.as_deref(),
        )
        .map_err(ApiError::from)
    })
    .await
    .map_err(|_| ApiError::internal("Verification task panicked"))??;

    // Same rule as the upload route.
    Ok(Json(if result.is_degraded() {
        ApiResponse::degraded(result)
    } else {
        ApiResponse::ok(result)
    }))
}

// ── Protect: Sign ────────────────────────────────────────────────────────────

/// `POST /api/v1/protect/sign` — sign an uploaded file with C2PA credentials.
///
/// Multipart fields:
/// - `file` — binary content of a JPEG, PNG, TIFF or WebP image (v1.3.0:
///   the formats in the C2PA conformance listing; anything else is refused
///   with `UnsupportedFormat`)
/// - `creator_name` — creator / rights holder name
/// - `made_with` — how the signer says it was made: `capture`,
///   `digital_creation`, `ai_assisted` or `ai_generated` (v1.3.0)
/// - `model` (optional) — the AI tool or model, for the two AI answers
/// - `license` (optional) — SPDX licence identifier
/// - `timestamp` (optional) — `yes` or `no`: whether the signature should
///   carry a trusted timestamp, for a caller that cannot answer the question
///   in the app (v1.2.0). It answers for this request only, and only when
///   nobody has chosen; it never overrides a choice already made.
/// - `remove_location` (optional): `yes` or `no` (default `no`): leave the
///   picture's GPS location and camera serial numbers out of the signed
///   copy (v1.3.0). The upload is not otherwise changed.
///
/// Returns the signed file as an `application/octet-stream` binary response.
#[utoipa::path(
    post,
    path = "/api/v1/protect/sign",
    tag = "Protect",
    operation_id = "protectSign",
    summary = "Sign a file with C2PA credentials",
    description = "Embed a C2PA content credential into the uploaded file. \
                   Signs JPEG, PNG, TIFF and WebP images, the formats in Jura Trace's \
                   C2PA conformance listing. Returns the signed file as \
                   application/octet-stream.",
    request_body(
        content_type = "multipart/form-data",
        description = "Multipart form with 'file' (a JPEG, PNG, TIFF or WebP image), 'creator_name' (string), \
                       'made_with' ('capture', 'digital_creation', 'ai_assisted' or \
                       'ai_generated'), optional 'model' (AI tool name, for the two AI \
                       answers), optional 'license' (SPDX identifier string), optional \
                       'timestamp' ('yes' or 'no') and optional 'remove_location' ('yes' \
                       or 'no', default no: leave GPS location and camera serial numbers \
                       out of the signed copy) fields"
    ),
    responses(
        (status = 200, description = "Signed file (application/octet-stream)"),
        (status = 400, description = "MissingField, EmptyFile, or InvalidParameter (a 'timestamp' \
            value other than yes or no, or one that contradicts the installation's setting)"),
        (status = 409, description = "TimestampChoiceRequired: Standard network mode, nobody has \
            chosen, and no 'timestamp' field was sent"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "OutOfScope: not open to a check key"),
        (status = 422, description = "UnsupportedFormat: a PDF, or a format other than JPEG, PNG, \
            TIFF and WebP. C2pa: signing failed, for example the certificate"),
        (status = 429, description = "Rate limit exceeded"),
    )
)]
pub async fn protect_sign(
    State(state): State<SharedState>,
    mut multipart: Multipart,
) -> Result<Response, ApiError> {
    // Stream the upload directly to a tempfile — avoids holding the full file
    // in RAM during the async multipart parse. The temp file is created
    // *with* the correct extension up-front (sniffed from the first chunk),
    // eliminating the prior keep+rename TOCTOU window.
    let mut src_tmp: Option<tempfile::NamedTempFile> = None;
    let mut sniffed_ext: Option<&'static str> = None;
    let mut creator_name = String::new();
    let mut license: Option<String> = None;
    let mut timestamp: Option<bool> = None;
    let mut remove_location = false;
    let mut made_with: Option<crate::c2pa::SourceKind> = None;
    let mut model: Option<String> = None;
    let mut original_filename: Option<String> = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::from_multipart("Invalid multipart data", e))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                // Capture filename hint before consuming the field.
                original_filename = field.file_name().map(str::to_string);

                let first = field
                    .chunk()
                    .await
                    .map_err(|e| ApiError::from_multipart("Failed to read file chunk", e))?
                    .ok_or_else(ApiError::empty_file)?;
                if first.is_empty() {
                    return Err(ApiError::empty_file());
                }
                let ext = infer_extension(&first);
                sniffed_ext = Some(ext);

                let tmp = tempfile::Builder::new()
                    .suffix(&format!(".{ext}"))
                    .tempfile()
                    .map_err(|e| ApiError::internal(format!("Failed to create temp file: {e}")))?;
                let tmp_tokio =
                    tokio::fs::File::from_std(tmp.as_file().try_clone().map_err(|e| {
                        ApiError::internal(format!("Failed to dup temp file handle: {e}"))
                    })?);
                let mut writer = tokio::io::BufWriter::new(tmp_tokio);

                writer.write_all(&first).await.map_err(|e| {
                    ApiError::internal(format!("Failed to write chunk to temp file: {e}"))
                })?;
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|e| ApiError::from_multipart("Failed to read file chunk", e))?
                {
                    writer.write_all(&chunk).await.map_err(|e| {
                        ApiError::internal(format!("Failed to write chunk to temp file: {e}"))
                    })?;
                }
                writer
                    .flush()
                    .await
                    .map_err(|e| ApiError::internal(format!("Failed to flush temp file: {e}")))?;
                drop(writer);
                src_tmp = Some(tmp);
            }
            "creator_name" => {
                creator_name = field.text().await.map_err(|e| {
                    ApiError::bad_request(format!("Failed to read creator_name: {e}"))
                })?;
            }
            "license" => {
                let text = field
                    .text()
                    .await
                    .map_err(|e| ApiError::bad_request(format!("Failed to read license: {e}")))?;
                license = Some(text);
            }
            "timestamp" => {
                let text = field
                    .text()
                    .await
                    .map_err(|e| ApiError::bad_request(format!("Failed to read timestamp: {e}")))?;
                timestamp = Some(match text.trim() {
                    "yes" => true,
                    "no" => false,
                    other => {
                        return Err(ApiError::invalid_parameter(format!(
                            "'timestamp' must be yes or no, not '{other}'"
                        )))
                    }
                });
            }
            "remove_location" => {
                let text = field.text().await.map_err(|e| {
                    ApiError::bad_request(format!("Failed to read remove_location: {e}"))
                })?;
                remove_location = match text.trim() {
                    "yes" => true,
                    "no" => false,
                    other => {
                        return Err(ApiError::invalid_parameter(format!(
                            "'remove_location' must be yes or no, not '{other}'"
                        )))
                    }
                };
            }
            // How the signer says the content was made (v1.3.0). Required:
            // C2PA 2.x needs a source type on the created action.
            "made_with" => {
                let text = field
                    .text()
                    .await
                    .map_err(|e| ApiError::bad_request(format!("Failed to read made_with: {e}")))?;
                made_with = Some(
                    serde_json::from_value(serde_json::Value::String(text.trim().to_string()))
                        .map_err(|_| {
                            ApiError::invalid_parameter(format!(
                                "'made_with' must be capture, digital_creation, ai_assisted or ai_generated, not '{}'",
                                text.trim()
                            ))
                        })?,
                );
            }
            "model" => {
                let text = field
                    .text()
                    .await
                    .map_err(|e| ApiError::bad_request(format!("Failed to read model: {e}")))?;
                model = Some(text);
            }
            _ => {}
        }
    }

    let src_tmp = src_tmp.ok_or_else(|| ApiError::missing_field("Missing 'file' field"))?;
    let ext = sniffed_ext.ok_or_else(ApiError::empty_file)?;
    // Before anything else is asked of the caller: a PDF, or any format
    // Jura Trace does not sign, is refused as such (B5). `sign_file_how`
    // refuses it too; this gives the caller the UnsupportedFormat code.
    if let Some(refusal) = crate::c2pa::signing_refusal(src_tmp.path()) {
        return Err(ApiError::unsupported_format(refusal));
    }
    if creator_name.is_empty() {
        return Err(ApiError::missing_field("Missing 'creator_name' field"));
    }
    let made_with = made_with.ok_or_else(|| {
        ApiError::missing_field(
            "Missing 'made_with' field: capture, digital_creation, ai_assisted or ai_generated",
        )
    })?;

    let filename_hint = original_filename.as_deref().unwrap_or("upload").to_string();

    let signed_bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, ApiError> {
        let src_path = src_tmp.path().to_path_buf();

        // Output path for the signed file.  c2pa-rs Builder.sign_file refuses
        // to overwrite an existing destination, so we get a tempfile path
        // then immediately remove the file, leaving only the path reservation
        // for c2pa to write to. The output suffix must match the input format
        // for c2pa-rs to write the right wrapper.
        let suffix = format!(".{ext}");
        let out_tmp = tempfile::Builder::new()
            .suffix(&suffix)
            .tempfile()
            .map_err(|e| ApiError::internal(format!("Failed to create output temp: {e}")))?;
        let out_path = out_tmp.into_temp_path();
        std::fs::remove_file(&out_path)
            .map_err(|e| ApiError::internal(format!("Failed to remove output temp: {e}")))?;
        let out_path = out_path.to_path_buf();

        // An upload that could be a marked copy is hashed before the state
        // lock is taken, so a large file does not hold up other calls.
        let upload_sha = if crate::watermark::could_be_marked_copy(&src_path) {
            Some(
                crate::watermark::sha256_file(&src_path)
                    .map_err(|e| ApiError::internal(format!("Failed to read upload: {e}")))?,
            )
        } else {
            None
        };

        // Acquire state to get the data directory for certificate storage.
        let guard = state
            .lock()
            .map_err(|_| ApiError::internal("State lock poisoned"))?;

        // Resolve certificate directory from the database path sibling.
        let db_path = std::path::PathBuf::from(&guard.db_path);
        let data_dir = db_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .to_path_buf();
        // An upload that is byte for byte a marked copy this install made
        // gets the watermark into its credentials, as in the app.
        let watermark = match &upload_sha {
            Some(sha) => crate::watermark::binding_for_sha256(&guard.db, sha).map_err(|e| {
                ApiError::internal(format!("Watermark register lookup failed: {e}"))
            })?,
            None => None,
        };
        drop(guard); // release lock before CPU-heavy signing

        // BL-CLAIM-004 option 3. The API cannot ask a person, so in Standard
        // mode with no remembered answer it refuses rather than decide
        // either way; the answer is given once in the app.
        // A `timestamp` field answers the Standard-mode question for this
        // request when nobody has, so a caller with no window (jura sign) can
        // sign at all. It is not remembered, and it cannot override a choice
        // already made: a disagreement is an error, not a silent winner.
        use crate::network_mode::SigningTimestamp as Ts;
        let decided = crate::network_mode::signing_timestamp(&data_dir);
        let tsa_url = match (decided, timestamp) {
            (Ts::Ask, Some(true)) | (Ts::Use, None | Some(true)) => Some(crate::c2pa::TSA_URL),
            (Ts::Ask, Some(false)) | (Ts::Skip, None | Some(false)) => None,
            (Ts::Use, Some(false)) | (Ts::Skip, Some(true)) => {
                let setting = if decided == Ts::Use {
                    "with"
                } else {
                    "without"
                };
                return Err(ApiError::invalid_parameter(format!(
                    "This installation signs {setting} a trusted timestamp (Enhanced network \
                     mode, or the answer remembered in Standard mode), and the request asked \
                     for the opposite. Change it in the app's Settings, Network Access, or \
                     drop the 'timestamp' field."
                )));
            }
            (Ts::Ask, None) => {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "TimestampChoiceRequired",
                    "Standard network mode is on and no one has chosen whether signatures \
                     should carry a trusted timestamp. Send timestamp=yes or timestamp=no \
                     (jura sign --timestamp or --no-timestamp), sign once in the Jura Trace \
                     app, or set it in Settings, Network Access."
                        .to_string(),
                ));
            }
        };

        let (cert_bytes, key_bytes) = crate::c2pa::ensure_certificate(&data_dir)
            .map_err(|e| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "C2pa", e))?;
        // REST API defaults to SignAction::Created. A future v1.0.x exposes
        // the action selector as an additional multipart field so /protect
        // callers can declare
        // publication rather than authorship. Tracked alongside Generator-
        // track audit item #9 follow-up.
        let info = crate::c2pa::sign_file_how_with(
            &src_path,
            &out_path,
            &creator_name,
            license.as_deref(),
            crate::c2pa::SignAction::Created,
            Some(&crate::c2pa::HowMade {
                kind: made_with,
                model,
            }),
            watermark.as_ref().map(|(_, b)| b),
            &cert_bytes,
            &key_bytes,
            tsa_url,
            remove_location,
        )
        .map_err(|e| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "C2pa", e))?;
        if let Some((entry, _)) = &watermark {
            match state.lock() {
                Ok(guard) => crate::watermark::keep_credentials(&guard.db, &entry.mark_id, &info),
                Err(_) => log::error!(
                    "State lock poisoned; credentials not kept for {}",
                    entry.mark_id
                ),
            }
        }

        let result = std::fs::read(&out_path)
            .map_err(|e| ApiError::internal(format!("Failed to read signed output: {e}")));
        // src_tmp drops at end of closure → auto-cleans source file.
        drop(src_tmp);
        // Clean up output temp path explicitly (not a NamedTempFile after into_temp_path + remove).
        let _ = std::fs::remove_file(&out_path);
        result
    })
    .await
    .map_err(|_| ApiError::internal("Signing task panicked"))??;

    // Determine a download filename.
    let download_name = format!(
        "{}_signed.{}",
        std::path::Path::new(&filename_hint)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("file"),
        ext
    );

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (
                header::CONTENT_DISPOSITION,
                &format!("attachment; filename=\"{download_name}\""),
            ),
        ],
        signed_bytes,
    )
        .into_response())
}

// ── Protect: Fingerprint ─────────────────────────────────────────────────────

/// `POST /api/v1/protect/fingerprint` — compute perceptual hashes for an image.
///
/// Returns aHash, dHash, and pHash values. Only images are supported;
/// non-image uploads return a 422.
#[utoipa::path(
    post,
    path = "/api/v1/protect/fingerprint",
    tag = "Protect",
    operation_id = "protectFingerprint",
    summary = "Compute perceptual hashes",
    description = "Compute aHash, dHash, and pHash perceptual fingerprints for an image. \
                   Non-image files return 422.",
    request_body(
        content_type = "multipart/form-data",
        description = "Multipart form with 'file' (binary image) field"
    ),
    responses(
        (status = 200, description = "Hash values", body = FingerprintResponse),
        (status = 400, description = "Missing file field"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "OutOfScope: not open to a check key"),
        (status = 422, description = "Unsupported format or hashing failed"),
        (status = 429, description = "Rate limit exceeded"),
    )
)]
pub async fn protect_fingerprint(
    State(_state): State<SharedState>,
    mut multipart: Multipart,
) -> Result<Json<ApiResponse<FingerprintResponse>>, ApiError> {
    let mut file_bytes: Option<Bytes> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::from_multipart("Invalid multipart data", e))?
    {
        if field.name().unwrap_or("") == "file" {
            file_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| ApiError::from_multipart("Failed to read file field", e))?,
            );
        }
    }

    let bytes = file_bytes.ok_or_else(|| ApiError::missing_field("Missing 'file' field"))?;
    if bytes.is_empty() {
        return Err(ApiError::empty_file());
    }

    let hashes = tokio::task::spawn_blocking(move || -> Result<Vec<FingerprintEntry>, ApiError> {
        // supports_fingerprinting expects content-type like "image", not MIME.
        // Map the MIME type to a content-type category for the check.
        let mime = infer_extension_str(&bytes);
        let content_type_str = if mime.starts_with("image/") {
            "image"
        } else if mime.starts_with("video/") {
            "video"
        } else if mime.starts_with("audio/") {
            "audio"
        } else {
            "unknown"
        };
        if !fingerprint::supports_fingerprinting(content_type_str) {
            return Err(ApiError::unsupported_format(
                "Perceptual fingerprinting requires an image file (JPEG, PNG, WebP, etc.)",
            ));
        }

        // Write to a temp file with the correct extension so the image crate
        // can determine the format by extension (magic-byte fallback is
        // not universally available across image crate versions).
        let ext = infer_extension(&bytes);
        let mut tmp = tempfile::Builder::new()
            .suffix(&format!(".{ext}"))
            .tempfile()
            .map_err(|e| ApiError::internal(format!("Failed to create temp file: {e}")))?;
        tmp.write_all(&bytes)
            .map_err(|e| ApiError::internal(format!("Failed to write temp file: {e}")))?;
        let path = tmp.path().to_path_buf();

        let results = fingerprint::compute_hashes(&path);
        if results.is_empty() {
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "FingerprintFailed",
                "Could not compute hashes — the file may not be a valid image",
            ));
        }

        Ok(results
            .into_iter()
            .map(|h| FingerprintEntry {
                algorithm: h.algorithm.as_str().to_string(),
                hash_hex: h.hash_hex,
            })
            .collect())
    })
    .await
    .map_err(|_| ApiError::internal("Fingerprint task panicked"))??;

    Ok(Json(ApiResponse::ok(FingerprintResponse { hashes })))
}

// ── Protect: Watermark embed ─────────────────────────────────────────────────
//
// Compiled only with the `watermark` cargo feature, which is off by default,
// and answers 503 when it is on. The app marks files through the sidecar
// (TrustMark-Q, B1); a REST shape for marking is not designed yet. Reading a
// mark needs no route of its own: `POST /api/v1/verify` returns
// `watermarkCheck`. The extract route was removed in B1 phase 4b.

/// `POST /api/v1/protect/watermark/embed` — not available in this release.
#[cfg(feature = "watermark")]
#[utoipa::path(
    post,
    path = "/api/v1/protect/watermark/embed",
    tag = "Protect",
    operation_id = "protectWatermarkEmbed",
    summary = "Embed an invisible watermark (not available)",
    description = "Not available in this release: always answers 503. Jura Trace \
                   marks files in the desktop app with a TrustMark-Q watermark; \
                   POST /api/v1/verify reports a mark it finds as watermarkCheck.",
    responses(
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "OutOfScope: not open to a check key"),
        (status = 429, description = "Rate limit exceeded"),
        (status = 503, description = "Not available in this release"),
    )
)]
pub async fn protect_watermark_embed(
    State(_state): State<SharedState>,
    _multipart: Multipart,
) -> Result<Response, ApiError> {
    Err(ApiError::service_unavailable(
        "Invisible watermark embedding is not available in this release. \
         See the project release notes for the roadmap.",
    ))
}

// ── Stats ────────────────────────────────────────────────────────────────────

/// `GET /api/v1/stats` — database statistics.
#[utoipa::path(
    get,
    path = "/api/v1/stats",
    tag = "System",
    operation_id = "getStats",
    summary = "Database statistics",
    description = "Returns counts of assets, verifications, fingerprints, and C2PA-signed files.",
    responses(
        (status = 200, description = "Stats summary", body = StatsResponse),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "OutOfScope: not open to a check key"),
        (status = 429, description = "Rate limit exceeded"),
    )
)]
pub async fn get_stats(
    State(state): State<SharedState>,
) -> Result<Json<ApiResponse<StatsResponse>>, ApiError> {
    let stats = tokio::task::spawn_blocking(move || {
        let guard = state
            .lock()
            .map_err(|_| ApiError::internal("State lock poisoned"))?;
        guard
            .db
            .get_stats()
            .map_err(|e| ApiError::internal(format!("Database error: {e}")))
    })
    .await
    .map_err(|_| ApiError::internal("Stats task panicked"))??;

    Ok(Json(ApiResponse::ok(StatsResponse {
        total_assets: stats.total_assets,
        total_verifications: stats.total_verifications,
        total_fingerprints: stats.total_fingerprints,
        c2pa_signed_count: stats.c2pa_signed_count,
    })))
}

// ── API key management ───────────────────────────────────────────────────────

/// `POST /api/v1/auth/keys` — create a new API key.
///
/// The raw key is returned once in the `key` field and cannot be retrieved
/// again. Store it securely.
#[utoipa::path(
    post,
    path = "/api/v1/auth/keys",
    tag = "Auth",
    operation_id = "createApiKey",
    summary = "Create API key",
    description = "Create a new API key. The raw key is returned once only — store it securely. \
                   Send scope check for a key that may only check files (v1.3.1).",
    request_body(content = CreateKeyRequest, content_type = "application/json"),
    responses(
        (status = 200, description = "New key (shown once only)", body = CreateKeyResponse),
        (status = 400, description = "Invalid request, or InvalidParameter for an unknown scope"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "OutOfScope: a check key cannot manage keys"),
        (status = 429, description = "Rate limit exceeded"),
    )
)]
pub async fn create_api_key(
    State(state): State<SharedState>,
    Json(body): Json<CreateKeyRequest>,
) -> Result<Json<ApiResponse<CreateKeyResponse>>, ApiError> {
    if body.name.trim().is_empty() {
        return Err(ApiError::bad_request("Key name must not be empty"));
    }

    let name = body.name.trim().to_string();
    let rate_limit = body.rate_limit.unwrap_or(100).max(1);
    let scope = match body.scope.as_deref() {
        None => crate::db::KeyScope::Full,
        Some(raw) => crate::db::KeyScope::from_request(raw).ok_or_else(|| {
            ApiError::invalid_parameter(format!(
                "Unknown scope '{raw}'. Use 'full' or 'check', or leave scope out for full."
            ))
        })?,
    };

    let response = tokio::task::spawn_blocking(move || -> Result<CreateKeyResponse, ApiError> {
        // Generate a 256-bit raw key (two UUID v4 values concatenated) so the
        // entropy matches the sidecar shared secret pattern. SHA-256 hashed
        // before storage; entropy of the raw key is the only thing that
        // matters for resistance to brute force.
        let (key, key_hash) = super::auth::new_key();
        let key_id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();

        let guard = state
            .lock()
            .map_err(|_| ApiError::internal("State lock poisoned"))?;
        guard
            .db
            .create_api_key_scoped(&key_id, &name, &key_hash, rate_limit, scope)
            .map_err(|e| ApiError::internal(format!("Database error: {e}")))?;
        drop(guard);

        Ok(CreateKeyResponse {
            key_id,
            key,
            name,
            rate_limit,
            created_at: now,
            scope: scope.as_str().to_string(),
        })
    })
    .await
    .map_err(|_| ApiError::internal("Key creation task panicked"))??;

    Ok(Json(ApiResponse::ok(response)))
}

/// `GET /api/v1/auth/keys` — list all API keys (raw key values are never returned).
///
/// The `key_hash` field is stripped from each record before returning —
/// the hash is only used for internal lookup and must never be exposed.
#[utoipa::path(
    get,
    path = "/api/v1/auth/keys",
    tag = "Auth",
    operation_id = "listApiKeys",
    summary = "List API keys",
    description = "List all API keys. Raw key values and hashes are never returned.",
    responses(
        (status = 200, description = "Key list (no raw values)"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "OutOfScope: not open to a check key"),
        (status = 429, description = "Rate limit exceeded"),
    )
)]
pub async fn list_api_keys_handler(
    state: State<SharedState>,
) -> Result<Json<ApiResponse<Vec<serde_json::Value>>>, ApiError> {
    let keys = tokio::task::spawn_blocking({
        let state = state.0.clone();
        move || {
            let guard = state
                .lock()
                .map_err(|_| ApiError::internal("State lock poisoned"))?;
            guard
                .db
                .list_api_keys()
                .map_err(|e| ApiError::internal(format!("Database error: {e}")))
        }
    })
    .await
    .map_err(|_| ApiError::internal("List keys task panicked"))??;

    let sanitized: Vec<serde_json::Value> = keys
        .into_iter()
        .map(|k| {
            json!({
                "keyId": k.key_id,
                "name": k.name,
                "rateLimit": k.rate_limit,
                "revoked": k.revoked,
                "createdAt": k.created_at,
                "scope": k.scope.as_str(),
            })
        })
        .collect();

    Ok(Json(ApiResponse::ok(sanitized)))
}

/// `DELETE /api/v1/auth/keys/{key_id}` — revoke an API key.
#[utoipa::path(
    delete,
    path = "/api/v1/auth/keys/{key_id}",
    tag = "Auth",
    operation_id = "revokeApiKey",
    summary = "Revoke API key",
    description = "Permanently revoke an API key. Authentication using the revoked key \
                   will immediately return 401.",
    params(
        ("key_id" = String, Path, description = "UUID of the key to revoke")
    ),
    responses(
        (status = 200, description = "Key revoked"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "OutOfScope: not open to a check key"),
        (status = 429, description = "Rate limit exceeded"),
    )
)]
pub async fn revoke_api_key(
    State(state): State<SharedState>,
    AxumPath(key_id): AxumPath<String>,
) -> Result<Json<ApiResponse<serde_json::Value>>, ApiError> {
    tokio::task::spawn_blocking(move || {
        let guard = state
            .lock()
            .map_err(|_| ApiError::internal("State lock poisoned"))?;
        guard
            .db
            .revoke_api_key(&key_id)
            .map_err(|e| ApiError::internal(format!("Database error: {e}")))
    })
    .await
    .map_err(|_| ApiError::internal("Revoke key task panicked"))??;

    Ok(Json(ApiResponse::ok(json!({ "revoked": true }))))
}

// ── Batch verify ─────────────────────────────────────────────────────────────

/// `POST /api/v1/verify/batch` — verify multiple files in one request.
///
/// Accepts a multipart upload with one or more `files` fields and an optional
/// `mode` field. Files are processed sequentially. Each file gets its own
/// result entry in the response array, so partial failures don't fail the
/// whole batch.
#[utoipa::path(
    post,
    path = "/api/v1/verify/batch",
    tag = "Verify",
    operation_id = "verify_batch",
    summary = "Batch verify multiple files",
    description = "Upload multiple files for verification. Each file is processed \
                   independently and returns its own result. Maximum 20 files per request.",
    request_body(
        content_type = "multipart/form-data",
        description = "Multipart upload with `files` fields and optional `mode` field."
    ),
    params(
        ("mode" = Option<String>, Query, description = "quick, standard or deep. Default deep. \
            May be sent as a form field instead; if both are sent they must agree."),
        ("record" = Option<String>, Query, description = "history (default) or none. With none \
            the check is not written to Verify history; the audit log keeps one line with no \
            file details. May be sent as a form field instead; if both are sent they must agree. \
            A key paired with a browser extension (v1.3.1) defaults to none and is \
            refused 403 HistoryNotAllowed if it asks for history. \
            A request without a key (keyless local access, v1.3.0) defaults to none and is \
            refused 403 KeyRequired if it asks for history.")
    ),
    responses(
        (status = 200, description = "Batch verification results"),
        (status = 400, description = "MissingField (no files), InvalidParameter, UnsupportedParameter or BadRequest"),
        (status = 401, description = "Missing or invalid API key")
    )
)]
pub async fn verify_batch(
    State(state): State<SharedState>,
    keyless: Option<Extension<Keyless>>,
    key: Option<Extension<super::rate_limit::AuthenticatedKey>>,
    Query(query): Query<HashMap<String, String>>,
    mut multipart: Multipart,
) -> Result<Json<ApiResponse<super::types::BatchVerifyResponse>>, ApiError> {
    use super::types::{BatchVerifyItem, BatchVerifyResponse};

    let caller = Caller::of(keyless.is_some(), key.as_ref().map(|k| &k.0));
    reject_unimplemented(&query)?;
    // A bad `record` in the query is refused before the files are read.
    resolve_record_for(caller, &query, None)?;

    let mut files: Vec<(String, Bytes)> = Vec::new();
    // Default mode is "deep" so batch verification exercises the full
    // 10-detector automatic pipeline by default (matches the single-file
    // /api/v1/verify endpoint). Explicit `mode=standard` still available.
    let mut form_mode: Option<String> = None;
    let mut form_record: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::from_multipart("Invalid multipart data", e))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "files" | "file" => {
                let filename = field.file_name().unwrap_or("unknown").to_string();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| ApiError::from_multipart("Failed to read file", e))?;
                if !bytes.is_empty() {
                    files.push((filename, bytes));
                }
            }
            "mode" => {
                let text = field.text().await.map_err(|e| {
                    ApiError::bad_request(format!("Failed to read mode field: {e}"))
                })?;
                form_mode = Some(text);
            }
            "record" => {
                let text = field.text().await.map_err(|e| {
                    ApiError::bad_request(format!("Failed to read record field: {e}"))
                })?;
                form_record = Some(text);
            }
            _ => {}
        }
    }
    let mode = resolve_mode(&query, form_mode, Some("deep"))?;
    let record = resolve_record_for(caller, &query, form_record)?;

    if files.is_empty() {
        return Err(ApiError::missing_field("No files provided"));
    }

    if files.len() > 20 {
        return Err(ApiError::bad_request("Maximum 20 files per batch request"));
    }

    let mut items: Vec<BatchVerifyItem> = Vec::with_capacity(files.len());

    for (filename, bytes) in files {
        let state_clone = state.clone();
        let mode_clone = mode.clone();

        let item = tokio::task::spawn_blocking(move || {
            // Write to temp file with the correct extension so format_router
            // classifies it correctly (otherwise C2PA + image detectors are skipped).
            let ext = infer_extension(&bytes);
            let suffix = format!(".{ext}");
            let tmp = match tempfile::Builder::new().suffix(&suffix).tempfile() {
                Ok(mut f) => {
                    if let Err(e) = f.write_all(&bytes) {
                        return BatchVerifyItem {
                            filename,
                            success: false,
                            result: None,
                            error: Some(format!("Failed to write temp file: {e}")),
                            degraded: false,
                        };
                    }
                    f
                }
                Err(e) => {
                    return BatchVerifyItem {
                        filename,
                        success: false,
                        result: None,
                        error: Some(format!("Failed to create temp file: {e}")),
                        degraded: false,
                    };
                }
            };

            let tmp_path = match tmp.into_temp_path().keep() {
                Ok(p) => p,
                Err(e) => {
                    return BatchVerifyItem {
                        filename,
                        success: false,
                        result: None,
                        error: Some(format!("Failed to persist temp file: {e}")),
                        degraded: false,
                    };
                }
            };

            let result = match ensure_supported(&tmp_path) {
                Ok(()) => crate::verify::pipeline::verify_content_inner_with(
                    &tmp_path.to_string_lossy(),
                    "upload",
                    mode_clone.as_deref(),
                    &state_clone,
                    record,
                    None,
                ),
                Err(e) => Err(crate::error::AppError::Validation(e.message)),
            };
            let _ = std::fs::remove_file(&tmp_path);

            match result {
                Ok(r) => {
                    let degraded = r.is_degraded();
                    let value = serde_json::to_value(&r).ok();
                    BatchVerifyItem {
                        filename,
                        success: true,
                        result: value,
                        error: None,
                        degraded,
                    }
                }
                Err(e) => BatchVerifyItem {
                    filename,
                    success: false,
                    result: None,
                    error: Some(e.to_string()),
                    degraded: false,
                },
            }
        })
        .await
        .unwrap_or_else(|_| BatchVerifyItem {
            filename: "unknown".to_string(),
            success: false,
            result: None,
            error: Some("Verification task panicked".to_string()),
            degraded: false,
        });

        items.push(item);
    }

    let total = items.len();
    let succeeded = items.iter().filter(|i| i.success).count();
    let failed = total - succeeded;

    Ok(Json(ApiResponse::ok(BatchVerifyResponse {
        items,
        total,
        succeeded,
        failed,
    })))
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Infer a file extension from the first bytes using the `infer` crate.
fn infer_extension(bytes: &[u8]) -> &'static str {
    if let Some(kind) = infer::get(bytes) {
        return match kind.extension() {
            "jpg" | "jpeg" => "jpg",
            "png" => "png",
            "webp" => "webp",
            "gif" => "gif",
            "tiff" | "tif" => "tiff",
            "mp4" => "mp4",
            "mov" => "mov",
            "mp3" => "mp3",
            "wav" => "wav",
            "pdf" => "pdf",
            _ => "bin",
        };
    }
    "bin"
}

/// Infer a MIME-like content type string for fingerprint support check.
fn infer_extension_str(bytes: &[u8]) -> String {
    if let Some(kind) = infer::get(bytes) {
        kind.mime_type().to_string()
    } else {
        "application/octet-stream".to_string()
    }
}
