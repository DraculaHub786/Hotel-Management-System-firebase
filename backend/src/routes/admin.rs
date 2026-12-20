use crate::auth::{
    log_audit_denied, random_hex, require_roles, require_user, sanitize_user_doc,
    session_set_cookie_header,
};
use crate::db::{safe_sort_key, Filter};
use crate::error::{api_success, AppError};
use crate::services::pricing::{resolve_room_doc, round2};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Map, Value};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/admin/dashboard", get(admin_dashboard_api))
        .route("/api/admin/analytics", get(admin_analytics_api))
        .route("/api/admin/staff", get(admin_staff_list))
        .route("/api/admin/staff/invite", post(admin_invite_staff))
        .route("/api/admin/staff/:user_id", get(admin_staff_detail).patch(admin_staff_update))
        .route("/api/admin/rooms", get(admin_rooms_get).post(admin_rooms_post))
        .route("/api/admin/rooms/:id", patch(admin_room_update).put(admin_room_update).delete(admin_room_delete))
        .route("/api/admin/facilities", get(admin_facilities_get).post(admin_facilities_post))
        .route("/api/admin/facilities/:id", patch(admin_facility_update).put(admin_facility_update).delete(admin_facility_delete))
        .route("/api/admin/menu", get(admin_menu_get).post(admin_menu_post))
        .route("/api/admin/menu/:id", patch(admin_menu_update).put(admin_menu_update).delete(admin_menu_delete))
        .route("/api/proposals", get(proposals_get_api).post(proposals_post_api))
        .route("/api/admin/proposals", get(proposals_get_api))
        .route("/api/admin/proposals/:id/review", post(proposal_review_api))
        .route("/api/admin/proposals/:id/approve", post(proposal_approve_alias_api))
        .route("/api/admin/proposals/:id/reject", post(proposal_reject_alias_api))
        .route("/api/admin/promo-codes", get(promo_get).post(promo_post))
        .route("/api/admin/services", get(services_catalogue_get))
        .route("/api/admin/all-bookings", get(all_bookings_api))
        .route("/api/admin/incidents", get(all_incidents_api))
        .route("/api/admin/backup-export", get(backup_export_api))
        .route("/api/super-admin/audit-log", get(audit_logs_api))
        .route("/api/super-admin/settings", get(settings_get).post(settings_post))
        .route("/api/super-admin/admins", get(super_admins_get))
        .route("/api/super-admin/impersonate", post(impersonate_api))
        .route("/api/staff/shift/clock", post(shift_clock_api))
}

async fn admin_dashboard_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin", "manager"], state.db.as_ref(), "/api/admin/dashboard").await?;
    let rooms = state.db.stream("rooms").await.unwrap_or_default();
    let bookings = state.db.stream("bookings").await.unwrap_or_default();
    let txns = state.db.stream("transactions").await.unwrap_or_default();
    let users = state.db.stream("users").await.unwrap_or_default();
    let total_revenue: f64 = txns
        .iter()
        .filter(|t| matches!(t.get_str("status").unwrap_or(""), "paid" | "settled"))
        .map(|t| t.get_f64("amount").unwrap_or(0.0))
        .sum();
    let occupied = rooms.iter().filter(|r| r.get_str("status") == Some("occupied")).count();

    Ok(api_success(json!({
        "total_rooms": rooms.len(),
        "occupied_rooms": occupied,
        "total_bookings": bookings.len(),
        "total_users": users.len(),
        "total_revenue": round2(total_revenue),
        "staff_count": users.iter().filter(|u| !matches!(u.get_str("role").unwrap_or("guest"), "guest" | "user" | "member")).count(),
    })))
}

async fn admin_analytics_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin", "manager", "accountant"], state.db.as_ref(), "/api/admin/analytics").await?;
    let txns = state.db.stream("transactions").await.unwrap_or_default();
    let rooms = state.db.stream("rooms").await.unwrap_or_default();
    let mut by_cat: Map<String, Value> = Map::new();
    let mut paid_rev = 0.0;
    for t in &txns {
        if matches!(t.get_str("status").unwrap_or(""), "paid" | "settled") {
            let amt = t.get_f64("amount").unwrap_or(0.0);
            paid_rev += amt;
            let cat = t.get_str("category").unwrap_or("room").to_string();
            let cur = by_cat.get(&cat).and_then(|v| v.as_f64()).unwrap_or(0.0);
            by_cat.insert(cat, json!(round2(cur + amt)));
        }
    }
    Ok(api_success(json!({
        "total_revenue": round2(paid_rev),
        "revenue_by_category": by_cat,
        "room_count": rooms.len(),
        "transaction_count": txns.len(),
    })))
}

async fn admin_staff_list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/staff").await?;
    let users = state.db.stream("users").await.map_err(AppError::internal)?;
    let out: Vec<Value> = users.iter().map(sanitize_user_doc).collect();
    Ok(api_success(out))
}

async fn admin_staff_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/staff/detail").await?;
    let doc = state
        .db
        .get_doc("users", &user_id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Staff member not found"))?;
    Ok(api_success(sanitize_user_doc(&doc)))
}

