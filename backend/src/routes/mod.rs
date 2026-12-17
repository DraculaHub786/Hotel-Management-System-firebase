pub mod admin;
pub mod auth;
pub mod concierge;
pub mod core;
pub mod crm;
pub mod dining;
pub mod events;
pub mod frontdesk;
pub mod maintenance;
pub mod manager;
pub mod payments;
pub mod security;
pub mod services;

use crate::auth::constant_time_eq;
use crate::db::DEMO_SANDBOX_ACTIVE;
use crate::error::api_error;
use crate::state::AppState;
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Method, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::Router;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use tower::ServiceExt;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;

const CSRF_EXEMPT_PREFIXES: &[&str] = &[
    "/api/auth/login",
    "/api/login",
    "/api/auth/demo-login",
    "/api/demo-login",
    "/api/auth/register",
    "/api/register",
    "/api/auth/google",
    "/api/google-auth",
    "/api/auth/logout",
    "/api/auth/forgot",
    "/api/auth/reset",
    "/api/auth/verify-otp",
    "/api/auth/resend-otp",
    "/api/otp/resend",
    "/api/auth/invite/accept",
    "/api/invite/",
    "/api/chatbot",
    "/api/newsletter/subscribe",
];

async fn csrf_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let sess = state.session(req.headers());
    let is_mutation = !matches!(method, Method::GET | Method::HEAD | Method::OPTIONS | Method::TRACE);

    // Enforce read-only preview mode across all API mutations (except signing out,
    // switching sessions, or read-only Q&A chatbot queries).
    if sess.read_only && path.starts_with("/api/") && is_mutation {
        let allowed_readonly_post = matches!(
            path.as_str(),
            "/api/auth/logout"
                | "/api/auth/login"
                | "/api/login"
                | "/api/auth/demo-login"
                | "/api/demo-login"
                | "/api/auth/register"
                | "/api/register"
                | "/api/chatbot"
                | "/api/chatbot/message"
        );
        if !allowed_readonly_post {
            return api_error(
                StatusCode::FORBIDDEN,
                "Demo preview accounts are read-only. Changes cannot be saved.",
            )
            .into_response();
        }
    }

    let run_next = |r: Request<Body>| async move {
        if sess.read_only {
            DEMO_SANDBOX_ACTIVE.scope(true, next.run(r)).await
        } else {
            next.run(r).await
        }
    };

    if state.csrf_bypass_for_tests
        || !is_mutation
        || !path.starts_with("/api/")
        || CSRF_EXEMPT_PREFIXES.iter().any(|p| path.starts_with(p))
    {
        return run_next(req).await;
    }

    if sess.user_email.is_none() {
        return run_next(req).await;
    }

    if let Some(hdr) = req
        .headers()
        .get("x-csrf-token")
        .or_else(|| req.headers().get("X-CSRF-Token"))
        .and_then(|v| v.to_str().ok())
    {
        if !hdr.is_empty()
            && !sess.csrf_token.is_empty()
            && constant_time_eq(hdr, &sess.csrf_token)
        {
            return run_next(req).await;
        }
        return api_error(StatusCode::FORBIDDEN, "Invalid or missing CSRF token.").into_response();
    }

    // Check JSON body fallback if header wasn't passed
    let (parts, body) = req.into_parts();
    let bytes = axum::body::to_bytes(body, 2 * 1024 * 1024)
        .await
        .unwrap_or_default();
    let body_tok = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|v| v.get("csrf_token").and_then(|t| t.as_str()).map(str::to_string))
        .unwrap_or_default();

    if body_tok.is_empty()
        || sess.csrf_token.is_empty()
        || !constant_time_eq(&body_tok, &sess.csrf_token)
    {
        return api_error(StatusCode::FORBIDDEN, "Invalid or missing CSRF token.").into_response();
    }

    let rebuilt = Request::from_parts(parts, Body::from(bytes));
    run_next(rebuilt).await
}

pub fn build_router(state: AppState) -> Router {
    let static_dir = state.config.static_dir.clone();
    let dist_dir = state.config.frontend_dist_dir.clone();
    let allowed = state.config.allowed_origins.clone();
    let is_prod = state.config.env_name == "production";

    let cors = if is_prod {
        let origins: Vec<_> = allowed
            .iter()
            .filter_map(|o| o.parse().ok())
            .collect();
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_credentials(true)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::CONTENT_TYPE,
                header::AUTHORIZATION,
                header::HeaderName::from_static("x-csrf-token"),
            ])
    } else {
        CorsLayer::very_permissive()
    };

    let mut app = Router::new()
        .merge(auth::router())
        .merge(core::router())
        .merge(frontdesk::router())
        .merge(dining::router())
        .merge(services::router())
        .merge(maintenance::router())
        .merge(concierge::router())
        .merge(events::router())
        .merge(payments::router())
        .merge(security::router())
        .merge(manager::router())
        .merge(admin::router())
        .merge(crm::router())
        .layer(middleware::from_fn_with_state(state.clone(), csrf_middleware))
        .with_state(state);

    if Path::new(&static_dir).exists() {
        app = app.nest_service("/static", ServeDir::new(&static_dir));
    }

    let index_html_path = Path::new(&dist_dir).join("index.html");
    let cached_index: Option<Arc<String>> = std::fs::read_to_string(&index_html_path).ok().map(Arc::new);
    let dist_dir_owned = Arc::new(dist_dir);

    app = app.fallback(move |req: Request<Body>| {
        let dist_dir_owned = dist_dir_owned.clone();
        let cached_index = cached_index.clone();
        async move {
            let path = req.uri().path().to_string();
            if path.starts_with("/api/") {
                return api_error(StatusCode::NOT_FOUND, "API endpoint not found.").into_response();
            }
            if Path::new(dist_dir_owned.as_str()).exists() {
                let Ok(resp) = ServeDir::new(dist_dir_owned.as_str()).oneshot(req).await;
                if resp.status() != StatusCode::NOT_FOUND {
                    return resp.into_response();
                }
            }
            if let Some(html) = cached_index {
                return (StatusCode::OK, Html(html.as_str().to_string())).into_response();
            }
            api_error(StatusCode::NOT_FOUND, "Not found.").into_response()
        }
    });

    app.layer(CompressionLayer::new()).layer(cors)
}
