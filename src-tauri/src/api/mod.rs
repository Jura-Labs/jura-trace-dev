// SPDX-License-Identifier: AGPL-3.0-or-later

//! Local REST API wrapper for Jura Trace (Phase A, PV-A2).
//!
//! Exposes the core Rust verification engine as an HTTP API on port 8300.
//! The server binds exclusively to `127.0.0.1` — it is never reachable from
//! other machines.
//!
//! # Authentication
//! Every endpoint except `GET /api/v1/health` and `GET /api/v1/ready` requires a valid API key
//! supplied via `Authorization: Bearer jt_<key>`.  Keys are created in the
//! app (Settings, API keys), with `jura-trace-api keys add`, or with
//! `POST /api/v1/auth/keys` (which needs a key already). None is made
//! automatically.
//!
//! # Rate Limiting
//! Each key is limited to `rate_limit` requests per minute (default 100).
//! Exceeded requests receive HTTP 429 with `X-RateLimit-*` headers.
//!
//! # Browsers
//! Requests from web pages are refused with 403: any `Origin` other than
//! this server's own (the Swagger UI) or one the operator allowed, and any
//! `Sec-Fetch-Site` other than `none` or `same-origin` (see [`local`]).
//! No origin is allowed by default, so CORS grants nothing (v1.3.0).
//!
//! # Pairing a browser extension (v1.3.1)
//! `POST /api/v1/pair` takes no key: while the app shows a pairing code, an
//! extension sends it and gets a check key bound to its origin. With no
//! code live the route answers as a path with no route (see [`pairing`]).
//!
//! # Keyless local access
//! Off by default. When on, programs on this computer may use the checking
//! routes without a key; everything else still needs one (see [`local`]).
//!
//! # Host header
//! Requests addressed to any name but `localhost`, `127.0.0.1` or `[::1]`
//! are refused with 403, which blocks DNS rebinding (see [`host`]).
//!
//! # OpenAPI
//! The spec is served at `GET /openapi.json` (utoipa-generated).
//! Swagger UI is served at `GET /swagger-ui/`.

pub mod auth;
pub mod error;
pub mod host;
pub mod local;
pub mod pairing;
pub mod rate_limit;
pub mod routes;
pub mod types;

use axum::{
    middleware,
    routing::{any, delete, get, post},
    Router,
};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tower_http::{cors::CorsLayer, limit::RequestBodyLimitLayer, trace::TraceLayer};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::AppState;
use rate_limit::RateLimiter;

// ── OpenAPI document ─────────────────────────────────────────────────────────

/// Root OpenAPI document assembled from utoipa derive macros.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Jura Trace Local API",
        description = "Local REST API for the Jura Trace verification engine. \
                       Binds to 127.0.0.1:8300. All endpoints except /api/v1/health \
                       require Bearer authentication.",
        version = env!("CARGO_PKG_VERSION"),
        contact(name = "Jura Labs CIC", url = "https://juralabs.org"),
        license(
            name = "AGPL-3.0-or-later",
            url = "https://www.gnu.org/licenses/agpl-3.0.html"
        )
    ),
    servers(
        (url = "http://127.0.0.1:8300", description = "Local API server")
    ),
    security(
        ("bearerAuth" = [])
    ),
    components(
        schemas(
            types::HealthResponse,
            types::ReadyResponse,
            types::VerifyUrlRequest,
            types::CreateKeyRequest,
            types::CreateKeyResponse,
            types::StatsResponse,
            types::FingerprintEntry,
            types::FingerprintResponse,
            types::BatchVerifyItem,
            types::BatchVerifyResponse,
        )
    ),
    modifiers(&BearerSecurityAddon),
    paths(
        routes::health,
        routes::ready,
        routes::verify_file,
        routes::verify_url,
        routes::protect_sign,
        routes::protect_fingerprint,
        routes::get_stats,
        routes::create_api_key,
        routes::list_api_keys_handler,
        routes::revoke_api_key,
        routes::verify_batch,
    ),
    tags(
        (name = "System", description = "Server health and statistics"),
        (name = "Verify", description = "Content verification endpoints"),
        (name = "Protect", description = "Content protection and signing"),
        (name = "Auth", description = "API key management"),
    )
)]
pub struct ApiDoc;

