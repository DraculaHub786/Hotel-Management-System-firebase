use crate::auth::{require_roles, require_user};
use crate::db::{safe_sort_key, Filter};
use crate::error::{api_success, AppError};
use crate::services::pricing::{calculate_order_pricing, parse_date, resolve_room_doc, round2};
use crate::services::qr::generate_qr_data_uri;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{Duration, Utc};
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tracing::info;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/rooms", get(list_rooms_api))
        .route("/api/rooms/available", get(available_rooms_api))
        .route("/api/rooms/:id", get(room_detail_api))
        .route("/api/cart/checkout", post(cart_checkout_api))
        .route("/api/user/bookings", get(bookings_get_api))
        .route("/api/user/orders", get(user_orders_api))
        .route("/api/user/facilities", get(user_facilities_api))
        .route("/api/bookings", get(bookings_get_api).post(bookings_post_api))
        .route("/api/bookings/:id", get(booking_detail_api))
        .route("/api/bookings/:id/cancel", post(cancel_booking_api))
        .route("/api/front-desk/queue", get(frontdesk_queue_api))
        .route("/api/front-desk/board", get(list_rooms_api))
        .route("/api/front-desk/checkin", post(frontdesk_checkin_api))
        .route("/api/front-desk/checkout", post(frontdesk_checkout_api))
        .route("/api/front-desk/mark-clean", post(frontdesk_mark_clean_api))
        .route("/api/front-desk/walkin", post(frontdesk_walkin_api))
        .route("/api/front-desk/guests", get(frontdesk_guests_api))
        .route("/api/front-desk/night-audit", get(night_audit_get_api).post(night_audit_post_api))
}

async fn list_rooms_api(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let mut rooms = state.db.stream("rooms").await.unwrap_or_default();
    if rooms.is_empty() {
        let mut items: Vec<Value> = state.catalog.rooms.clone();
        items.sort_by(|a, b| safe_sort_key(a.get("number")).cmp(&safe_sort_key(b.get("number"))));
        return Ok(api_success(items));
    }
    rooms.sort_by(|a, b| safe_sort_key(a.data.get("number")).cmp(&safe_sort_key(b.data.get("number"))));
    let items: Vec<Value> = rooms.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(items))
}

async fn room_detail_api(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    if let Some(doc) = resolve_room_doc(state.db.as_ref(), &id).await {
        return Ok(api_success(doc.into_value_with_id()));
    }
    if let Some(cat) = state.catalog.rooms.iter().find(|r| {
        r.get("id").and_then(|v| v.as_str()) == Some(id.as_str())
            || r.get("number").and_then(|v| v.as_str()) == Some(id.as_str())
    }) {
        return Ok(api_success(cat.clone()));
    }
    Err(AppError::not_found("Room not found."))
}

#[derive(Deserialize)]
struct AvailQuery {
    check_in: Option<String>,
    check_out: Option<String>,
    room_type: Option<String>,
}