async fn admin_staff_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/staff/update").await?;
    let mut upd = Map::new();
    for k in ["name", "role", "staff_role", "department_id", "is_active"] {
        if let Some(v) = body.get(k) {
            upd.insert(k.into(), v.clone());
        }
    }
    let updated = state
        .db
        .update_doc("users", &user_id, upd)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Staff member not found"))?;
    Ok(api_success(sanitize_user_doc(&updated)))
}

async fn admin_invite_staff(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/staff/invite").await?;
    let role = body.get("role").and_then(|v| v.as_str()).unwrap_or("staff");

    if matches!(role, "admin" | "super_admin") && sess.user_role.as_deref() != Some("super_admin") {
        log_audit_denied(
            state.db.as_ref(),
            sess.user_email.as_deref().unwrap_or("unknown"),
            &sess.effective_role(),
            "/api/admin/staff/invite",
            "Attempted to invite admin without super_admin privileges",
        )
        .await;
        return Err(AppError::forbidden("Only super_admin can invite admin staff."));
    }

    let token = format!("inv_{}", random_hex(12));
    let now = Utc::now();
    let expires_at = (now + Duration::days(3)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut doc = Map::new();
    doc.insert("email".into(), json!(body.get("email").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase()));
    doc.insert("name".into(), json!(body.get("name").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("role".into(), json!(role));
    doc.insert("token".into(), json!(token));
    doc.insert("department_id".into(), json!(body.get("department_id").and_then(|v| v.as_str()).unwrap_or(&format!("dept_{role}"))));
    doc.insert("used".into(), json!(false));
    doc.insert("expires_at".into(), json!(expires_at));
    doc.insert("created_at".into(), json!(now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    state.db.set_doc("staff_invites", &token, doc).await.map_err(AppError::internal)?;

    Ok(api_success(json!({
        "invite_token": token,
        "invite_id": token,
        "invite_url": format!("/invite/{token}"),
        "email_sent": false,
        "expires_at": expires_at,
        "message": format!("Invitation generated. Onboarding path: /invite/{token}")
    })))
}

fn sanitize_image_input(body: &Value) -> Result<Option<String>, AppError> {
    let raw = body
        .get("image")
        .or_else(|| body.get("image_url"))
        .or_else(|| body.get("img"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    if raw.is_empty() {
        return Ok(None);
    }
    if raw.len() > 900_000 {
        return Err(AppError::bad_request("Attached image is too large (max ~650 KB after compression)."));
    }
    let ok_scheme = raw.starts_with("https://")
        || raw.starts_with("http://")
        || raw.starts_with("/static/")
        || raw.starts_with("data:image/");
    if !ok_scheme {
        return Err(AppError::bad_request("Image must be an https:// URL, /static/ path, or data:image/ attachment."));
    }
    Ok(Some(raw.to_string()))
}

fn parse_non_neg_price(body: &Value, default_val: f64) -> Result<f64, AppError> {
    let val = body
        .get("price_per_night")
        .or_else(|| body.get("price"))
        .and_then(|v| v.as_f64().or_else(|| v.as_i64().map(|n| n as f64)).or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())))
        .unwrap_or(default_val);
    if !val.is_finite() || val < 0.0 {
        return Err(AppError::bad_request("Price must be a non-negative number."));
    }
    Ok(round2(val))
}

fn normalize_amenities(val: Option<&Value>) -> Value {
    match val {
        Some(Value::Array(arr)) => Value::Array(arr.clone()),
        Some(Value::String(s)) => {
            let list: Vec<Value> = s
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(|x| json!(x))
                .collect();
            if list.is_empty() { json!(["WiFi", "AC", "Smart TV"]) } else { Value::Array(list) }
        }
        _ => json!(["WiFi", "AC", "Smart TV"]),
    }
}

fn normalize_slots(val: Option<&Value>) -> Value {
    match val {
        Some(Value::Array(arr)) if !arr.is_empty() => Value::Array(arr.clone()),
        Some(Value::String(s)) => {
            let list: Vec<Value> = s
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(|x| json!(x))
                .collect();
            if list.is_empty() { json!(["10:00 AM", "02:00 PM", "05:00 PM"]) } else { Value::Array(list) }
        }
        _ => json!(["10:00 AM", "02:00 PM", "05:00 PM"]),
    }
}

async fn admin_rooms_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/rooms").await?;
    let docs = state.db.stream("rooms").await.map_err(AppError::internal)?;
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn admin_rooms_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/rooms").await?;
    let number = body.get("number").and_then(|v| v.as_str()).unwrap_or("").trim();
    if number.is_empty() {
        return Err(AppError::bad_request("Room number is required"));
    }
    let existing = state.db.query("rooms", vec![Filter::eq("number", number.to_string())], Some(1)).await.unwrap_or_default();
    if !existing.is_empty() {
        return Err(AppError {
            status: StatusCode::CONFLICT,
            message: format!("Room {number} already exists on this property."),
            errors: None,
        });
    }
    let price = parse_non_neg_price(&body, 3500.0)?;
    let img_opt = sanitize_image_input(&body)?;
    let doc_id = format!("room_{number}");
    let mut room = Map::new();
    room.insert("id".into(), json!(doc_id));
    room.insert("number".into(), json!(number));
    room.insert("type".into(), json!(body.get("type").and_then(|v| v.as_str()).unwrap_or("Deluxe Room").trim()));
    room.insert("wing".into(), json!(body.get("wing").and_then(|v| v.as_str()).unwrap_or("Heritage Wing").trim()));
    room.insert("description".into(), json!(body.get("description").and_then(|v| v.as_str()).unwrap_or("").trim()));
    room.insert("price_per_night".into(), json!(price));
    room.insert("price".into(), json!(price));
    room.insert("capacity".into(), json!(body.get("capacity").and_then(|v| v.as_i64()).unwrap_or(2)));
    room.insert("floor".into(), json!(body.get("floor").and_then(|v| v.as_i64()).unwrap_or(1)));
    room.insert("amenities".into(), normalize_amenities(body.get("amenities")));
    room.insert("status".into(), json!(body.get("status").and_then(|v| v.as_str()).unwrap_or("available")));
    if let Some(img) = img_opt {
        room.insert("image".into(), json!(img.clone()));
        room.insert("image_url".into(), json!(img));
    }
    room.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    state.db.set_doc("rooms", &doc_id, room).await.map_err(AppError::internal)?;
    state.sync.publish("catalog", "room_created", json!({ "room_id": doc_id }));
    Ok(api_success(json!({ "room_id": doc_id, "message": "Room created successfully" })))
}

async fn admin_room_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/rooms/update").await?;
    let doc = resolve_room_doc(state.db.as_ref(), &id).await.ok_or_else(|| AppError::not_found("Room not found"))?;
    let mut upd = Map::new();
    if body.get("price_per_night").is_some() || body.get("price").is_some() {
        let p = parse_non_neg_price(&body, doc.get_f64("price").unwrap_or(3500.0))?;
        upd.insert("price_per_night".into(), json!(p));
        upd.insert("price".into(), json!(p));
    }
    if let Some(img) = sanitize_image_input(&body)? {
        upd.insert("image".into(), json!(img.clone()));
        upd.insert("image_url".into(), json!(img));
    }
    if body.get("amenities").is_some() {
        upd.insert("amenities".into(), normalize_amenities(body.get("amenities")));
    }
    for k in ["type", "wing", "description", "capacity", "floor", "status"] {
        if let Some(v) = body.get(k) {
            upd.insert(k.into(), v.clone());
        }
    }
    upd.insert("updated_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let _ = state.db.update_doc("rooms", &doc.id, upd).await.map_err(AppError::internal)?;
    state.sync.publish("catalog", "room_updated", json!({ "room_id": doc.id }));
    Ok(api_success(json!({ "room_id": doc.id, "message": "Room updated successfully" })))
}

async fn admin_room_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/rooms/delete").await?;
    let doc = resolve_room_doc(state.db.as_ref(), &id).await.ok_or_else(|| AppError::not_found("Room not found"))?;
    let _ = state.db.delete_doc("rooms", &doc.id).await;
    state.sync.publish("catalog", "room_deleted", json!({ "room_id": doc.id }));
    Ok(api_success(json!({ "message": "Room deleted successfully" })))
}

async fn admin_facilities_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/facilities").await?;
    let docs = state.db.stream("facilities").await.map_err(AppError::internal)?;
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn admin_facilities_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/facilities").await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if name.is_empty() {
        return Err(AppError::bad_request("Facility name is required"));
    }
    let price = parse_non_neg_price(&body, 0.0)?;
    let img_opt = sanitize_image_input(&body)?;
    let mut doc = Map::new();
    doc.insert("name".into(), json!(name));
    doc.insert("category".into(), json!(body.get("category").and_then(|v| v.as_str()).unwrap_or("Wellness").trim()));
    doc.insert("price".into(), json!(price));
    doc.insert("duration".into(), json!(body.get("duration").and_then(|v| v.as_str()).unwrap_or("60 mins").trim()));
    doc.insert("location".into(), json!(body.get("location").and_then(|v| v.as_str()).unwrap_or("Wellness Wing").trim()));
    doc.insert("slots".into(), normalize_slots(body.get("slots")));
    doc.insert("description".into(), json!(body.get("description").and_then(|v| v.as_str()).unwrap_or("").trim()));
    doc.insert("status".into(), json!(body.get("status").and_then(|v| v.as_str()).unwrap_or("active")));
    if let Some(img) = img_opt {
        doc.insert("image".into(), json!(img.clone()));
        doc.insert("image_url".into(), json!(img));
    }
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("facilities", doc).await.map_err(AppError::internal)?;
    state.sync.publish("catalog", "facility_created", json!({ "facility_id": id }));
    Ok(api_success(json!({ "facility_id": id, "id": id, "message": "Facility created successfully" })))
}

async fn admin_facility_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/facilities/update").await?;
    let mut obj = Map::new();
    for k in ["name", "category", "duration", "location", "description", "status"] {
        if let Some(v) = body.get(k) {
            obj.insert(k.into(), v.clone());
        }
    }
    if body.get("price").is_some() {
        obj.insert("price".into(), json!(parse_non_neg_price(&body, 0.0)?));
    }
    if body.get("slots").is_some() {
        obj.insert("slots".into(), normalize_slots(body.get("slots")));
    }
    if let Some(img) = sanitize_image_input(&body)? {
        obj.insert("image".into(), json!(img.clone()));
        obj.insert("image_url".into(), json!(img));
    }
    obj.insert("updated_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let _ = state.db.update_doc("facilities", &id, obj).await.map_err(AppError::internal)?;
    state.sync.publish("catalog", "facility_updated", json!({ "facility_id": id }));
    Ok(api_success(json!({ "facility_id": id, "id": id, "message": "Facility updated" })))
}

async fn admin_facility_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/facilities/delete").await?;
    let _ = state.db.delete_doc("facilities", &id).await;
    state.sync.publish("catalog", "facility_deleted", json!({ "facility_id": id }));
    Ok(api_success(json!({ "message": "Facility deleted successfully" })))
}