/// The watermark embed route, documented only when it is compiled in.
#[cfg(feature = "watermark")]
#[derive(OpenApi)]
#[openapi(paths(routes::protect_watermark_embed))]
struct WatermarkDoc;

/// The OpenAPI document for the routes this build serves.
pub fn openapi() -> utoipa::openapi::OpenApi {
    #[allow(unused_mut)]
    let mut doc = ApiDoc::openapi();
    #[cfg(feature = "watermark")]
    doc.merge(WatermarkDoc::openapi());
    doc
}

/// Modifier that injects the `bearerAuth` security scheme into the OpenAPI
/// `components/securitySchemes` map. Using a modifier avoids the deprecated
/// `security_schemes` attribute syntax in utoipa v5.
struct BearerSecurityAddon;

impl utoipa::Modify for BearerSecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearerAuth",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("jt_<key>")
                    .description(Some(
                        "API key with jt_ prefix. Create one in the Jura Trace app (Settings, API keys) or with `jura-trace-api keys add --name <label>`. A 401 answer has a `reason`: missing_key, malformed_key, unknown_key or revoked_key.",
                    ))
                    .build(),
            ),
        );
    }
}

// ── Server entry point ───────────────────────────────────────────────────────

/// Start the Axum HTTP server on `127.0.0.1:{port}`.
///
/// If the port is already in use (e.g. another Jura Trace instance), a warning
/// is logged and the function returns normally — the Tauri app continues without
/// the API server.
pub async fn start_server(
    state: Arc<Mutex<AppState>>,
    port: u16,
    access: local::LocalAccess,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    routes::init_start_time();

    // Build the router.
    let app = build_router_with(state, access);

    // Bind to loopback only — never expose to external interfaces.
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    // The desktop app carries on without the API when the port is taken (a
    // second copy of the app, say). The headless binary treats the same
    // failure as fatal; see `bind`.
    let listener = match bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            log::warn!(
                "API server: could not bind to {addr}: {e}. \
                 The REST API will be unavailable for this session."
            );
            return Ok(());
        }
    };

    axum::serve(listener, app).await?;

    Ok(())
}

/// Bind the API listener. Logs "listening" only after the bind has
/// succeeded: until v1.2.0 the line was written before the attempt, so a
/// failed bind still left "API server listening" in the log.
pub async fn bind(addr: SocketAddr) -> std::io::Result<tokio::net::TcpListener> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    log::info!("API server listening on http://{}", listener.local_addr()?);
    Ok(listener)
}

/// Serve the API on an already-bound listener until `shutdown` completes,
/// then finish in-flight requests and return. Used by the headless binary.
pub async fn serve(
    listener: tokio::net::TcpListener,
    state: Arc<Mutex<AppState>>,
    access: local::LocalAccess,
    shutdown: impl std::future::Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    routes::init_start_time();
    axum::serve(listener, build_router_with(state, access))
        .with_graceful_shutdown(shutdown)
        .await
}

/// Assemble the router with the defaults: keyless access off and no
/// browser origin allowed.
pub fn build_router(state: Arc<Mutex<AppState>>) -> Router {
    build_router_with(state, local::LocalAccess::default())
}

