use crate::auth::{require_roles, require_user};
use crate::db::safe_sort_key;
use crate::error::{api_success, AppError};
use crate::services::pricing::{resolve_room_doc, round2};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{Duration, Utc};
use serde_json::{json, Map, Value};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/manager/dashboard", get(dashboard_api))
        .route("/api/manager/tasks", post(assign_task_api))
        .route("/api/manager/rates", post(update_rate_api))
        .route("/api/manager/calendar", get(calendar_api))
        .route("/api/manager/reports", get(reports_api))
        .route("/api/manager/reports/csv", get(reports_csv_api))
        .route("/api/manager/announcements", get(announcements_get).post(announcements_post))
        .route("/api/announcements/active", get(active_announcements_api))
        .route("/api/announcements/:id/read", post(mark_announcement_read_api))
        .route("/api/manager/shifts", get(shifts_get))
        .route("/api/manager/expenses", get(expenses_get).post(expenses_post))
        .route("/api/manager/expenses/:id", patch(expenses_patch).post(expenses_patch))
}

async fn dashboard_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/dashboard").await?;

    let rooms = state.db.stream("rooms").await.unwrap_or_default();
    let bookings = state.db.stream("bookings").await.unwrap_or_default();
    let hk = state.db.stream("housekeeping_tasks").await.unwrap_or_default();
    let maint = state.db.stream("maintenance_tickets").await.unwrap_or_default();
    let txns = state.db.stream("transactions").await.unwrap_or_default();

    let total_rooms = rooms.len();
    let occupied = rooms.iter().filter(|r| r.get_str("status") == Some("occupied")).count();
    let occupancy_rate = if total_rooms > 0 {
        round2(occupied as f64 / total_rooms as f64 * 100.0)
    } else {
        0.0
    };
    let rev: f64 = txns
        .iter()
        .filter(|t| matches!(t.get_str("status").unwrap_or(""), "paid" | "settled"))
        .map(|t| t.get_f64("amount").unwrap_or(0.0))
        .sum();

    Ok(api_success(json!({
        "total_rooms": total_rooms,
        "occupied_rooms": occupied,
        "occupancy_rate": occupancy_rate,
        "total_bookings": bookings.len(),
        "open_housekeeping": hk.iter().filter(|t| t.get_str("status") != Some("done")).count(),
        "open_maintenance": maint.iter().filter(|t| t.get_str("status") != Some("resolved")).count(),
        "total_revenue": round2(rev),
    })))
}

async fn assign_task_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/tasks").await?;
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut doc = Map::new();
    doc.insert("title".into(), json!(body.get("title").and_then(|v| v.as_str()).unwrap_or("Operational Task")));
    doc.insert("department".into(), json!(body.get("department").and_then(|v| v.as_str()).unwrap_or("housekeeping")));
    doc.insert("assigned_to".into(), json!(body.get("assigned_to").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("room_number".into(), json!(body.get("room_number").and_then(|v| v.as_str()).unwrap_or("101")));
    doc.insert("priority".into(), json!(body.get("priority").and_then(|v| v.as_str()).unwrap_or("normal")));
    doc.insert("status".into(), json!("pending"));
    doc.insert("created_at".into(), json!(now));

    let dept = doc.get("department").and_then(|v| v.as_str()).unwrap_or("housekeeping");
    let col = if dept == "maintenance" { "maintenance_tickets" } else { "housekeeping_tasks" };
    let id = state.db.add_doc(col, doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Task assigned cleanly." })))
}

async fn update_rate_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/rates").await?;
    let rref = body.get("room_id").and_then(|v| v.as_str()).unwrap_or("");
    let new_price = body.get("price").and_then(|v| v.as_f64()).unwrap_or(3500.0);
    let rm = resolve_room_doc(state.db.as_ref(), rref)
        .await
        .ok_or_else(|| AppError::not_found("Room not found"))?;
    let mut upd = Map::new();
    upd.insert("price".into(), json!(new_price));
    upd.insert("price_per_night".into(), json!(new_price));
    let _ = state.db.update_doc("rooms", &rm.id, upd).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "message": "Base rate updated" })))
}