async fn admin_menu_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin", "chef", "kitchen"], state.db.as_ref(), "/api/admin/menu").await?;
    let docs = state.db.stream("menu_items").await.map_err(AppError::internal)?;
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn admin_menu_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/menu").await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if name.is_empty() {
        return Err(AppError::bad_request("Item name is required"));
    }
    let price = parse_non_neg_price(&body, 350.0)?;
    let img_opt = sanitize_image_input(&body)?;
    let avail = body.get("available").and_then(|v| v.as_bool()).unwrap_or(true);
    let desc = body.get("description").or_else(|| body.get("desc")).and_then(|v| v.as_str()).unwrap_or("").trim();
    let mut doc = Map::new();
    doc.insert("name".into(), json!(name));
    doc.insert("category".into(), json!(body.get("category").and_then(|v| v.as_str()).unwrap_or("Mains").trim()));
    doc.insert("price".into(), json!(price));
    doc.insert("description".into(), json!(desc));
    doc.insert("desc".into(), json!(desc));
    doc.insert("prep".into(), json!(body.get("prep").and_then(|v| v.as_str()).unwrap_or("18 mins").trim()));
    doc.insert("is_veg".into(), json!(body.get("is_veg").and_then(|v| v.as_bool()).unwrap_or(true)));
    doc.insert("available".into(), json!(avail));
    doc.insert("is_available".into(), json!(avail));
    if let Some(img) = img_opt {
        doc.insert("img".into(), json!(img.clone()));
        doc.insert("image_url".into(), json!(img.clone()));
        doc.insert("image".into(), json!(img));
    }
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("menu_items", doc).await.map_err(AppError::internal)?;
    state.sync.publish("catalog", "menu_created", json!({ "item_id": id }));
    Ok(api_success(json!({ "item_id": id, "id": id, "message": "Menu item created successfully" })))
}