async fn available_rooms_api(
    State(state): State<AppState>,
    Query(q): Query<AvailQuery>,
) -> Result<impl IntoResponse, AppError> {
    let mut all_rooms = state.db.stream("rooms").await.unwrap_or_default();
    if all_rooms.is_empty() {
        all_rooms = state
            .catalog
            .rooms
            .iter()
            .filter_map(|v| {
                let obj = v.as_object()?.clone();
                let id = obj.get("id").and_then(|x| x.as_str()).unwrap_or("room_101").to_string();
                Some(crate::db::Document { id, data: obj })
            })
            .collect();
    }
    let bookings = state.db.stream("bookings").await.unwrap_or_default();

    let ci = q.check_in.as_deref().and_then(parse_date);
    let co = q.check_out.as_deref().and_then(parse_date);
    let rtype_filter = q.room_type.unwrap_or_default().trim().to_ascii_lowercase();

    let mut unavailable = std::collections::HashSet::new();
    for b in bookings {
        let st = b.get_str("status").unwrap_or("").to_ascii_lowercase();
        if !matches!(st.as_str(), "confirmed" | "checked_in" | "active" | "booked") {
            continue;
        }
        let rnum = b.get_str("room_number").unwrap_or("").to_string();
        let rid = b.get_str("room_id").unwrap_or("").to_string();
        if let (Some(req_ci), Some(req_co), Some(b_ci), Some(b_co)) = (
            ci,
            co,
            b.get_str("check_in").and_then(parse_date),
            b.get_str("check_out").and_then(parse_date),
        ) {
            if req_ci < b_co && b_ci < req_co {
                if !rnum.is_empty() {
                    unavailable.insert(rnum);
                }
                if !rid.is_empty() {
                    unavailable.insert(rid);
                }
            }
        }
    }

    let mut avail = Vec::new();
    for r in all_rooms {
        let st = r.get_str("status").unwrap_or("available").to_ascii_lowercase();
        if st == "maintenance" || st == "out_of_order" {
            continue;
        }
        let rnum = r.get_str("number").unwrap_or("");
        if ci.is_none() && (st == "occupied" || st == "dirty") {
            continue;
        }
        if unavailable.contains(rnum) || unavailable.contains(&r.id) {
            continue;
        }
        if !rtype_filter.is_empty() && rtype_filter != "all" {
            let ty = r.get_str("type").unwrap_or("").to_ascii_lowercase();
            if !ty.contains(&rtype_filter) {
                continue;
            }
        }
        avail.push(r.into_value_with_id());
    }

    avail.sort_by(|a, b| safe_sort_key(a.get("number")).cmp(&safe_sort_key(b.get("number"))));
    Ok(api_success(avail))
}

