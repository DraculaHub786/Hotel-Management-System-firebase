use crate::auth::{require_roles, require_user};
use crate::error::{api_success, AppError};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde_json::{json, Map, Value};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/facilities", get(facilities_list_api))
        .route("/api/facilities/:id", get(facility_detail_api))
        .route("/api/facilities/book", post(facility_book_api))
        .route("/api/events/banquets", post(banquet_book_api))
        .route("/api/catering/select", post(catering_select_api))
        .route("/api/events/calendar", get(events_calendar_get).post(events_calendar_post))
        .route("/api/events/enquiries", get(enquiries_get))
        .route("/api/events/enquiries/:id/respond", post(enquiry_respond))
        .route("/api/wellness/spa", get(spa_bookings_list_api).post(spa_book_api))
        .route("/api/wellness/fitness", post(fitness_book_api))
}

async fn facilities_list_api(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let db_facs = state.db.stream("facilities").await.unwrap_or_default();
    let db_list: Vec<Value> = if db_facs.is_empty() {
        state.catalog.seeder_facilities.clone()
    } else {
        db_facs.into_iter().map(|d| d.into_value_with_id()).collect()
    };
    Ok(api_success(json!({
        "sections": state.catalog.facility_sections,
        "catalog": state.catalog.facilities_catalog,
        "facilities": db_list,
    })))
}

async fn facility_detail_api(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    if let Ok(Some(doc)) = state.db.get_doc("facilities", &id).await {
        return Ok(api_success(doc.into_value_with_id()));
    }
    if let Some(item) = state.catalog.facilities_catalog.get(&id) {
        return Ok(api_success(item.clone()));
    }
    Err(AppError::not_found("Facility not found"))
}

async fn facility_book_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let fid = body.get("facility_id").and_then(|v| v.as_str()).unwrap_or("royal_spa");
    let ftype = body
        .get("facility_type")
        .or_else(|| body.get("category"))
        .and_then(|v| v.as_str())
        .unwrap_or("spa")
        .to_ascii_lowercase();
    let col = if ftype.contains("pool") {
        "pool_bookings"
    } else if ftype.contains("gym") || ftype.contains("fitness") {
        "gym_bookings"
    } else {
        "spa_bookings"
    };

    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut bdoc = Map::new();
    bdoc.insert("facility_id".into(), json!(fid));
    bdoc.insert("facility_name".into(), json!(body.get("facility_name").and_then(|v| v.as_str()).unwrap_or(fid)));
    bdoc.insert("user_email".into(), json!(email));
    bdoc.insert("guest_name".into(), json!(sess.user_name.clone().unwrap_or_else(|| "Guest".into())));
    bdoc.insert("date".into(), json!(body.get("date").and_then(|v| v.as_str()).unwrap_or("Today")));
    bdoc.insert("slot_time".into(), json!(body.get("slot_time").or_else(|| body.get("time_slot")).and_then(|v| v.as_str()).unwrap_or("10:00 AM")));
    bdoc.insert("guests".into(), json!(body.get("guests").and_then(|v| v.as_i64()).unwrap_or(1)));
    bdoc.insert("notes".into(), json!(body.get("notes").and_then(|v| v.as_str()).unwrap_or("")));
    bdoc.insert("status".into(), json!("confirmed"));
    bdoc.insert("created_at".into(), json!(now));

    let id = state.db.add_doc(col, bdoc).await.map_err(AppError::internal)?;

    let mut notif = Map::new();
    notif.insert("target_role".into(), json!("spa"));
    notif.insert("title".into(), json!(format!("New Facility Reservation: {fid}")));
    notif.insert("message".into(), json!(format!("Guest {email} booked {fid}")));
    notif.insert("is_read".into(), json!(false));
    notif.insert("created_at".into(), json!(now));
    let _ = state.db.add_doc("notifications", notif).await;

    Ok(api_success(json!({
        "id": id,
        "booking_id": id,
        "status": "confirmed",
        "message": "Facility session confirmed!"
    })))
}

