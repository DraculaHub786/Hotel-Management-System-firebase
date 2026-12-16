use crate::auth::{require_roles, require_user};
use crate::db::{safe_sort_key, Filter};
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

const HK_ROLES: &[&str] = &["admin", "manager", "housekeeping", "front_desk"];
const LAUNDRY_ROLES: &[&str] = &["admin", "manager", "laundry", "housekeeping", "front_desk"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/housekeeping/tasks", get(hk_tasks_get).post(hk_tasks_post))
        .route("/api/housekeeping/tasks/:id", post(hk_task_update).patch(hk_task_update))
        .route("/api/housekeeping/tasks/:id/report-issue", post(hk_report_issue))
        .route("/api/laundry/tasks", get(laundry_get).post(laundry_post))
        .route("/api/laundry/tasks/:id", post(laundry_update).patch(laundry_update))
        .route("/api/service-requests", get(service_requests_get).post(service_requests_post))
        .route("/api/services/request", post(service_requests_post))
        .route("/api/housekeeping/lost-found", get(lost_found_get).post(lost_found_post))
        .route("/api/housekeeping/linen", get(linen_get).post(linen_post))
}

async fn hk_tasks_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, HK_ROLES, state.db.as_ref(), "/api/housekeeping/tasks").await?;
    let mut docs = state.db.stream("housekeeping_tasks").await.map_err(AppError::internal)?;
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn hk_tasks_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, HK_ROLES, state.db.as_ref(), "/api/housekeeping/tasks").await?;
    let mut doc = Map::new();
    doc.insert("room_number".into(), json!(body.get("room_number").and_then(|v| v.as_str()).unwrap_or("101")));
    doc.insert("type".into(), json!(body.get("type").and_then(|v| v.as_str()).unwrap_or("Daily Cleaning")));
    doc.insert("priority".into(), json!(body.get("priority").and_then(|v| v.as_str()).unwrap_or("normal")));
    doc.insert("status".into(), json!(body.get("status").and_then(|v| v.as_str()).unwrap_or("pending")));
    doc.insert("assigned_to".into(), json!(body.get("assigned_to").and_then(|v| v.as_str()).unwrap_or("cleaning@nur-e-haya.com")));
    doc.insert("notes".into(), json!(body.get("notes").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("housekeeping_tasks", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Housekeeping task created." })))
}

async fn hk_task_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, HK_ROLES, state.db.as_ref(), "/api/housekeeping/tasks/update").await?;
    let status = body.get("status").and_then(|v| v.as_str()).unwrap_or("in_progress").to_string();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut upd = Map::new();
    upd.insert("status".into(), json!(status));
    upd.insert("updated_at".into(), json!(now));

    let doc = state.db.update_doc("housekeeping_tasks", &task_id, upd).await.map_err(AppError::internal)?;
    if let Some(ref td) = doc {
        if status == "done" {
            if let Some(tbl_id) = td.get_str("table_id") {
                let mut r = Map::new();
                r.insert("status".into(), json!("available"));
                r.insert("guest_name".into(), json!(""));
                r.insert("order_id".into(), json!(""));
                r.insert("cleaned_at".into(), json!(now));
                let _ = state.db.update_doc("restaurant_tables", tbl_id, r).await;
            }
            let rnum = td.get_str("room_number").unwrap_or("");
            if !rnum.is_empty() && !rnum.starts_with("Table ") {
                if let Some(rm) = resolve_room_doc(state.db.as_ref(), rnum).await {
                    let mut rupd = Map::new();
                    rupd.insert("status".into(), json!("available"));
                    let _ = state.db.update_doc("rooms", &rm.id, rupd).await;
                }
            }
        }
        return Ok(api_success(td.to_value_with_id()));
    }
    Ok(api_success(json!({ "id": task_id, "status": status })))
}