async fn calendar_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/calendar").await?;

    let mut rooms = state.db.stream("rooms").await.unwrap_or_default();
    rooms.sort_by(|a, b| safe_sort_key(a.data.get("number")).cmp(&safe_sort_key(b.data.get("number"))));
    let bookings = state.db.stream("bookings").await.unwrap_or_default();
    let today = Utc::now().date_naive();
    let days: Vec<_> = (0..7).map(|i| today + Duration::days(i)).collect();
    let days_labels: Vec<Value> = days
        .iter()
        .enumerate()
        .map(|(i, d)| {
            json!({
                "key": d.format("%Y-%m-%d").to_string(),
                "label": if i == 0 { "Today".to_string() } else { format!("+{i}d ({})", d.format("%b %d")) },
            })
        })
        .collect();

    let mut matrix = Vec::new();
    for r in &rooms {
        let rnum = r.get_str("number").unwrap_or("");
        let rstatus = r.get_str("status").unwrap_or("available");
        let mut day_cells = Vec::new();
        for d in &days {
            let ds = d.format("%Y-%m-%d").to_string();
            let bmatch = bookings.iter().find(|b| {
                b.get_str("room_number") == Some(rnum)
                    && matches!(b.get_str("status").unwrap_or(""), "confirmed" | "checked_in" | "active" | "booked")
                    && {
                        let cin = b.get_str("check_in").unwrap_or("");
                        let cout = b.get_str("check_out").unwrap_or("");
                        let c1 = if cin.len() >= 10 { &cin[..10] } else { cin };
                        let c2 = if cout.len() >= 10 { &cout[..10] } else { cout };
                        !c1.is_empty() && !c2.is_empty() && ((c1 <= ds.as_str() && ds.as_str() < c2) || (c1 == ds && c2 == ds))
                    }
            });
            let is_occ = bmatch.is_some() || (*d == today && rstatus == "occupied");
            let (st_text, st_cls) = if is_occ {
                ("Booked", "status-occupied")
            } else if *d == today && rstatus == "maintenance" {
                ("Maintenance", "status-maintenance")
            } else {
                ("Available", "status-available")
            };
            day_cells.push(json!({
                "date": ds,
                "status": st_text,
                "class": st_cls,
                "guest": bmatch.and_then(|b| b.get_str("guest_name")).unwrap_or(""),
            }));
        }
        matrix.push(json!({
            "number": rnum,
            "type": r.get_str("type").unwrap_or("Deluxe"),
            "status": rstatus,
            "days": day_cells,
        }));
    }

    Ok(api_success(json!({ "days_labels": days_labels, "matrix": matrix })))
}

async fn reports_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/reports").await?;
    let docs = state.db.stream("bookings").await.unwrap_or_default();
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn reports_csv_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/reports/csv").await?;
    let docs = state.db.stream("bookings").await.unwrap_or_default();
    let mut csv = String::from("Booking No,Guest Name,Room,Check In,Check Out,Total Price,Status\n");
    for d in docs {
        let row = [
            d.get_str("booking_no").unwrap_or(""),
            d.get_str("guest_name").unwrap_or(""),
            d.get_str("room_number").unwrap_or(""),
            d.get_str("check_in").unwrap_or(""),
            d.get_str("check_out").unwrap_or(""),
            &d.get_f64("total_price").unwrap_or(0.0).to_string(),
            d.get_str("status").unwrap_or(""),
        ]
        .iter()
        .map(|cell| {
            let safe = if cell.starts_with(['=', '+', '-', '@']) {
                format!("'{cell}")
            } else {
                cell.to_string()
            };
            format!("\"{}\"", safe.replace('"', "\"\""))
        })
        .collect::<Vec<_>>()
        .join(",");
        csv.push_str(&row);
        csv.push('\n');
    }

    let mut hdrs = HeaderMap::new();
    hdrs.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    hdrs.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment;filename=hotel_operations_report.csv"),
    );
    Ok((StatusCode::OK, hdrs, csv))
}

