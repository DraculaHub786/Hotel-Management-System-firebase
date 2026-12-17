use crate::auth::{require_user, sanitize_user_doc, session_set_cookie_header, random_hex};
use crate::db::{safe_sort_key, Filter};
use crate::error::{api_success, AppError};
use crate::state::AppState;
use crate::sync::resolve_allowed_channels;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tracing::warn;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/health", get(health_api))
        .route("/api/user/active-stay-dining", get(active_stay_dining_api))
        .route("/api/user/profile", get(profile_get_api).put(profile_update_api).post(profile_update_api))
        .route("/api/notifications", get(notifications_get_api).post(notifications_post_api))
        .route("/api/notifications/:id/read", post(notification_read_api))
        .route("/api/search", get(search_api))
        .route("/api/chatbot", post(chatbot_api))
        .route("/api/chatbot/message", post(chatbot_message_api))
        .route("/api/chatbot/suggestions", get(chatbot_suggestions_api))
        .route("/api/chatbot/history", get(chatbot_history_api))
        .route("/api/chatbot/transfer", post(chatbot_transfer_api))
        .route("/api/sync/stream", get(sync_stream_api))
}

async fn health_api() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "status": "healthy",
            "service": "nur-e-haya-os"
        })),
    )
}

async fn active_stay_dining_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;

    let mut active_room: Option<Value> = None;
    if let Ok(mut bdocs) = state
        .db
        .query("bookings", vec![Filter::eq("user_email", email.to_string())], None)
        .await
    {
        bdocs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
        for b in bdocs {
            let status = b.get_str("status").unwrap_or("").to_ascii_lowercase();
            if matches!(status.as_str(), "confirmed" | "checked_in" | "paid" | "active") {
                active_room = Some(json!({
                    "id": b.id,
                    "room_number": b.get_str("room_number").or_else(|| b.get_str("room_id")).unwrap_or("101"),
                    "booking_no": b.get_str("booking_no").unwrap_or(""),
                    "status": status,
                    "check_in": b.get_str("check_in").unwrap_or(""),
                    "check_out": b.get_str("check_out").unwrap_or(""),
                    "guest_name": b.get_str("guest_name").unwrap_or(""),
                }));
                break;
            }
        }
    }

    let mut active_dining: Option<Value> = None;
    if let Ok(mut odocs) = state
        .db
        .query("orders", vec![Filter::eq("user_email", email.to_string())], None)
        .await
    {
        odocs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
        for o in odocs {
            if let Some(tbl) = o.get_str("table_number").filter(|t| !t.is_empty()) {
                let status = o.get_str("status").unwrap_or("").to_ascii_lowercase();
                if matches!(
                    status.as_str(),
                    "received" | "preparing" | "ready" | "delivering" | "delivered" | "bill_pending" | "active" | "paid"
                ) {
                    let pay_status = o
                        .get_str("payment_status")
                        .map(|s| s.to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| if status == "paid" { "paid".into() } else { "pending".into() });
                    active_dining = Some(json!({
                        "id": o.id,
                        "table_number": tbl,
                        "order_no": o.get_str("order_no").unwrap_or(""),
                        "status": status,
                        "payment_status": pay_status,
                        "payment_method": o.get_str("payment_method").unwrap_or("card"),
                        "items": o.data.get("items").cloned().unwrap_or_else(|| json!([])),
                        "subtotal": o.get_f64("subtotal").unwrap_or(0.0),
                        "tax": o.get_f64("tax").unwrap_or(0.0),
                        "total": o.get_f64("total").unwrap_or(0.0),
                        "created_at": o.get_str("created_at").unwrap_or(""),
                        "txn_id": o.get_str("txn_id").unwrap_or(""),
                    }));
                    break;
                }
            }
        }
    }

    Ok(api_success(json!({
        "has_active_stay": active_room.is_some(),
        "active_room": active_room,
        "has_active_dining": active_dining.is_some(),
        "active_dining": active_dining,
    })))
}

