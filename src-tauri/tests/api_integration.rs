// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for the Jura Trace local REST API (port 8300).
//!
//! Each test spawns the Axum server on a randomly-assigned port, exercises it
//! via `reqwest`, then the tokio runtime is dropped naturally at the end of
//! the test function.
//!
//! The tests are compiled only when the `api` feature is enabled (it is in
//! `default`, so `cargo test` covers them automatically).

#![cfg(feature = "api")]

use jura_trace_lib::{api, db::Database, sidecar::SidecarClient, AppState, LicenceTier};
use reqwest::StatusCode;
use serde_json::Value;
use std::io::Write;
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

// ── Test harness ─────────────────────────────────────────────────────────────

/// Build a throwaway `AppState` backed by a temp SQLite database.
///
/// Returns the state and the temp directory path. The caller should call
/// `std::mem::forget` on the `TempDir` if dropping inside an async context
/// to avoid the "Cannot drop a runtime in a context where blocking is not
/// allowed" panic.  The OS cleans up temp dirs on process exit.
fn build_test_state() -> (Arc<Mutex<AppState>>, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temp dir");
    let db_path = dir.path().join("test.db");
    let db = Database::open(&db_path).expect("open test db");
    let sidecar = SidecarClient::new("http://127.0.0.1:8200", "");

    let state = AppState {
        db,
        sidecar,
        db_path: db_path.to_string_lossy().to_string(),
        network_mode_dir: None,
        licence_tier: LicenceTier::Community,
        sidecar_process: None,
        classifier_model_hash: None,
        univfd_probe_model_hash: None,
        scheduler_handle: None,
        last_heatmap_session: None,
        last_sidecar_request_ts: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        power_saver_mode: false,
        respawn_in_progress: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        sidecar_port: 8200,
        sidecar_startup_status: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0)),
        sidecar_startup_started_at: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        sidecar_status_since: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
    };

    (Arc::new(Mutex::new(state)), dir)
}

/// Convenience wrapper for async tests: builds the `AppState` inside a
/// `spawn_blocking` call so that `SidecarClient::new` (which initialises a
/// blocking reqwest runtime) does not panic when called from an async context.
async fn build_test_state_async() -> Arc<Mutex<AppState>> {
    tokio::task::spawn_blocking(|| {
        let (state, dir) = build_test_state();
        // Prevent blocking I/O on drop inside async context.
        // The OS will reclaim the temp dir on process exit.
        std::mem::forget(dir);
        state
    })
    .await
    .expect("build_test_state spawn_blocking failed")
}

/// Bind a TCP listener on a random free port and return it.
fn bind_random_port() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("local addr").port();
    (listener, port)
}

/// Start the Axum server on the given `std::net::TcpListener`, returning the
/// base URL.  The server runs on a background tokio task for the lifetime of
/// the current test.
async fn start_test_server(state: Arc<Mutex<AppState>>, listener: TcpListener) -> String {
    // Convert std listener to tokio listener.
    listener.set_nonblocking(true).expect("set nonblocking");
    let tokio_listener = tokio::net::TcpListener::from_std(listener).expect("tokio listener");
    let port = tokio_listener.local_addr().expect("addr").port();

    api::routes::init_start_time();
    let router = api::build_router(state);

    tokio::spawn(async move {
        axum::serve(tokio_listener, router)
            .await
            .expect("server error");
    });

    // Wait until the server actually answers, rather than assuming it will
    // have started within a fixed delay.
    //
    // A TCP connect would not be signal enough: the listener is bound before
    // `axum::serve` is spawned, so the kernel accepts connections whether or
    // not the router is running yet. `/api/v1/health` needs no auth (see
    // `test_health_no_auth`), so a success from it is the first moment the
    // server is genuinely usable.
    //
    // This replaces a fixed 20 ms sleep. See `backlog/BL-TEST-002`: a
    // duration is an assumption about the runner, and CI runs on a shared
    // 2-vCPU VM where scheduling jitter makes that assumption occasionally
    // false. Every test in this file goes through here, so when that
    // assumption broke it would have surfaced as a connection error rather
    // than as a timing problem. Polling costs nothing in the normal case,
    // because it succeeds on the first attempt.
    let base_url = format!("http://127.0.0.1:{port}");
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        match reqwest::get(format!("{base_url}/api/v1/health")).await {
            Ok(response) if response.status().is_success() => break,
            _ if std::time::Instant::now() >= deadline => {
                panic!("test server did not answer /api/v1/health within 10s")
            }
            _ => tokio::time::sleep(Duration::from_millis(5)).await,
        }
    }

    base_url
}

/// Store a new key named `test-key` in the database and return the part
/// after `jt_` (the call sites add the prefix). The app no longer makes a
/// key by itself (v1.3.0), so every test that needs one makes it here.
///
/// Runs inside `spawn_blocking` to avoid calling rusqlite from an async context.
async fn insert_test_key(state: Arc<Mutex<AppState>>) -> String {
    tokio::task::spawn_blocking(move || {
        let guard = state.lock().unwrap();
        let (key, hash) = api::auth::new_key();
        let key_id = uuid::Uuid::new_v4().to_string();
        guard
            .db
            .create_api_key(&key_id, "test-key", &hash, 100)
            .expect("store test key");
        key.strip_prefix("jt_").expect("jt_ prefix").to_string()
    })
    .await
    .expect("insert_test_key spawn_blocking failed")
}

// ── Tests ─────────────────────────────────────────────────────────────────────

/// Test 1: Health endpoint returns 200 with version info (no auth required).
#[tokio::test]
async fn test_health_no_auth() {
    let state = build_test_state_async().await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let resp = reqwest::get(format!("{base_url}/api/v1/health"))
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::OK);

    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["status"], "ok");
    assert!(body["version"].is_string(), "version should be a string");
    // HealthResponse serialises with camelCase.
    assert!(
        body["uptimeSeconds"].is_number(),
        "uptimeSeconds should be present in health response"
    );
}

/// A request addressed to a name other than a loopback one (as a DNS
/// rebinding page would send) is refused, even on the routes that need no
/// key; the same request addressed to localhost is answered.
#[tokio::test]
async fn test_foreign_host_header_refused() {
    let state = build_test_state_async().await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;
    let client = reqwest::Client::new();

    for path in ["/api/v1/health", "/openapi.json"] {
        let resp = client
            .get(format!("{base_url}{path}"))
            .header("Host", "attacker.example:8300")
            .send()
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{path}");
        let body: Value = resp.json().await.expect("json");
        assert_eq!(body["code"], "HostNotAllowed", "{path}");
    }

    let resp = client
        .get(format!("{base_url}/api/v1/health"))
        .header("Host", "localhost:8300")
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
}

/// Test 2: Verify endpoint returns 401 without auth header.
#[tokio::test]
async fn test_verify_requires_auth() {
    let state = build_test_state_async().await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new().text("mode", "quick").part(
        "file",
        reqwest::multipart::Part::bytes(minimal_png())
            .file_name("test.png")
            .mime_str("image/png")
            .unwrap(),
    );

    let resp = client
        .post(format!("{base_url}/api/v1/verify"))
        .multipart(form)
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "Unauthorized");
    assert_eq!(body["reason"], "missing_key");
    let message = body["message"].as_str().expect("message");
    assert!(message.contains("No API key was sent"), "{message}");
    assert!(message.contains("Settings, API keys"), "{message}");
}

/// A header that is not `Bearer jt_<key>` is `malformed_key`, still 401
/// with code `Unauthorized` (v1.3.0).
#[tokio::test]
async fn test_malformed_auth_header_says_so() {
    let state = build_test_state_async().await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    for header in ["Bearer sk_abc", "jt_abc", "Bearer jt_", "Basic abc"] {
        let resp = client
            .get(format!("{base_url}/api/v1/stats"))
            .header("Authorization", header)
            .send()
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "{header}");
        let body: Value = resp.json().await.expect("json");
        assert_eq!(body["code"], "Unauthorized", "{header}");
        assert_eq!(body["reason"], "malformed_key", "{header}");
    }
}

/// Test 3: Verify endpoint returns 401 with an invalid / random key.
#[tokio::test]
async fn test_verify_invalid_key() {
    let state = build_test_state_async().await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new().part(
        "file",
        reqwest::multipart::Part::bytes(minimal_png())
            .file_name("test.png")
            .mime_str("image/png")
            .unwrap(),
    );

    let resp = client
        .post(format!("{base_url}/api/v1/verify"))
        .header(
            "Authorization",
            "Bearer jt_notarealkey0000000000000000000000",
        )
        .multipart(form)
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "Unauthorized");
    assert_eq!(body["reason"], "unknown_key");
    let message = body["message"].as_str().expect("message");
    assert!(
        message.contains("not known to this Jura Trace database"),
        "{message}"
    );
}

/// Test 4: Auth key creation — POST /api/v1/auth/keys creates a key, then
/// authenticate with it successfully.
#[tokio::test]
async fn test_create_key_and_authenticate() {
    let state = build_test_state_async().await;

    // Seed a key so we can call POST /auth/keys with auth.
    let seed_raw = insert_test_key(state.clone()).await;
    let seed_key = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();

    // Create a new named key.
    let resp = client
        .post(format!("{base_url}/api/v1/auth/keys"))
        .header("Authorization", format!("Bearer {seed_key}"))
        .json(&serde_json::json!({ "name": "test-key", "rate_limit": 200 }))
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::OK, "should create key");

    let body: Value = resp.json().await.expect("json");
    let new_key = body["data"]["key"].as_str().expect("key").to_string();
    assert!(new_key.starts_with("jt_"), "key should start with jt_");
    assert_eq!(body["data"]["rateLimit"], 200);

    // Use the new key to call an authenticated endpoint.
    let stats_resp = client
        .get(format!("{base_url}/api/v1/stats"))
        .header("Authorization", format!("Bearer {new_key}"))
        .send()
        .await
        .expect("request");

    assert_eq!(
        stats_resp.status(),
        StatusCode::OK,
        "new key should authenticate"
    );
}

/// Test 5: Key listing — GET /api/v1/auth/keys returns the created key.
#[tokio::test]
async fn test_list_keys() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{base_url}/api/v1/auth/keys"))
        .header("Authorization", format!("Bearer {auth}"))
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::OK);

    let body: Value = resp.json().await.expect("json");
    let keys = body["data"].as_array().expect("array");
    assert!(!keys.is_empty(), "should list at least the test key");

    // Verify that the test key appears.
    let test_entry = keys.iter().find(|k| k["name"] == "test-key");
    assert!(test_entry.is_some(), "test key should appear in list");

    // Key hash must NOT be present in the response.
    for key in keys {
        assert!(
            key.get("keyHash").is_none() || key["keyHash"].is_null(),
            "keyHash must not be returned in key listing"
        );
    }
}

/// Test 6: Key revocation — DELETE /api/v1/auth/keys/{id} revokes, then auth
/// fails with that key.
#[tokio::test]
async fn test_revoke_key() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let seed_key = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();

    // Create a secondary key to revoke.
    let create_resp = client
        .post(format!("{base_url}/api/v1/auth/keys"))
        .header("Authorization", format!("Bearer {seed_key}"))
        .json(&serde_json::json!({ "name": "to-revoke" }))
        .send()
        .await
        .expect("request");
    assert_eq!(create_resp.status(), StatusCode::OK);

    let create_body: Value = create_resp.json().await.expect("json");
    let secondary_key = create_body["data"]["key"]
        .as_str()
        .expect("key")
        .to_string();
    let secondary_id = create_body["data"]["keyId"]
        .as_str()
        .expect("keyId")
        .to_string();

    // Verify secondary key works before revocation.
    let before_resp = client
        .get(format!("{base_url}/api/v1/stats"))
        .header("Authorization", format!("Bearer {secondary_key}"))
        .send()
        .await
        .expect("request");
    assert_eq!(
        before_resp.status(),
        StatusCode::OK,
        "key should work before revocation"
    );

    // Revoke the secondary key.
    let revoke_resp = client
        .delete(format!("{base_url}/api/v1/auth/keys/{secondary_id}"))
        .header("Authorization", format!("Bearer {seed_key}"))
        .send()
        .await
        .expect("request");
    assert_eq!(revoke_resp.status(), StatusCode::OK);

    let revoke_body: Value = revoke_resp.json().await.expect("json");
    assert_eq!(revoke_body["data"]["revoked"], true);

    // Revoked key must now be rejected.
    let after_resp = client
        .get(format!("{base_url}/api/v1/stats"))
        .header("Authorization", format!("Bearer {secondary_key}"))
        .send()
        .await
        .expect("request");
    assert_eq!(
        after_resp.status(),
        StatusCode::UNAUTHORIZED,
        "revoked key should be rejected"
    );
    let after_body: Value = after_resp.json().await.expect("json");
    assert_eq!(after_body["code"], "Unauthorized");
    assert_eq!(after_body["reason"], "revoked_key");
    let message = after_body["message"].as_str().expect("message");
    assert!(message.contains("has been revoked"), "{message}");
}

/// Test 7: Verify file upload — POST /api/v1/verify with a small test image
/// returns a VerificationResult JSON with the top-level envelope fields.
#[tokio::test]
async fn test_verify_file_upload() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new().text("mode", "quick").part(
        "file",
        reqwest::multipart::Part::bytes(minimal_png())
            .file_name("test.png")
            .mime_str("image/png")
            .unwrap(),
    );

    let resp = client
        .post(format!("{base_url}/api/v1/verify"))
        .header("Authorization", format!("Bearer {auth}"))
        .multipart(form)
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::OK, "verify should return 200");

    let body: Value = resp.json().await.expect("json");
    // Top-level envelope fields.
    assert_eq!(body["apiVersion"], "1.0", "api_version should be 1.0");
    assert!(body["degraded"].is_boolean(), "degraded should be boolean");
    // Verification result fields (camelCase from serde rename_all).
    let data = &body["data"];
    // VerificationResult.overall_trust → "overallTrust"
    assert!(
        data["overallTrust"].is_number(),
        "overallTrust should be present in verification result"
    );
    assert!(data["mode"].is_string(), "mode should be present");
    assert!(
        data["contentType"].is_string(),
        "contentType should be present"
    );
}

/// Test 8: Stats endpoint — GET /api/v1/stats returns counts.
#[tokio::test]
async fn test_stats_endpoint() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let resp = reqwest::Client::new()
        .get(format!("{base_url}/api/v1/stats"))
        .header("Authorization", format!("Bearer {auth}"))
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::OK);

    let body: Value = resp.json().await.expect("json");
    let data = &body["data"];
    for field in &[
        "totalAssets",
        "totalVerifications",
        "totalFingerprints",
        "c2paSignedCount",
    ] {
        assert!(
            data[field].is_number(),
            "{field} should be a number in stats"
        );
    }
    // Fresh database should have zero counts.
    assert_eq!(data["totalAssets"], 0);
    assert_eq!(data["totalVerifications"], 0);
}

/// Test 9: Rate limiting — send requests exceeding the per-key limit, verify
/// 429 responses with correct headers.
#[tokio::test]
async fn test_rate_limiting_429() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let seed_auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();

    // Create a key with a limit of 2 requests per minute.
    let create_resp = client
        .post(format!("{base_url}/api/v1/auth/keys"))
        .header("Authorization", format!("Bearer {seed_auth}"))
        .json(&serde_json::json!({ "name": "limited", "rate_limit": 2 }))
        .send()
        .await
        .expect("request");
    assert_eq!(create_resp.status(), StatusCode::OK);

    let create_body: Value = create_resp.json().await.expect("json");
    let limited_key = create_body["data"]["key"]
        .as_str()
        .expect("key")
        .to_string();

    // Fire 3 requests — the third should be rate limited.
    let mut statuses = Vec::new();
    for _ in 0..3 {
        let resp = client
            .get(format!("{base_url}/api/v1/stats"))
            .header("Authorization", format!("Bearer {limited_key}"))
            .send()
            .await
            .expect("request");
        statuses.push(resp.status());
    }

    assert_eq!(statuses[0], StatusCode::OK, "first request should succeed");
    assert_eq!(statuses[1], StatusCode::OK, "second request should succeed");
    assert_eq!(
        statuses[2],
        StatusCode::TOO_MANY_REQUESTS,
        "third request should be rate-limited (429)"
    );

    // Fire another request and inspect headers and body.
    let rl_resp = client
        .get(format!("{base_url}/api/v1/stats"))
        .header("Authorization", format!("Bearer {limited_key}"))
        .send()
        .await
        .expect("request");

    assert_eq!(rl_resp.status(), StatusCode::TOO_MANY_REQUESTS);

    let headers = rl_resp.headers().clone();

    // All four rate-limit headers must be present.
    assert!(
        headers.contains_key("x-ratelimit-limit"),
        "X-RateLimit-Limit header should be present on 429"
    );
    assert!(
        headers.contains_key("x-ratelimit-remaining"),
        "X-RateLimit-Remaining header should be present on 429"
    );
    assert!(
        headers.contains_key("x-ratelimit-reset"),
        "X-RateLimit-Reset header should be present on 429"
    );
    assert!(
        headers.contains_key("retry-after"),
        "Retry-After header should be present on 429"
    );

    // Verify header values.
    assert_eq!(
        headers["x-ratelimit-limit"], "2",
        "limit should match key's rate_limit"
    );
    assert_eq!(headers["x-ratelimit-remaining"], "0", "no tokens remain");

    let reset_secs: u64 = headers["x-ratelimit-reset"]
        .to_str()
        .unwrap()
        .parse()
        .expect("reset seconds should be numeric");
    assert!(
        reset_secs > 0 && reset_secs <= 60,
        "reset should be 1-60 seconds"
    );

    // JSON body should contain the error code and rate limit info.
    let body: Value = rl_resp.json().await.expect("json");
    assert_eq!(body["code"], "RateLimitExceeded");
    let rl_info = &body["rateLimitInfo"];
    assert!(
        rl_info.is_object(),
        "rateLimitInfo should be present in 429 body"
    );
    assert_eq!(rl_info["limit"], 2);
    assert_eq!(rl_info["remaining"], 0);
}