async fn announcements_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "super_admin"], state.db.as_ref(), "/api/manager/announcements").await?;
    let mut docs = state.db.stream("announcements").await.unwrap_or_default();
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn announcements_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "super_admin"], state.db.as_ref(), "/api/manager/announcements").await?;
    let mut doc = Map::new();
    doc.insert("title".into(), json!(body.get("title").and_then(|v| v.as_str()).unwrap_or("Broadcast")));
    doc.insert("message".into(), json!(body.get("message").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("target_role".into(), json!(body.get("target_role").and_then(|v| v.as_str()).unwrap_or("all")));
    doc.insert("priority".into(), json!(body.get("priority").and_then(|v| v.as_str()).unwrap_or("normal")));
    doc.insert("posted_by".into(), json!(sess.user_name.clone().or(sess.user_email.clone()).unwrap_or_else(|| "Management".into())));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("announcements", doc.clone()).await.map_err(AppError::internal)?;
    doc.insert("id".into(), json!(id));
    state.sync.publish("announcements", "new_announcement", Value::Object(doc));
    Ok(api_success(json!({ "id": id, "message": "Announcement broadcasted successfully." })))
}

async fn active_announcements_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let role = sess.effective_role().to_ascii_lowercase();
    let mut docs = state.db.stream("announcements").await.unwrap_or_default();
    let mut active = Vec::new();
    for d in docs.drain(..) {
        let already_read = d
            .data
            .get("read_by")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().any(|x| x.as_str() == Some(email)))
            .unwrap_or(false);
        if already_read {
            continue;
        }
        let target = d.get_str("target_role").unwrap_or("all").to_ascii_lowercase();
        let ok = matches!(target.as_str(), "all" | "" | "everyone" | "all_staff")
            || target == role
            || matches!(role.as_str(), "super_admin" | "admin" | "manager")
            || (matches!(role.as_str(), "guest" | "member" | "vip" | "user") && matches!(target.as_str(), "guest" | "guests" | "member" | "vip"));
        if ok {
            active.push(d.into_value_with_id());
        }
    }
    active.sort_by(|a, b| safe_sort_key(b.get("created_at")).cmp(&safe_sort_key(a.get("created_at"))));
    active.truncate(15);
    Ok(api_success(active))
}

async fn mark_announcement_read_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let doc = state
        .db
        .get_doc("announcements", &id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Announcement not found"))?;
    let mut read_by: Vec<Value> = doc
        .data
        .get("read_by")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if !read_by.iter().any(|v| v.as_str() == Some(&email)) {
        read_by.push(json!(email));
        let mut upd = Map::new();
        upd.insert("read_by".into(), json!(read_by));
        let _ = state.db.update_doc("announcements", &doc.id, upd).await;
    }
    Ok(api_success(json!({ "message": "Marked as read", "announcement_id": id })))
}

async fn shifts_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/shifts").await?;
    Ok(api_success(json!([
        {"staff_name": "Ravi Kumar", "department": "Housekeeping", "shift": "Morning (07:00 - 15:30)", "status": "On Duty"},
        {"staff_name": "Pooja Sharma", "department": "Front Desk", "shift": "General (09:00 - 18:00)", "status": "On Duty"},
        {"staff_name": "Chef Anthony", "department": "Kitchen", "shift": "Evening (14:00 - 23:00)", "status": "Scheduled"},
        {"staff_name": "Suresh Patel", "department": "Maintenance", "shift": "Night (23:00 - 07:00)", "status": "Off Duty"}
    ])))
}

async fn expenses_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/expenses").await?;
    let docs = state.db.stream("expenses").await.unwrap_or_default();
    if docs.is_empty() {
        return Ok(api_success(json!([
            {"id": "EXP-101", "expense_id": "EXP-101", "department": "Kitchen", "item": "Imported Olive Oil & Herbs", "amount": 4200, "status": "pending"},
            {"id": "EXP-102", "expense_id": "EXP-102", "department": "Maintenance", "item": "Emergency AC Compressor Valves", "amount": 8500, "status": "approved"},
            {"id": "EXP-103", "expense_id": "EXP-103", "department": "Housekeeping", "item": "Eco-friendly Linen Detergent Drums", "amount": 6300, "status": "pending"}
        ])));
    }
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn expenses_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/expenses").await?;
    let mut doc = Map::new();
    doc.insert("department".into(), json!(body.get("department").and_then(|v| v.as_str()).unwrap_or("Operations")));
    doc.insert("item".into(), json!(body.get("item").and_then(|v| v.as_str()).unwrap_or("Expense")));
    doc.insert("amount".into(), json!(body.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0)));
    doc.insert("status".into(), json!(body.get("status").and_then(|v| v.as_str()).unwrap_or("approved")));
    let id = state.db.add_doc("expenses", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Expense recorded." })))
}

async fn expenses_patch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/manager/expenses/update").await?;
    let status = body.get("status").and_then(|v| v.as_str()).unwrap_or("approved");
    let mut upd = Map::new();
    upd.insert("status".into(), json!(status));
    upd.insert("reviewed_by".into(), json!(sess.user_email));
    let _ = state.db.update_doc("expenses", &id, upd).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "status": status, "message": format!("Expense marked {status}") })))
}