async fn profile_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let docs = state
        .db
        .query("users", vec![Filter::eq("email", email.to_string())], Some(1))
        .await
        .map_err(AppError::internal)?;
    let doc = docs.into_iter().next().ok_or_else(|| AppError::not_found("User not found"))?;
    Ok(api_success(sanitize_user_doc(&doc)))
}

async fn profile_update_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let mut sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();

    let docs = state
        .db
        .query("users", vec![Filter::eq("email", email.clone())], Some(1))
        .await
        .map_err(AppError::internal)?;
    let doc = docs.into_iter().next().ok_or_else(|| AppError::not_found("User not found"))?;

    let mut updates = Map::new();
    if let Some(val) = body.get("name").or_else(|| body.get("username")).and_then(|v| v.as_str()) {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            updates.insert("name".into(), json!(trimmed));
            updates.insert("username".into(), json!(trimmed));
            sess.user_name = Some(trimmed.to_string());
        }
    }
    if let Some(new_em) = body.get("email").and_then(|v| v.as_str()).map(|s| s.trim().to_ascii_lowercase()) {
        if !new_em.is_empty() && new_em != email {
            let dup = state
                .db
                .query("users", vec![Filter::eq("email", new_em.clone())], Some(1))
                .await
                .map_err(AppError::internal)?;
            if !dup.is_empty() {
                return Err(AppError {
                    status: StatusCode::CONFLICT,
                    message: "That email address is already in use by another account.".into(),
                    errors: None,
                });
            }
            updates.insert("email".into(), json!(new_em));
            sess.user_email = Some(new_em);
        }
    }

    for field in [
        "phone",
        "secondary_email",
        "age",
        "gender",
        "nationality",
        "id_type",
        "id_number",
        "address",
        "city",
        "state",
        "country",
        "pincode",
        "dietary_preference",
        "stay_preferences",
        "emergency_contact_name",
        "emergency_contact_phone",
    ] {
        if let Some(v) = body.get(field) {
            let s = v.as_str().map(str::trim).map(str::to_string).unwrap_or_else(|| v.to_string());
            updates.insert(field.into(), json!(s));
            if field == "phone" {
                sess.user_phone = Some(s);
            }
        }
    }
    if let Some(prefs) = body.get("preferences") {
        updates.insert("preferences".into(), prefs.clone());
    }

    let fresh = if updates.is_empty() {
        doc
    } else {
        updates.insert("updated_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
        state
            .db
            .update_doc("users", &doc.id, updates)
            .await
            .map_err(AppError::internal)?
            .unwrap_or(doc)
    };

    let mut resp_hdrs = HeaderMap::new();
    resp_hdrs.insert(header::SET_COOKIE, session_set_cookie_header(&sess, &state.config));
    Ok((
        StatusCode::OK,
        resp_hdrs,
        Json(json!({
            "ok": true,
            "data": {
                "message": "Profile and account settings updated successfully",
                "user": sanitize_user_doc(&fresh),
            }
        })),
    )
        .into_response())
}

async fn notifications_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let role = sess.effective_role();

    let mut combined = Vec::new();
    if let Ok(docs) = state.db.query("notifications", vec![Filter::eq("target_email", email.to_string())], None).await {
        combined.extend(docs);
    }
    if let Ok(docs) = state.db.query("notifications", vec![Filter::eq("target_role", role.clone())], None).await {
        for d in docs {
            if !combined.iter().any(|x| x.id == d.id) {
                combined.push(d);
            }
        }
    }
    if let Ok(docs) = state.db.query("notifications", vec![Filter::eq("role", role)], None).await {
        for d in docs {
            if !combined.iter().any(|x| x.id == d.id) {
                combined.push(d);
            }
        }
    }

    combined.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let items: Vec<Value> = combined.into_iter().take(50).map(|d| d.into_value_with_id()).collect();
    Ok(api_success(items))
}

async fn notifications_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let mut notif = Map::new();
    notif.insert(
        "target_email".into(),
        json!(body.get("target_email").and_then(|v| v.as_str()).unwrap_or(&email)),
    );
    notif.insert(
        "target_role".into(),
        body.get("target_role").cloned().unwrap_or(Value::Null),
    );
    notif.insert("title".into(), json!(body.get("title").and_then(|v| v.as_str()).unwrap_or("Notification")));
    notif.insert("message".into(), json!(body.get("message").and_then(|v| v.as_str()).unwrap_or("")));
    notif.insert("is_read".into(), json!(false));
    notif.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("notifications", notif).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Notification created" })))
}