/// Test 10: OpenAPI spec endpoint returns valid JSON at /openapi.json.
#[tokio::test]
async fn test_openapi_spec_available() {
    let state = build_test_state_async().await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    // No auth required for the OpenAPI spec.
    let resp = reqwest::get(format!("{base_url}/openapi.json"))
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::OK);

    let body: Value = resp.json().await.expect("json");
    assert!(
        body["openapi"].is_string(),
        "openapi version field should be present"
    );
    assert!(body["info"]["title"].is_string(), "title should be present");
    assert!(body["paths"].is_object(), "paths object should be present");

    // Verify key paths are documented.
    let paths = &body["paths"];
    assert!(
        paths.get("/api/v1/health").is_some(),
        "health path should be documented in spec"
    );
    assert!(
        paths.get("/api/v1/verify").is_some(),
        "verify path should be documented in spec"
    );
    assert!(
        paths.get("/api/v1/stats").is_some(),
        "stats path should be documented in spec"
    );
    assert!(
        paths.get("/api/v1/auth/keys").is_some(),
        "auth keys path should be documented in spec"
    );
    assert!(
        paths.get("/api/v1/auth/keys/{key_id}").is_some(),
        "revoke key path should be documented in spec"
    );

    // Verify bearer auth security scheme is present.
    let security_schemes = &body["components"]["securitySchemes"];
    assert!(
        security_schemes.get("bearerAuth").is_some(),
        "bearerAuth security scheme should be in spec"
    );
}

/// Test 10b: Swagger UI is served from assets compiled into the binary.
/// The page used to load unpinned scripts from unpkg.com (SR-24, JTV-209);
/// every asset it references must now come from this server.
#[tokio::test]
async fn test_swagger_ui_served_locally() {
    let state = build_test_state_async().await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let resp = reqwest::get(format!("{base_url}/swagger-ui/"))
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
    let html = resp.text().await.expect("text");

    assert!(
        !html.contains("http://") && !html.contains("https://"),
        "Swagger UI page must not reference any remote URL"
    );

    for asset in [
        "swagger-ui.css",
        "swagger-ui-bundle.js",
        "swagger-initializer.js",
    ] {
        assert!(html.contains(asset), "page should reference {asset}");
        let resp = reqwest::get(format!("{base_url}/swagger-ui/{asset}"))
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::OK, "{asset} should be served");
    }

    let init = reqwest::get(format!("{base_url}/swagger-ui/swagger-initializer.js"))
        .await
        .expect("request")
        .text()
        .await
        .expect("text");
    assert!(
        init.contains("/openapi.json"),
        "Swagger UI should load the local spec"
    );
}

/// Test 11: Empty file upload returns 400 with its own code, `EmptyFile`.
#[tokio::test]
async fn test_verify_empty_file_rejected() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new().part(
        "file",
        reqwest::multipart::Part::bytes(vec![])
            .file_name("empty.png")
            .mime_str("image/png")
            .unwrap(),
    );

    let resp = client
        .post(format!("{base_url}/api/v1/verify"))
        .header("Authorization", format!("Bearer {auth}"))
        .multipart(form)
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "EmptyFile");
}

/// A PNG that is only its header, claiming `w` by `h` pixels. Decoding it
/// would fail, so a refusal can only come from reading the header.
fn header_only_png(w: u32, h: u32) -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    let mut ihdr = b"IHDR".to_vec();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(&ihdr);
    bytes.extend_from_slice(&crc32(&ihdr).to_be_bytes());
    // An empty IDAT chunk: a header read stops at the start of the pixels.
    bytes.extend_from_slice(&0u32.to_be_bytes());
    bytes.extend_from_slice(b"IDAT");
    bytes.extend_from_slice(&crc32(b"IDAT").to_be_bytes());
    bytes
}

/// An image over the pixel limit is refused with 400 and the message that
/// names its size and the limit (v1.3.1). It is refused from the header.
#[tokio::test]
async fn test_verify_image_over_the_pixel_limit_is_refused_with_a_message() {
    let (base_url, auth, _) = server_with_key().await;
    let form = reqwest::multipart::Form::new().part(
        "file",
        reqwest::multipart::Part::bytes(header_only_png(50_000, 50_000))
            .file_name("huge.png")
            .mime_str("image/png")
            .unwrap(),
    );
    let resp = reqwest::Client::new()
        .post(format!("{base_url}/api/v1/verify"))
        .header("Authorization", auth)
        .multipart(form)
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "FileTooLarge", "{body}");
    assert_eq!(
        body["message"],
        "This image is too large to check (50000 \u{d7} 50000, 2500 megapixels). \
         Jura Trace checks images up to 179 megapixels."
    );
}

/// In a batch, an image over the pixel limit fails alone with its message and
/// the files after it are still checked (v1.3.1). The response shape is the
/// same as before.
#[tokio::test]
async fn test_batch_oversized_image_fails_alone_and_the_rest_carry_on() {
    let (base_url, auth, _) = server_with_key().await;
    let part = |bytes: Vec<u8>, name: &str| {
        reqwest::multipart::Part::bytes(bytes)
            .file_name(name.to_string())
            .mime_str("image/png")
            .unwrap()
    };
    let form = reqwest::multipart::Form::new()
        .text("mode", "quick")
        .part("files", part(minimal_png(), "a.png"))
        .part("files", part(header_only_png(50_000, 50_000), "huge.png"))
        .part("files", part(minimal_png(), "c.png"));
    let resp = reqwest::Client::new()
        .post(format!("{base_url}/api/v1/verify/batch"))
        .header("Authorization", auth)
        .multipart(form)
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.expect("json");
    let items = body["data"]["items"].as_array().expect("items array");
    assert_eq!(items.len(), 3, "every file gets an item");
    assert_eq!(items[1]["filename"], "huge.png");
    assert_eq!(items[1]["success"], false);
    assert!(
        items[1]["error"]
            .as_str()
            .unwrap_or_default()
            .contains("too large to check (50000 \u{d7} 50000"),
        "{:?}",
        items[1]["error"]
    );
    // The file after the oversized one was still attempted.
    assert_eq!(items[2]["filename"], "c.png");
    assert!(body["data"].get("skipped").is_none(), "shape unchanged");
}

/// Test 12: Fingerprint endpoint returns hashes for a valid image.
#[tokio::test]
async fn test_fingerprint_endpoint() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new().part(
        "file",
        reqwest::multipart::Part::bytes(minimal_png())
            .file_name("test.png")
            .mime_str("image/png")
            .unwrap(),
    );

    let resp = client
        .post(format!("{base_url}/api/v1/protect/fingerprint"))
        .header("Authorization", format!("Bearer {auth}"))
        .multipart(form)
        .send()
        .await
        .expect("request");

    let status = resp.status();
    let body: Value = resp.json().await.expect("json");

    if status != StatusCode::OK {
        panic!("Expected 200, got {status}: {body}");
    }

    let hashes = body["data"]["hashes"].as_array().expect("hashes array");
    assert!(!hashes.is_empty(), "should return at least one hash");

    // Each entry should have algorithm and hashHex fields.
    for entry in hashes {
        assert!(
            entry["algorithm"].is_string(),
            "algorithm should be a string"
        );
        assert!(entry["hashHex"].is_string(), "hashHex should be a string");
    }
}

/// Test 13: Rate-limit headers are present on successful requests too.
#[tokio::test]
async fn test_rate_limit_headers_on_success() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let resp = reqwest::Client::new()
        .get(format!("{base_url}/api/v1/stats"))
        .header("Authorization", format!("Bearer {auth}"))
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::OK);

    // Rate-limit headers should be attached to all authenticated responses.
    let headers = resp.headers();
    assert!(
        headers.contains_key("x-ratelimit-limit"),
        "X-RateLimit-Limit should be on successful responses"
    );
    assert!(
        headers.contains_key("x-ratelimit-remaining"),
        "X-RateLimit-Remaining should be on successful responses"
    );
    assert!(
        headers.contains_key("x-ratelimit-reset"),
        "X-RateLimit-Reset should be on successful responses"
    );
}

/// Test 14: Batch verify — POST /api/v1/verify/batch with multiple files.
#[tokio::test]
async fn test_batch_verify() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new()
        .text("mode", "quick")
        .part(
            "files",
            reqwest::multipart::Part::bytes(minimal_png())
                .file_name("a.png")
                .mime_str("image/png")
                .unwrap(),
        )
        .part(
            "files",
            reqwest::multipart::Part::bytes(minimal_png())
                .file_name("b.png")
                .mime_str("image/png")
                .unwrap(),
        );

    let resp = client
        .post(format!("{base_url}/api/v1/verify/batch"))
        .header("Authorization", format!("Bearer {auth}"))
        .multipart(form)
        .send()
        .await
        .expect("request");

    assert_eq!(
        resp.status(),
        StatusCode::OK,
        "batch verify should return 200"
    );

    let body: Value = resp.json().await.expect("json");
    let data = &body["data"];
    assert_eq!(data["total"], 2, "should process 2 files");
    let items = data["items"].as_array().expect("items array");
    assert_eq!(items.len(), 2, "should return 2 results");
    for item in items {
        assert!(item["filename"].is_string(), "filename should be present");
    }
}

/// Test 15: Batch verify with no files returns 400.
#[tokio::test]
async fn test_batch_verify_no_files() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new().text("mode", "quick");

    let resp = client
        .post(format!("{base_url}/api/v1/verify/batch"))
        .header("Authorization", format!("Bearer {auth}"))
        .multipart(form)
        .send()
        .await
        .expect("request");

    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "MissingField");
}

/// Test 16: Verify endpoint streams the multipart upload to a tempfile rather
/// than buffering the whole body in memory.  A valid PNG posted to
/// `POST /api/v1/verify` must reach the verification pipeline and return
/// a 200 with a JSON body — confirming the streaming fix (Fix 6) does not
/// regress the happy path.
#[tokio::test]
async fn test_verify_file_streaming_returns_200() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new().text("mode", "quick").part(
        "file",
        reqwest::multipart::Part::bytes(minimal_png())
            .file_name("test.png")
            .mime_str("image/png")
            .unwrap(),
    );

    let resp = client
        .post(format!("{base_url}/api/v1/verify"))
        .header("Authorization", format!("Bearer {auth}"))
        .multipart(form)
        .send()
        .await
        .expect("request");

    // The sidecar is not available in CI, so we accept either 200 (full result)
    // or a degraded 200 — the key assertion is that the streaming rewrite does
    // not break the multipart parse or temp-file routing.
    assert_eq!(
        resp.status(),
        StatusCode::OK,
        "verify should return 200 for a valid PNG upload"
    );

    let body: Value = resp.json().await.expect("json body");
    // Top-level envelope fields (same shape as test_verify_file_upload).
    assert_eq!(body["apiVersion"], "1.0", "apiVersion must be 1.0");
    assert!(
        body["degraded"].is_boolean(),
        "degraded field must be present"
    );
    // Verify the routing reached the pipeline: overallTrust must be present.
    assert!(
        body["data"]["overallTrust"].is_number(),
        "overallTrust must be present — streaming fix must not break pipeline routing"
    );
    // v1.3.0 C1: every new result carries the credentials block.
    let block = &body["data"]["credentials"];
    assert_eq!(block["state"], "none", "{block}");
    assert!(block["summary"].is_string(), "{block}");
    assert!(block["signer"].is_null(), "{block}");
}

/// Test 17: A non-image file (PDF stub) verified in standard mode must NOT
/// return `degraded: true`, even though ELA and deepfake are both absent.
/// Prior to the Finding 5 fix, every non-image standard/deep verify was
/// incorrectly marked degraded because the heuristic was not content-aware.
#[tokio::test]
async fn test_non_image_standard_verify_not_degraded() {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let auth = format!("jt_{seed_raw}");

    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;

    let client = reqwest::Client::new();
    // A minimal PDF stub — enough for the pipeline to detect the format
    // and route to the document path. The pipeline returns without ELA/deepfake
    // (document content), which was the false-degraded trigger before the fix.
    let pdf_stub = b"%PDF-1.4\n%%EOF\n";
    let form = reqwest::multipart::Form::new()
        .text("mode", "standard")
        .part(
            "file",
            reqwest::multipart::Part::bytes(pdf_stub.to_vec())
                .file_name("test.pdf")
                .mime_str("application/pdf")
                .unwrap(),
        );

    let resp = client
        .post(format!("{base_url}/api/v1/verify"))
        .header("Authorization", format!("Bearer {auth}"))
        .multipart(form)
        .send()
        .await
        .expect("request");

    assert_eq!(
        resp.status(),
        StatusCode::OK,
        "non-image standard verify should return 200"
    );

    let body: Value = resp.json().await.expect("json body");
    assert_eq!(body["apiVersion"], "1.0");
    assert_eq!(
        body["degraded"], false,
        "non-image content must not be marked degraded (Finding 5): {body}"
    );
    // The pipeline should report document content type.
    assert_eq!(
        body["data"]["contentType"], "document",
        "PDF stub must be classified as document"
    );
}

// ── Verify-pipeline freeze-fix tests (VERIFY_GATE + snapshot-and-drop) ───────
//
// These three tests verify the fix for the verify-pipeline mutex hold that
// previously froze the Tauri event loop and blocked every other IPC command
// for the entire 5-45 s verify duration.
//
// Test strategy: call `verify_content_inner` directly (it is `pub`) with a
// real AppState backed by a temp SQLite database.  No stub sidecar is needed
// because when the sidecar is not reachable `sidecar.is_available()` returns
// false and all detector groups are skipped — graceful degradation means the
// pipeline still completes successfully (EXIF + C2PA + trust score) and
// writes its row, making these tests deterministic and fast (~100-400 ms each).

/// Write a minimal 16×16 PNG to a named temp file and return the path.
fn write_test_png() -> (tempfile::NamedTempFile, String) {
    let mut tmp = tempfile::Builder::new()
        .suffix(".png")
        .tempfile()
        .expect("temp png file");
    tmp.write_all(&minimal_png()).expect("write png");
    let path = tmp.path().to_string_lossy().to_string();
    (tmp, path)
}

/// Build a minimal `AppState` with a real Database — sync version for use
/// inside `std::thread::spawn` (no async context).
fn build_sync_state() -> (Arc<Mutex<AppState>>, tempfile::TempDir) {
    // Point at a port that nothing is listening on — sidecar will be
    // reported unavailable, all detector groups skip gracefully.
    build_sync_state_at("http://127.0.0.1:19999", 19999)
}

/// Like `build_sync_state` but with an explicit sidecar base URL/port, so a
/// test can point the pipeline at a local stub sidecar.
fn build_sync_state_at(
    sidecar_url: &str,
    sidecar_port: u16,
) -> (Arc<Mutex<AppState>>, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temp dir");
    let db_path = dir.path().join("verify_test.db");
    let db = Database::open(&db_path).expect("open db");
    let sidecar = SidecarClient::new(sidecar_url, "");
    let state = AppState {
        db,
        sidecar,
        db_path: db_path.to_string_lossy().to_string(),
        network_mode_dir: None,
        licence_tier: LicenceTier::Community,
        sidecar_process: None,
        classifier_model_hash: Some("testhash_gbm".to_string()),
        univfd_probe_model_hash: Some("testhash_univfd".to_string()),
        scheduler_handle: None,
        last_heatmap_session: None,
        last_sidecar_request_ts: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        power_saver_mode: false,
        respawn_in_progress: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        sidecar_port,
        sidecar_startup_status: Arc::new(std::sync::atomic::AtomicU8::new(0)),
        sidecar_startup_started_at: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        sidecar_status_since: Arc::new(std::sync::atomic::AtomicU64::new(0)),
    };
    (Arc::new(Mutex::new(state)), dir)
}

/// Test 18: State mutex is NOT held during the verify detector pipeline.
///
/// With the old code, `verify_content_inner` held the `AppState` mutex for
/// the entire pipeline (snapshot + all detector groups + DB write), so a
/// concurrent `try_lock()` would fail.  With the fix, the lock is dropped
/// after the snapshot and re-acquired once at the end for the DB write, so it
/// is free throughout the detector phase.
///
/// **This test used to be flaky, and the reason is worth keeping.** It pointed
/// at `build_sync_state()`, whose sidecar port has nothing listening on it, so
/// `sidecar_up` was false and every detector group was skipped. That collapses
/// the free window down to the gap between the snapshot drop and the final DB
/// write at `verify/pipeline.rs:1644` — the very window the test exists to
/// observe. A single `try_lock()` at a fixed 50 ms then samples an interval
/// that is only reliably wide on an idle machine, and under CI load it landed
/// on a held lock and failed a green branch.
///
/// Two changes make it deterministic. It now runs against a reachable stub
/// sidecar, as `verifies_are_serialised` does, so the detector phase really
/// happens and the free window is hundreds of milliseconds wide. And it
/// samples repeatedly until the worker finishes rather than at one instant:
/// the invariant is that the lock is free at *some* point while the pipeline
/// is still running, which the old long-held-lock code could never satisfy no
/// matter when it was sampled.
#[test]
fn lock_free_during_verify() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    // Detector calls sleep for `delay` before answering 500, and detectors
    // degrade gracefully on errors, so the verify still completes while the
    // detector phase stays open long enough to observe.
    let (port, _windows) = spawn_stub_sidecar(Duration::from_millis(150));
    let (state, _dir) = build_sync_state_at(&format!("http://127.0.0.1:{port}"), port);
    let (tmp_png, png_path) = write_test_png();

    let done = Arc::new(AtomicBool::new(false));
    let done_worker = Arc::clone(&done);
    let state_clone = Arc::clone(&state);
    let path_clone = png_path.clone();

    // Spawn the verify on a worker thread.
    let handle = std::thread::spawn(move || {
        let result = jura_trace_lib::verify_content_inner(
            &path_clone,
            "file",
            Some("standard"),
            &state_clone,
        );
        done_worker.store(true, Ordering::SeqCst);
        result
    });

    // Give the worker thread time to enter the pipeline and take the lock for
    // the snapshot.  On the old code it would still be holding that lock for
    // the whole run, so every sample below would see it blocked.
    std::thread::sleep(Duration::from_millis(50));

    let mut observed_free = false;
    let mut samples = 0u32;
    while !done.load(Ordering::SeqCst) {
        samples += 1;
        let free = {
            let attempt = state.try_lock();
            attempt.is_ok()
            // guard, if any, drops here — never held across the sleep
        };
        if free {
            observed_free = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    // Wait for the verify to complete and confirm it succeeded.
    let result = handle.join().expect("verify thread panicked");

    assert!(
        samples > 0,
        "the pipeline finished before sampling began, so the invariant was \
         never exercised — the stub sidecar delay is too short"
    );
    assert!(
        observed_free,
        "AppState mutex must be free during the verify detector pipeline \
         (snapshot-and-drop fix regressed or not applied); {samples} samples \
         taken while the pipeline ran and the lock was held for every one"
    );
    assert!(
        result.is_ok(),
        "verify_content_inner must succeed when the sidecar answers 500 (graceful degradation): {result:?}"
    );

    // Keep the temp file alive until the verify is done.
    drop(tmp_png);
}

/// Spawn a minimal stub sidecar on an ephemeral port.
///
/// `GET /health` answers 200 immediately so `SidecarClient::is_available`
/// reports the sidecar as up.  Every other request (the detector calls)
/// sleeps for `delay`, then answers 500 — detectors degrade gracefully on
/// errors, so the verify still completes while the stub records the time
/// window in which detector traffic arrived.  Connections are handled on
/// their own threads so parallel detector calls within one verify are
/// served concurrently.  The accept-loop thread lives until process exit,
/// like the tokio servers spawned by the async tests above.
#[allow(clippy::type_complexity)]
fn spawn_stub_sidecar(
    delay: Duration,
) -> (
    u16,
    Arc<Mutex<Vec<(std::time::Instant, std::time::Instant)>>>,
) {
    use std::io::Read;

    fn read_request_head(stream: &mut std::net::TcpStream) -> String {
        // First read blocks for the request line + headers; the short
        // timeout afterwards drains whatever body bytes have arrived so the
        // client's write never stalls.
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        if let Ok(n) = stream.read(&mut chunk) {
            buf.extend_from_slice(&chunk[..n]);
        }
        stream
            .set_read_timeout(Some(Duration::from_millis(30)))
            .ok();
        while let Ok(n) = stream.read(&mut chunk) {
            if n == 0 || buf.len() > 262_144 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        String::from_utf8_lossy(&buf).into_owned()
    }

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind stub sidecar");
    let port = listener.local_addr().expect("stub addr").port();
    let windows = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&windows);

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let recorder = Arc::clone(&recorder);
            std::thread::spawn(move || {
                let head = read_request_head(&mut stream);
                if head.starts_with("GET") && head.contains("/health") {
                    let _ = stream.write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"status\":\"ok\"}",
                    );
                } else {
                    let start = std::time::Instant::now();
                    std::thread::sleep(delay);
                    let _ = stream.write_all(
                        b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    recorder
                        .lock()
                        .unwrap()
                        .push((start, std::time::Instant::now()));
                }
            });
        }
    });

    (port, windows)
}