async fn banquet_book_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let mut doc = Map::new();
    doc.insert("user_email".into(), json!(email));
    doc.insert("guest_name".into(), json!(body.get("guest_name").and_then(|v| v.as_str()).or(sess.user_name.as_deref()).unwrap_or("Host")));
    doc.insert("hall_name".into(), json!(body.get("hall_name").and_then(|v| v.as_str()).unwrap_or("Grand Kohinoor Ballroom")));
    doc.insert("event_type".into(), json!(body.get("event_type").and_then(|v| v.as_str()).unwrap_or("Private Gala")));
    doc.insert("event_date".into(), json!(body.get("event_date").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("guest_count".into(), json!(body.get("guest_count").and_then(|v| v.as_i64()).unwrap_or(50)));
    doc.insert("notes".into(), json!(body.get("notes").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("status".into(), json!("enquiry"));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("banquet_bookings", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Banquet enquiry submitted! Our events director will contact you shortly." })))
}

async fn catering_select_api(Json(body): Json<Value>) -> Result<impl IntoResponse, AppError> {
    let pkg = body.get("package_name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if pkg.is_empty() {
        return Err(AppError::bad_request("Package name is required"));
    }
    let price = body.get("price_per_plate").and_then(|v| v.as_f64()).unwrap_or(0.0);
    Ok(api_success(json!({
        "message": format!("Catering package '{pkg}' successfully selected."),
        "package": { "package_name": pkg, "price_per_plate": price }
    })))
}

async fn events_calendar_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk", "events"], state.db.as_ref(), "/api/events/calendar").await?;

    let mut events = Vec::new();
    for d in state.db.stream("banquet_bookings").await.unwrap_or_default() {
        events.push(json!({
            "id": d.id,
            "type": "banquet",
            "event_type": d.get_str("event_type").unwrap_or("Banquet / Gala"),
            "hall": d.get_str("hall_name").unwrap_or("Grand Kohinoor Ballroom"),
            "date": d.get_str("event_date").or_else(|| d.get_str("date")).unwrap_or("Upcoming"),
            "host": d.get_str("user_email").or_else(|| d.get_str("guest_name")).unwrap_or("Host Organizer"),
            "guests": d.data.get("guest_count").cloned().unwrap_or(json!(50)),
            "status": d.get_str("status").unwrap_or("confirmed"),
        }));
    }
    for d in state.db.stream("spa_bookings").await.unwrap_or_default() {
        events.push(json!({
            "id": d.id,
            "type": "spa",
            "event_type": "Wellness Retreat",
            "hall": format!("Spa Suite ({})", d.get_str("slot_time").unwrap_or("Morning")),
            "date": d.get_str("date").unwrap_or("Today"),
            "host": d.get_str("guest_name").or_else(|| d.get_str("user_email")).unwrap_or("Guest"),
            "guests": 1,
            "status": d.get_str("status").unwrap_or("confirmed"),
        }));
    }
    if events.is_empty() {
        events = vec![
            json!({"id": "ev_seed_1", "date": "2026-09-20", "hall": "Grand Kohinoor Ballroom", "event_type": "Global Tech Leadership Summit", "host": "Nasscom", "guests": 350, "status": "confirmed"}),
            json!({"id": "ev_seed_2", "date": "2026-09-24", "hall": "Palm Lawn & Poolside Deck", "event_type": "Destination Sangeet & Cocktail Soiree", "host": "Mehta & Singhania Wedding", "guests": 280, "status": "confirmed"}),
        ];
    }
    Ok(api_success(events))
}

async fn events_calendar_post(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk", "events"], state.db.as_ref(), "/api/events/calendar").await?;

    let hall = body.get("hall_name").and_then(|v| v.as_str()).unwrap_or("").trim();
    let date = body.get("event_date").and_then(|v| v.as_str()).unwrap_or("").trim();
    if hall.is_empty() || date.is_empty() {
        return Err(AppError::bad_request("Hall name and event date are required"));
    }

    let mut rec = Map::new();
    rec.insert("hall_name".into(), json!(hall));
    rec.insert("event_type".into(), json!(body.get("event_type").and_then(|v| v.as_str()).unwrap_or("Private Gala")));
    rec.insert("event_date".into(), json!(date));
    rec.insert("guest_count".into(), json!(body.get("guest_count").and_then(|v| v.as_i64()).unwrap_or(50)));
    rec.insert("user_email".into(), json!(body.get("host").and_then(|v| v.as_str()).or(sess.user_email.as_deref()).unwrap_or("admin@nur-e-haya.com")));
    rec.insert("status".into(), json!("confirmed"));
    rec.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));

    let id = state.db.add_doc("banquet_bookings", rec.clone()).await.map_err(AppError::internal)?;
    rec.insert("id".into(), json!(id));
    Ok(api_success(json!({ "message": "Event scheduled successfully.", "event": Value::Object(rec) })))
}

async fn enquiries_get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/events/enquiries").await?;
    let docs = state.db.stream("banquet_bookings").await.unwrap_or_default();
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn enquiry_respond(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/events/enquiries/respond").await?;
    let quote = body.get("quote_amount").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let mut upd = Map::new();
    upd.insert("quote_amount".into(), json!(quote));
    upd.insert("proposal_notes".into(), json!(body.get("notes").and_then(|v| v.as_str()).unwrap_or("")));
    upd.insert("status".into(), json!("proposal_sent"));
    upd.insert("responded_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let _ = state.db.update_doc("banquet_bookings", &id, upd).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "message": format!("Proposal of ₹{quote} dispatched to client.") })))
}

async fn spa_bookings_list_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "super_admin", "manager", "spa", "concierge", "front_desk"], state.db.as_ref(), "/api/wellness/spa").await?;
    let mut docs = state.db.stream("spa_bookings").await.unwrap_or_default();
    docs.sort_by(|a, b| crate::db::safe_sort_key(b.data.get("created_at")).cmp(&crate::db::safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn spa_book_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut doc = Map::new();
    doc.insert("treatment".into(), json!(body.get("treatment").and_then(|v| v.as_str()).unwrap_or("Full Body Ayurvedic Massage")));
    doc.insert("slot_time".into(), json!(body.get("slot_time").and_then(|v| v.as_str()).unwrap_or("11:00 AM")));
    doc.insert("date".into(), json!(body.get("date").and_then(|v| v.as_str()).unwrap_or("Today")));
    doc.insert("user_email".into(), json!(email));
    doc.insert("status".into(), json!("confirmed"));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("spa_bookings", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Spa session reserved successfully!" })))
}

async fn fitness_book_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut doc = Map::new();
    doc.insert("facility".into(), json!(body.get("facility").and_then(|v| v.as_str()).unwrap_or("pool")));
    doc.insert("time_slot".into(), json!(body.get("time_slot").and_then(|v| v.as_str()).unwrap_or("07:00 AM")));
    doc.insert("date".into(), json!(body.get("date").and_then(|v| v.as_str()).unwrap_or("Today")));
    doc.insert("user_email".into(), json!(email));
    doc.insert("status".into(), json!("confirmed"));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("pool_bookings", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Fitness session booked." })))
}