async fn cart_checkout_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let user_email = require_user(&sess)?.to_string();
    let user_role = sess.effective_role();

    let raw_items = body
        .get("items")
        .and_then(|v| v.as_array())
        .ok_or_else(|| AppError::bad_request("Cart is empty."))?;
    if raw_items.is_empty() {
        return Err(AppError::bad_request("Cart is empty."));
    }

    let pricing = calculate_order_pricing(state.db.as_ref(), &state.catalog, raw_items, &user_role)
        .await
        .map_err(AppError::bad_request)?;

    let payment_method = body
        .get("payment_method")
        .and_then(|v| v.as_str())
        .unwrap_or("card");
    let phone_val = body
        .get("phone")
        .and_then(|v| v.as_str())
        .or(sess.user_phone.as_deref())
        .unwrap_or("9876543210")
        .to_string();
    let guest_name = body
        .get("guest_name")
        .or_else(|| body.get("billing_name"))
        .and_then(|v| v.as_str())
        .or(sess.user_name.as_deref())
        .unwrap_or("Guest")
        .to_string();

    let now = Utc::now();
    let now_iso = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let rand_num: u32 = rand::thread_rng().gen_range(1000..=9999);
    let booking_no = format!("NH-{}-{}", now.format("%Y"), rand_num);
    let txn_id = format!("txn_{}_{}", now.timestamp(), rand::thread_rng().gen_range(100..=999));
    let dynamic_otp = format!("{:06}", rand::thread_rng().gen_range(100000..=999999));

    let first_room = pricing
        .items
        .iter()
        .find(|i| i.get("type").and_then(|v| v.as_str()) == Some("room"));
    let room_id = first_room
        .and_then(|r| r.get("id").and_then(|v| v.as_str()))
        .unwrap_or("room_101");
    let room_num = room_id.strip_prefix("room_").unwrap_or(room_id);

    let default_ci = now.format("%Y-%m-%d").to_string();
    let default_co = (now + Duration::days(1)).format("%Y-%m-%d").to_string();
    let check_in = raw_items
        .first()
        .and_then(|i| i.get("check_in").and_then(|v| v.as_str()))
        .unwrap_or(&default_ci);
    let check_out = raw_items
        .first()
        .and_then(|i| i.get("check_out").and_then(|v| v.as_str()))
        .unwrap_or(&default_co);

    let mut bdoc = Map::new();
    bdoc.insert("booking_no".into(), json!(booking_no));
    bdoc.insert("user_email".into(), json!(user_email));
    bdoc.insert("guest_name".into(), json!(guest_name));
    bdoc.insert("phone".into(), json!(phone_val));
    bdoc.insert("room_id".into(), json!(room_id));
    bdoc.insert("room_number".into(), json!(room_num));
    bdoc.insert("check_in".into(), json!(check_in));
    bdoc.insert("check_out".into(), json!(check_out));
    bdoc.insert("items".into(), json!(pricing.items));
    bdoc.insert("subtotal".into(), json!(pricing.subtotal));
    bdoc.insert("discount_amount".into(), json!(pricing.discount_amount));
    bdoc.insert("gst".into(), json!(pricing.gst));
    bdoc.insert("service_charge".into(), json!(pricing.service_charge));
    bdoc.insert("total_price".into(), json!(pricing.total));
    bdoc.insert("status".into(), json!("confirmed"));
    bdoc.insert("payment_status".into(), json!("pending"));
    bdoc.insert("txn_id".into(), json!(txn_id));
    bdoc.insert("payment_method".into(), json!(payment_method));
    bdoc.insert("created_at".into(), json!(now_iso));

    let booking_id = state.db.add_doc("bookings", bdoc).await.map_err(AppError::internal)?;

    let order_sum = json!({
        "items": pricing.items,
        "subtotal": pricing.subtotal,
        "discount": pricing.discount_amount,
        "tax": pricing.gst,
        "service_charge": pricing.service_charge,
        "total": pricing.total,
        "currency": "INR",
    });

    let mut tdoc = Map::new();
    tdoc.insert("transaction_id".into(), json!(txn_id));
    tdoc.insert("user_email".into(), json!(user_email));
    tdoc.insert("phone".into(), json!(phone_val));
    tdoc.insert("amount".into(), json!(pricing.total));
    tdoc.insert("total".into(), json!(pricing.total));
    tdoc.insert("payment_method".into(), json!(payment_method));
    tdoc.insert("payment_status".into(), json!("pending"));
    tdoc.insert("status".into(), json!("pending"));
    tdoc.insert("category".into(), json!("multi"));
    tdoc.insert("booking_id".into(), json!(booking_id));
    tdoc.insert("reference_no".into(), json!(booking_no));
    tdoc.insert("order_summary".into(), order_sum.clone());
    tdoc.insert("otp".into(), json!(dynamic_otp));
    tdoc.insert("created_at".into(), json!(now_iso));
    state.db.set_doc("transactions", &txn_id, tdoc).await.map_err(AppError::internal)?;

    info!("Checkout initiated txn={txn_id} booking={booking_no} otp={dynamic_otp}");

    let mut resp = json!({
        "booking_id": booking_id,
        "booking_no": booking_no,
        "txn_id": txn_id,
        "order_summary": order_sum,
        "total": pricing.total,
        "redirect_url": format!("/pay/{txn_id}/otp"),
        "next_url": format!("/pay/{txn_id}"),
    });
    if state.config.demo_mode && state.config.env_name != "production" {
        resp["otp_code"] = json!(dynamic_otp);
    }
    Ok(api_success(resp))
}

#[derive(Deserialize)]
struct BookingsQuery {
    all: Option<String>,
}