async fn hk_report_issue(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "housekeeping"], state.db.as_ref(), "/api/housekeeping/report-issue").await?;

    let existing = state.db.get_doc("housekeeping_tasks", &task_id).await.ok().flatten();
    let rnum = body
        .get("room_number")
        .and_then(|v| v.as_str())
        .or_else(|| existing.as_ref().and_then(|d| d.get_str("room_number")))
        .unwrap_or("101")
        .to_string();

    let mut room_id = body.get("room_id").and_then(|v| v.as_str()).map(str::to_string);
    if let Some(rm) = resolve_room_doc(state.db.as_ref(), room_id.as_deref().unwrap_or(&rnum)).await {
        room_id = Some(rm.id.clone());
        let mut rupd = Map::new();
        rupd.insert("status".into(), json!("maintenance"));
        let _ = state.db.update_doc("rooms", &rm.id, rupd).await;
    }

    let resolved_rid = room_id.unwrap_or_else(|| format!("room_{rnum}"));
    let mut ticket = Map::new();
    ticket.insert("source".into(), json!("housekeeping"));
    ticket.insert("task_id".into(), json!(task_id));
    ticket.insert("room_number".into(), json!(rnum));
    ticket.insert("room_id".into(), json!(resolved_rid));
    ticket.insert("issue_type".into(), json!(body.get("issue_type").and_then(|v| v.as_str()).unwrap_or("general")));
    ticket.insert("description".into(), json!(body.get("description").and_then(|v| v.as_str()).unwrap_or("")));
    ticket.insert("priority".into(), json!(body.get("priority").and_then(|v| v.as_str()).unwrap_or("high")));
    ticket.insert("status".into(), json!("open"));
    ticket.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));

    let tid = state.db.add_doc("maintenance_tickets", ticket).await.map_err(AppError::internal)?;
    Ok(api_success(json!({
        "maintenance_ticket_id": tid,
        "room_id": resolved_rid,
        "room_blocked": true,
        "message": "Maintenance issue reported and ticket dispatched."
    })))
}

async fn laundry_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, LAUNDRY_ROLES, state.db.as_ref(), "/api/laundry/tasks").await?;
    let docs = state.db.stream("laundry_tasks").await.map_err(AppError::internal)?;
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn laundry_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, LAUNDRY_ROLES, state.db.as_ref(), "/api/laundry/tasks").await?;
    let mut doc = Map::new();
    doc.insert("room_guest".into(), json!(body.get("room_guest").and_then(|v| v.as_str()).unwrap_or("Guest")));
    doc.insert("items".into(), body.get("items").cloned().unwrap_or_else(|| json!([])));
    doc.insert("pickup_time".into(), body.get("pickup_time").cloned().unwrap_or(Value::Null));
    doc.insert("delivery_time".into(), body.get("delivery_time").cloned().unwrap_or(Value::Null));
    doc.insert("status".into(), json!(body.get("status").and_then(|v| v.as_str()).unwrap_or("received")));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("laundry_tasks", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "task_id": id, "id": id, "message": "Laundry order created" })))
}

async fn laundry_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, LAUNDRY_ROLES, state.db.as_ref(), "/api/laundry/tasks/update").await?;
    let mut upd = Map::new();
    if let Some(s) = body.get("status") {
        upd.insert("status".into(), s.clone());
    }
    if let Some(d) = body.get("delivery_time") {
        upd.insert("delivery_time".into(), d.clone());
    }
    upd.insert("updated_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let doc = state.db.update_doc("laundry_tasks", &id, upd.clone()).await.map_err(AppError::internal)?;
    Ok(api_success(
        doc.map(|d| d.into_value_with_id()).unwrap_or_else(|| json!({ "id": id })),
    ))
}