/// Test 19: Concurrent verify calls are serialised — never interleaved.
///
/// Each verify gets its OWN stub sidecar, so the time window in which a stub
/// receives detector traffic is exactly the window in which that verify's
/// gated section ran.  VERIFY_GATE serialises gated sections, so the two
/// windows must not overlap.  (Wall-clock ratio assertions are unreliable
/// here because the pre-gate stages — hashing, EXIF, C2PA — legitimately run
/// in parallel and dominate when the sidecar work is short.)
#[test]
fn verifies_are_serialised() {
    let delay = Duration::from_millis(150);
    let (port_a, windows_a) = spawn_stub_sidecar(delay);
    let (port_b, windows_b) = spawn_stub_sidecar(delay);

    let (state_a, _dir_a) = build_sync_state_at(&format!("http://127.0.0.1:{port_a}"), port_a);
    let (state_b, _dir_b) = build_sync_state_at(&format!("http://127.0.0.1:{port_b}"), port_b);

    let (tmp_a, path_a) = write_test_png();
    let (tmp_b, path_b) = write_test_png();

    // Spawn both verify calls at the same instant.
    let h_a = {
        let s = Arc::clone(&state_a);
        std::thread::spawn(move || {
            jura_trace_lib::verify_content_inner(&path_a, "file", Some("standard"), &s).is_ok()
        })
    };
    let h_b = {
        let s = Arc::clone(&state_b);
        std::thread::spawn(move || {
            jura_trace_lib::verify_content_inner(&path_b, "file", Some("standard"), &s).is_ok()
        })
    };

    assert!(
        h_a.join().expect("thread A panicked"),
        "verify A must succeed"
    );
    assert!(
        h_b.join().expect("thread B panicked"),
        "verify B must succeed"
    );

    let windows_a = windows_a.lock().unwrap();
    let windows_b = windows_b.lock().unwrap();
    assert!(
        !windows_a.is_empty(),
        "stub A must have received detector traffic — did the standard group run?"
    );
    assert!(
        !windows_b.is_empty(),
        "stub B must have received detector traffic — did the standard group run?"
    );

    // The gated section of one verify must finish before the other's begins.
    let a_start = windows_a.iter().map(|w| w.0).min().unwrap();
    let a_end = windows_a.iter().map(|w| w.1).max().unwrap();
    let b_start = windows_b.iter().map(|w| w.0).min().unwrap();
    let b_end = windows_b.iter().map(|w| w.1).max().unwrap();

    assert!(
        a_end <= b_start || b_end <= a_start,
        "Detector windows overlap — VERIFY_GATE is not serialising concurrent verifies \
         (A {a_start:?}..{a_end:?}, B {b_start:?}..{b_end:?})"
    );

    drop((tmp_a, tmp_b));
}

/// Test 20: After a successful verify, the verifications table has a row.
///
/// Verifies that the DB-write re-acquisition step actually commits the row
/// (regression guard for a hypothetical bug where the lock re-acquire fails
/// silently and the row is never written).
#[test]
fn verify_row_persisted() {
    let (state, _dir) = build_sync_state();
    let (tmp_png, png_path) = write_test_png();

    let result = jura_trace_lib::verify_content_inner(&png_path, "file", Some("quick"), &state);

    assert!(
        result.is_ok(),
        "verify_content_inner must succeed in quick mode: {result:?}"
    );

    // Read verification history through the Database public API.
    let history = state
        .lock()
        .expect("state lock")
        .db
        .get_verification_history(10, 0)
        .expect("get_verification_history");

    assert_eq!(
        history.len(),
        1,
        "exactly one verification row must be persisted after a successful verify \
         (re-acquire for DB write may have silently failed). Got {} rows.",
        history.len()
    );

    drop(tmp_png);
}

// ── v1.2.0 B2a stage 4: assertions A6 and A8 (design section 11) ───────────────

/// Every object key in a JSON value, at any depth.
fn all_keys(v: &Value, out: &mut std::collections::BTreeSet<String>) {
    match v {
        Value::Object(map) => {
            for (k, child) in map {
                out.insert(k.clone());
                all_keys(child, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| all_keys(i, out)),
        _ => {}
    }
}

/// A8. The same file verified twice gives the same JSON, apart from the
/// fields that record when it ran. Callers archive these bodies as
/// evidence; a result that changed between identical runs could not be
/// reproduced.
#[tokio::test]
async fn test_a8_the_same_file_gives_the_same_result() {
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();
    let mut bodies = Vec::new();
    for _ in 0..2 {
        let resp = client
            .post(format!("{base_url}/api/v1/verify"))
            .header("Authorization", &auth)
            .multipart(reqwest::multipart::Form::new().part("file", png_part()))
            .send()
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::OK);
        let mut body: Value = resp.json().await.expect("json");
        // The floor: a real result, not two identical empty ones.
        assert!(body["data"]["overallTrust"].is_number(), "{body}");
        assert!(body["data"]["verdict"]["band"].is_string(), "{body}");
        for time_field in [
            "/data/provenance/timestampUtc",
            "/data/methodology/analysedAt",
        ] {
            let slot = body
                .pointer_mut(time_field)
                .unwrap_or_else(|| panic!("{time_field} missing"));
            assert!(slot.is_string(), "{time_field} should be a timestamp");
            *slot = Value::Null;
        }
        bodies.push(body);
    }
    if bodies[0] != bodies[1] {
        let (a, b) = (bodies[0].to_string(), bodies[1].to_string());
        let at = a
            .bytes()
            .zip(b.bytes())
            .position(|(x, y)| x != y)
            .unwrap_or(0);
        panic!(
            "two verifications of one file differ near byte {at}:\n  {}\n  {}",
            &a[at.saturating_sub(80)..(at + 80).min(a.len())],
            &b[at.saturating_sub(80)..(at + 80).min(b.len())]
        );
    }
}

/// A6. Every field name in a JSON example in `docs/API_WRAPPER.md` exists in
/// a real response from this server, so the document cannot drift from the
/// wire again (BL-API-001: twenty rows of drift found in September 2026).
///
/// Names are taken from the ```json blocks with a pattern rather than a JSON
/// parser, because several examples are fragments. The floor: the pattern
/// must find more than thirty names, so a formatting change that made it
/// find none cannot pass as a clean run.
#[tokio::test]
async fn test_a6_the_api_document_matches_the_wire() {
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/API_WRAPPER.md"
    ))
    .expect("read docs/API_WRAPPER.md");
    let mut documented = std::collections::BTreeSet::new();
    let mut in_json = false;
    for line in doc.lines() {
        let t = line.trim_start();
        if t.starts_with("```") {
            in_json = t == "```json";
            continue;
        }
        if !in_json {
            continue;
        }
        let mut rest = line;
        while let Some(start) = rest.find('"') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('"') else { break };
            let name = &after[..end];
            let tail = after[end + 1..].trim_start();
            if tail.starts_with(':')
                && !name.is_empty()
                && name.chars().next().unwrap().is_ascii_alphabetic()
                && name.chars().all(|c| c.is_ascii_alphanumeric())
            {
                documented.insert(name.to_string());
            }
            rest = &after[end + 1..];
        }
    }
    assert!(
        documented.len() > 30,
        "found only {} field names in the document's JSON examples; has its formatting changed? {documented:?}",
        documented.len()
    );

    // Responses from every route the examples describe.
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut take = |v: Value| all_keys(&v, &mut seen);

    take(
        reqwest::get(format!("{base_url}/api/v1/health"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap(),
    );
    take(
        reqwest::get(format!("{base_url}/api/v1/ready"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap(),
    );
    let get = |path: &str| {
        client
            .get(format!("{base_url}{path}"))
            .header("Authorization", &auth)
            .send()
    };
    take(get("/api/v1/stats").await.unwrap().json().await.unwrap());
    take(
        get("/api/v1/auth/keys")
            .await
            .unwrap()
            .json()
            .await
            .unwrap(),
    );
    let post_form = |path: &str, form: reqwest::multipart::Form| {
        client
            .post(format!("{base_url}{path}"))
            .header("Authorization", &auth)
            .multipart(form)
            .send()
    };
    take(
        post_form(
            "/api/v1/verify",
            reqwest::multipart::Form::new().part("file", png_part()),
        )
        .await
        .unwrap()
        .json()
        .await
        .unwrap(),
    );
    take(
        post_form(
            "/api/v1/verify/batch",
            reqwest::multipart::Form::new()
                .part("files", png_part())
                .text("mode", "quick"),
        )
        .await
        .unwrap()
        .json()
        .await
        .unwrap(),
    );
    take(
        post_form(
            "/api/v1/protect/fingerprint",
            reqwest::multipart::Form::new().part("file", png_part()),
        )
        .await
        .unwrap()
        .json()
        .await
        .unwrap(),
    );
    // An error body.
    take(
        post_form(
            "/api/v1/verify",
            reqwest::multipart::Form::new().text("mode", "quick"),
        )
        .await
        .unwrap()
        .json()
        .await
        .unwrap(),
    );
    // A new key, then a 429 from a key limited to one request a minute.
    let created: Value = client
        .post(format!("{base_url}/api/v1/auth/keys"))
        .header("Authorization", &auth)
        .json(&serde_json::json!({ "name": "a6", "rate_limit": 1 }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let limited = format!(
        "Bearer {}",
        created["data"]["key"].as_str().expect("new key")
    );
    take(created);
    for _ in 0..2 {
        let resp = client
            .get(format!("{base_url}/api/v1/stats"))
            .header("Authorization", &limited)
            .send()
            .await
            .unwrap();
        take(resp.json().await.unwrap());
    }

    // A pairing (v1.3.1), on a server whose pairing state this test holds.
    let access = LocalAccess::default();
    let pair_base = start_server_with(build_test_state_async().await, access.clone()).await;
    let code = access.pairing().start().code;
    take(
        client
            .post(format!("{pair_base}/api/v1/pair"))
            .header("Origin", FX_ORIGIN)
            .json(&serde_json::json!({ "code": code }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap(),
    );

    // The request bodies in the examples are not responses; their fields
    // are checked against the request types instead.
    let request_fields = ["url", "mode", "claim", "context", "name", "rate_limit"];
    let missing: Vec<&String> = documented
        .iter()
        .filter(|f| !seen.contains(*f) && !request_fields.contains(&f.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "docs/API_WRAPPER.md shows fields no response has: {missing:?}. \
         The server is the contract; correct the document."
    );
}

// ── URL route: local and private addresses ───────────────────────────────────

async fn post_verify_url(target: &str) -> (StatusCode, Value) {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state, listener).await;
    let resp = reqwest::Client::new()
        .post(format!("{base_url}/api/v1/verify/url"))
        .header("Authorization", format!("Bearer jt_{seed_raw}"))
        .json(&serde_json::json!({ "url": target, "mode": "quick" }))
        .send()
        .await
        .expect("request");
    let status = resp.status();
    (status, resp.json().await.expect("json"))
}

/// The URL route refuses this machine however it is written. Before
/// v1.2.0 the check compared strings: `[::1]` did not match `::1`, so the
/// IPv6 forms were fetched.
///
/// The listener counts connections, so the test fails if the server so much
/// as connects, not only if it answers with the wrong status.
#[tokio::test]
async fn test_verify_url_refuses_local_addresses_in_every_spelling() {
    let v6 = std::net::TcpListener::bind("[::1]:0").expect("bind [::1]");
    let port = v6.local_addr().unwrap().port();
    let v4 = std::net::TcpListener::bind(("127.0.0.1", port));
    let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for listener in std::iter::once(v6).chain(v4.ok()) {
        let hits = Arc::clone(&hits);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                hits.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                drop(stream);
            }
        });
    }

    for target in [
        format!("http://[::1]:{port}/a.jpg"),
        format!("http://[::ffff:127.0.0.1]:{port}/a.jpg"),
        format!("http://127.0.0.1:{port}/a.jpg"),
        format!("http://2130706433:{port}/a.jpg"),
        format!("http://localhost:{port}/a.jpg"),
        format!("http://app.localhost:{port}/a.jpg"),
    ] {
        let (status, body) = post_verify_url(&target).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{target}: {body}");
        assert!(
            body["message"]
                .as_str()
                .unwrap_or("")
                .contains("local or private"),
            "{target}: {body}"
        );
    }
    assert_eq!(
        hits.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the server connected to a local address"
    );
}

/// A public URL still downloads through the pinned client. Needs the
/// network, so it does not run in CI: `cargo test -- --ignored public_url`.
#[tokio::test]
#[ignore = "needs network access"]
async fn test_verify_url_still_fetches_a_public_url() {
    let (status, body) = post_verify_url("https://www.w3.org/Graphics/PNG/nurbcup2si.png").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["contentType"], "image", "{body}");
    assert_eq!(body["data"]["sourceType"], "url", "{body}");
}

// ── v1.2.0 B2a stage 2: API corrections ──────────────────────────────────────

/// Start a server on a fresh state and return its base URL and a key.
async fn server_with_key() -> (String, String, Arc<Mutex<AppState>>) {
    let state = build_test_state_async().await;
    let seed_raw = insert_test_key(state.clone()).await;
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state.clone(), listener).await;
    (base_url, format!("Bearer jt_{seed_raw}"), state)
}

fn png_part() -> reqwest::multipart::Part {
    reqwest::multipart::Part::bytes(minimal_png())
        .file_name("test.png")
        .mime_str("image/png")
        .unwrap()
}

/// Every verify response carries the `verdict` block, and it is the band
/// the screen shows. A quick-mode image runs neither ELA nor the deepfake
/// detector, which the screen calls "Inconclusive / Insufficient signal"
/// whatever the score.
#[tokio::test]
async fn test_verify_response_carries_the_verdict_block() {
    let (base_url, auth, _) = server_with_key().await;
    let form = reqwest::multipart::Form::new()
        .text("mode", "quick")
        .part("file", png_part());
    let resp = reqwest::Client::new()
        .post(format!("{base_url}/api/v1/verify"))
        .header("Authorization", &auth)
        .multipart(form)
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.expect("json");
    let data = &body["data"];
    let verdict = &data["verdict"];
    assert_eq!(verdict["band"], "inconclusive", "{body}");
    assert_eq!(verdict["ceilingApplied"], "insufficientSignal", "{body}");
    assert_eq!(verdict["score"], data["overallTrust"], "{body}");
    assert_eq!(verdict["bandBoundaries"]["trusted"], 0.7, "{body}");
    assert_eq!(verdict["bandBoundaries"]["uncertain"], 0.4, "{body}");
    // The floor: the detectors that would make it conclusive really are
    // absent, so the band is not inconclusive for some other reason.
    let ran: Vec<&str> = data["detectorsRun"]
        .as_array()
        .expect("detectorsRun")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(!ran.is_empty(), "{body}");
    assert!(
        !ran.contains(&"ela") && !ran.contains(&"deepfake"),
        "{body}"
    );
}

/// `record=none` (v1.3.0): a check sent by the browser extension or the
/// phone app is not written to Verify history, and the audit line it leaves
/// names no file. `record=history` and no `record` keep the old behaviour;
/// any other value is refused with 400 before the file is analysed.
#[tokio::test]
async fn test_record_none_keeps_nothing_of_the_check() {
    let (base_url, auth, state) = server_with_key().await;
    let client = reqwest::Client::new();
    let post = |url: String, form: reqwest::multipart::Form| {
        client
            .post(url)
            .header("Authorization", &auth)
            .multipart(form)
            .send()
    };
    let rows = |state: &Arc<Mutex<AppState>>| {
        state
            .lock()
            .unwrap()
            .db
            .get_verification_history(100, 0)
            .unwrap()
            .len()
    };
    let verify_audit = |state: &Arc<Mutex<AppState>>| {
        state
            .lock()
            .unwrap()
            .db
            .get_audit_log(100, Some("verify"))
            .unwrap()
    };

    for url in [
        format!("{base_url}/api/v1/verify?mode=quick&record=none"),
        format!("{base_url}/api/v1/verify/batch?mode=quick&record=none"),
    ] {
        let field = if url.contains("batch") {
            "files"
        } else {
            "file"
        };
        let resp = post(url, reqwest::multipart::Form::new().part(field, png_part()))
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::OK);
    }
    // As a form field too.
    let resp = post(
        format!("{base_url}/api/v1/verify?mode=quick"),
        reqwest::multipart::Form::new()
            .text("record", "none")
            .part("file", png_part()),
    )
    .await
    .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(rows(&state), 0, "record=none wrote a history row");
    let audit = verify_audit(&state);
    assert_eq!(audit.len(), 3, "one content-free audit line per check");
    for entry in &audit {
        assert_eq!(entry.target_id, jura_trace_lib::UNRECORDED_TARGET);
        let details = entry.details.as_deref().unwrap_or("");
        assert!(!details.contains("score"), "{details}");
        assert!(!details.contains(".png"), "{details}");
        assert!(details.contains("\"record\":\"none\""), "{details}");
    }

    // The default and record=history keep the check, as before.
    for url in [
        format!("{base_url}/api/v1/verify?mode=quick"),
        format!("{base_url}/api/v1/verify?mode=quick&record=history"),
    ] {
        let resp = post(
            url,
            reqwest::multipart::Form::new().part("file", png_part()),
        )
        .await
        .expect("request");
        assert_eq!(resp.status(), StatusCode::OK);
    }
    assert_eq!(rows(&state), 2);

    // Anything else is refused, on every verify route, and nothing is kept.
    for (url, field) in [
        (format!("{base_url}/api/v1/verify?record=None"), "file"),
        (format!("{base_url}/api/v1/verify?record=off"), "file"),
        (
            format!("{base_url}/api/v1/verify/batch?record=nothing"),
            "files",
        ),
    ] {
        let resp = post(url, reqwest::multipart::Form::new().part(field, png_part()))
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body: Value = resp.json().await.expect("json");
        assert_eq!(body["code"], "InvalidParameter", "{body}");
    }
    let resp = post(
        format!("{base_url}/api/v1/verify?record=none"),
        reqwest::multipart::Form::new()
            .text("record", "history")
            .part("file", png_part()),
    )
    .await
    .expect("request");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let resp = client
        .post(format!("{base_url}/api/v1/verify/url?record=maybe"))
        .header("Authorization", &auth)
        .json(&serde_json::json!({ "url": "https://example.org/a.jpg" }))
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "InvalidParameter", "{body}");
    assert_eq!(rows(&state), 2);
}