async fn admin_menu_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin", "chef", "kitchen"], state.db.as_ref(), "/api/admin/menu/update").await?;
    let mut obj = Map::new();
    let is_kitchen_only = !sess.has_any_role(&["admin", "super_admin"]);
    if is_kitchen_only {
        // Chefs/kitchen staff can toggle 86 availability directly; full menu edits/new dishes go through Admin approval.
        if let Some(av) = body.get("available").or_else(|| body.get("is_available")).and_then(|v| v.as_bool()) {
            obj.insert("available".into(), json!(av));
            obj.insert("is_available".into(), json!(av));
        }
    } else {
        for k in ["name", "category", "prep", "is_veg", "available"] {
            if let Some(v) = body.get(k) {
                obj.insert(k.into(), v.clone());
            }
        }
        if let Some(av) = obj.get("available").and_then(|v| v.as_bool()) {
            obj.insert("is_available".into(), json!(av));
        }
        if body.get("price").is_some() {
            obj.insert("price".into(), json!(parse_non_neg_price(&body, 350.0)?));
        }
        if let Some(desc) = body.get("description").or_else(|| body.get("desc")).and_then(|v| v.as_str()) {
            obj.insert("description".into(), json!(desc.trim()));
            obj.insert("desc".into(), json!(desc.trim()));
        }
        if let Some(img) = sanitize_image_input(&body)? {
            obj.insert("img".into(), json!(img.clone()));
            obj.insert("image_url".into(), json!(img.clone()));
            obj.insert("image".into(), json!(img));
        }
    }
    obj.insert("updated_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let _ = state.db.update_doc("menu_items", &id, obj).await.map_err(AppError::internal)?;
    state.sync.publish("catalog", "menu_updated", json!({ "item_id": id }));
    Ok(api_success(json!({ "item_id": id, "message": "Menu item updated" })))
}

async fn admin_menu_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/menu/delete").await?;
    let _ = state.db.delete_doc("menu_items", &id).await;
    state.sync.publish("catalog", "menu_deleted", json!({ "item_id": id }));
    Ok(api_success(json!({ "message": "Menu item deleted" })))
}

const PROPOSAL_ROLES: &[&str] = &[
    "admin",
    "super_admin",
    "manager",
    "chef",
    "kitchen",
    "waiter",
    "room_service",
    "spa",
    "front_desk",
    "housekeeping",
    "laundry",
    "maintenance",
    "concierge",
];

#[derive(Deserialize)]
struct ProposalQuery {
    status: Option<String>,
    proposal_type: Option<String>,
}