async fn bookings_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<BookingsQuery>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let is_staff = sess.has_any_role(&["admin", "manager", "front_desk"]);

    let mut docs = if is_staff && q.all.as_deref() == Some("true") {
        state.db.stream("bookings").await.map_err(AppError::internal)?
    } else {
        state
            .db
            .query("bookings", vec![Filter::eq("user_email", email.to_string())], None)
            .await
            .map_err(AppError::internal)?
    };
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn bookings_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let user_email = require_user(&sess)?.to_string();
    let user_name = sess.user_name.clone().unwrap_or_else(|| "Guest".into());
    let room_ref = body
        .get("room_number")
        .or_else(|| body.get("room_id"))
        .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string())))
        .unwrap_or_else(|| "101".into());

    let rdoc = resolve_room_doc(state.db.as_ref(), &room_ref).await;
    let room_price = rdoc
        .as_ref()
        .and_then(|r| r.get_f64("price_per_night").or_else(|| r.get_f64("price")).or_else(|| r.get_f64("rate")))
        .unwrap_or(3500.0);
    let room_type = rdoc
        .as_ref()
        .and_then(|r| r.get_str("type"))
        .unwrap_or_else(|| body.get("room_type").and_then(|v| v.as_str()).unwrap_or("Deluxe Heritage"))
        .to_string();
    let resolved_num = rdoc
        .as_ref()
        .and_then(|r| r.get_str("number"))
        .unwrap_or(&room_ref)
        .to_string();
    let resolved_id = rdoc
        .as_ref()
        .map(|r| r.id.clone())
        .unwrap_or_else(|| format!("room_{resolved_num}"));

    let now = Utc::now();
    let default_ci = now.format("%Y-%m-%d").to_string();
    let default_co = (now + Duration::days(1)).format("%Y-%m-%d").to_string();
    let check_in = body.get("check_in").and_then(|v| v.as_str()).unwrap_or(&default_ci);
    let check_out = body.get("check_out").and_then(|v| v.as_str()).unwrap_or(&default_co);
    let nights = match (parse_date(check_in), parse_date(check_out)) {
        (Some(d1), Some(d2)) => std::cmp::max(1, (d2 - d1).num_days()),
        _ => 1,
    };

    // Always compute pricing server-side from catalog rate + taxes!
    let base_sub = round2(room_price * nights as f64);
    let disc = if matches!(sess.effective_role().as_str(), "member" | "vip") {
        round2(base_sub * 0.05)
    } else {
        0.0
    };
    let after_disc = round2(base_sub - disc);
    let gst = round2(after_disc * 0.05);
    let svc = round2(after_disc * 0.025);
    let total_price = round2(after_disc + gst + svc);

    let now_iso = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let booking_no = format!("NH-{}-{}", now.format("%Y"), rand::thread_rng().gen_range(1000..=9999));
    let txn_id = format!("txn_{}_{}", now.timestamp(), rand::thread_rng().gen_range(100..=999));
    let dynamic_otp = format!("{:06}", rand::thread_rng().gen_range(100000..=999999));
    let guests = body.get("guests").and_then(|v| v.as_i64()).unwrap_or(1);
    let payment_method = body.get("payment_method").and_then(|v| v.as_str()).unwrap_or("card");
    let guest_name = body
        .get("billing_name")
        .or_else(|| body.get("guest_name"))
        .and_then(|v| v.as_str())
        .unwrap_or(&user_name);
    let phone = body
        .get("phone")
        .and_then(|v| v.as_str())
        .or(sess.user_phone.as_deref())
        .unwrap_or("9876543210");
    let special_requests = body.get("special_requests").and_then(|v| v.as_str()).unwrap_or("");

    let mut bdoc = Map::new();
    bdoc.insert("booking_no".into(), json!(booking_no));
    bdoc.insert("user_email".into(), json!(user_email));
    bdoc.insert("guest_name".into(), json!(guest_name));
    bdoc.insert("phone".into(), json!(phone));
    bdoc.insert("room_id".into(), json!(resolved_id));
    bdoc.insert("room_number".into(), json!(resolved_num));
    bdoc.insert("room_type".into(), json!(room_type));
    bdoc.insert("room_name".into(), json!(format!("Room {resolved_num} — {room_type}")));
    bdoc.insert("check_in".into(), json!(check_in));
    bdoc.insert("check_out".into(), json!(check_out));
    bdoc.insert("nights".into(), json!(nights));
    bdoc.insert("guests".into(), json!(guests));
    bdoc.insert("subtotal".into(), json!(base_sub));
    bdoc.insert("total_price".into(), json!(total_price));
    bdoc.insert("special_requests".into(), json!(special_requests));
    bdoc.insert("status".into(), json!("confirmed"));
    bdoc.insert("payment_status".into(), json!("pending"));
    bdoc.insert("txn_id".into(), json!(txn_id));
    bdoc.insert("payment_method".into(), json!(payment_method));
    bdoc.insert("created_at".into(), json!(now_iso));

    let booking_id = state.db.add_doc("bookings", bdoc).await.map_err(AppError::internal)?;

    let order_sum = json!({
        "subtotal": base_sub,
        "discount": disc,
        "tax": gst,
        "service_charge": svc,
        "total": total_price,
        "currency": "INR",
    });

    let mut tdoc = Map::new();
    tdoc.insert("transaction_id".into(), json!(txn_id));
    tdoc.insert("user_email".into(), json!(user_email));
    tdoc.insert("phone".into(), json!(phone));
    tdoc.insert("amount".into(), json!(total_price));
    tdoc.insert("total".into(), json!(total_price));
    tdoc.insert("payment_method".into(), json!(payment_method));
    tdoc.insert("payment_status".into(), json!("pending"));
    tdoc.insert("status".into(), json!("pending"));
    tdoc.insert("category".into(), json!("room"));
    tdoc.insert("booking_id".into(), json!(booking_id));
    tdoc.insert("reference_no".into(), json!(booking_no));
    tdoc.insert("order_summary".into(), order_sum);
    tdoc.insert("otp".into(), json!(dynamic_otp));
    tdoc.insert("created_at".into(), json!(now_iso));
    state.db.set_doc("transactions", &txn_id, tdoc).await.map_err(AppError::internal)?;

    let mut payload = json!({
        "booking_id": booking_id,
        "booking_no": booking_no,
        "txn_id": txn_id,
        "amount": total_price,
        "redirect_url": format!("/pay/{txn_id}/otp"),
        "next_url": format!("/pay/{txn_id}"),
        "message": format!("Booking for Room {resolved_num} initiated! Proceeding to verification...")
    });
    if state.config.demo_mode && state.config.env_name != "production" {
        payload["otp_code"] = json!(dynamic_otp);
    }
    Ok(api_success(payload))
}