/// `mode` is accepted in the query string, where every example in the old
/// documentation put it and where it was silently ignored.
#[tokio::test]
async fn test_mode_is_read_from_the_query_string() {
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();
    let post = |url: String, form: reqwest::multipart::Form| {
        client
            .post(url)
            .header("Authorization", &auth)
            .multipart(form)
            .send()
    };

    // Query only. Without the fix this ran the default, deep.
    let resp = post(
        format!("{base_url}/api/v1/verify?mode=quick"),
        reqwest::multipart::Form::new().part("file", png_part()),
    )
    .await
    .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["data"]["mode"], "quick", "{body}");

    // Neither: the default is still deep.
    let resp = post(
        format!("{base_url}/api/v1/verify"),
        reqwest::multipart::Form::new().part("file", png_part()),
    )
    .await
    .expect("request");
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["data"]["mode"], "deep", "{body}");

    // Both, agreeing.
    let resp = post(
        format!("{base_url}/api/v1/verify?mode=quick"),
        reqwest::multipart::Form::new()
            .text("mode", "quick")
            .part("file", png_part()),
    )
    .await
    .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);

    // Both, disagreeing: refused, and the message names both values.
    let resp = post(
        format!("{base_url}/api/v1/verify?mode=quick"),
        reqwest::multipart::Form::new()
            .text("mode", "standard")
            .part("file", png_part()),
    )
    .await
    .expect("request");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "InvalidParameter", "{body}");
    let message = body["message"].as_str().unwrap_or("");
    assert!(
        message.contains("quick") && message.contains("standard"),
        "{body}"
    );

    // The batch route takes it the same way.
    let resp = post(
        format!("{base_url}/api/v1/verify/batch?mode=quick"),
        reqwest::multipart::Form::new().part("files", png_part()),
    )
    .await
    .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(
        body["data"]["items"][0]["result"]["mode"], "quick",
        "{body}"
    );
}

/// An unknown or wrong-case mode is refused on all three verify routes. It
/// used to run `standard` in silence. The accepted values, with their two
/// synonyms, still work.
#[tokio::test]
async fn test_unknown_mode_is_refused() {
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();

    for bad in ["Deep", "DEEP", "fast2", ""] {
        // As a form field, as a query parameter, in a batch, and as JSON.
        let form = client.post(format!("{base_url}/api/v1/verify")).multipart(
            reqwest::multipart::Form::new()
                .text("mode", bad.to_string())
                .part("file", png_part()),
        );
        let query = client
            .post(format!("{base_url}/api/v1/verify?mode={bad}"))
            .multipart(reqwest::multipart::Form::new().part("file", png_part()));
        let batch = client
            .post(format!("{base_url}/api/v1/verify/batch?mode={bad}"))
            .multipart(reqwest::multipart::Form::new().part("files", png_part()));
        let url = client
            .post(format!("{base_url}/api/v1/verify/url"))
            .json(&serde_json::json!({ "url": "https://example.org/a.jpg", "mode": bad }));
        for (name, request) in [
            ("form", form),
            ("query", query),
            ("batch", batch),
            ("url", url),
        ] {
            let resp = request
                .header("Authorization", &auth)
                .send()
                .await
                .expect("request");
            assert_eq!(
                resp.status(),
                StatusCode::BAD_REQUEST,
                "{name} mode={bad:?}"
            );
            let body: Value = resp.json().await.expect("json");
            assert_eq!(
                body["code"], "InvalidParameter",
                "{name} mode={bad:?}: {body}"
            );
            assert!(
                body["message"]
                    .as_str()
                    .unwrap_or("")
                    .contains("Unknown mode"),
                "{name} mode={bad:?}: {body}"
            );
        }
    }

    for (sent, ran) in [("quick", "quick"), ("fast", "quick")] {
        let resp = client
            .post(format!("{base_url}/api/v1/verify?mode={sent}"))
            .header("Authorization", &auth)
            .multipart(reqwest::multipart::Form::new().part("file", png_part()))
            .send()
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::OK, "mode={sent}");
        let body: Value = resp.json().await.expect("json");
        assert_eq!(body["data"]["mode"], ran, "mode={sent}: {body}");
    }
}

/// `mime_type` and `concurrency` were documented and never implemented.
/// They are refused by name; any other unknown parameter is ignored.
#[tokio::test]
async fn test_unimplemented_parameters_are_refused_by_name() {
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();
    for (path, field, param) in [
        ("/api/v1/verify", "file", "mime_type=image/png"),
        ("/api/v1/verify/batch", "files", "concurrency=4"),
    ] {
        let name = param.split('=').next().unwrap();
        let resp = client
            .post(format!("{base_url}{path}?{param}"))
            .header("Authorization", &auth)
            .multipart(reqwest::multipart::Form::new().part(field, png_part()))
            .send()
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "{path}");
        let body: Value = resp.json().await.expect("json");
        assert_eq!(body["code"], "UnsupportedParameter", "{body}");
        assert!(
            body["message"].as_str().unwrap_or("").contains(name),
            "{body}"
        );
    }

    let resp = client
        .post(format!("{base_url}/api/v1/verify?mode=quick&trace_id=abc"))
        .header("Authorization", &auth)
        .multipart(reqwest::multipart::Form::new().part("file", png_part()))
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
}

/// A missing field, unsupported content and an oversized body each have
/// their own `code`. (An empty file is covered by Test 11.)
#[tokio::test]
async fn test_caller_mistakes_have_distinct_codes() {
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();

    let resp = client
        .post(format!("{base_url}/api/v1/verify"))
        .header("Authorization", &auth)
        .multipart(reqwest::multipart::Form::new().text("mode", "quick"))
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "MissingField", "{body}");

    // Bytes no format detector recognises.
    let junk = reqwest::multipart::Part::bytes(b"this is not a media file at all".to_vec())
        .file_name("notes.xyz");
    let resp = client
        .post(format!("{base_url}/api/v1/verify"))
        .header("Authorization", &auth)
        .multipart(reqwest::multipart::Form::new().part("file", junk))
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "UnsupportedFormat", "{body}");

    // In a batch the same file fails alone and the others still run.
    let junk = reqwest::multipart::Part::bytes(b"this is not a media file at all".to_vec())
        .file_name("notes.xyz");
    let resp = client
        .post(format!("{base_url}/api/v1/verify/batch?mode=quick"))
        .header("Authorization", &auth)
        .multipart(
            reqwest::multipart::Form::new()
                .part("files", junk)
                .part("files", png_part()),
        )
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["data"]["succeeded"], 1, "{body}");
    assert_eq!(body["data"]["failed"], 1, "{body}");
    assert!(
        body["data"]["items"][0]["error"]
            .as_str()
            .unwrap_or("")
            .contains("not supported"),
        "{body}"
    );

    // Over the 200 MB limit, declared in Content-Length. The server answers
    // from the header, so the test sends no body.
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let addr = base_url.trim_start_matches("http://");
    let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
    let head = format!(
        "POST /api/v1/verify HTTP/1.1\r\nHost: {addr}\r\nAuthorization: {auth}\r\n\
         Content-Type: multipart/form-data; boundary=x\r\nContent-Length: 300000000\r\n\
         Connection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await.expect("write");
    let mut raw = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut raw)).await;
    let raw = String::from_utf8_lossy(&raw);
    assert!(raw.starts_with("HTTP/1.1 413"), "{raw}");
    assert!(raw.contains("\"code\":\"PayloadTooLarge\""), "{raw}");
}

/// The watermark routes are not in this build: not served, not documented.
/// `/api/v1/ready` is documented.
#[cfg(not(feature = "watermark"))]
#[tokio::test]
async fn test_watermark_routes_are_compiled_out() {
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();
    for route in ["embed", "extract"] {
        let resp = client
            .post(format!("{base_url}/api/v1/protect/watermark/{route}"))
            .header("Authorization", &auth)
            .multipart(reqwest::multipart::Form::new().part("file", png_part()))
            .send()
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::NOT_FOUND, "{route}");
    }

    let spec: Value = reqwest::get(format!("{base_url}/openapi.json"))
        .await
        .expect("request")
        .json()
        .await
        .expect("json");
    let paths = spec["paths"].as_object().expect("paths");
    // The floor: the document is not simply empty.
    assert!(paths.len() >= 10, "only {} paths documented", paths.len());
    assert!(paths.contains_key("/api/v1/ready"));
    assert!(
        !paths.keys().any(|p| p.contains("watermark")),
        "watermark routes are still documented: {:?}",
        paths.keys().collect::<Vec<_>>()
    );
}

/// With the `watermark` feature the embed route answers 503, and the extract
/// route removed in B1 phase 4b is not served: marks are read through
/// `/api/v1/verify`.
#[cfg(feature = "watermark")]
#[tokio::test]
async fn test_watermark_embed_is_503_and_extract_is_gone() {
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();
    for (route, status) in [
        ("embed", StatusCode::SERVICE_UNAVAILABLE),
        ("extract", StatusCode::NOT_FOUND),
    ] {
        let resp = client
            .post(format!("{base_url}/api/v1/protect/watermark/{route}"))
            .header("Authorization", &auth)
            .multipart(reqwest::multipart::Form::new().part("file", png_part()))
            .send()
            .await
            .expect("request");
        assert_eq!(resp.status(), status, "{route}");
    }
}

/// `/api/v1/ready` needs no key and reports the cached sidecar state.
#[tokio::test]
async fn test_ready_reports_the_cached_sidecar_state() {
    use jura_trace_lib::SidecarStartupStatus;
    use std::sync::atomic::Ordering;

    let (base_url, _, state) = server_with_key().await;
    let (status, since) = {
        let g = state.lock().unwrap();
        (
            Arc::clone(&g.sidecar_startup_status),
            Arc::clone(&g.sidecar_status_since),
        )
    };
    let ready = || async {
        let resp = reqwest::get(format!("{base_url}/api/v1/ready"))
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::OK);
        resp.json::<Value>().await.expect("json")
    };

    let body = ready().await;
    assert_eq!(body["data"]["server"], "ready", "{body}");
    assert_eq!(body["data"]["sidecar"], "absent", "{body}");
    assert_eq!(body["data"]["sidecarPort"], 8200, "{body}");
    assert_eq!(body["degraded"], true, "{body}");
    assert!(body["data"]["sidecarSince"].is_null(), "{body}");
    assert!(body["data"]["detail"].is_string(), "{body}");

    status.store(SidecarStartupStatus::Connecting.to_u8(), Ordering::Relaxed);
    assert_eq!(ready().await["data"]["sidecar"], "starting");

    status.store(SidecarStartupStatus::Ready.to_u8(), Ordering::Relaxed);
    since.store(1_793_610_847, Ordering::Relaxed);
    let body = ready().await;
    assert_eq!(body["data"]["sidecar"], "ready", "{body}");
    assert_eq!(
        body["data"]["sidecarSince"], "2026-11-02T09:14:07Z",
        "{body}"
    );
    assert!(body["data"]["detail"].is_null(), "{body}");
    assert_eq!(body["degraded"], false, "{body}");

    // 3 is the supervisor's Failed.
    status.store(3, Ordering::Relaxed);
    let body = ready().await;
    assert_eq!(body["data"]["sidecar"], "failed", "{body}");
    assert_eq!(body["degraded"], true, "{body}");
}

/// The cached flag must not go stale (BL-SILENT-001): kill the sidecar out
/// from under a running server and `/api/v1/ready` says `failed` within the
/// supervisor's one-second watch interval, with a later `sidecarSince`.
///
/// The sidecar here is a shell script that stays alive, with the test
/// answering `/health/ready` on its port. The real supervisor spawns it and
/// watches it.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn test_ready_turns_failed_when_the_sidecar_dies() {
    use jura_trace_lib::sidecar_supervisor::SidecarSupervisor;
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let pid_file = dir.path().join("pid");
    let script = dir.path().join("fake-sidecar");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho $$ > '{}'\nexec sleep 120\n",
            pid_file.display()
        ),
    )
    .expect("write script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let (stub_port, _) = spawn_stub_sidecar(Duration::from_millis(0));
    let supervisor = tokio::task::spawn_blocking({
        let script = script.clone();
        move || {
            let s = SidecarSupervisor::spawn(&script, None, stub_port, "k").expect("spawn");
            s.wait_ready(Duration::from_secs(20)).expect("ready");
            s
        }
    })
    .await
    .expect("join");

    let state = build_test_state_async().await;
    state.lock().unwrap().sidecar_process = Some(supervisor);
    let (listener, _) = bind_random_port();
    let base_url = start_test_server(state.clone(), listener).await;
    let ready = || async {
        reqwest::get(format!("{base_url}/api/v1/ready"))
            .await
            .expect("request")
            .json::<Value>()
            .await
            .expect("json")
    };

    let before = ready().await;
    assert_eq!(before["data"]["sidecar"], "ready", "{before}");
    assert_eq!(before["degraded"], false, "{before}");

    let pid = std::fs::read_to_string(&pid_file).expect("pid file");
    let killed = std::process::Command::new("kill")
        .args(["-KILL", pid.trim()])
        .status()
        .expect("run kill");
    assert!(killed.success(), "kill {pid} failed");

    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    let after = loop {
        let body = ready().await;
        if body["data"]["sidecar"] == "failed" {
            break body;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "still not failed 3 s after the sidecar was killed: {body}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(after["degraded"], true, "{after}");
    assert!(after["data"]["detail"].is_string(), "{after}");

    // Dropping the supervisor inside the runtime would block; hand it to a
    // blocking thread.
    let supervisor = state.lock().unwrap().sidecar_process.take();
    tokio::task::spawn_blocking(move || drop(supervisor))
        .await
        .expect("join");
}

// ── v1.2.0 B2a stage 6: signing with no window to ask in ─────────────────────

/// Put the test server's installation into Standard network mode, with or
/// without a remembered answer about timestamps.
fn set_standard_mode(state: &Arc<Mutex<AppState>>, remembered: Option<bool>) {
    let db_path = std::path::PathBuf::from(&state.lock().unwrap().db_path);
    let mut config = serde_json::json!({ "mode": "standard" });
    if let Some(answer) = remembered {
        config["standard_mode_timestamp"] = Value::Bool(answer);
    }
    std::fs::write(
        db_path.parent().unwrap().join("network_mode.json"),
        config.to_string(),
    )
    .unwrap();
}

async fn sign(base_url: &str, auth: &str, timestamp: Option<&str>) -> reqwest::Response {
    let mut form = reqwest::multipart::Form::new()
        .part("file", png_part())
        .text("creator_name", "Test Creator")
        .text("made_with", "capture");
    if let Some(t) = timestamp {
        form = form.text("timestamp", t.to_string());
    }
    reqwest::Client::new()
        .post(format!("{base_url}/api/v1/protect/sign"))
        .header("Authorization", auth)
        .multipart(form)
        .send()
        .await
        .expect("request")
}

/// In Standard mode with nobody asked, a caller with no window can answer
/// for one request; it is not remembered. Every case here signs without a
/// timestamp or refuses, so none of them reaches the network.
#[tokio::test]
async fn test_sign_takes_a_timestamp_answer_only_when_nobody_has_chosen() {
    let (base_url, auth, state) = server_with_key().await;
    set_standard_mode(&state, None);

    let resp = sign(&base_url, &auth, None).await;
    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "TimestampChoiceRequired", "{body}");
    assert!(
        body["message"].as_str().unwrap().contains("timestamp=no"),
        "{body}"
    );

    let resp = sign(&base_url, &auth, Some("maybe")).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "InvalidParameter", "{body}");

    let resp = sign(&base_url, &auth, Some("no")).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.bytes().await.unwrap();
    assert!(bytes.starts_with(b"\x89PNG"), "a PNG comes back");
    assert!(
        bytes.windows(4).any(|w| w == b"c2pa"),
        "the PNG carries a C2PA manifest"
    );

    // Not remembered: the next request without the field is asked again.
    let resp = sign(&base_url, &auth, None).await;
    assert_eq!(resp.status(), StatusCode::CONFLICT);
}