async fn proposals_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ProposalQuery>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, PROPOSAL_ROLES, state.db.as_ref(), "/api/proposals").await?;
    let email = require_user(&sess)?.to_string();
    let is_admin = sess.has_any_role(&["admin", "super_admin"]);

    let mut docs = if is_admin {
        state.db.stream("catalog_proposals").await.unwrap_or_default()
    } else {
        state
            .db
            .query("catalog_proposals", vec![Filter::eq("submitted_by", email)], None)
            .await
            .unwrap_or_default()
    };

    if let Some(st) = q.status.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty() && s != "all") {
        docs.retain(|d| d.get_str("status").unwrap_or("pending").to_ascii_lowercase() == st);
    }
    if let Some(pt) = q.proposal_type.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty() && s != "all") {
        docs.retain(|d| d.get_str("proposal_type").unwrap_or("menu").to_ascii_lowercase() == pt);
    }
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn proposals_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, PROPOSAL_ROLES, state.db.as_ref(), "/api/proposals").await?;
    let submitter_email = require_user(&sess)?.to_string();
    let submitter_name = sess.user_name.clone().unwrap_or_else(|| submitter_email.clone());
    let submitter_role = sess.effective_role();

    let ptype = body
        .get("proposal_type")
        .or_else(|| body.get("type"))
        .and_then(|v| v.as_str())
        .unwrap_or("menu")
        .trim()
        .to_ascii_lowercase();
    if !matches!(ptype.as_str(), "menu" | "facility" | "room") {
        return Err(AppError::bad_request("proposal_type must be 'menu', 'facility', or 'room'."));
    }

    let name = body
        .get("name")
        .or_else(|| body.get("type_label"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let number = body.get("number").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if ptype == "room" && number.is_empty() && name.is_empty() {
        return Err(AppError::bad_request("Room number or room type is required."));
    }
    if ptype != "room" && name.is_empty() {
        return Err(AppError::bad_request("Item name is required."));
    }

    let price = parse_non_neg_price(&body, 350.0)?;
    let img_opt = sanitize_image_input(&body)?;
    let desc = body
        .get("description")
        .or_else(|| body.get("desc"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let recipe_notes = body
        .get("recipe_notes")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    let mut prop = Map::new();
    prop.insert("proposal_type".into(), json!(ptype));
    prop.insert("name".into(), json!(if name.is_empty() { format!("Room {number}") } else { name.clone() }));
    if !number.is_empty() {
        prop.insert("number".into(), json!(number));
    }
    prop.insert("price".into(), json!(price));
    prop.insert("description".into(), json!(desc));
    if !recipe_notes.is_empty() {
        prop.insert("recipe_notes".into(), json!(recipe_notes));
    }
    prop.insert(
        "category".into(),
        json!(body.get("category").and_then(|v| v.as_str()).unwrap_or(match ptype.as_str() {
            "facility" => "Ayurvedic Spa & Wellness",
            "room" => "Deluxe Room",
            _ => "Mains",
        }).trim()),
    );
    if ptype == "menu" {
        prop.insert("is_veg".into(), json!(body.get("is_veg").and_then(|v| v.as_bool()).unwrap_or(true)));
        prop.insert("prep".into(), json!(body.get("prep").and_then(|v| v.as_str()).unwrap_or("20 mins").trim()));
    } else if ptype == "facility" {
        prop.insert("duration".into(), json!(body.get("duration").and_then(|v| v.as_str()).unwrap_or("60 mins").trim()));
        prop.insert("location".into(), json!(body.get("location").and_then(|v| v.as_str()).unwrap_or("Wellness Wing").trim()));
        prop.insert("slots".into(), normalize_slots(body.get("slots")));
    } else {
        prop.insert("wing".into(), json!(body.get("wing").and_then(|v| v.as_str()).unwrap_or("Heritage Wing").trim()));
        prop.insert("floor".into(), json!(body.get("floor").and_then(|v| v.as_i64()).unwrap_or(1)));
        prop.insert("capacity".into(), json!(body.get("capacity").and_then(|v| v.as_i64()).unwrap_or(2)));
        prop.insert("amenities".into(), normalize_amenities(body.get("amenities")));
    }
    if let Some(img) = img_opt {
        prop.insert("image".into(), json!(img.clone()));
        prop.insert("image_url".into(), json!(img));
    }
    prop.insert("status".into(), json!("pending"));
    prop.insert("submitted_by".into(), json!(submitter_email));
    prop.insert("submitted_by_name".into(), json!(submitter_name));
    prop.insert("submitted_role".into(), json!(submitter_role));
    prop.insert("created_at".into(), json!(now));

    let pid = state.db.add_doc("catalog_proposals", prop).await.map_err(AppError::internal)?;

    let mut notif = Map::new();
    notif.insert("title".into(), json!(format!("New {} proposal for review", ptype)));
    notif.insert("message".into(), json!(format!("{} ({}) proposed '{}' at ₹{}.", submitter_name, submitter_role, if name.is_empty() { number } else { name }, price)));
    notif.insert("target_role".into(), json!("admin"));
    notif.insert("priority".into(), json!("high"));
    notif.insert("is_read".into(), json!(false));
    notif.insert("created_at".into(), json!(now));
    let _ = state.db.add_doc("notifications", notif).await;

    state.sync.publish("admin", "proposal_submitted", json!({ "proposal_id": pid, "proposal_type": ptype }));
    state.sync.publish("proposals", "proposal_submitted", json!({ "proposal_id": pid, "proposal_type": ptype }));

    Ok(api_success(json!({
        "proposal_id": pid,
        "id": pid,
        "status": "pending",
        "message": "Proposal forwarded to Admin & Super Admin for approval!"
    })))
}

async fn proposal_approve_alias_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<Value>>,
) -> Result<impl IntoResponse, AppError> {
    let mut payload = body.map(|b| b.0).unwrap_or_else(|| json!({}));
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("action".into(), json!("approve"));
    }
    proposal_review_inner(&state, &headers, &id, payload).await
}

async fn proposal_reject_alias_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<Value>>,
) -> Result<impl IntoResponse, AppError> {
    let mut payload = body.map(|b| b.0).unwrap_or_else(|| json!({}));
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("action".into(), json!("reject"));
    }
    proposal_review_inner(&state, &headers, &id, payload).await
}