/// Assemble the full Axum router with middleware.
pub fn build_router_with(state: Arc<Mutex<AppState>>, access: local::LocalAccess) -> Router {
    // CORS: the origins the operator allowed, none by default. Until v1.3.0
    // the list named the Vite dev server (port 1420) and the API's own
    // origin, but the app's window talks to the backend over Tauri IPC, never
    // over HTTP (its CSP has no connect-src for port 8300), and a request
    // from the API's own origin needs no CORS.
    let cors_origins: Vec<axum::http::HeaderValue> = access
        .allowed_origins()
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(cors_origins)
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderName::from_static(local::CLIENT_HEADER),
        ]);

    // Request body size limit: 200 MB (matches the import pipeline).
    let body_limit = RequestBodyLimitLayer::new(200 * 1024 * 1024);

    // Per-extractor body limit for Multipart. Axum's Multipart extractor has its
    // own 2 MB default limit that IS NOT overridden by RequestBodyLimitLayer.
    // Without this, any upload >2 MB (most photos) fails with
    // "Error parsing `multipart/form-data` request". Set to 200 MB to match
    // the outer limit.
    let multipart_limit = axum::extract::DefaultBodyLimit::max(200 * 1024 * 1024);

    // Shared rate limiter — one instance per server lifetime.
    let limiter = RateLimiter::new();

    // Auth middleware applied to the API sub-router.
    // Rate limiter runs after auth (needs AuthenticatedKey extension).
    let api_routes = Router::new()
        .route("/v1/health", get(routes::health))
        .route("/v1/ready", get(routes::ready))
        .route("/v1/verify", post(routes::verify_file))
        .route("/v1/verify/url", post(routes::verify_url))
        .route("/v1/verify/batch", post(routes::verify_batch))
        .route("/v1/protect/sign", post(routes::protect_sign))
        .route("/v1/protect/fingerprint", post(routes::protect_fingerprint))
        .route("/v1/stats", get(routes::get_stats))
        .route("/v1/auth/keys", post(routes::create_api_key))
        .route("/v1/auth/keys", get(routes::list_api_keys_handler))
        .route("/v1/auth/keys/{key_id}", delete(routes::revoke_api_key));
    #[cfg(feature = "watermark")]
    let api_routes = api_routes.route(
        "/v1/protect/watermark/embed",
        post(routes::protect_watermark_embed),
    );
    let api_routes = api_routes
        .layer(middleware::from_fn_with_state(
            (state.clone(), limiter),
            rate_limit::rate_limit_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_api_key,
        ))
        // Runs before the key check: may mark a request keyless.
        .layer(middleware::from_fn_with_state(
            access.clone(),
            local::keyless_gate,
        ))
        // Pairing a browser extension (v1.3.1). Added after the layers
        // above, so it is outside the key check, the keyless gate and the
        // per-key rate limiter: it has its own code and its own limit. Every
        // method, so a method other than POST is a 404 like a path with no
        // route, not a 405 that would show the route is there.
        .route(
            "/v1/pair",
            any(pairing::pair).with_state((access.pairing().clone(), state.clone())),
        )
        .with_state(state.clone());

    // OpenAPI spec and Swagger UI (no auth). The Swagger assets are compiled
    // into the binary by utoipa-swagger-ui's `vendored` feature, so this page
    // makes no request off the machine (SR-24, JTV-209).
    let openapi_routes: Router<Arc<Mutex<AppState>>> = SwaggerUi::new("/swagger-ui")
        .url("/openapi.json", openapi())
        .into();

    Router::new()
        .nest("/api", api_routes)
        .merge(openapi_routes)
        .layer(cors)
        .layer(body_limit)
        .layer(middleware::map_response(json_payload_too_large))
        .layer(multipart_limit)
        .layer(axum::Extension(access.clone()))
        .layer(middleware::from_fn_with_state(
            (access, state.clone()),
            local::guard_browser_requests,
        ))
        .layer(middleware::from_fn(host::require_loopback_host))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// `RequestBodyLimitLayer` answers an oversized body with a bare 413 and a
/// plain-text body, before any handler runs. Give it the same JSON error
/// envelope as every other failure, so a client reads one `code` field.
async fn json_payload_too_large(response: axum::response::Response) -> axum::response::Response {
    use axum::response::IntoResponse;
    let is_json = response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    if response.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE && !is_json {
        return error::ApiError::payload_too_large().into_response();
    }
    response
}