async fn notification_read_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let _ = require_user(&sess)?;
    let mut upd = Map::new();
    upd.insert("is_read".into(), json!(true));
    upd.insert("read".into(), json!(true));
    let _ = state.db.update_doc("notifications", &id, upd).await;
    Ok(api_success(json!({ "id": id, "is_read": true })))
}

#[derive(Deserialize)]
struct SearchParams {
    q: Option<String>,
}

async fn search_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<SearchParams>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let is_staff = !matches!(sess.effective_role().as_str(), "guest" | "user" | "member");
    let q = params.q.unwrap_or_default().trim().to_ascii_lowercase();
    if q.is_empty() {
        return Ok(api_success(json!({ "results": [] })));
    }

    let mut results = Vec::new();
    if let Ok(rooms) = state.db.stream("rooms").await {
        for r in rooms {
            let num = r.get_str("number").unwrap_or("");
            let ty = r.get_str("type").unwrap_or("");
            if num.to_ascii_lowercase().contains(&q) || ty.to_ascii_lowercase().contains(&q) {
                results.push(json!({
                    "type": "room",
                    "title": format!("Room {num} ({ty})"),
                    "url": format!("/rooms/{}", r.id),
                }));
            }
        }
    }
    if let Ok(menu) = state.db.stream("menu_items").await {
        for m in menu {
            let name = m.get_str("name").unwrap_or("");
            let cat = m.get_str("category").unwrap_or("");
            if name.to_ascii_lowercase().contains(&q) || cat.to_ascii_lowercase().contains(&q) {
                results.push(json!({
                    "type": "dining",
                    "title": format!("{name} ({cat})"),
                    "url": "/menu",
                }));
            }
        }
    }
    if let Ok(bookings) = state.db.stream("bookings").await {
        for b in bookings {
            if !is_staff && b.get_str("user_email") != Some(email) {
                continue;
            }
            let bno = b.get_str("booking_no").unwrap_or("");
            let gname = b.get_str("guest_name").unwrap_or("");
            if bno.to_ascii_lowercase().contains(&q) || gname.to_ascii_lowercase().contains(&q) {
                results.push(json!({
                    "type": "booking",
                    "title": format!("Booking #{bno} — {gname}"),
                    "url": format!("/confirmation/{}", b.id),
                }));
            }
        }
    }
    results.truncate(20);
    Ok(api_success(json!({ "results": results })))
}

async fn chatbot_api(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let msg = body.get("message").and_then(|v| v.as_str()).unwrap_or("").trim();
    if msg.is_empty() {
        return Err(AppError::bad_request("Message cannot be empty"));
    }
    let res = state
        .chatbot
        .respond_smart(msg, &state.catalog, &state.http)
        .await;
    Ok((
        StatusCode::OK,
        Json(json!({
            "success": true,
            "response": res["response"],
            "intent": res["intent"],
            "confidence": res["confidence"],
            "model": res["model"],
            "suggest_transfer": res["suggest_transfer"],
            "suggestions": res["suggestions"],
        })),
    ))
}