/// A remembered choice is never overridden by the request.
#[tokio::test]
async fn test_sign_refuses_to_contradict_a_remembered_choice() {
    let (base_url, auth, state) = server_with_key().await;
    set_standard_mode(&state, Some(false));

    let resp = sign(&base_url, &auth, Some("yes")).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "InvalidParameter", "{body}");
    assert!(
        body["message"].as_str().unwrap().contains("without"),
        "{body}"
    );

    // Agreeing with it, or not mentioning it, signs.
    assert_eq!(
        sign(&base_url, &auth, Some("no")).await.status(),
        StatusCode::OK
    );
    assert_eq!(sign(&base_url, &auth, None).await.status(), StatusCode::OK);
}

// ── Test image helper ─────────────────────────────────────────────────────────

/// A valid 16×16 pixel PNG in raw bytes.
///
/// Generated via Python's `struct`/`zlib` with correct CRC values.
/// Hard-coded to avoid any filesystem dependency at test time.
/// 16×16 is large enough for perceptual hash algorithms (need at least 8×8).
fn minimal_png() -> Vec<u8> {
    // 16×16 RGB PNG (solid red): signature + IHDR + IDAT + IEND.
    vec![
        137, 80, 78, 71, 13, 10, 26, 10, // PNG signature
        0, 0, 0, 13, // IHDR length = 13
        73, 72, 68, 82, // "IHDR"
        0, 0, 0, 16, 0, 0, 0, 16, // width=16, height=16
        8, 2, 0, 0, 0, // 8-bit RGB, no interlace
        144, 145, 104, 54, // IHDR CRC
        0, 0, 0, 23, // IDAT length = 23
        73, 68, 65, 84, // "IDAT"
        120, 156, 99, 248, 207, 192, 64, 18, 34, 77, 245, 168, 134, 81, 13, 67, 74, 3, 0, 144, 249,
        255, 1, 249, 225, 250, 120, // IDAT CRC
        0, 0, 0, 0, // IEND length = 0
        73, 69, 78, 68, // "IEND"
        174, 66, 96, 130, // IEND CRC
    ]
}

/// v1.3.0: the signer must say how the content was made. Without it the
/// route refuses, rather than declaring a camera as it used to.
#[tokio::test]
async fn test_sign_requires_made_with() {
    let (base_url, auth, state) = server_with_key().await;
    set_standard_mode(&state, None);
    let form = reqwest::multipart::Form::new()
        .part("file", png_part())
        .text("creator_name", "Test Creator")
        .text("timestamp", "no");
    let resp = reqwest::Client::new()
        .post(format!("{base_url}/api/v1/protect/sign"))
        .header("Authorization", auth.clone())
        .multipart(form)
        .send()
        .await
        .expect("request");
    assert!(resp.status().is_client_error(), "{}", resp.status());
    let body = resp.text().await.unwrap();
    assert!(body.contains("made_with"), "{body}");

    let form = reqwest::multipart::Form::new()
        .part("file", png_part())
        .text("creator_name", "Test Creator")
        .text("timestamp", "no")
        .text("made_with", "camera_obscura");
    let resp = reqwest::Client::new()
        .post(format!("{base_url}/api/v1/protect/sign"))
        .header("Authorization", auth)
        .multipart(form)
        .send()
        .await
        .expect("request");
    assert!(resp.status().is_client_error(), "{}", resp.status());
}

/// W48-17: `remove_location` takes yes or no, and signing with yes works.
/// What it removes is tested in `c2pa` and `sign_privacy`.
#[tokio::test]
async fn test_sign_remove_location_field() {
    let (base_url, auth, state) = server_with_key().await;
    set_standard_mode(&state, None);
    let send = |value: &'static str| {
        let form = reqwest::multipart::Form::new()
            .part("file", png_part())
            .text("creator_name", "Test Creator")
            .text("timestamp", "no")
            .text("made_with", "capture")
            .text("remove_location", value);
        reqwest::Client::new()
            .post(format!("{base_url}/api/v1/protect/sign"))
            .header("Authorization", auth.clone())
            .multipart(form)
            .send()
    };
    let resp = send("maybe").await.expect("request");
    assert!(resp.status().is_client_error(), "{}", resp.status());
    assert!(resp.text().await.unwrap().contains("remove_location"));
    let resp = send("yes").await.expect("request");
    assert!(resp.status().is_success(), "{}", resp.status());
}

// ── B5: PDFs are read, never signed; other documents are refused ────────────

/// A one-page PDF, built with lopdf.
fn tiny_pdf_bytes() -> Vec<u8> {
    use lopdf::{dictionary, Document, Object, Stream};
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let content_id = doc.add_object(Stream::new(dictionary! {}, b"BT ET".to_vec()));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Contents" => content_id,
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog_id);
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("save PDF");
    out
}

/// The first ZIP entry of a DOCX: enough for magic-byte detection to call
/// it a Word document.
fn docx_bytes() -> Vec<u8> {
    let name = b"word/document.xml";
    let body = b"<w:document/>";
    let mut v = b"PK\x03\x04".to_vec();
    v.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0]); // version, flags, method, time, date
    v.extend([0u8; 4]); // crc (not checked by detection)
    v.extend((body.len() as u32).to_le_bytes());
    v.extend((body.len() as u32).to_le_bytes());
    v.extend((name.len() as u16).to_le_bytes());
    v.extend(0u16.to_le_bytes());
    v.extend(name);
    v.extend(body);
    v
}

#[tokio::test]
async fn test_sign_refuses_a_pdf_as_unsupported_format() {
    let (base_url, auth, _) = server_with_key().await;
    let form = reqwest::multipart::Form::new()
        .part(
            "file",
            reqwest::multipart::Part::bytes(tiny_pdf_bytes()).file_name("report.pdf"),
        )
        .text("creator_name", "Test Creator")
        .text("made_with", "capture")
        .text("timestamp", "no");
    let resp = reqwest::Client::new()
        .post(format!("{base_url}/api/v1/protect/sign"))
        .header("Authorization", auth)
        .multipart(form)
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "UnsupportedFormat", "{body}");
    assert_eq!(
        body["message"], "Jura Trace does not sign or watermark PDF files.",
        "{body}"
    );
}

/// v1.3.0: the route signs JPEG, PNG, TIFF and WebP and refuses the rest,
/// HEIC and MP4 included. The bytes are the headers that
/// `c2pa::tests::signing_guard_refuses_heic_and_mp4_read_as_such` shows are
/// read as HEIF and MP4.
#[tokio::test]
async fn test_sign_refuses_heic_and_mp4() {
    let (base_url, auth, _) = server_with_key().await;
    let mut heic = vec![0, 0, 0, 0x18];
    heic.extend(b"ftypheic\0\0\0\0mif1heic");
    let mut mp4 = vec![0, 0, 0, 0x18];
    mp4.extend(b"ftypisom\0\0\x02\0isomiso2");
    for (name, bytes) in [("photo.heic", heic), ("clip.mp4", mp4)] {
        let form = reqwest::multipart::Form::new()
            .part(
                "file",
                reqwest::multipart::Part::bytes(bytes).file_name(name),
            )
            .text("creator_name", "Test Creator")
            .text("made_with", "capture")
            .text("timestamp", "no");
        let resp = reqwest::Client::new()
            .post(format!("{base_url}/api/v1/protect/sign"))
            .header("Authorization", &auth)
            .multipart(form)
            .send()
            .await
            .expect("request");
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY, "{name}");
        let body: Value = resp.json().await.expect("json");
        assert_eq!(body["code"], "UnsupportedFormat", "{name}: {body}");
        assert_eq!(
            body["message"], "Jura Trace signs JPEG, PNG, TIFF and WebP images only.",
            "{name}: {body}"
        );
    }
}

#[tokio::test]
async fn test_verify_refuses_docx_but_reads_a_pdf() {
    let (base_url, auth, _) = server_with_key().await;
    let client = reqwest::Client::new();

    let resp = client
        .post(format!("{base_url}/api/v1/verify?mode=quick"))
        .header("Authorization", &auth)
        .multipart(reqwest::multipart::Form::new().part(
            "file",
            reqwest::multipart::Part::bytes(docx_bytes()).file_name("letter.docx"),
        ))
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body: Value = resp.json().await.expect("json");
    assert_eq!(body["code"], "UnsupportedFormat", "{body}");
    assert!(
        body["message"]
            .as_str()
            .unwrap_or("")
            .contains("wordprocessingml"),
        "refused as a Word document, not as unknown bytes: {body}"
    );

    let resp = client
        .post(format!("{base_url}/api/v1/verify?mode=quick"))
        .header("Authorization", &auth)
        .multipart(reqwest::multipart::Form::new().part(
            "file",
            reqwest::multipart::Part::bytes(tiny_pdf_bytes()).file_name("report.pdf"),
        ))
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.expect("json");
    let data = &body["data"];
    assert_eq!(data["contentType"], "document", "{body}");
    assert_eq!(data["verdict"]["ceilingApplied"], "documentMode", "{body}");
    assert_eq!(data["verdict"]["band"], "inconclusive", "{body}");
    assert!(data["pdfProvenance"].is_object(), "{body}");
    assert!(data["c2paManifest"].is_null(), "{body}");
}

// ── Browser guard and keyless local access (v1.3.0, W48-17) ─────────────────

use jura_trace_lib::api::local::LocalAccess;

/// Start a server with the given access settings. Returns its base URL.
async fn start_server_with(state: Arc<Mutex<AppState>>, access: LocalAccess) -> String {
    let (listener, port) = bind_random_port();
    listener.set_nonblocking(true).expect("set nonblocking");
    let tokio_listener = tokio::net::TcpListener::from_std(listener).expect("tokio listener");
    api::routes::init_start_time();
    let router = api::build_router_with(state, access);
    tokio::spawn(async move {
        axum::serve(tokio_listener, router)
            .await
            .expect("server error");
    });
    let base_url = format!("http://127.0.0.1:{port}");
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        match reqwest::get(format!("{base_url}/api/v1/ready")).await {
            Ok(r) if r.status().is_success() => break,
            _ if std::time::Instant::now() >= deadline => panic!("test server did not start"),
            _ => tokio::time::sleep(Duration::from_millis(5)).await,
        }
    }
    base_url
}

/// Store a new test key in the temp database; returns the header value.
async fn add_test_key(state: Arc<Mutex<AppState>>) -> String {
    tokio::task::spawn_blocking(move || {
        let (key, hash) = api::auth::new_key();
        state
            .lock()
            .unwrap()
            .db
            .create_api_key(&uuid_like(), "test", &hash, 100)
            .expect("store test key");
        format!("Bearer {key}")
    })
    .await
    .unwrap()
}

fn uuid_like() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!(
        "00000000-0000-4000-8000-{:012}",
        N.fetch_add(1, Ordering::Relaxed)
    )
}

fn history_rows(state: &Arc<Mutex<AppState>>) -> usize {
    state
        .lock()
        .unwrap()
        .db
        .get_verification_history(100, 0)
        .unwrap()
        .len()
}

fn verify_form() -> reqwest::multipart::Form {
    reqwest::multipart::Form::new()
        .text("mode", "quick")
        .part("file", png_part())
}

#[tokio::test]
async fn test_foreign_host_is_refused_even_with_keyless_on() {
    let state = build_test_state_async().await;
    let base = start_server_with(state, LocalAccess::new(true, vec![])).await;
    let resp = reqwest::Client::new()
        .post(format!("{base}/api/v1/verify"))
        .header("Host", "rebound.attacker.example:8300")
        .header("X-Jura-Client", "test")
        .multipart(verify_form())
        .send()
        .await
        .expect("request");
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "HostNotAllowed");
}

#[tokio::test]
async fn test_requests_with_a_web_origin_are_refused() {
    let state = build_test_state_async().await;
    let auth = add_test_key(state.clone()).await;
    let base = start_server_with(state, LocalAccess::default()).await;
    let port = base.rsplit(':').next().unwrap().to_string();
    let client = reqwest::Client::new();

    // A foreign origin, a local origin on another port (a dev server), and
    // the `null` origin of a sandboxed frame or file:// page: refused, with a
    // key or without, preflight included.
    for origin in [
        "https://attacker.example",
        "http://localhost:1420",
        "http://127.0.0.1:1420",
        "null",
    ] {
        let resp = client
            .get(format!("{base}/api/v1/health"))
            .header("Origin", origin)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{origin}");
        let body: Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "OriginNotAllowed", "{origin}");

        let resp = client
            .post(format!("{base}/api/v1/verify"))
            .header("Origin", origin)
            .header("Authorization", &auth)
            .multipart(verify_form())
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{origin} with a key");

        let resp = client
            .request(reqwest::Method::OPTIONS, format!("{base}/api/v1/verify"))
            .header("Origin", origin)
            .header("Access-Control-Request-Method", "POST")
            .header("Access-Control-Request-Headers", "authorization")
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{origin} preflight");
        assert!(resp.headers().get("access-control-allow-origin").is_none());
    }

    // Sec-Fetch-Site from another site, with no Origin: refused.
    for site in ["cross-site", "same-site"] {
        let resp = client
            .get(format!("{base}/api/v1/health"))
            .header("Sec-Fetch-Site", site)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{site}");
        let body: Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "CrossSiteRequest", "{site}");
    }

    // The Swagger UI this server serves: same origin, and an address typed
    // into the browser. Both still work.
    let resp = client
        .get(format!("{base}/api/v1/health"))
        .header("Origin", format!("http://127.0.0.1:{port}"))
        .header("Sec-Fetch-Site", "same-origin")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let resp = client
        .get(format!("{base}/swagger-ui/"))
        .header("Sec-Fetch-Site", "none")
        .header("Sec-Fetch-Mode", "navigate")
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // A program sends neither header and is unaffected.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Authorization", &auth)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_an_allowed_origin_needs_a_key_and_gets_cors() {
    let state = build_test_state_async().await;
    let auth = add_test_key(state.clone()).await;
    let base = start_server_with(
        state,
        LocalAccess::new(true, vec!["https://tool.example".to_string()]),
    )
    .await;
    let client = reqwest::Client::new();

    let resp = client
        .request(reqwest::Method::OPTIONS, format!("{base}/api/v1/verify"))
        .header("Origin", "https://tool.example")
        .header("Access-Control-Request-Method", "POST")
        .header("Access-Control-Request-Headers", "authorization")
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success(), "{}", resp.status());
    assert_eq!(
        resp.headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("https://tool.example")
    );

    // From a browser, even an allowed one, keyless access never applies.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Origin", "https://tool.example")
        .header("Sec-Fetch-Site", "cross-site")
        .header("X-Jura-Client", "page")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Origin", "https://tool.example")
        .header("Sec-Fetch-Site", "cross-site")
        .header("Authorization", &auth)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

/// What a web page's hidden form sends to the API: a multipart or text/plain
/// POST with no custom header. Refused whatever the keyless setting, and
/// even from an old browser that sends neither Origin nor Sec-Fetch-*.
#[tokio::test]
async fn test_a_form_post_from_a_web_page_is_refused() {
    let state = build_test_state_async().await;
    let base = start_server_with(state.clone(), LocalAccess::new(true, vec![])).await;
    let client = reqwest::Client::new();

    // A current browser.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Origin", "https://attacker.example")
        .header("Sec-Fetch-Site", "cross-site")
        .header("Sec-Fetch-Mode", "navigate")
        .header("Sec-Fetch-Dest", "iframe")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // `fetch(..., {mode: "no-cors"})` from a browser that leaves out Origin.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Sec-Fetch-Site", "cross-site")
        .header("Sec-Fetch-Mode", "no-cors")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // An old browser: no Origin, no Sec-Fetch-*, but no custom header
    // either, because a page cannot add one without a preflight.
    for (ctype, body) in [
        ("text/plain", "file=x".to_string()),
        ("application/x-www-form-urlencoded", "file=x".to_string()),
    ] {
        let resp = client
            .post(format!("{base}/api/v1/verify"))
            .header("Content-Type", ctype)
            .body(body)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{ctype}");
        let b: Value = resp.json().await.unwrap();
        assert_eq!(b["code"], "ClientHeaderRequired", "{ctype}");
    }
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    assert_eq!(history_rows(&state), 0);
}