async fn booking_detail_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let is_staff = sess.has_any_role(&["admin", "manager", "front_desk"]);

    let mut doc = state.db.get_doc("bookings", &id).await.map_err(AppError::internal)?;
    if doc.is_none() {
        doc = state
            .db
            .query("bookings", vec![Filter::eq("booking_no", id.clone())], Some(1))
            .await
            .map_err(AppError::internal)?
            .into_iter()
            .next();
    }
    let doc = doc.ok_or_else(|| AppError::not_found("Booking not found."))?;
    let owner = doc.get_str("user_email").unwrap_or("");
    if !is_staff && !owner.is_empty() && !owner.eq_ignore_ascii_case(email) {
        return Err(AppError::forbidden("You are not authorized to view this booking."));
    }

    let mut val = doc.to_value_with_id();
    let qr_payload = format!(
        "NUR-E-HAYA:TICKET:{}:{}:{}",
        doc.get_str("booking_no").unwrap_or(&doc.id),
        doc.get_str("room_number").unwrap_or("101"),
        doc.get_str("check_in").unwrap_or("")
    );
    val["qr_code"] = json!(generate_qr_data_uri(&qr_payload));
    Ok(api_success(val))
}

async fn cancel_booking_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let is_staff = sess.has_any_role(&["admin", "manager", "front_desk"]);

    let doc = state
        .db
        .get_doc("bookings", &id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Booking not found"))?;
    let owner = doc.get_str("user_email").unwrap_or("");
    if !is_staff && !owner.eq_ignore_ascii_case(email) {
        return Err(AppError::forbidden("You are not authorized to cancel this booking."));
    }
    if !is_staff {
        if doc.get_str("status").unwrap_or("") != "confirmed" {
            return Err(AppError::bad_request("Only confirmed bookings can be cancelled."));
        }
        if let Some(ci) = doc.get_str("check_in").and_then(parse_date) {
            let today = Utc::now().date_naive();
            if (ci - today).num_days() < 1 {
                return Err(AppError::bad_request(
                    "Bookings can only be cancelled at least 24 hours prior to check-in date.",
                ));
            }
        }
    }
    let mut upd = Map::new();
    upd.insert("status".into(), json!("cancelled"));
    upd.insert("cancelled_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let _ = state.db.update_doc("bookings", &doc.id, upd).await;
    Ok(api_success(json!({ "message": "Booking cancelled successfully" })))
}

async fn user_orders_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut docs = state
        .db
        .query("orders", vec![Filter::eq("user_email", email.to_string())], None)
        .await
        .map_err(AppError::internal)?;
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn user_facilities_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut all = Vec::new();
    for col in ["spa_bookings", "pool_bookings", "gym_bookings"] {
        if let Ok(docs) = state.db.query(col, vec![Filter::eq("user_email", email.to_string())], None).await {
            all.extend(docs);
        }
    }
    all.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = all.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn frontdesk_queue_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/front-desk/queue").await?;

    let today = Utc::now().date_naive().format("%Y-%m-%d").to_string();
    let docs = state.db.stream("bookings").await.map_err(AppError::internal)?;
    let mut arrivals = Vec::new();
    let mut departures = Vec::new();
    let mut in_house = Vec::new();

    for d in docs {
        let cin = d.get_str("check_in").unwrap_or("");
        let cout = d.get_str("check_out").unwrap_or("");
        let st = d.get_str("status").unwrap_or("");
        let val = d.to_value_with_id();
        if cin.starts_with(&today) || st == "confirmed" {
            arrivals.push(val.clone());
        }
        if cout.starts_with(&today) {
            departures.push(val.clone());
        }
        if st == "checked_in" {
            in_house.push(val);
        }
    }

    Ok(api_success(json!({
        "arrivals": arrivals,
        "departures": departures,
        "in_house": in_house,
    })))
}