async fn service_requests_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut docs = if sess.has_any_role(&["admin", "manager", "housekeeping", "laundry", "maintenance"]) {
        state.db.stream("service_requests").await.map_err(AppError::internal)?
    } else {
        state
            .db
            .query("service_requests", vec![Filter::eq("user_email", email.to_string())], None)
            .await
            .map_err(AppError::internal)?
    };
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn service_requests_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let req_no = format!("SR{}", Utc::now().timestamp() % 100000);
    let stype = body.get("service_type").and_then(|v| v.as_str()).unwrap_or("cleaning").to_string();
    let room_num = body.get("room_number").and_then(|v| v.as_str()).unwrap_or("101").to_string();
    let priority = body.get("priority").and_then(|v| v.as_str()).unwrap_or("medium").to_string();
    let description = body.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();

    let mut sdoc = Map::new();
    sdoc.insert("request_no".into(), json!(req_no));
    sdoc.insert("user_email".into(), json!(email));
    sdoc.insert("room_number".into(), json!(room_num));
    sdoc.insert("service_type".into(), json!(stype));
    sdoc.insert("priority".into(), json!(priority));
    sdoc.insert("description".into(), json!(description));
    sdoc.insert("status".into(), json!("pending"));
    sdoc.insert("created_at".into(), json!(now));

    let id = state.db.add_doc("service_requests", sdoc).await.map_err(AppError::internal)?;

    if matches!(stype.as_str(), "cleaning" | "turnover") {
        let mut hk = Map::new();
        hk.insert("task_no".into(), json!(req_no));
        hk.insert("room_number".into(), json!(room_num));
        hk.insert("type".into(), json!(stype));
        hk.insert("priority".into(), json!(priority));
        hk.insert("description".into(), json!(description));
        hk.insert("status".into(), json!("pending"));
        hk.insert("created_at".into(), json!(now));
        let _ = state.db.add_doc("housekeeping_tasks", hk).await;
    } else if stype == "laundry" {
        let mut ld = Map::new();
        ld.insert("room_guest".into(), json!(format!("Room {room_num}")));
        ld.insert("items".into(), json!([{"name": "Laundry Bag", "qty": 1}]));
        ld.insert("status".into(), json!("pending"));
        ld.insert("created_at".into(), json!(now));
        let _ = state.db.add_doc("laundry_tasks", ld).await;
    }

    Ok(api_success(json!({
        "id": id,
        "request_id": id,
        "request_no": req_no,
        "message": "Service request submitted. Staff has been notified."
    })))
}

async fn lost_found_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, HK_ROLES, state.db.as_ref(), "/api/housekeeping/lost-found").await?;
    let docs = state.db.stream("lost_found").await.unwrap_or_default();
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn lost_found_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, HK_ROLES, state.db.as_ref(), "/api/housekeeping/lost-found").await?;
    let mut doc = Map::new();
    doc.insert("item_name".into(), json!(body.get("item_name").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("location_found".into(), json!(body.get("location_found").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("found_by".into(), json!(sess.user_email));
    doc.insert("status".into(), json!("stored"));
    doc.insert("description".into(), json!(body.get("description").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("lost_found", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Item registered in Lost & Found" })))
}

async fn linen_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "housekeeping"], state.db.as_ref(), "/api/housekeeping/linen").await?;
    let docs = state.db.stream("linen_stock").await.unwrap_or_default();
    if docs.is_empty() {
        return Ok(api_success(json!([
            {"id": "ln_1", "name": "Bed Sheets (King)", "clean": 120, "in_use": 80, "laundry": 30},
            {"id": "ln_2", "name": "Bath Towels", "clean": 200, "in_use": 140, "laundry": 60},
            {"id": "ln_3", "name": "Duvet Covers", "clean": 95, "in_use": 75, "laundry": 20},
            {"id": "ln_4", "name": "Bathrobes", "clean": 60, "in_use": 40, "laundry": 15}
        ])));
    }
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn linen_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "housekeeping"], state.db.as_ref(), "/api/housekeeping/linen").await?;
    let mut doc = Map::new();
    doc.insert("name".into(), json!(body.get("name").and_then(|v| v.as_str()).unwrap_or("Linen Item")));
    doc.insert("clean".into(), json!(body.get("clean").and_then(|v| v.as_i64()).unwrap_or(0)));
    doc.insert("in_use".into(), json!(body.get("in_use").and_then(|v| v.as_i64()).unwrap_or(0)));
    doc.insert("laundry".into(), json!(body.get("laundry").and_then(|v| v.as_i64()).unwrap_or(0)));
    let id = state.db.add_doc("linen_stock", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Linen stock updated" })))
}