#[tokio::test]
async fn test_keyless_off_means_401_without_a_key() {
    let state = build_test_state_async().await;
    let base = start_server_with(state, LocalAccess::default()).await;
    let client = reqwest::Client::new();

    let health: Value = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["keylessLocal"], false, "{health}");
    let ready: Value = client
        .get(format!("{base}/api/v1/ready"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ready["data"]["keylessLocal"], false, "{ready}");

    for path in ["/api/v1/verify", "/api/v1/verify/batch"] {
        let field = if path.ends_with("batch") {
            "files"
        } else {
            "file"
        };
        let resp = client
            .post(format!("{base}{path}"))
            .header("X-Jura-Client", "test")
            .multipart(reqwest::multipart::Form::new().part(field, png_part()))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[tokio::test]
async fn test_keyless_on_allows_checks_and_nothing_else() {
    let state = build_test_state_async().await;
    let access = LocalAccess::new(true, vec![]);
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();

    let health: Value = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["keylessLocal"], true, "{health}");

    // Checking a file and a batch: allowed, and not saved to History.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("X-Jura-Client", "test")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.unwrap();
    assert!(body["data"]["overallTrust"].is_number(), "{body}");
    assert!(resp_has_no_rate_limit_gap(&base).await);
    let resp = client
        .post(format!("{base}/api/v1/verify/batch?mode=quick"))
        .header("X-Jura-Client", "test")
        .multipart(reqwest::multipart::Form::new().part("files", png_part()))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(history_rows(&state), 0, "a keyless check was saved");

    // Node's built-in fetch adds Sec-Fetch-Mode: cors from a script; that
    // alone does not make it a browser.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("X-Jura-Client", "node-script")
        .header("Sec-Fetch-Mode", "cors")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Asking to save it is refused.
    let resp = client
        .post(format!("{base}/api/v1/verify?record=history"))
        .header("X-Jura-Client", "test")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let b: Value = resp.json().await.unwrap();
    assert_eq!(b["code"], "KeyRequired");

    // Everything else still needs a key.
    let tiny = || reqwest::multipart::Form::new().part("file", png_part());
    let cases: Vec<(reqwest::Method, &str, Option<reqwest::multipart::Form>)> = vec![
        (
            reqwest::Method::POST,
            "/api/v1/protect/sign",
            Some(
                tiny()
                    .text("creator_name", "x")
                    .text("made_with", "capture"),
            ),
        ),
        (
            reqwest::Method::POST,
            "/api/v1/protect/fingerprint",
            Some(tiny()),
        ),
        (reqwest::Method::POST, "/api/v1/auth/keys", None),
        (reqwest::Method::GET, "/api/v1/auth/keys", None),
        (
            reqwest::Method::DELETE,
            "/api/v1/auth/keys/00000000-0000-4000-8000-000000000000",
            None,
        ),
        (reqwest::Method::GET, "/api/v1/stats", None),
    ];
    for (method, path, form) in cases {
        let mut req = client
            .request(method.clone(), format!("{base}{path}"))
            .header("X-Jura-Client", "test");
        req = match form {
            Some(f) => req.multipart(f),
            None if method == reqwest::Method::POST => {
                req.json(&serde_json::json!({ "name": "sneaky" }))
            }
            None => req,
        };
        let resp = req.send().await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "{method} {path}");
    }
    let resp = client
        .post(format!("{base}/api/v1/verify/url"))
        .header("X-Jura-Client", "test")
        .json(&serde_json::json!({ "url": "https://example.com/a.jpg" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED, "verify/url");

    // A wrong key is not treated as no key.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("X-Jura-Client", "test")
        .header("Authorization", "Bearer jt_wrong")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // A key keeps full access.
    let auth = add_test_key(state.clone()).await;
    let resp = client
        .post(format!("{base}/api/v1/auth/keys"))
        .header("Authorization", &auth)
        .json(&serde_json::json!({ "name": "made with a key" }))
        .send()
        .await
        .unwrap();
    assert!(resp.status().is_success(), "{}", resp.status());

    // Turning it off applies to the next request.
    access.set_keyless(false);
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("X-Jura-Client", "test")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

/// Keyless requests share one rate-limit bucket, so they carry the headers.
async fn resp_has_no_rate_limit_gap(base: &str) -> bool {
    let resp = reqwest::Client::new()
        .post(format!("{base}/api/v1/verify"))
        .header("X-Jura-Client", "test")
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    resp.status() == StatusCode::OK && resp.headers().contains_key("x-ratelimit-limit")
}

// ── Key scope (v1.3.1, W48-17 WS-10a) ────────────────────────────────────────
//
// A key with the `check` scope may check files and nothing else: POST
// /api/v1/verify and /api/v1/verify/batch (and /api/v1/ready and
// /api/v1/health, which need no key at all). Every other route answers 403
// `OutOfScope` before its handler runs. Existing keys keep `full` scope.

use jura_trace_lib::db::KeyScope;

/// Store a key with `scope` and return the header value and its key id.
async fn add_scoped_key(state: Arc<Mutex<AppState>>, scope: KeyScope) -> (String, String) {
    tokio::task::spawn_blocking(move || {
        let (key, hash) = api::auth::new_key();
        let id = uuid_like();
        state
            .lock()
            .unwrap()
            .db
            .create_api_key_scoped(&id, "scoped", &hash, 100, scope)
            .expect("store scoped key");
        (format!("Bearer {key}"), id)
    })
    .await
    .unwrap()
}

fn key_count(state: &Arc<Mutex<AppState>>) -> usize {
    state.lock().unwrap().db.list_api_keys().unwrap().len()
}

fn key_revoked(state: &Arc<Mutex<AppState>>, id: &str) -> bool {
    state
        .lock()
        .unwrap()
        .db
        .list_api_keys()
        .unwrap()
        .into_iter()
        .find(|k| k.key_id == id)
        .expect("key row")
        .revoked
}

/// The routes a `check` key may use. Anything not here is refused.
const CHECK_ROUTES: [(&str, &str); 2] =
    [("POST", "/api/v1/verify"), ("POST", "/api/v1/verify/batch")];

/// Routes that need no key at all, so scope never applies.
const OPEN_ROUTES: [(&str, &str); 2] = [("GET", "/api/v1/health"), ("GET", "/api/v1/ready")];

/// Every documented method and path this build serves, from its own
/// OpenAPI document, with path parameters filled in.
async fn documented_routes(base: &str, target_key_id: &str) -> Vec<(reqwest::Method, String)> {
    let spec: Value = reqwest::get(format!("{base}/openapi.json"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let mut out = Vec::new();
    for (path, item) in spec["paths"].as_object().expect("paths") {
        for method in item.as_object().unwrap().keys() {
            let m: reqwest::Method = method.to_uppercase().parse().unwrap();
            out.push((m, path.replace("{key_id}", target_key_id)));
        }
    }
    // Eleven without the `watermark` feature, twelve with it.
    assert!(out.len() >= 11, "only {} routes documented", out.len());
    out
}

/// A body the route's handler would act on, so a refusal is not just a
/// parse error: a real image for file routes, a key name for key creation,
/// a local address (refused without a fetch) for the URL route.
fn request_for(
    client: &reqwest::Client,
    base: &str,
    method: &reqwest::Method,
    path: &str,
    auth: &str,
) -> reqwest::RequestBuilder {
    let req = client
        .request(method.clone(), format!("{base}{path}"))
        .header("Authorization", auth);
    if *method != reqwest::Method::POST {
        return req;
    }
    match path {
        "/api/v1/auth/keys" => req.json(&serde_json::json!({ "name": "made by a check key" })),
        "/api/v1/verify/url" => req.json(&serde_json::json!({ "url": "http://127.0.0.1/a.png" })),
        "/api/v1/verify/batch" => req.multipart(
            reqwest::multipart::Form::new()
                .text("mode", "quick")
                .part("files", png_part()),
        ),
        "/api/v1/protect/sign" => req.multipart(
            reqwest::multipart::Form::new()
                .part("file", png_part())
                .text("creator_name", "x")
                .text("made_with", "capture")
                .text("timestamp", "no"),
        ),
        _ => req.multipart(
            reqwest::multipart::Form::new()
                .text("mode", "quick")
                .part("file", png_part()),
        ),
    }
}

/// The security boundary: a `check` key is refused 403 `OutOfScope` on every
/// documented route outside its two, and the refused request changes
/// nothing (no key made, no key revoked, nothing saved).
#[tokio::test]
async fn test_check_key_is_refused_on_every_other_route() {
    let state = build_test_state_async().await;
    let (check, _) = add_scoped_key(state.clone(), KeyScope::Check).await;
    let (_, target) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let (listener, _) = bind_random_port();
    let base = start_test_server(state.clone(), listener).await;
    let client = reqwest::Client::new();

    let keys_before = key_count(&state);
    let mut refused = 0;
    for (method, path) in documented_routes(&base, &target).await {
        let allowed = CHECK_ROUTES
            .iter()
            .chain(OPEN_ROUTES.iter())
            .any(|(m, p)| *m == method.as_str() && *p == path);
        if allowed {
            continue;
        }
        let resp = request_for(&client, &base, &method, &path, &check)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{method} {path}");
        let body: Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "OutOfScope", "{method} {path}: {body}");
        refused += 1;
    }
    // Signing, fingerprint, URL, stats and the three key routes at least.
    assert!(refused >= 7, "only {refused} routes were tried");
    assert_eq!(key_count(&state), keys_before, "a check key made a key");
    assert!(!key_revoked(&state, &target), "a check key revoked a key");
    assert_eq!(history_rows(&state), 0, "a refused request was saved");

    // The scope is an allow list, not a block list: another method on an
    // allowed path is refused too.
    let resp = client
        .get(format!("{base}/api/v1/verify"))
        .header("Authorization", &check)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN, "GET /api/v1/verify");
    // A path with no route never reaches a handler: 404 as for any key
    // (axum answers it outside the key check), or 403 where a route exists
    // only with a feature (`watermark`).
    for path in [
        "/api/v1/verify/",
        "/api/v1/verify/batch/x",
        "/api/v1/protect/watermark/embed",
        "/api/v1/no-such-route",
    ] {
        let resp = client
            .post(format!("{base}{path}"))
            .header("Authorization", &check)
            .multipart(verify_form())
            .send()
            .await
            .unwrap();
        let status = resp.status();
        assert!(
            status == StatusCode::FORBIDDEN || status == StatusCode::NOT_FOUND,
            "POST {path}: {status}"
        );
    }
    assert_eq!(history_rows(&state), 0, "a refused request was saved");
}

/// A `check` key reaches its own routes: the handler runs (an empty form
/// gets the handler's own `MissingField`) and a real image is checked.
#[tokio::test]
async fn test_check_key_can_check_files() {
    let state = build_test_state_async().await;
    let (check, _) = add_scoped_key(state.clone(), KeyScope::Check).await;
    let (listener, _) = bind_random_port();
    let base = start_test_server(state.clone(), listener).await;
    let client = reqwest::Client::new();

    for path in ["/api/v1/verify", "/api/v1/verify/batch"] {
        let resp = client
            .post(format!("{base}{path}"))
            .header("Authorization", &check)
            .multipart(reqwest::multipart::Form::new().text("mode", "quick"))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "{path}");
        let body: Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "MissingField", "{path}: {body}");
    }

    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Authorization", &check)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.unwrap();
    assert!(body["data"]["overallTrust"].is_number(), "{body}");
    // Rate limiting still applies to a check key.
    assert!(resp_is_rate_limited_ok(&client, &base, &check).await);

    let resp = client
        .post(format!("{base}/api/v1/verify/batch?mode=quick"))
        .header("Authorization", &check)
        .multipart(reqwest::multipart::Form::new().part("files", png_part()))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    for path in ["/api/v1/ready", "/api/v1/health"] {
        let resp = client
            .get(format!("{base}{path}"))
            .header("Authorization", &check)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{path}");
    }
}

async fn resp_is_rate_limited_ok(client: &reqwest::Client, base: &str, auth: &str) -> bool {
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Authorization", auth)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    resp.status() == StatusCode::OK && resp.headers().contains_key("x-ratelimit-limit")
}

/// A full key is never refused for scope, on any documented route.
#[tokio::test]
async fn test_full_key_is_never_out_of_scope() {
    let state = build_test_state_async().await;
    let (full, _) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let (_, target) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let (listener, _) = bind_random_port();
    let base = start_test_server(state.clone(), listener).await;
    let client = reqwest::Client::new();

    for (method, path) in documented_routes(&base, &target).await {
        let resp = request_for(&client, &base, &method, &path, &full)
            .send()
            .await
            .unwrap();
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        assert_ne!(body["code"], "OutOfScope", "{method} {path}: {body}");
        assert!(
            status != StatusCode::FORBIDDEN && status != StatusCode::UNAUTHORIZED,
            "{method} {path}: {status} {body}"
        );
    }
}

/// A key whose stored scope this build does not know (a newer version may
/// add one) is refused everywhere, never treated as full.
#[tokio::test]
async fn test_unrecognised_scope_is_refused_everywhere() {
    let state = build_test_state_async().await;
    let (key, id) = add_scoped_key(state.clone(), KeyScope::Check).await;
    {
        let s = state.clone();
        let id = id.clone();
        tokio::task::spawn_blocking(move || {
            // As a newer version might write it: straight into the table.
            let path = s.lock().unwrap().db_path.clone();
            let conn = rusqlite::Connection::open(path).unwrap();
            let n = conn
                .execute(
                    "UPDATE api_keys SET scope = 'admin' WHERE key_id = ?1",
                    [&id],
                )
                .unwrap();
            assert_eq!(n, 1);
        })
        .await
        .unwrap();
    }
    let (listener, _) = bind_random_port();
    let base = start_test_server(state.clone(), listener).await;
    let client = reqwest::Client::new();

    for (method, path) in [
        (reqwest::Method::POST, "/api/v1/verify"),
        (reqwest::Method::POST, "/api/v1/verify/batch"),
        (reqwest::Method::GET, "/api/v1/stats"),
        (reqwest::Method::GET, "/api/v1/auth/keys"),
    ] {
        let resp = request_for(&client, &base, &method, path, &key)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{method} {path}");
        let body: Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "OutOfScope", "{method} {path}: {body}");
    }
}

/// `POST /api/v1/auth/keys` takes an optional `scope`: left out it is
/// `full`, `check` makes a check key, anything else is refused. The list
/// shows each key's scope.
#[tokio::test]
async fn test_create_key_with_scope_and_list_it() {
    let (base, auth, state) = server_with_key().await;
    let client = reqwest::Client::new();
    let create = |body: Value| {
        client
            .post(format!("{base}/api/v1/auth/keys"))
            .header("Authorization", &auth)
            .json(&body)
            .send()
    };

    let resp = create(serde_json::json!({ "name": "no scope" }))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["data"]["scope"], "full", "{body}");

    let resp = create(serde_json::json!({ "name": "browser", "scope": "check" }))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["data"]["scope"], "check", "{body}");
    let check = format!("Bearer {}", body["data"]["key"].as_str().unwrap());
    let check_id = body["data"]["keyId"].as_str().unwrap().to_string();

    // The new key really is a check key.
    let resp = client
        .get(format!("{base}/api/v1/stats"))
        .header("Authorization", &check)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    let before = key_count(&state);
    for bad in ["admin", "Check", "", " check", "full,check"] {
        let resp = create(serde_json::json!({ "name": "bad", "scope": bad }))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "{bad:?}");
        let body: Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "InvalidParameter", "{bad:?}: {body}");
    }
    assert_eq!(key_count(&state), before, "a refused scope made a key");

    let resp = client
        .get(format!("{base}/api/v1/auth/keys"))
        .header("Authorization", &auth)
        .send()
        .await
        .unwrap();
    let body: Value = resp.json().await.unwrap();
    let keys = body["data"].as_array().unwrap();
    for k in keys {
        let want = if k["keyId"] == check_id.as_str() {
            "check"
        } else {
            "full"
        };
        assert_eq!(k["scope"], want, "{k}");
    }

    // Revoking a check key works as for any key, and the refusal says so.
    let resp = client
        .delete(format!("{base}/api/v1/auth/keys/{check_id}"))
        .header("Authorization", &auth)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Authorization", &check)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["reason"], "revoked_key", "{body}");
}

// ── Paired origins (v1.3.1 WS-10b, W48-17) ──────────────────────────────────
//
// A browser extension's origin (`moz-extension://`, `chrome-extension://`)
// is accepted only with the check key bound to that origin, and only on
// POST /verify, POST /verify/batch and GET /ready. Everything else from an
// extension origin is 403 `OriginNotAllowed`, before any handler runs.
//
// The Origin and Sec-Fetch-Site an extension background really sends are
// not yet captured from real browsers; these tests follow the discovery
// note's assumption (an Origin of the extension's own scheme and ID).

const FX_ORIGIN: &str = "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90";
const CR_ORIGIN: &str = "chrome-extension://abcdefghijklmnopabcdefghijklmnop";

/// Store a paired check key bound to `origin`; returns the header and id.
async fn add_paired_key(state: Arc<Mutex<AppState>>, origin: &'static str) -> (String, String) {
    tokio::task::spawn_blocking(move || {
        let (key, hash) = api::auth::new_key();
        let id = uuid_like();
        state
            .lock()
            .unwrap()
            .db
            .create_paired_api_key(&id, "paired test", &hash, 100, origin)
            .expect("store paired key");
        (format!("Bearer {key}"), id)
    })
    .await
    .unwrap()
}

/// Every route an extension origin must be refused on when the key is not
/// its own: the documented routes plus the ones outside the key check.
async fn every_route(base: &str, target_key_id: &str) -> Vec<(reqwest::Method, String)> {
    let mut routes = documented_routes(base, target_key_id).await;
    for (m, p) in [
        ("GET", "/api/v1/health"),
        ("GET", "/api/v1/ready"),
        ("GET", "/openapi.json"),
        ("GET", "/swagger-ui/"),
        ("GET", "/api/v1/no-such-route"),
        // The pairing route, with no code live (v1.3.1 WS-10c).
        ("POST", "/api/v1/pair"),
        ("GET", "/api/v1/pair"),
        ("OPTIONS", "/api/v1/verify"),
        ("OPTIONS", "/api/v1/verify/batch"),
        ("GET", "/api/v1/verify"),
    ] {
        let m: reqwest::Method = m.parse().unwrap();
        if !routes.iter().any(|(rm, rp)| *rm == m && rp == p) {
            routes.push((m, p.to_string()));
        }
    }
    routes
}

fn ext_request(
    client: &reqwest::Client,
    base: &str,
    method: &reqwest::Method,
    path: &str,
    auth: Option<&str>,
    origin: &str,
) -> reqwest::RequestBuilder {
    let req = match auth {
        Some(a) => request_for(client, base, method, path, a),
        None if *method == reqwest::Method::POST => client
            .post(format!("{base}{path}"))
            .header("X-Jura-Client", "test")
            .multipart(verify_form()),
        None => client.request(method.clone(), format!("{base}{path}")),
    };
    req.header("Origin", origin)
}

/// Refused by the web-origin rule (v1.3.0).
async fn assert_origin_refused(resp: reqwest::Response, what: &str) {
    assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{what}");
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    assert_eq!(body["code"], "OriginNotAllowed", "{what}: {body}");
    assert!(
        !body["message"].as_str().unwrap_or("").contains("extension"),
        "{what}: {body}"
    );
}

/// Refused by the paired-origin rule (v1.3.1), not by the web-origin rule
/// it would otherwise fall through to: the message names the extension.
async fn assert_extension_refused(resp: reqwest::Response, what: &str) {
    assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{what}");
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    assert_eq!(body["code"], "OriginNotAllowed", "{what}: {body}");
    assert!(
        body["message"]
            .as_str()
            .unwrap_or("")
            .starts_with("This browser extension is not paired"),
        "{what}: {body}"
    );
}