async fn frontdesk_checkin_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/front-desk/checkin").await?;

    let booking_id = body.get("booking_id").and_then(|v| v.as_str()).unwrap_or("").trim();
    let mut room_num = body
        .get("room_number")
        .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string())))
        .unwrap_or_default();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    if !booking_id.is_empty() {
        let bdoc = state
            .db
            .get_doc("bookings", booking_id)
            .await
            .map_err(AppError::internal)?
            .ok_or_else(|| AppError::not_found("Booking not found"))?;
        if room_num.is_empty() {
            room_num = bdoc.get_str("room_number").unwrap_or("101").to_string();
        }
        let mut upd = Map::new();
        upd.insert("status".into(), json!("checked_in"));
        upd.insert("checked_in_at".into(), json!(now));
        upd.insert("room_number".into(), json!(room_num));
        let _ = state.db.update_doc("bookings", &bdoc.id, upd).await;
    }

    if !room_num.is_empty() {
        if let Some(rm) = resolve_room_doc(state.db.as_ref(), &room_num).await {
            let mut rupd = Map::new();
            rupd.insert("status".into(), json!("occupied"));
            let _ = state.db.update_doc("rooms", &rm.id, rupd).await;
        }
    }

    state.sync.publish("front_desk", "checkin_completed", json!({
        "booking_id": booking_id,
        "room_number": room_num,
        "status": "checked_in"
    }));
    Ok(api_success(json!({ "status": "checked_in", "room_number": room_num })))
}

async fn frontdesk_checkout_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/front-desk/checkout").await?;

    let booking_id = body.get("booking_id").and_then(|v| v.as_str()).unwrap_or("").trim();
    let mut room_id = body.get("room_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut room_num = body
        .get("room_number")
        .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string())))
        .unwrap_or_default();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    if !booking_id.is_empty() {
        let bdoc = state
            .db
            .get_doc("bookings", booking_id)
            .await
            .map_err(AppError::internal)?
            .ok_or_else(|| AppError::not_found("Booking not found"))?;
        if room_num.is_empty() {
            room_num = bdoc.get_str("room_number").unwrap_or("101").to_string();
        }
        if room_id.is_empty() {
            room_id = bdoc.get_str("room_id").unwrap_or("").to_string();
        }
        let mut upd = Map::new();
        upd.insert("status".into(), json!("checked_out"));
        upd.insert("checked_out_at".into(), json!(now));
        let _ = state.db.update_doc("bookings", &bdoc.id, upd).await;
    }

    let resolved = if !room_id.is_empty() {
        resolve_room_doc(state.db.as_ref(), &room_id).await
    } else if !room_num.is_empty() {
        resolve_room_doc(state.db.as_ref(), &room_num).await
    } else {
        None
    };

    if let Some(rm) = resolved {
        if room_num.is_empty() {
            room_num = rm.get_str("number").unwrap_or("101").to_string();
        }
        let mut rupd = Map::new();
        rupd.insert("status".into(), json!("cleaning"));
        let _ = state.db.update_doc("rooms", &rm.id, rupd).await;
    }

    let mut hk = Map::new();
    hk.insert("room_number".into(), json!(if room_num.is_empty() { "101" } else { &room_num }));
    hk.insert("type".into(), json!("turnover"));
    hk.insert("priority".into(), json!("high"));
    hk.insert("status".into(), json!("pending"));
    hk.insert("created_at".into(), json!(now));
    let task_id = state.db.add_doc("housekeeping_tasks", hk).await.map_err(AppError::internal)?;

    let mut notif = Map::new();
    notif.insert("target_role".into(), json!("housekeeping"));
    notif.insert("title".into(), json!(format!("Turnover Required: Room {room_num}")));
    notif.insert("message".into(), json!(format!("Guest checked out from Room {room_num}. Clean and inspect for next arrival.")));
    notif.insert("is_read".into(), json!(false));
    notif.insert("created_at".into(), json!(now));
    let _ = state.db.add_doc("notifications", notif).await;

    state.sync.publish("housekeeping", "turnover_task_created", json!({
        "task_id": task_id,
        "room_number": room_num,
        "status": "pending"
    }));
    state.sync.publish("front_desk", "checkout_completed", json!({
        "booking_id": booking_id,
        "room_number": room_num,
        "room_status": "cleaning"
    }));

    Ok(api_success(json!({
        "status": "checked_out",
        "housekeeping_task_id": task_id,
        "room_status": "cleaning",
        "room_number": room_num
    })))
}

