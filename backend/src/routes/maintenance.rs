use crate::auth::require_roles;
use crate::db::safe_sort_key;
use crate::error::{api_success, AppError};
use crate::services::pricing::resolve_room_doc;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde_json::{json, Map, Value};

const MAINT_ROLES: &[&str] = &["maintenance", "housekeeping", "front_desk", "manager", "admin"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/maintenance/tickets", get(tickets_get).post(tickets_post))
        .route("/api/maintenance/tickets/:id", post(ticket_update).patch(ticket_update))
        .route("/api/maintenance/preventive", get(preventive_get))
        .route("/api/maintenance/assets", get(assets_get).post(assets_post))
}

async fn tickets_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, MAINT_ROLES, state.db.as_ref(), "/api/maintenance/tickets").await?;
    let mut docs = state.db.stream("maintenance_tickets").await.map_err(AppError::internal)?;
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn tickets_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, MAINT_ROLES, state.db.as_ref(), "/api/maintenance/tickets").await?;
    let mut doc = Map::new();
    doc.insert("issue_type".into(), json!(body.get("issue_type").and_then(|v| v.as_str()).unwrap_or("general")));
    doc.insert("description".into(), json!(body.get("description").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("priority".into(), json!(body.get("priority").and_then(|v| v.as_str()).unwrap_or("medium")));
    doc.insert("location".into(), json!(body.get("location").and_then(|v| v.as_str()).unwrap_or("Hotel Main Building")));
    if let Some(rn) = body.get("room_number") {
        doc.insert("room_number".into(), rn.clone());
    }
    doc.insert("status".into(), json!(body.get("status").and_then(|v| v.as_str()).unwrap_or("open")));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let tid = state.db.add_doc("maintenance_tickets", doc).await.map_err(AppError::internal)?;

    state.sync.publish("maintenance", "ticket_created", json!({
        "ticket_id": tid,
        "issue_type": body.get("issue_type").and_then(|v| v.as_str()).unwrap_or("general"),
    }));
    Ok(api_success(json!({ "ticket_id": tid, "id": tid, "message": "Ticket created" })))
}

async fn ticket_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ticket_id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, MAINT_ROLES, state.db.as_ref(), "/api/maintenance/tickets/update").await?;

    let new_status = body.get("status").and_then(|v| v.as_str()).unwrap_or("");
    let note = body
        .get("resolution_note")
        .or_else(|| body.get("resolution_notes"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    if new_status == "resolved" && note.is_empty() {
        return Err(AppError::bad_request(
            "Resolution note is required when resolving a ticket.",
        ));
    }

    let existing = state.db.get_doc("maintenance_tickets", &ticket_id).await.map_err(AppError::internal)?;
    let mut updates = Map::new();
    if !new_status.is_empty() {
        updates.insert("status".into(), json!(new_status));
    }
    if !note.is_empty() {
        updates.insert("resolution_note".into(), json!(note));
    }
    if let Some(a) = body.get("assigned_to") {
        updates.insert("assigned_to".into(), a.clone());
    }
    updates.insert("updated_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));

    if new_status == "resolved" {
        updates.insert("room_unblocked".into(), json!(true));
        if let Some(ref td) = existing {
            let room_ref = td.get_str("room_id").or_else(|| td.get_str("room_number")).unwrap_or("");
            if !room_ref.is_empty() {
                if let Some(rm) = resolve_room_doc(state.db.as_ref(), room_ref).await {
                    let mut rupd = Map::new();
                    rupd.insert("status".into(), json!("available"));
                    let _ = state.db.update_doc("rooms", &rm.id, rupd).await;
                }
            }
        }
        state.sync.publish("front_desk", "room_unblocked", json!({ "ticket_id": ticket_id, "status": "available" }));
        state.sync.publish("housekeeping", "room_unblocked", json!({ "ticket_id": ticket_id, "status": "available" }));
    }

    let updated = state
        .db
        .update_doc("maintenance_tickets", &ticket_id, updates.clone())
        .await
        .map_err(AppError::internal)?;

    state.sync.publish("maintenance", "ticket_updated", json!({
        "ticket_id": ticket_id,
        "status": new_status
    }));

    Ok(api_success(
        updated
            .map(|d| d.into_value_with_id())
            .unwrap_or_else(|| json!({ "id": ticket_id, "ticket_id": ticket_id, "status": new_status })),
    ))
}

async fn preventive_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "maintenance"], state.db.as_ref(), "/api/maintenance/preventive").await?;
    Ok(api_success(json!([
        {"system": "Central HVAC & Chillers", "frequency": "Monthly", "next_due": "2026-10-01", "assigned_lead": "Prakash Nair", "status": "scheduled"},
        {"system": "Elevators & Escalators", "frequency": "Bi-weekly", "next_due": "2026-09-20", "assigned_lead": "Otis Tech", "status": "in_progress"},
        {"system": "Diesel Generator Backup", "frequency": "Monthly", "next_due": "2026-09-25", "assigned_lead": "Chief Engineer", "status": "scheduled"},
        {"system": "Water Filtration & Plumbing", "frequency": "Quarterly", "next_due": "2026-11-15", "assigned_lead": "Plumbing Team", "status": "scheduled"}
    ])))
}

async fn assets_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "maintenance"], state.db.as_ref(), "/api/maintenance/assets").await?;
    let docs = state.db.stream("assets").await.unwrap_or_default();
    if docs.is_empty() {
        return Ok(api_success(json!([
            {"asset_id": "AST-001", "name": "Daikin VRV Chiller Unit", "location": "Rooftop North", "serial": "DK-88902", "installed": "2024-02-10", "warranty_until": "2029-02-10"},
            {"asset_id": "AST-002", "name": "Cummins 250kVA Generator", "location": "Basement Power Room", "serial": "CM-44120", "installed": "2023-11-15", "warranty_until": "2028-11-15"},
            {"asset_id": "AST-003", "name": "Schindler Smart Passenger Elevator 1", "location": "East Wing Shaft", "serial": "SCH-9901", "installed": "2023-08-01", "warranty_until": "2028-08-01"}
        ])));
    }
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn assets_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "maintenance"], state.db.as_ref(), "/api/maintenance/assets").await?;
    let mut doc = Map::new();
    for k in ["asset_id", "name", "location", "serial", "installed", "warranty_until"] {
        if let Some(v) = body.get(k) {
            doc.insert(k.into(), v.clone());
        }
    }
    let id = state.db.add_doc("assets", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Asset registered" })))
}
