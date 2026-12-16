use crate::auth::{require_roles, require_user};
use crate::db::{safe_sort_key, Filter};
use crate::error::{api_success, AppError};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde_json::{json, Map, Value};

const CONCIERGE_STAFF: &[&str] = &["admin", "manager", "concierge", "bellhop", "front_desk"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/concierge/requests", get(requests_get).post(requests_post))
        .route("/api/concierge/:id/status", post(request_status_update).patch(request_status_update))
        .route("/api/concierge/transfers", get(transfers_get).post(transfers_post))
}

async fn requests_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut docs = if sess.has_any_role(CONCIERGE_STAFF) {
        state.db.stream("concierge_requests").await.map_err(AppError::internal)?
    } else {
        state
            .db
            .query("concierge_requests", vec![Filter::eq("guest_email", email.to_string())], None)
            .await
            .map_err(AppError::internal)?
    };
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn requests_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut doc = Map::new();
    doc.insert("guest_email".into(), json!(email));
    doc.insert("guest_name".into(), json!(sess.user_name.clone().unwrap_or_else(|| "Guest".into())));
    doc.insert("room_number".into(), json!(body.get("room_number").and_then(|v| v.as_str()).unwrap_or("101")));
    doc.insert("request_type".into(), json!(body.get("request_type").and_then(|v| v.as_str()).unwrap_or("General Assistance")));
    doc.insert("notes".into(), json!(body.get("notes").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("priority".into(), json!(body.get("priority").and_then(|v| v.as_str()).unwrap_or("medium")));
    doc.insert("status".into(), json!("pending"));
    doc.insert("created_at".into(), json!(now));

    let id = state.db.add_doc("concierge_requests", doc).await.map_err(AppError::internal)?;
    state.sync.publish("concierge", "new_request", json!({ "id": id, "guest_email": email }));
    Ok(api_success(json!({ "id": id, "request_id": id, "message": "Concierge request logged successfully." })))
}

async fn request_status_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, CONCIERGE_STAFF, state.db.as_ref(), "/api/concierge/status").await?;
    let status = body.get("status").and_then(|v| v.as_str()).unwrap_or("in_progress");
    let mut upd = Map::new();
    upd.insert("status".into(), json!(status));
    upd.insert("updated_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let doc = state.db.update_doc("concierge_requests", &id, upd).await.map_err(AppError::internal)?;
    Ok(api_success(
        doc.map(|d| d.into_value_with_id()).unwrap_or_else(|| json!({ "id": id, "status": status })),
    ))
}

async fn transfers_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, CONCIERGE_STAFF, state.db.as_ref(), "/api/concierge/transfers").await?;
    let docs = state.db.stream("transfers").await.unwrap_or_default();
    if docs.is_empty() {
        return Ok(api_success(json!([
            {"id": "tr_1", "guest": "Mr. Vikram Malhotra", "flight": "UK-855", "pickup": "Dabolim Airport", "drop": "Hotel Lobby", "vehicle": "Mercedes-Benz E-Class", "time": "02:30 PM", "status": "dispatched"},
            {"id": "tr_2", "guest": "Ms. Elena Rostova", "flight": "AI-663", "pickup": "Hotel Lobby", "drop": "Mopa International", "vehicle": "BMW 5 Series", "time": "05:45 PM", "status": "scheduled"}
        ])));
    }
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn transfers_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut doc = Map::new();
    doc.insert("guest".into(), json!(body.get("guest").and_then(|v| v.as_str()).or(sess.user_name.as_deref()).unwrap_or(email)));
    for k in ["flight", "pickup", "drop", "vehicle", "time"] {
        doc.insert(k.into(), json!(body.get(k).and_then(|v| v.as_str()).unwrap_or("")));
    }
    doc.insert("status".into(), json!("scheduled"));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("transfers", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Transfer scheduled" })))
}
