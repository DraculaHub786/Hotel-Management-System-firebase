use crate::auth::require_roles;
use crate::db::safe_sort_key;
use crate::error::{api_success, AppError};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde_json::{json, Map, Value};

const SEC_ROLES: &[&str] = &["security", "front_desk", "manager", "admin"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/security/incidents", get(incidents_get).post(incidents_post))
        .route("/api/security/incidents/:id", get(incident_detail).patch(incident_update).post(incident_update))
        .route("/api/security/flags", get(flags_get))
        .route("/api/security/visitors", get(visitors_get).post(visitors_post))
        .route("/api/security/visitors/:id/checkout", post(visitor_checkout))
        .route("/api/security/parking", get(parking_get))
        .route("/api/security/emergency", get(emergency_get))
}

async fn incidents_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, SEC_ROLES, state.db.as_ref(), "/api/security/incidents").await?;
    let mut docs = state.db.stream("security_incidents").await.map_err(AppError::internal)?;
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn incidents_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, SEC_ROLES, state.db.as_ref(), "/api/security/incidents").await?;
    let mut doc = Map::new();
    doc.insert("type".into(), json!(body.get("type").and_then(|v| v.as_str()).unwrap_or("Incident")));
    doc.insert("description".into(), json!(body.get("description").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("severity".into(), json!(body.get("severity").and_then(|v| v.as_str()).unwrap_or("medium")));
    doc.insert("location_room_id".into(), json!(body.get("location_room_id").and_then(|v| v.as_str()).unwrap_or("Main Lobby")));
    doc.insert("reported_by".into(), json!(sess.user_email.clone().unwrap_or_else(|| "security_officer".into())));
    doc.insert("status".into(), json!("investigating"));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("security_incidents", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "incident_id": id, "id": id, "message": "Security incident logged" })))
}

async fn incident_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, SEC_ROLES, state.db.as_ref(), "/api/security/incidents/detail").await?;
    let doc = state
        .db
        .get_doc("security_incidents", &id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Incident not found"))?;
    Ok(api_success(doc.into_value_with_id()))
}

async fn incident_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "security"], state.db.as_ref(), "/api/security/incidents/update").await?;
    let mut upd = Map::new();
    if let Some(s) = body.get("status") {
        upd.insert("status".into(), s.clone());
    }
    if let Some(n) = body.get("notes") {
        upd.insert("notes".into(), n.clone());
    }
    upd.insert("updated_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let doc = state.db.update_doc("security_incidents", &id, upd).await.map_err(AppError::internal)?;
    Ok(api_success(doc.map(|d| d.into_value_with_id()).unwrap_or_else(|| json!({ "id": id }))))
}

async fn flags_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "security"], state.db.as_ref(), "/api/security/flags").await?;
    Ok(api_success(json!([
        {"flag_type": "VIP Guest Protection", "room": "Suite 103", "status": "active"},
        {"flag_type": "Keycard Multiple Failed Access", "room": "Room 205", "status": "resolved"}
    ])))
}

async fn visitors_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, SEC_ROLES, state.db.as_ref(), "/api/security/visitors").await?;
    let docs = state.db.stream("visitor_logs").await.unwrap_or_default();
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn visitors_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, SEC_ROLES, state.db.as_ref(), "/api/security/visitors").await?;
    let mut doc = Map::new();
    doc.insert("visitor_name".into(), json!(body.get("visitor_name").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("host_room".into(), json!(body.get("host_room").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("purpose".into(), json!(body.get("purpose").and_then(|v| v.as_str()).unwrap_or("Personal visit")));
    doc.insert("in_time".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    doc.insert("out_time".into(), Value::Null);
    let id = state.db.add_doc("visitor_logs", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Visitor entry recorded" })))
}

async fn visitor_checkout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, SEC_ROLES, state.db.as_ref(), "/api/security/visitors/checkout").await?;
    let mut upd = Map::new();
    upd.insert("out_time".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let _ = state.db.update_doc("visitor_logs", &id, upd).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Visitor checked out" })))
}

async fn parking_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "security"], state.db.as_ref(), "/api/security/parking").await?;
    Ok(api_success(json!([
        {"slot_no": "P-01", "type": "Valet / VIP", "vehicle_no": "GA-01-AB-1234", "room": "Suite 103", "status": "occupied"},
        {"slot_no": "P-02", "type": "Guest Regular", "vehicle_no": "MH-02-CD-5678", "room": "Room 101", "status": "occupied"},
        {"slot_no": "P-03", "type": "EV Fast Charging", "vehicle_no": null, "room": null, "status": "available"},
        {"slot_no": "P-04", "type": "Guest Regular", "vehicle_no": null, "room": null, "status": "available"}
    ])))
}

async fn emergency_get() -> impl IntoResponse {
    api_success(json!([
        {"department": "Fire Emergency", "number": "101 / +91 832 222 5555"},
        {"department": "Medical Emergency / Ambulance", "number": "108 / +91 832 242 4242"},
        {"department": "Local Police Station", "number": "100 / +91 832 222 3333"},
        {"department": "Hotel Security Command Center", "number": "Ext. 0 / +91 832 678 9000"}
    ]))
}