/// The security boundary: an extension origin with no key, an unknown key,
/// a full key, an unbound check key, a key bound to another extension or a
/// revoked bound key is refused on every route, keyless access on or off,
/// and the refused request changes nothing.
#[tokio::test]
async fn test_extension_origin_is_refused_without_its_own_bound_key() {
    let state = build_test_state_async().await;
    let (full, target) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let (unbound, _) = add_scoped_key(state.clone(), KeyScope::Check).await;
    let (other, _) = add_paired_key(state.clone(), CR_ORIGIN).await;
    let (revoked, revoked_id) = add_paired_key(state.clone(), FX_ORIGIN).await;
    state
        .lock()
        .unwrap()
        .db
        .revoke_api_key(&revoked_id)
        .unwrap();
    let unknown = format!("Bearer jt_{}", "ab".repeat(32));
    let client = reqwest::Client::new();

    for keyless in [false, true] {
        let base = start_server_with(state.clone(), LocalAccess::new(keyless, vec![])).await;
        let keys_before = key_count(&state);
        let callers: [(&str, Option<&str>); 6] = [
            ("no key", None),
            ("unknown key", Some(&unknown)),
            ("full key", Some(&full)),
            ("unbound check key", Some(&unbound)),
            ("key bound to another extension", Some(&other)),
            ("revoked bound key", Some(&revoked)),
        ];
        let mut refused = 0;
        for (who, auth) in callers {
            for (method, path) in every_route(&base, &target).await {
                let resp = ext_request(&client, &base, &method, &path, auth, FX_ORIGIN)
                    .send()
                    .await
                    .unwrap();
                assert_extension_refused(
                    resp,
                    &format!("{who}, {method} {path}, keyless {keyless}"),
                )
                .await;
                refused += 1;
            }
        }
        assert!(refused >= 6 * 17, "only {refused} requests tried");
        assert_eq!(
            key_count(&state),
            keys_before,
            "a refused request made a key"
        );
        assert!(
            !key_revoked(&state, &target),
            "a refused request revoked a key"
        );
        assert_eq!(history_rows(&state), 0, "a refused request was saved");
    }
}

/// With its own bound key, an extension origin still reaches only
/// POST /verify, POST /verify/batch and GET /ready.
#[tokio::test]
async fn test_bound_key_with_its_origin_reaches_only_the_checking_routes() {
    let state = build_test_state_async().await;
    let (_, target) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let (paired, _) = add_paired_key(state.clone(), FX_ORIGIN).await;
    let base = start_server_with(state.clone(), LocalAccess::default()).await;
    let client = reqwest::Client::new();
    let allowed = [
        ("POST", "/api/v1/verify"),
        ("POST", "/api/v1/verify/batch"),
        ("GET", "/api/v1/ready"),
    ];
    let mut refused = 0;
    for (method, path) in every_route(&base, &target).await {
        if allowed
            .iter()
            .any(|(m, p)| method.as_str() == *m && path == *p)
        {
            continue;
        }
        let resp = ext_request(&client, &base, &method, &path, Some(&paired), FX_ORIGIN)
            .send()
            .await
            .unwrap();
        assert_extension_refused(resp, &format!("{method} {path}")).await;
        refused += 1;
    }
    assert!(refused >= 14, "only {refused} routes tried");
    assert_eq!(history_rows(&state), 0);
}

/// Origins that are close to the bound one but not equal to it.
#[tokio::test]
async fn test_near_miss_extension_origins_are_refused() {
    let state = build_test_state_async().await;
    let (paired, _) = add_paired_key(state.clone(), FX_ORIGIN).await;
    let base = start_server_with(state.clone(), LocalAccess::default()).await;
    let client = reqwest::Client::new();
    let near = [
        "chrome-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90",
        "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a9",
        "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a900",
        "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90:8300",
        "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90/",
        "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90/popup.html",
        "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90.attacker.example",
        "moz-extension://user@0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90",
        "moz-extension://",
        "moz-extension:0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90",
        "safari-web-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90",
        "http://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90",
    ];
    for origin in near {
        let by_extension_rule =
            origin.starts_with("moz-extension://") || origin.starts_with("chrome-extension://");
        let resp = ext_request(
            &client,
            &base,
            &reqwest::Method::POST,
            "/api/v1/verify",
            Some(&paired),
            origin,
        )
        .send()
        .await
        .unwrap();
        if by_extension_rule {
            assert_extension_refused(resp, origin).await;
        } else {
            assert_origin_refused(resp, origin).await;
        }
    }
    assert_eq!(history_rows(&state), 0);
}

/// A bound key does not open the door for a web page: web origins, `null`
/// and cross-site requests are refused exactly as before.
#[tokio::test]
async fn test_bound_key_does_not_let_a_web_page_in() {
    let state = build_test_state_async().await;
    let (paired, _) = add_paired_key(state.clone(), FX_ORIGIN).await;
    let base = start_server_with(state.clone(), LocalAccess::default()).await;
    let client = reqwest::Client::new();
    for origin in ["https://attacker.example", "http://127.0.0.1:1420", "null"] {
        let resp = ext_request(
            &client,
            &base,
            &reqwest::Method::POST,
            "/api/v1/verify",
            Some(&paired),
            origin,
        )
        .send()
        .await
        .unwrap();
        assert_origin_refused(resp, origin).await;
    }
    let resp = request_for(
        &client,
        &base,
        &reqwest::Method::POST,
        "/api/v1/verify",
        &paired,
    )
    .header("Sec-Fetch-Site", "cross-site")
    .send()
    .await
    .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "CrossSiteRequest", "{body}");
    assert_eq!(history_rows(&state), 0);
}

/// A full key given a bound origin by hand reads as unrecognised: refused
/// with its origin and without.
#[tokio::test]
async fn test_hand_edited_bound_full_key_is_refused() {
    let state = build_test_state_async().await;
    let (full, full_id) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let path = state.lock().unwrap().db_path.clone();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute(
        "UPDATE api_keys SET bound_origin = ?1 WHERE key_id = ?2",
        [FX_ORIGIN, full_id.as_str()],
    )
    .unwrap();
    drop(conn);
    let base = start_server_with(state.clone(), LocalAccess::default()).await;
    let client = reqwest::Client::new();
    let resp = ext_request(
        &client,
        &base,
        &reqwest::Method::POST,
        "/api/v1/verify",
        Some(&full),
        FX_ORIGIN,
    )
    .send()
    .await
    .unwrap();
    assert_extension_refused(resp, "with origin").await;
    let resp = request_for(
        &client,
        &base,
        &reqwest::Method::POST,
        "/api/v1/verify",
        &full,
    )
    .send()
    .await
    .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "OutOfScope", "{body}");
}

/// The way in: the bound key with its own origin may check a file, check a
/// batch and ask whether the engine is ready, whatever Sec-Fetch-Site says
/// (the key already had to match). Checks are never saved to History, and
/// asking for it is refused.
#[tokio::test]
async fn test_bound_key_with_its_origin_can_check_files() {
    let state = build_test_state_async().await;
    let (fx, _) = add_paired_key(state.clone(), FX_ORIGIN).await;
    let (cr, _) = add_paired_key(state.clone(), CR_ORIGIN).await;
    let base = start_server_with(state.clone(), LocalAccess::default()).await;
    let client = reqwest::Client::new();
    for (auth, origin) in [(&fx, FX_ORIGIN), (&cr, CR_ORIGIN)] {
        for site in [None, Some("none"), Some("cross-site"), Some("same-site")] {
            for path in ["/api/v1/verify", "/api/v1/verify/batch"] {
                let mut req = ext_request(
                    &client,
                    &base,
                    &reqwest::Method::POST,
                    path,
                    Some(auth),
                    origin,
                );
                if let Some(s) = site {
                    req = req.header("Sec-Fetch-Site", s);
                }
                let resp = req.send().await.unwrap();
                let status = resp.status();
                let body: Value = resp.json().await.unwrap();
                assert_eq!(status, StatusCode::OK, "{origin} {path} {site:?}: {body}");
            }
            let resp = client
                .get(format!("{base}/api/v1/ready"))
                .header("Authorization", auth)
                .header("Origin", origin)
                .send()
                .await
                .unwrap();
            assert_ne!(
                resp.status(),
                StatusCode::FORBIDDEN,
                "{origin} ready {site:?}"
            );
        }
    }
    assert_eq!(
        history_rows(&state),
        0,
        "a paired check was saved by default"
    );

    let resp = client
        .post(format!("{base}/api/v1/verify?record=history"))
        .header("Authorization", &fx)
        .header("Origin", FX_ORIGIN)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "HistoryNotAllowed", "{body}");
    // As a form field, on a batch, and without the Origin: refused too.
    let resp = client
        .post(format!("{base}/api/v1/verify/batch"))
        .header("Authorization", &fx)
        .multipart(
            reqwest::multipart::Form::new()
                .text("mode", "quick")
                .text("record", "history")
                .part("files", png_part()),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "HistoryNotAllowed", "{body}");
    assert_eq!(history_rows(&state), 0, "a paired check reached History");
}

/// Paired treatment belongs to the key, not the header: a bound key sent
/// without an Origin is still not saved. Other keys keep the
/// History default.
#[tokio::test]
async fn test_record_default_follows_the_bound_key() {
    let state = build_test_state_async().await;
    let (paired, _) = add_paired_key(state.clone(), FX_ORIGIN).await;
    let (unbound, _) = add_scoped_key(state.clone(), KeyScope::Check).await;
    let (full, _) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let base = start_server_with(state.clone(), LocalAccess::default()).await;
    let client = reqwest::Client::new();
    let post = |auth: String| {
        client
            .post(format!("{base}/api/v1/verify"))
            .header("Authorization", auth)
            .multipart(verify_form())
            .send()
    };
    assert_eq!(post(paired.clone()).await.unwrap().status(), StatusCode::OK);
    assert_eq!(
        history_rows(&state),
        0,
        "bound key without Origin was saved"
    );
    assert_eq!(post(unbound).await.unwrap().status(), StatusCode::OK);
    assert_eq!(
        history_rows(&state),
        1,
        "unbound check key lost its default"
    );
    assert_eq!(post(full).await.unwrap().status(), StatusCode::OK);
    assert_eq!(history_rows(&state), 2, "full key lost its default");
}

/// Send a multipart upload by hand, so the test controls Content-Length and
/// chunking. `declared` sets Content-Length (and only the preamble is sent);
/// `None` sends `send` bytes chunked. Returns the status and JSON body.
fn raw_upload(
    base: &str,
    headers: &[(&str, &str)],
    declared: Option<u64>,
    send: usize,
) -> (u16, Value) {
    use std::io::{Read, Write as _};
    let addr = base.trim_start_matches("http://");
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let mut head = format!(
        "POST /api/v1/verify HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\
         Content-Type: multipart/form-data; boundary=XB\r\n"
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    match declared {
        Some(n) => head.push_str(&format!("Content-Length: {n}\r\n")),
        None => head.push_str("Transfer-Encoding: chunked\r\n"),
    }
    head.push_str("\r\n");
    let preamble = "--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\n\
                    Content-Type: image/png\r\n\r\n";
    s.write_all(head.as_bytes()).unwrap();
    if declared.is_some() {
        let _ = s.write_all(preamble.as_bytes());
    } else {
        let chunk = |data: &[u8]| {
            let mut c = format!("{:x}\r\n", data.len()).into_bytes();
            c.extend_from_slice(data);
            c.extend_from_slice(b"\r\n");
            c
        };
        let _ = s.write_all(&chunk(preamble.as_bytes()));
        let block = vec![0u8; 1024 * 1024];
        let mut sent = 0;
        while sent < send {
            if s.write_all(&chunk(&block)).is_err() {
                break;
            }
            sent += block.len();
        }
    }
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out);
    let status: u16 = text
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or_else(|| panic!("no status line in {text:?}"));
    let body = text
        .split_once("\r\n\r\n")
        .and_then(|(_, b)| serde_json::from_str(b.trim()).ok())
        .unwrap_or(Value::Null);
    (status, body)
}

/// A paired client may upload at most 50 MB, refused before reading when
/// Content-Length says so and cut off at 50 MB when the body is chunked.
/// With its origin or without.
#[tokio::test]
async fn test_paired_uploads_are_capped_at_50_mb() {
    let state = build_test_state_async().await;
    let (paired, _) = add_paired_key(state.clone(), FX_ORIGIN).await;
    let base = start_server_with(state.clone(), LocalAccess::default()).await;
    for headers in [
        vec![("Authorization", paired.as_str()), ("Origin", FX_ORIGIN)],
        vec![("Authorization", paired.as_str())],
    ] {
        let b = base.clone();
        let h: Vec<(String, String)> = headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let (status, body) = tokio::task::spawn_blocking(move || {
            let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            raw_upload(&b, &h, Some(60 * 1024 * 1024), 0)
        })
        .await
        .unwrap();
        assert_eq!(status, 413, "declared 60 MB {headers:?}: {body}");
        assert_eq!(body["code"], "PayloadTooLarge", "{body}");
        assert!(
            body["message"].as_str().unwrap().contains("50 MB"),
            "{body}"
        );

        let b = base.clone();
        let h: Vec<(String, String)> = headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let (status, body) = tokio::task::spawn_blocking(move || {
            let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            raw_upload(&b, &h, None, 60 * 1024 * 1024)
        })
        .await
        .unwrap();
        assert_eq!(status, 413, "chunked 60 MB {headers:?}: {body}");
        assert_eq!(body["code"], "PayloadTooLarge", "{body}");
        assert!(
            body["message"].as_str().unwrap().contains("50 MB"),
            "{body}"
        );
    }
    assert_eq!(history_rows(&state), 0);
}

/// Keys that are not bound keep the 200 MB limit: a 60 MB upload is read.
#[tokio::test]
async fn test_unbound_keys_keep_the_200_mb_limit() {
    let state = build_test_state_async().await;
    let (full, _) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let (unbound, _) = add_scoped_key(state.clone(), KeyScope::Check).await;
    let base = start_server_with(state.clone(), LocalAccess::default()).await;
    let client = reqwest::Client::new();
    for auth in [full, unbound] {
        let part = reqwest::multipart::Part::bytes(vec![0u8; 60 * 1024 * 1024])
            .file_name("big.png")
            .mime_str("image/png")
            .unwrap();
        let resp = client
            .post(format!("{base}/api/v1/verify?record=none"))
            .header("Authorization", &auth)
            .multipart(
                reqwest::multipart::Form::new()
                    .text("mode", "quick")
                    .part("file", part),
            )
            .send()
            .await
            .unwrap();
        assert_ne!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_ne!(resp.status(), StatusCode::FORBIDDEN);
    }
}

// ── Pairing code (v1.3.1 WS-10c, W48-17) ────────────────────────────────────
//
// The app starts pairing and shows a code. POST /api/v1/pair with that code,
// no key and an extension Origin returns one check key bound to that origin.
// With no code live the route answers exactly as a path with no route.

/// Status, headers (minus `date`) and body bytes: what a caller can see.
async fn seen(resp: reqwest::Response) -> (StatusCode, Vec<(String, String)>, Vec<u8>) {
    let status = resp.status();
    let mut headers: Vec<(String, String)> = resp
        .headers()
        .iter()
        .filter(|(k, _)| k.as_str() != "date")
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    headers.sort();
    let body = resp.bytes().await.unwrap().to_vec();
    (status, headers, body)
}

/// One request to `path`, as a given caller.
fn caller_request(
    client: &reqwest::Client,
    base: &str,
    method: &reqwest::Method,
    path: &str,
    origin: Option<&str>,
    auth: Option<&str>,
    body: &Value,
) -> reqwest::RequestBuilder {
    let mut req = client.request(method.clone(), format!("{base}{path}"));
    if let Some(o) = origin {
        req = req.header("Origin", o);
    }
    if let Some(a) = auth {
        req = req.header("Authorization", a);
    }
    if *method != reqwest::Method::GET {
        req = req.json(body);
    }
    req
}

/// Send `body` to /api/v1/pair from `origin` with no key.
async fn pair(
    client: &reqwest::Client,
    base: &str,
    origin: &str,
    body: Value,
) -> reqwest::Response {
    client
        .post(format!("{base}/api/v1/pair"))
        .header("Origin", origin)
        .json(&body)
        .send()
        .await
        .unwrap()
}

/// Every caller and method gets from /api/v1/pair exactly what it gets from
/// a path with no route, except `skip` (the one request pairing serves).
async fn assert_pair_route_is_dead(
    base: &str,
    auths: &[(&str, Option<&str>)],
    code: &str,
    skip_live_extension_post: bool,
) {
    let client = reqwest::Client::new();
    let origins: [(&str, Option<&str>); 5] = [
        ("no origin", None),
        ("web origin", Some("http://attacker.example")),
        ("extension", Some(FX_ORIGIN)),
        ("other extension", Some(CR_ORIGIN)),
        ("malformed extension", Some("moz-extension://x/popup.html")),
    ];
    let methods = ["GET", "POST", "PUT", "DELETE", "OPTIONS", "PATCH"];
    let body = serde_json::json!({ "code": code });
    let mut compared = 0;
    for (who, origin) in origins {
        for (key_name, auth) in auths {
            for m in methods {
                let m: reqwest::Method = m.parse().unwrap();
                if skip_live_extension_post
                    && m == reqwest::Method::POST
                    && auth.is_none()
                    && matches!(who, "extension" | "other extension")
                {
                    continue;
                }
                let pair_seen = seen(
                    caller_request(&client, base, &m, "/api/v1/pair", origin, *auth, &body)
                        .send()
                        .await
                        .unwrap(),
                )
                .await;
                let none_seen = seen(
                    caller_request(
                        &client,
                        base,
                        &m,
                        "/api/v1/no-such-route",
                        origin,
                        *auth,
                        &body,
                    )
                    .send()
                    .await
                    .unwrap(),
                )
                .await;
                assert_eq!(pair_seen, none_seen, "{who}, {key_name}, {m}");
                compared += 1;
            }
        }
    }
    assert!(compared >= 5 * 6 * auths.len() - 2 * auths.len());
}