async fn frontdesk_mark_clean_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(
        &sess,
        &["admin", "manager", "front_desk", "housekeeping"],
        state.db.as_ref(),
        "/api/front-desk/mark-clean",
    )
    .await?;

    let rref = body
        .get("room_number")
        .or_else(|| body.get("room_id"))
        .and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string())))
        .unwrap_or_default();
    let rm = resolve_room_doc(state.db.as_ref(), &rref)
        .await
        .ok_or_else(|| AppError::not_found("Room not found"))?;
    let mut rupd = Map::new();
    rupd.insert("status".into(), json!("available"));
    let _ = state.db.update_doc("rooms", &rm.id, rupd).await;

    state.sync.publish("front_desk", "room_status_changed", json!({
        "room_id": rm.id,
        "room_number": rm.get_str("number").unwrap_or(&rref),
        "status": "available"
    }));
    Ok(api_success(json!({
        "room_id": rm.id,
        "status": "available",
        "message": "Room marked available and ready for check-in"
    })))
}

async fn frontdesk_walkin_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/front-desk/walkin").await?;

    let guest_name = body.get("guest_name").and_then(|v| v.as_str()).unwrap_or("").trim();
    let email = body.get("email").and_then(|v| v.as_str()).unwrap_or("walkin@nur-e-haya.com").trim();
    let phone = body.get("phone").and_then(|v| v.as_str()).unwrap_or("9876543210").trim();
    let rref = body
        .get("room_number")
        .or_else(|| body.get("room_id"))
        .and_then(|v| v.as_str())
        .unwrap_or("101");
    if guest_name.is_empty() {
        return Err(AppError::bad_request("Guest name is required."));
    }

    let rm = resolve_room_doc(state.db.as_ref(), rref)
        .await
        .ok_or_else(|| AppError::not_found("Selected room not found"))?;
    let price = rm.get_f64("price_per_night").or_else(|| rm.get_f64("price")).unwrap_or(3500.0);
    let nights = body.get("nights").and_then(|v| v.as_i64()).unwrap_or(1).max(1);
    let total = round2(price * nights as f64 * 1.075);

    let now = Utc::now();
    let now_iso = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let ci = now.format("%Y-%m-%d").to_string();
    let co = (now + Duration::days(nights)).format("%Y-%m-%d").to_string();
    let bno = format!("NH-WI-{}", rand::thread_rng().gen_range(1000..=9999));

    let mut bdoc = Map::new();
    bdoc.insert("booking_no".into(), json!(bno));
    bdoc.insert("user_email".into(), json!(email.to_ascii_lowercase()));
    bdoc.insert("guest_name".into(), json!(guest_name));
    bdoc.insert("phone".into(), json!(phone));
    bdoc.insert("room_id".into(), json!(rm.id));
    bdoc.insert("room_number".into(), json!(rm.get_str("number").unwrap_or(rref)));
    bdoc.insert("room_type".into(), json!(rm.get_str("type").unwrap_or("Deluxe")));
    bdoc.insert("check_in".into(), json!(ci));
    bdoc.insert("check_out".into(), json!(co));
    bdoc.insert("nights".into(), json!(nights));
    bdoc.insert("total_price".into(), json!(total));
    bdoc.insert("status".into(), json!("checked_in"));
    bdoc.insert("payment_status".into(), json!(body.get("payment_status").and_then(|v| v.as_str()).unwrap_or("paid")));
    bdoc.insert("created_at".into(), json!(now_iso));

    let bid = state.db.add_doc("bookings", bdoc).await.map_err(AppError::internal)?;
    let mut rupd = Map::new();
    rupd.insert("status".into(), json!("occupied"));
    let _ = state.db.update_doc("rooms", &rm.id, rupd).await;

    Ok(api_success(json!({
        "booking_id": bid,
        "booking_no": bno,
        "room_number": rm.get_str("number").unwrap_or(rref),
        "total": total,
        "message": format!("Walk-in guest {guest_name} checked in cleanly.")
    })))
}