async fn proposal_review_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    proposal_review_inner(&state, &headers, &id, body).await
}

async fn proposal_review_inner(
    state: &AppState,
    headers: &HeaderMap,
    id: &str,
    body: Value,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/proposals/review").await?;
    let reviewer = require_user(&sess)?.to_string();

    let doc = state
        .db
        .get_doc("catalog_proposals", id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Proposal not found"))?;

    if doc.get_str("status").unwrap_or("pending") != "pending" {
        return Err(AppError::bad_request("This proposal has already been reviewed."));
    }

    let action = body
        .get("action")
        .and_then(|v| v.as_str())
        .unwrap_or("approve")
        .trim()
        .to_ascii_lowercase();
    if !matches!(action.as_str(), "approve" | "reject") {
        return Err(AppError::bad_request("Action must be 'approve' or 'reject'."));
    }

    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let admin_note = body.get("admin_note").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let ptype = doc.get_str("proposal_type").unwrap_or("menu").to_ascii_lowercase();
    let submitter_email = doc.get_str("submitted_by").unwrap_or("").to_string();
    let submitter_role = doc.get_str("submitted_role").unwrap_or("chef").to_string();

    let mut published_id: Option<String> = None;
    let final_name = body
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| doc.get_str("name").unwrap_or("Untitled"))
        .to_string();
    let final_price = if body.get("price").is_some() || body.get("price_per_night").is_some() {
        parse_non_neg_price(&body, doc.get_f64("price").unwrap_or(0.0))?
    } else {
        round2(doc.get_f64("price").unwrap_or(0.0))
    };
    let final_desc = body
        .get("description")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or_else(|| doc.get_str("description").unwrap_or(""))
        .to_string();
    let final_img = sanitize_image_input(&body)?.or_else(|| {
        doc.get_str("image")
            .or_else(|| doc.get_str("image_url"))
            .or_else(|| doc.get_str("img"))
            .map(str::to_string)
    });

    if action == "approve" {
        if ptype == "menu" {
            let mut dish = Map::new();
            dish.insert("name".into(), json!(final_name));
            dish.insert("category".into(), json!(body.get("category").and_then(|v| v.as_str()).unwrap_or_else(|| doc.get_str("category").unwrap_or("Mains"))));
            dish.insert("price".into(), json!(final_price));
            dish.insert("description".into(), json!(final_desc));
            dish.insert("desc".into(), json!(final_desc));
            dish.insert("prep".into(), json!(doc.get_str("prep").unwrap_or("20 mins")));
            dish.insert("is_veg".into(), json!(doc.get_bool("is_veg").unwrap_or(true)));
            dish.insert("available".into(), json!(true));
            dish.insert("is_available".into(), json!(true));
            if let Some(ref notes) = doc.get_str("recipe_notes") {
                dish.insert("recipe_notes".into(), json!(notes));
            }
            if let Some(ref img) = final_img {
                dish.insert("img".into(), json!(img));
                dish.insert("image_url".into(), json!(img));
                dish.insert("image".into(), json!(img));
            }
            dish.insert("submitted_by".into(), json!(submitter_email));
            dish.insert("approved_by".into(), json!(reviewer));
            dish.insert("created_at".into(), json!(now));
            published_id = Some(state.db.add_doc("menu_items", dish).await.map_err(AppError::internal)?);
        } else if ptype == "facility" {
            let mut fac = Map::new();
            fac.insert("name".into(), json!(final_name));
            fac.insert("category".into(), json!(body.get("category").and_then(|v| v.as_str()).unwrap_or_else(|| doc.get_str("category").unwrap_or("Ayurvedic Spa & Wellness"))));
            fac.insert("price".into(), json!(final_price));
            fac.insert("duration".into(), json!(doc.get_str("duration").unwrap_or("60 mins")));
            fac.insert("location".into(), json!(doc.get_str("location").unwrap_or("Wellness Wing")));
            fac.insert("slots".into(), doc.data.get("slots").cloned().unwrap_or_else(|| json!(["10:00 AM", "02:00 PM", "05:00 PM"])));
            fac.insert("description".into(), json!(final_desc));
            fac.insert("status".into(), json!("active"));
            if let Some(ref img) = final_img {
                fac.insert("image".into(), json!(img));
                fac.insert("image_url".into(), json!(img));
            }
            fac.insert("submitted_by".into(), json!(submitter_email));
            fac.insert("approved_by".into(), json!(reviewer));
            fac.insert("created_at".into(), json!(now));
            published_id = Some(state.db.add_doc("facilities", fac).await.map_err(AppError::internal)?);
        } else {
            let num = doc.get_str("number").unwrap_or("").trim().to_string();
            let rid = if num.is_empty() { format!("room_{id}") } else { format!("room_{num}") };
            let rnum = if num.is_empty() { id.to_string() } else { num };
            let mut rm = Map::new();
            rm.insert("id".into(), json!(rid));
            rm.insert("number".into(), json!(rnum));
            rm.insert("type".into(), json!(body.get("category").and_then(|v| v.as_str()).unwrap_or(&final_name)));
            rm.insert("wing".into(), json!(doc.get_str("wing").unwrap_or("Heritage Wing")));
            rm.insert("description".into(), json!(final_desc));
            rm.insert("price_per_night".into(), json!(final_price));
            rm.insert("price".into(), json!(final_price));
            rm.insert("capacity".into(), json!(doc.data.get("capacity").cloned().unwrap_or_else(|| json!(2))));
            rm.insert("floor".into(), json!(doc.data.get("floor").cloned().unwrap_or_else(|| json!(1))));
            rm.insert("amenities".into(), doc.data.get("amenities").cloned().unwrap_or_else(|| json!(["WiFi", "AC", "Smart TV"])));
            rm.insert("status".into(), json!("available"));
            if let Some(ref img) = final_img {
                rm.insert("image".into(), json!(img));
                rm.insert("image_url".into(), json!(img));
            }
            rm.insert("submitted_by".into(), json!(submitter_email));
            rm.insert("approved_by".into(), json!(reviewer));
            rm.insert("created_at".into(), json!(now));
            state.db.set_doc("rooms", &rid, rm).await.map_err(AppError::internal)?;
            published_id = Some(rid);
        }
    }

    let final_status = if action == "approve" { "approved" } else { "rejected" };
    let mut upd = Map::new();
    upd.insert("status".into(), json!(final_status));
    upd.insert("reviewed_by".into(), json!(reviewer));
    upd.insert("reviewed_at".into(), json!(now));
    upd.insert("admin_note".into(), json!(admin_note));
    if let Some(ref pid) = published_id {
        upd.insert("published_id".into(), json!(pid));
    }
    let _ = state.db.update_doc("catalog_proposals", id, upd).await.map_err(AppError::internal)?;

    let mut notif = Map::new();
    notif.insert("title".into(), json!(format!("Catalog proposal {}", final_status)));
    notif.insert("message".into(), json!(format!("Admin {} your {} proposal '{}'.", final_status, ptype, final_name)));
    notif.insert("target_role".into(), json!(submitter_role));
    if !submitter_email.is_empty() {
        notif.insert("target_email".into(), json!(submitter_email));
    }
    notif.insert("is_read".into(), json!(false));
    notif.insert("created_at".into(), json!(now));
    let _ = state.db.add_doc("notifications", notif).await;

    state.sync.publish("catalog", "proposal_reviewed", json!({ "proposal_id": id, "status": final_status }));
    state.sync.publish("proposals", "proposal_reviewed", json!({ "proposal_id": id, "status": final_status }));

    Ok(api_success(json!({
        "proposal_id": id,
        "status": final_status,
        "published_id": published_id,
        "message": if action == "approve" {
            format!("Approved & published '{}' to live catalog!", final_name)
        } else {
            format!("Proposal '{}' rejected.", final_name)
        }
    })))
}