#[tokio::test]
async fn test_pair_route_with_no_code_live_is_a_path_with_no_route() {
    let state = build_test_state_async().await;
    let (full, _) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let (bound, _) = add_paired_key(state.clone(), FX_ORIGIN).await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let auths = [
        ("no key", None),
        ("full key", Some(full.as_str())),
        ("bound key", Some(bound.as_str())),
    ];
    let keys_before = key_count(&state);

    // Never started.
    assert_pair_route_is_dead(&base, &auths, "ABCD-EFGH", false).await;
    // Expired.
    let code = access.pairing().start_with_lifetime(Duration::ZERO).code;
    assert_pair_route_is_dead(&base, &auths, &code, false).await;
    // Cancelled.
    let code = access.pairing().start().code;
    access.pairing().cancel();
    assert_pair_route_is_dead(&base, &auths, &code, false).await;
    // While a code is live, everything but a keyless POST from an extension
    // still sees no route.
    let code = access.pairing().start().code;
    assert_pair_route_is_dead(&base, &auths, &code, true).await;
    assert!(
        access.pairing().is_live(),
        "a dead-route request spent the code"
    );

    assert_eq!(key_count(&state), keys_before, "a key was made");
}

#[tokio::test]
async fn test_pairing_returns_one_bound_check_key() {
    let state = build_test_state_async().await;
    let (full, full_id) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();

    let started = access.pairing().start();
    assert_eq!(started.code.len(), 9);
    // Typed as a person might: lower case, no hyphen, spaces round it.
    let typed = format!(" {} ", started.code.replace('-', "").to_lowercase());
    let resp = pair(
        &client,
        &base,
        FX_ORIGIN,
        serde_json::json!({ "code": typed, "name": "Firefox on the office laptop" }),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    assert_eq!(
        resp.headers().get("cache-control").unwrap(),
        "no-store",
        "the key must not be cached"
    );
    let body: Value = resp.json().await.unwrap();
    let key = body["key"].as_str().unwrap().to_string();
    let key_id = body["keyId"].as_str().unwrap().to_string();
    assert!(key.starts_with("jt_") && key.len() == 67, "{body}");
    assert_eq!(body["scope"], "check");
    assert_eq!(body["boundOrigin"], FX_ORIGIN);
    assert_eq!(body["name"], "Firefox on the office laptop");
    assert!(!access.pairing().is_live(), "the code was not spent");

    // Stored as a check key bound to the origin, listed as a paired client.
    let clients = jura_trace_lib::paired_clients(&state.lock().unwrap().db).unwrap();
    assert_eq!(clients.len(), 1);
    assert_eq!(clients[0].key_id, key_id);
    assert_eq!(clients[0].origin, FX_ORIGIN);
    assert_eq!(clients[0].name, "Firefox on the office laptop");
    assert!(!clients[0].revoked);

    // Single use: the same code again sees no route.
    let again = seen(
        pair(
            &client,
            &base,
            FX_ORIGIN,
            serde_json::json!({ "code": started.code }),
        )
        .await,
    )
    .await;
    let none = seen(
        client
            .post(format!("{base}/api/v1/no-such-route"))
            .header("Origin", FX_ORIGIN)
            .json(&serde_json::json!({ "code": started.code }))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(again, none, "a spent code");

    // The key works on /verify from its own origin, and without one.
    let auth = format!("Bearer {key}");
    for origin in [Some(FX_ORIGIN), None] {
        let mut req = client
            .post(format!("{base}/api/v1/verify"))
            .header("Authorization", &auth)
            .multipart(verify_form());
        if let Some(o) = origin {
            req = req.header("Origin", o);
        }
        let resp = req.send().await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "{origin:?}");
    }
    // Not from another extension.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Authorization", &auth)
        .header("Origin", CR_ORIGIN)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_extension_refused(resp, "another extension").await;
    // Refused everywhere else: from its origin by the guard, without an
    // origin by its scope.
    for (method, path) in every_route(&base, &full_id).await {
        if (method == reqwest::Method::POST
            && matches!(path.as_str(), "/api/v1/verify" | "/api/v1/verify/batch"))
            || (method == reqwest::Method::GET && path == "/api/v1/ready")
        {
            continue;
        }
        let resp = ext_request(&client, &base, &method, &path, Some(&auth), FX_ORIGIN)
            .send()
            .await
            .unwrap();
        assert_extension_refused(resp, &format!("{method} {path}")).await;
    }
    for (method, path) in documented_routes(&base, &full_id).await {
        if CHECK_ROUTES
            .iter()
            .chain(OPEN_ROUTES.iter())
            .any(|(m, p)| method.as_str() == *m && path == *p)
        {
            continue;
        }
        let resp = request_for(&client, &base, &method, &path, &auth)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{method} {path}");
        let body: Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "OutOfScope", "{method} {path}: {body}");
    }
    assert!(
        !key_revoked(&state, &full_id),
        "the paired key revoked a key"
    );
    assert_eq!(history_rows(&state), 0, "a paired check was saved");

    // Revoke: only a paired key, and then it stops working.
    assert!(
        jura_trace_lib::revoke_paired(&state.lock().unwrap().db, &full_id).is_err(),
        "revoked an ordinary key as a paired client"
    );
    assert!(!key_revoked(&state, &full_id));
    jura_trace_lib::revoke_paired(&state.lock().unwrap().db, &key_id).unwrap();
    let clients = jura_trace_lib::paired_clients(&state.lock().unwrap().db).unwrap();
    assert!(clients[0].revoked);
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Authorization", &auth)
        .header("Origin", FX_ORIGIN)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_extension_refused(resp, "revoked, with its origin").await;
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Authorization", &auth)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        StatusCode::UNAUTHORIZED,
        "revoked, no origin"
    );
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["reason"], "revoked_key");

    // The full key is untouched by all of this.
    let resp = client
        .post(format!("{base}/api/v1/verify"))
        .header("Authorization", &full)
        .multipart(verify_form())
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_chrome_extension_pairs_with_a_default_name() {
    let state = build_test_state_async().await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();
    let code = access.pairing().start().code;
    let resp = pair(
        &client,
        &base,
        CR_ORIGIN,
        serde_json::json!({ "code": code }),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["boundOrigin"], CR_ORIGIN);
    assert_eq!(body["name"], "Browser extension");
    assert_eq!(body["scope"], "check");
}

#[tokio::test]
async fn test_wrong_and_expired_codes_make_no_key() {
    let state = build_test_state_async().await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();

    let code = access.pairing().start().code;
    let mut wrong = code.replace('-', "").into_bytes();
    wrong[0] = if wrong[0] == b'Z' { b'Y' } else { b'Z' };
    let wrong = String::from_utf8(wrong).unwrap();
    for body in [
        serde_json::json!({ "code": wrong }),
        serde_json::json!({ "code": "" }),
        serde_json::json!({ "name": "no code" }),
        serde_json::json!({ "code": format!("{}X", code) }),
    ] {
        let resp = pair(&client, &base, FX_ORIGIN, body.clone()).await;
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{body}");
        let got: Value = resp.json().await.unwrap();
        assert_eq!(got["code"], "PairingCodeWrong", "{body}: {got}");
        assert!(!got.to_string().contains("jt_"), "{got}");
    }
    assert_eq!(key_count(&state), 0, "a wrong code made a key");
    assert!(
        access.pairing().is_live(),
        "a wrong code spent the live one"
    );

    // Expired: the right code after its time sees no route.
    let code = access.pairing().start_with_lifetime(Duration::ZERO).code;
    let expired = seen(
        pair(
            &client,
            &base,
            FX_ORIGIN,
            serde_json::json!({ "code": code }),
        )
        .await,
    )
    .await;
    let none = seen(
        client
            .post(format!("{base}/api/v1/no-such-route"))
            .header("Origin", FX_ORIGIN)
            .json(&serde_json::json!({ "code": code }))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(expired, none, "an expired code");
    assert_eq!(key_count(&state), 0, "an expired code made a key");
}

#[tokio::test]
async fn test_sixth_wrong_code_in_a_minute_is_refused() {
    let state = build_test_state_async().await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();
    let code = access.pairing().start().code;

    // From two origins: the limit is not per origin.
    for i in 0..5 {
        let origin = if i % 2 == 0 { FX_ORIGIN } else { CR_ORIGIN };
        let resp = pair(
            &client,
            &base,
            origin,
            serde_json::json!({ "code": "0000-0000" }),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::FORBIDDEN, "attempt {}", i + 1);
    }
    let resp = pair(
        &client,
        &base,
        FX_ORIGIN,
        serde_json::json!({ "code": "0000-0000" }),
    )
    .await;
    assert_eq!(
        resp.status(),
        StatusCode::TOO_MANY_REQUESTS,
        "sixth wrong code"
    );
    assert!(resp.headers().contains_key("retry-after"));
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "TooManyAttempts");
    // The right code is refused too while the limit holds: it is not
    // compared, so guessing cannot go on at speed.
    let resp = pair(
        &client,
        &base,
        CR_ORIGIN,
        serde_json::json!({ "code": code }),
    )
    .await;
    assert_eq!(
        resp.status(),
        StatusCode::TOO_MANY_REQUESTS,
        "right code, limited"
    );
    assert_eq!(key_count(&state), 0);
    assert!(access.pairing().is_live(), "the limit spent the code");
}

/// A web page, a local program with no Origin, a malformed extension origin
/// and an extension that sends a key are all refused while a code is live,
/// and none of them uses up an attempt or the code.
#[tokio::test]
async fn test_only_a_keyless_extension_may_pair() {
    let state = build_test_state_async().await;
    let (full, _) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();
    let code = access.pairing().start().code;
    let body = serde_json::json!({ "code": code });

    for _ in 0..6 {
        // A web page.
        let resp = client
            .post(format!("{base}/api/v1/pair"))
            .header("Origin", "https://attacker.example")
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_origin_refused(resp, "web origin").await;
        // A program with no Origin, with and without a key.
        for auth in [None, Some(full.as_str())] {
            let mut req = client.post(format!("{base}/api/v1/pair")).json(&body);
            if let Some(a) = auth {
                req = req.header("Authorization", a);
            }
            let resp = req.send().await.unwrap();
            assert_eq!(resp.status(), StatusCode::NOT_FOUND, "no origin, {auth:?}");
        }
        // Malformed extension origins, and an extension sending a key.
        for origin in [
            "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90/",
            "moz-extension://",
            "chrome-extension://abc:8300",
        ] {
            let resp = pair(&client, &base, origin, body.clone()).await;
            assert_extension_refused(resp, origin).await;
        }
        let resp = client
            .post(format!("{base}/api/v1/pair"))
            .header("Origin", FX_ORIGIN)
            .header("Authorization", &full)
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_extension_refused(resp, "extension with a key").await;
    }
    assert_eq!(key_count(&state), 1, "a refused caller made a key");
    assert!(access.pairing().is_live());
    // None of that counted against the limit: the code still works.
    let resp = pair(&client, &base, FX_ORIGIN, body).await;
    assert_eq!(resp.status(), StatusCode::CREATED);
}

/// Two right answers at once make one key.
#[tokio::test]
async fn test_a_code_makes_one_key_when_sent_twice_at_once() {
    let state = build_test_state_async().await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();
    for _ in 0..5 {
        let code = access.pairing().start().code;
        let handles: Vec<_> = (0..8)
            .map(|i| {
                let (client, base, code) = (client.clone(), base.clone(), code.clone());
                let origin = if i % 2 == 0 { FX_ORIGIN } else { CR_ORIGIN };
                tokio::spawn(async move {
                    pair(&client, &base, origin, serde_json::json!({ "code": code }))
                        .await
                        .status()
                })
            })
            .collect();
        let mut statuses = Vec::new();
        for h in handles {
            statuses.push(h.await.unwrap());
        }
        assert_eq!(
            statuses
                .iter()
                .filter(|s| **s == StatusCode::CREATED)
                .count(),
            1,
            "{statuses:?}"
        );
    }
    assert_eq!(key_count(&state), 5);
}

/// The leaf paths where `a` and `b` differ: the fields that change from
/// one check of the same file to the next.
fn differing_paths(a: &Value, b: &Value, path: String, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                let (va, vb) = (
                    x.get(k).unwrap_or(&Value::Null),
                    y.get(k).unwrap_or(&Value::Null),
                );
                differing_paths(va, vb, format!("{path}/{k}"), out);
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (va, vb)) in x.iter().zip(y).enumerate() {
                differing_paths(va, vb, format!("{path}/{i}"), out);
            }
        }
        _ if a != b => out.push(path),
        _ => {}
    }
}

/// `v` with the given paths set to null.
fn masked(mut v: Value, paths: &[String]) -> Value {
    for p in paths {
        if let Some(slot) = v.pointer_mut(p) {
            *slot = Value::Null;
        }
    }
    v
}

/// A full key's /verify answer is the same with pairing in play: a code
/// live, a paired key stored, and after a pairing.
#[tokio::test]
async fn test_full_key_verify_is_unchanged_by_pairing() {
    let state = build_test_state_async().await;
    let (full, _) = add_scoped_key(state.clone(), KeyScope::Full).await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();
    let check = || async {
        let mut out = Vec::new();
        for mode in ["quick", "standard"] {
            let resp = client
                .post(format!("{base}/api/v1/verify?record=none"))
                .header("Authorization", &full)
                .multipart(
                    reqwest::multipart::Form::new()
                        .text("mode", mode)
                        .part("file", png_part()),
                )
                .send()
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "{mode}");
            out.push(resp.json::<Value>().await.unwrap());
        }
        out
    };
    // Two checks before any pairing say which fields are volatile; only
    // those are masked.
    let first = check().await;
    let second = check().await;
    let mut volatile = Vec::new();
    for (a, b) in first.iter().zip(&second) {
        differing_paths(a, b, String::new(), &mut volatile);
    }
    volatile.sort();
    volatile.dedup();
    // Only the two clock fields change between identical checks.
    assert!(
        volatile
            .iter()
            .all(|p| p == "/data/methodology/analysedAt" || p == "/data/provenance/timestampUtc"),
        "{volatile:?}"
    );
    let mask =
        |v: Vec<Value>| -> Vec<Value> { v.into_iter().map(|x| masked(x, &volatile)).collect() };
    let before = mask(first);
    // Not an empty comparison: the result and its verdict are compared.
    for v in &before {
        assert!(v["data"]["verdict"].is_object(), "{v}");
        assert!(v["data"].as_object().unwrap().len() > 5, "{v}");
    }
    let code = access.pairing().start().code;
    assert_eq!(mask(check().await), before, "with a code live");
    let resp = pair(
        &client,
        &base,
        FX_ORIGIN,
        serde_json::json!({ "code": code }),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    assert_eq!(mask(check().await), before, "after a pairing");
}

/// Wrong codes sent before pairing starts cannot lock the new code: only
/// the person at the desktop can start pairing, and starting clears the
/// count (security review of #433, item 1a).
#[tokio::test]
async fn test_a_lockout_before_start_does_not_lock_the_new_code() {
    let state = build_test_state_async().await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();
    access.pairing().start();
    for _ in 0..6 {
        pair(
            &client,
            &base,
            CR_ORIGIN,
            serde_json::json!({ "code": "0000-0000" }),
        )
        .await;
    }
    let resp = pair(
        &client,
        &base,
        CR_ORIGIN,
        serde_json::json!({ "code": "0000-0000" }),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::TOO_MANY_REQUESTS);
    let code = access.pairing().start().code;
    let resp = pair(
        &client,
        &base,
        FX_ORIGIN,
        serde_json::json!({ "code": code }),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
}

/// A body that is not `application/json` is refused (as a wrong code while
/// a code is live, as no route when none is), is never counted, and never
/// spends the code (security review of #433, item 1b).
#[tokio::test]
async fn test_pairing_needs_a_json_body() {
    let state = build_test_state_async().await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();
    let send = |ct: &'static str, code: String| {
        client
            .post(format!("{base}/api/v1/pair"))
            .header("Origin", FX_ORIGIN)
            .header("Content-Type", ct)
            .body(serde_json::json!({ "code": code }).to_string())
            .send()
    };
    // No code live: the same as a path with no route.
    let dead = seen(send("text/plain", "ABCD-EFGH".into()).await.unwrap()).await;
    let none = seen(
        client
            .post(format!("{base}/api/v1/no-such-route"))
            .header("Origin", FX_ORIGIN)
            .header("Content-Type", "text/plain")
            .body("x")
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(dead.0, none.0);
    assert_eq!(dead.2, none.2);

    let code = access.pairing().start().code;
    for ct in [
        "text/plain",
        "text/plain;charset=UTF-8",
        "application/x-www-form-urlencoded",
        "multipart/form-data; boundary=x",
        "application/jsonx",
    ] {
        // More than the limit, to show none of them is counted.
        for _ in 0..3 {
            let resp = send(ct, code.clone()).await.unwrap();
            assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{ct}");
            let body: Value = resp.json().await.unwrap();
            assert_eq!(body["code"], "PairingCodeWrong", "{ct}");
        }
    }
    assert_eq!(key_count(&state), 0);
    assert!(access.pairing().is_live());
    let resp = send("application/json; charset=utf-8", code).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
}

/// Pairing the same extension again replaces its earlier key; another
/// extension's key is untouched (security review of #433, item 3).
#[tokio::test]
async fn test_pairing_again_revokes_the_origins_earlier_keys() {
    let state = build_test_state_async().await;
    let (other, other_id) = add_paired_key(state.clone(), CR_ORIGIN).await;
    let access = LocalAccess::default();
    let base = start_server_with(state.clone(), access.clone()).await;
    let client = reqwest::Client::new();
    let mut ids = Vec::new();
    let mut keys = Vec::new();
    for _ in 0..2 {
        let code = access.pairing().start().code;
        let body: Value = pair(
            &client,
            &base,
            FX_ORIGIN,
            serde_json::json!({ "code": code }),
        )
        .await
        .json()
        .await
        .unwrap();
        ids.push(body["keyId"].as_str().unwrap().to_string());
        keys.push(format!("Bearer {}", body["key"].as_str().unwrap()));
    }
    assert!(key_revoked(&state, &ids[0]), "the earlier key still works");
    assert!(!key_revoked(&state, &ids[1]));
    assert!(
        !key_revoked(&state, &other_id),
        "another extension's key was revoked"
    );
    for (auth, origin, want) in [
        (&keys[0], FX_ORIGIN, false),
        (&keys[1], FX_ORIGIN, true),
        (&other, CR_ORIGIN, true),
    ] {
        let resp = client
            .post(format!("{base}/api/v1/verify"))
            .header("Authorization", auth)
            .header("Origin", origin)
            .multipart(verify_form())
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status() == StatusCode::OK, want, "{origin}");
    }
}