async fn frontdesk_guests_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/front-desk/guests").await?;
    let users = state
        .db
        .query("users", vec![Filter::is_in("role", vec![json!("guest"), json!("user"), json!("member")])], None)
        .await
        .map_err(AppError::internal)?;
    let out: Vec<Value> = users.iter().map(crate::auth::sanitize_user_doc).collect();
    Ok(api_success(out))
}

async fn night_audit_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/front-desk/night-audit").await?;
    let mut audits = state.db.stream("night_audits").await.map_err(AppError::internal)?;
    audits.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = audits.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn night_audit_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/front-desk/night-audit").await?;

    let today_str = Utc::now().format("%Y-%m-%d").to_string();
    let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let rooms = state.db.stream("rooms").await.unwrap_or_default();
    let total_rooms = rooms.len();
    let occupied = rooms.iter().filter(|r| r.get_str("status") == Some("occupied")).count();
    let occupancy_pct = if total_rooms > 0 {
        ((occupied as f64 / total_rooms as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };

    let txns = state.db.stream("transactions").await.unwrap_or_default();
    let mut daily_rev = 0.0;
    for tx in txns {
        if tx.get_str("created_at").unwrap_or("").starts_with(&today_str) {
            daily_rev += tx.get_f64("amount").unwrap_or(0.0);
        }
    }
    daily_rev = round2(daily_rev);
    let adr = if occupied > 0 { round2(daily_rev / occupied as f64) } else { 0.0 };
    let revpar = if total_rooms > 0 { round2(daily_rev / total_rooms as f64) } else { 0.0 };

    let mut no_shows = 0;
    if let Ok(confirmed) = state.db.query("bookings", vec![Filter::eq("status", "confirmed")], None).await {
        for b in confirmed {
            let cin = b.get_str("check_in").unwrap_or("");
            if !cin.is_empty() && cin < today_str.as_str() {
                let mut upd = Map::new();
                upd.insert("status".into(), json!("no_show"));
                upd.insert("marked_no_show_at".into(), json!(now_iso));
                let _ = state.db.update_doc("bookings", &b.id, upd).await;
                no_shows += 1;
            }
        }
    }

    let mut entry = Map::new();
    entry.insert("audit_date".into(), json!(today_str));
    entry.insert("total_rooms".into(), json!(total_rooms));
    entry.insert("occupied_rooms".into(), json!(occupied));
    entry.insert("occupancy_rate".into(), json!(occupancy_pct));
    entry.insert("total_revenue".into(), json!(daily_rev));
    entry.insert("average_daily_rate".into(), json!(adr));
    entry.insert("revpar".into(), json!(revpar));
    entry.insert("no_shows_processed".into(), json!(no_shows));
    entry.insert("audited_by".into(), json!(sess.user_email));
    entry.insert("created_at".into(), json!(now_iso));
    let id = state.db.add_doc("night_audits", entry.clone()).await.map_err(AppError::internal)?;
    entry.insert("id".into(), json!(id));

    Ok(api_success(json!({
        "message": "Night audit completed successfully.",
        "audit": Value::Object(entry)
    })))
}