async fn promo_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/promo-codes").await?;
    let docs = state.db.stream("promo_codes").await.unwrap_or_default();
    if docs.is_empty() {
        return Ok(api_success(json!([
            {"code": "WELCOME10", "discount_pct": 10, "max_uses": 500, "active": true},
            {"code": "VIPMONSOON", "discount_pct": 15, "max_uses": 100, "active": true}
        ])));
    }
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn promo_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/promo-codes").await?;
    let obj = body.as_object().cloned().unwrap_or_default();
    let id = state.db.add_doc("promo_codes", obj).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Promo code created" })))
}

async fn services_catalogue_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/services").await?;
    Ok(api_success(json!([
        {"name": "Express Laundry & Dry Cleaning", "category": "Housekeeping", "base_price": 500},
        {"name": "Airport Luxury Chauffeur Transfer", "category": "Concierge", "base_price": 2500},
        {"name": "In-room Ayurvedic Rejuvenation", "category": "Wellness", "base_price": 3500}
    ])))
}

async fn all_bookings_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/all-bookings").await?;
    let docs = state.db.stream("bookings").await.map_err(AppError::internal)?;
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn all_incidents_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/incidents").await?;
    let docs = state.db.stream("security_incidents").await.map_err(AppError::internal)?;
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

#[derive(Deserialize)]
struct ExportQuery {
    collection: Option<String>,
}