async fn chatbot_message_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let msg = body.get("message").and_then(|v| v.as_str()).unwrap_or("").trim();
    if msg.is_empty() {
        return Err(AppError::bad_request("Message cannot be empty"));
    }
    let mut sess = state.session(&headers);
    let user_id = if let Some(ref em) = sess.user_email {
        em.clone()
    } else if let Some(ref cid) = sess.chat_session_id {
        cid.clone()
    } else {
        let cid = format!("anon_{}", random_hex(12));
        sess.chat_session_id = Some(cid.clone());
        cid
    };

    let res = state
        .chatbot
        .respond_smart(msg, &state.catalog, &state.http)
        .await;
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut entry = Map::new();
    entry.insert("user_email".into(), json!(user_id));
    entry.insert("user_message".into(), json!(msg));
    entry.insert("bot_response".into(), res["response"].clone());
    entry.insert("intent".into(), res["intent"].clone());
    entry.insert("confidence".into(), res["confidence"].clone());
    entry.insert("timestamp".into(), json!(now));
    entry.insert("created_at".into(), json!(now));
    if !sess.read_only {
        if let Err(e) = state.db.add_doc("chat_history", entry).await {
            warn!("Could not persist chat history: {e}");
        }
    }

    let mut hdrs = HeaderMap::new();
    hdrs.insert(header::SET_COOKIE, session_set_cookie_header(&sess, &state.config));
    Ok((
        StatusCode::OK,
        hdrs,
        Json(json!({
            "success": true,
            "response": res["response"],
            "intent": res["intent"],
            "confidence": res["confidence"],
            "model": res["model"],
            "suggest_transfer": res["suggest_transfer"],
            "suggestions": res["suggestions"],
            "timestamp": now,
        })),
    )
        .into_response())
}

async fn chatbot_suggestions_api(State(state): State<AppState>) -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "suggestions": state.chatbot.suggestions(),
        })),
    )
}

async fn chatbot_history_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let sess = state.session(&headers);
    let ident = sess
        .user_email
        .as_deref()
        .or(sess.chat_session_id.as_deref())
        .unwrap_or("");
    let mut history = Vec::new();
    if !ident.is_empty() {
        if let Ok(mut docs) = state
            .db
            .query("chat_history", vec![Filter::eq("user_email", ident.to_string())], None)
            .await
        {
            docs.sort_by(|a, b| safe_sort_key(b.data.get("timestamp")).cmp(&safe_sort_key(a.data.get("timestamp"))));
            let mut recent: Vec<_> = docs.into_iter().take(15).collect();
            recent.reverse();
            for d in recent {
                history.push(json!({
                    "user_message": d.get_str("user_message").unwrap_or(""),
                    "bot_response": d.get_str("bot_response").unwrap_or(""),
                    "timestamp": d.get_str("timestamp").unwrap_or(""),
                }));
            }
        }
    }
    (StatusCode::OK, Json(json!({ "success": true, "history": history })))
}

async fn chatbot_transfer_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let sess = state.session(&headers);
    let user_email = sess.user_email.as_deref().unwrap_or("guest@nur-e-haya.com");
    let reason = body
        .get("reason")
        .and_then(|v| v.as_str())
        .unwrap_or("User requested human assistance");
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    let mut creq = Map::new();
    creq.insert("guest_email".into(), json!(user_email));
    creq.insert("request_type".into(), json!("Human Support Escalation"));
    creq.insert("notes".into(), json!(reason));
    creq.insert("status".into(), json!("pending"));
    creq.insert("priority".into(), json!("high"));
    creq.insert("created_at".into(), json!(now));
    let _ = state.db.add_doc("concierge_requests", creq).await;

    let mut notif = Map::new();
    notif.insert("title".into(), json!("Concierge Chat Escalation"));
    notif.insert("message".into(), json!(format!("Guest {user_email} requested live concierge assistance.")));
    notif.insert("target_role".into(), json!("concierge"));
    notif.insert("priority".into(), json!("high"));
    notif.insert("is_read".into(), json!(false));
    notif.insert("created_at".into(), json!(now));
    let _ = state.db.add_doc("notifications", notif).await;

    (
        StatusCode::OK,
        Json(json!({
            "success": true,
            "message": "Transfer request submitted to concierge."
        })),
    )
}

#[derive(Deserialize)]
struct StreamParams {
    channels: Option<String>,
}

async fn sync_stream_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<StreamParams>,
) -> impl IntoResponse {
    let sess = state.session(&headers);
    let requested: Vec<String> = params
        .channels
        .unwrap_or_else(|| "announcements".into())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let allowed = resolve_allowed_channels(
        requested,
        &sess.effective_role(),
        sess.staff_role.as_deref(),
        sess.user_email.as_deref(),
        sess.room_number.as_deref(),
    );
    state.sync.subscribe(allowed)
}