async fn backup_export_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ExportQuery>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/admin/backup-export").await?;
    let col_name = match q.collection.as_deref().unwrap_or("bookings") {
        "users" => "users",
        "transactions" => "transactions",
        "rooms" => "rooms",
        _ => "bookings",
    };
    let docs = state.db.stream(col_name).await.map_err(AppError::internal)?;
    let mut csv = String::new();
    if let Some(first) = docs.first() {
        let mut keys: Vec<String> = first
            .data
            .keys()
            .filter(|k| k.as_str() != "password")
            .cloned()
            .collect();
        keys.sort();
        csv.push_str(&keys.join(","));
        csv.push('\n');
        for d in &docs {
            let line = keys
                .iter()
                .map(|k| {
                    let s = d
                        .data
                        .get(k)
                        .map(|v| match v {
                            Value::String(st) => st.clone(),
                            other => other.to_string(),
                        })
                        .unwrap_or_default();
                    let safe = if s.starts_with(['=', '+', '-', '@']) {
                        format!("'{s}")
                    } else {
                        s
                    };
                    format!("\"{}\"", safe.replace('"', "\"\""))
                })
                .collect::<Vec<_>>()
                .join(",");
            csv.push_str(&line);
            csv.push('\n');
        }
    }
    let mut hdrs = HeaderMap::new();
    hdrs.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment;filename=nurehaya_export_{col_name}.csv")) {
        hdrs.insert(header::CONTENT_DISPOSITION, cd);
    }
    Ok((StatusCode::OK, hdrs, csv))
}

async fn audit_logs_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/super-admin/audit-log").await?;
    let mut docs = state.db.stream("audit_logs").await.map_err(AppError::internal)?;
    docs.sort_by(|a, b| safe_sort_key(b.data.get("timestamp")).cmp(&safe_sort_key(a.data.get("timestamp"))));
    let out: Vec<Value> = docs.into_iter().take(100).map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn settings_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/super-admin/settings").await?;
    let mut sdata = state
        .db
        .get_doc("settings", "global")
        .await
        .ok()
        .flatten()
        .map(|d| d.data)
        .unwrap_or_default();

    if let Some(pay) = sdata.get_mut("payment").and_then(|v| v.as_object_mut()) {
        if let Some(raw) = pay.get("api_key").and_then(|v| v.as_str()).map(str::to_string) {
            let masked = if raw.len() > 12 {
                format!("{}••••{}", &raw[..8], &raw[raw.len() - 4..])
            } else {
                "••••••••".to_string()
            };
            pay.insert("api_key".into(), json!(masked));
        }
    } else {
        sdata.insert("payment".into(), json!({ "provider": "razorpay", "api_key": "rzp_live_••••1234" }));
    }
    sdata.entry("otp".to_string()).or_insert_with(|| json!({ "provider": "twilio", "length": 6, "expiry_minutes": 5, "max_attempts": 5 }));
    sdata.entry("pricing".to_string()).or_insert_with(|| json!({ "tax_percent": 5, "service_charge_percent": 2.5 }));
    sdata.entry("feature_flags".to_string()).or_insert_with(|| json!({ "facility_booking_enabled": true, "dark_mode_enabled": false }));
    Ok(api_success(Value::Object(sdata)))
}

async fn settings_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin"], state.db.as_ref(), "/api/super-admin/settings").await?;
    let obj = body.as_object().cloned().unwrap_or_default();
    state.db.set_doc("settings", "global", obj).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "message": "Settings updated" })))
}

async fn super_admins_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["super_admin"], state.db.as_ref(), "/api/super-admin/admins").await?;
    let docs = state
        .db
        .query("users", vec![Filter::is_in("role", vec![json!("admin"), json!("super_admin")])], None)
        .await
        .map_err(AppError::internal)?;
    let out: Vec<Value> = docs.iter().map(sanitize_user_doc).collect();
    Ok(api_success(out))
}

async fn impersonate_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let mut sess = state.session(&headers);
    require_roles(&sess, &["super_admin"], state.db.as_ref(), "/api/super-admin/impersonate").await?;
    let target_email = body
        .get("target_user_email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let target_role = body
        .get("target_role")
        .and_then(|v| v.as_str())
        .unwrap_or("guest")
        .to_string();
    if target_email.is_empty() {
        return Err(AppError::bad_request("target_user_email is required"));
    }

    sess.user_email = Some(target_email.clone());
    sess.user_role = Some(target_role.clone());
    sess.staff_role = None;

    let mut hdrs = HeaderMap::new();
    hdrs.insert(header::SET_COOKIE, session_set_cookie_header(&sess, &state.config));
    Ok((
        StatusCode::OK,
        hdrs,
        Json(json!({
            "ok": true,
            "data": { "message": format!("Now impersonating {target_email}"), "role": target_role }
        })),
    )
        .into_response())
}

async fn shift_clock_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let action = body.get("action").and_then(|v| v.as_str()).unwrap_or("toggle");
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut alog = Map::new();
    alog.insert("timestamp".into(), json!(now));
    alog.insert("actor_id".into(), json!(email));
    alog.insert("actor_role".into(), json!(sess.effective_role()));
    alog.insert("action".into(), json!(format!("shift_clock_{action}")));
    alog.insert("target_type".into(), json!("shift_punch"));
    alog.insert("target_id".into(), json!(email));
    alog.insert("details".into(), json!(format!("Staff shift punch: {action}")));
    let _ = state.db.add_doc("audit_logs", alog).await;
    Ok(api_success(json!({
        "action": action,
        "timestamp": now,
        "message": format!("Successfully clocked {action}")
    })))
}
