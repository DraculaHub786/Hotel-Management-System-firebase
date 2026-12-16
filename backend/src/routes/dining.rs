use crate::auth::{constant_time_eq, require_roles, require_user};
use crate::db::{safe_sort_key, Document, Filter};
use crate::error::{api_success, AppError};
use crate::services::pricing::round2;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Map, Value};

const DINING_STAFF: &[&str] = &[
    "kitchen",
    "chef",
    "waiter",
    "room_service",
    "front_desk",
    "manager",
    "admin",
];
const MAX_ITEM_QTY: i64 = 25;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/menu", get(menu_list_api))
        .route("/api/orders", get(orders_get_api).post(orders_post_api))
        .route("/api/orders/:id/status", post(order_status_api).patch(order_status_api))
        .route("/api/kitchen/orders", get(kitchen_orders_api))
        .route("/api/dining/tables", get(tables_get_api).post(tables_post_api))
        .route("/api/dining/tables/:id/status", post(table_status_api).patch(table_status_api))
        .route("/api/dining/orders/:order_ref", get(order_detail_api))
        .route("/api/dining/orders/:order_ref/pay", post(order_pay_api))
        .route("/api/dining/minibar", post(minibar_post_api))
        .route("/api/dining/inventory", get(inventory_get_api).post(inventory_post_api))
}

#[derive(Deserialize)]
struct MenuQuery {
    category: Option<String>,
}

async fn menu_list_api(
    State(state): State<AppState>,
    Query(q): Query<MenuQuery>,
) -> Result<impl IntoResponse, AppError> {
    let mut items = state.db.stream("menu_items").await.unwrap_or_default();
    if items.is_empty() {
        items = state
            .catalog
            .menu_items
            .iter()
            .enumerate()
            .filter_map(|(idx, v)| {
                let obj = v.as_object()?.clone();
                let id = obj.get("id").and_then(|x| x.as_str()).map(str::to_string).unwrap_or_else(|| format!("menu_{idx}"));
                Some(crate::db::Document { id, data: obj })
            })
            .collect();
    }
    if let Some(cat) = q.category.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty() && s != "all") {
        items.retain(|m| {
            let mc = m.get_str("category").unwrap_or("").to_ascii_lowercase();
            match cat.as_str() {
                "foods" | "food" => matches!(mc.as_str(), "starters" | "mains" | "desserts" | "food"),
                "drinks" | "drink" | "beverages" => mc == "beverages" || mc == "drinks",
                "snacks" | "snack" => mc == "snacks" || mc == "desserts",
                other => mc == other,
            }
        });
    }
    let out: Vec<Value> = items.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn price_dining_items(
    state: &AppState,
    raw_items: &[Value],
) -> Result<(Vec<Value>, f64), String> {
    let menu = state.db.stream("menu_items").await.unwrap_or_default();
    let mut priced = Vec::new();
    let mut subtotal = 0.0;

    for raw in raw_items {
        let Some(obj) = raw.as_object() else {
            return Err("Invalid order item.".into());
        };
        let qty = obj
            .get("qty")
            .or_else(|| obj.get("quantity"))
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
            .unwrap_or(1);
        if qty <= 0 || qty > MAX_ITEM_QTY {
            return Err(format!("Quantity must be between 1 and {MAX_ITEM_QTY}."));
        }

        let id = obj.get("id").or_else(|| obj.get("item_id")).and_then(|v| v.as_str()).unwrap_or("");
        let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
        let name_lower = name.to_ascii_lowercase();

        let matched = menu.iter().find(|m| {
            (!id.is_empty() && (m.id == id || m.get_str("id") == Some(id)))
                || (!name_lower.is_empty() && m.get_str("name").map(|s| s.to_ascii_lowercase()) == Some(name_lower.clone()))
        });

        let (item_name, unit_price, item_id) = if let Some(md) = matched {
            if md.get_bool("available") == Some(false) || md.get_bool("is_available") == Some(false) {
                return Err(format!("'{}' is currently out of stock.", md.get_str("name").unwrap_or(name)));
            }
            (
                md.get_str("name").unwrap_or(name).to_string(),
                md.get_f64("price").unwrap_or(0.0),
                md.id.clone(),
            )
        } else if state.config.demo_mode && !name.is_empty() {
            let p = obj.get("price").and_then(|v| v.as_f64()).filter(|p| *p > 0.0).unwrap_or(350.0);
            (name.to_string(), p, id.to_string())
        } else {
            return Err(format!("Unknown menu item: {}", if name.is_empty() { id } else { name }));
        };

        let line_total = round2(unit_price * qty as f64);
        subtotal += line_total;
        priced.push(json!({
            "id": item_id,
            "name": item_name,
            "qty": qty,
            "price": round2(unit_price),
            "line_total": line_total,
        }));
    }

    Ok((priced, round2(subtotal)))
}

async fn orders_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut docs = if sess.has_any_role(DINING_STAFF) {
        state.db.stream("orders").await.map_err(AppError::internal)?
    } else {
        state
            .db
            .query("orders", vec![Filter::eq("user_email", email.to_string())], None)
            .await
            .map_err(AppError::internal)?
    };
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn orders_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let raw_items = body
        .get("items")
        .and_then(|v| v.as_array())
        .filter(|a| !a.is_empty())
        .ok_or_else(|| AppError::bad_request("Order must include at least one item."))?;

    let (priced_items, subtotal) = price_dining_items(&state, raw_items)
        .await
        .map_err(AppError::bad_request)?;
    let tax = round2(subtotal * 0.05);
    let service_charge = round2(subtotal * 0.025);
    let total = round2(subtotal + tax + service_charge);

    let now = Utc::now();
    let now_iso = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let order_no = format!("ORD{}", now.timestamp() % 100000);
    let delivery_otp = format!("{:06}", rand::thread_rng().gen_range(100000..=999999));

    let room_number = body.get("room_number").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let table_number = body.get("table_number").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let payment_method = body.get("payment_method").and_then(|v| v.as_str()).unwrap_or("card");
    let guest_name = sess.user_name.clone().unwrap_or_else(|| "Guest".into());

    let mut odoc = Map::new();
    odoc.insert("order_no".into(), json!(order_no));
    odoc.insert("user_email".into(), json!(email));
    odoc.insert("guest_email".into(), json!(email));
    odoc.insert("guest_name".into(), json!(guest_name));
    odoc.insert("room_number".into(), json!(room_number));
    odoc.insert("table_number".into(), json!(table_number));
    odoc.insert("items".into(), json!(priced_items));
    odoc.insert("subtotal".into(), json!(subtotal));
    odoc.insert("tax".into(), json!(tax));
    odoc.insert("service_charge".into(), json!(service_charge));
    odoc.insert("total".into(), json!(total));
    odoc.insert("status".into(), json!("received"));
    odoc.insert("payment_status".into(), json!("pending"));
    odoc.insert("payment_method".into(), json!(payment_method));
    odoc.insert("notes".into(), json!(body.get("notes").and_then(|v| v.as_str()).unwrap_or("")));
    odoc.insert("delivery_otp".into(), json!(delivery_otp));
    odoc.insert("created_at".into(), json!(now_iso));

    let order_id = state.db.add_doc("orders", odoc.clone()).await.map_err(AppError::internal)?;

    state.sync.publish("kitchen", "order_created", json!({
        "order_id": order_id,
        "order_no": order_no,
        "room_number": room_number,
        "table_number": table_number,
        "status": "received",
    }));

    let mut resp = json!({
        "order_id": order_id,
        "id": order_id,
        "order_no": order_no,
        "subtotal": subtotal,
        "tax": tax,
        "service_charge": service_charge,
        "total": total,
        "status": "received",
        "message": "Order transmitted to the kitchen."
    });
    if state.config.demo_mode && state.config.env_name != "production" {
        resp["delivery_otp"] = json!(delivery_otp);
    }
    Ok(api_success(resp))
}

async fn order_status_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(order_id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let is_staff = sess.has_any_role(DINING_STAFF);

    let new_status = body
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if new_status.is_empty() {
        return Err(AppError::bad_request("Status is required."));
    }

    let doc = state
        .db
        .get_doc("orders", &order_id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Order not found"))?;
    let owner = doc
        .get_str("user_email")
        .or_else(|| doc.get_str("guest_email"))
        .unwrap_or("");
    let cur_status = doc.get_str("status").unwrap_or("received").to_ascii_lowercase();

    if !is_staff {
        if !owner.eq_ignore_ascii_case(&email) || new_status != "cancelled" {
            return Err(AppError::forbidden("Guests may only cancel their own unstarted orders."));
        }
        if !matches!(cur_status.as_str(), "received" | "pending") {
            return Err(AppError::bad_request("Order is already being prepared and cannot be cancelled."));
        }
    }

    if new_status == "delivered" {
        let provided_otp = body.get("delivery_otp").or_else(|| body.get("otp")).and_then(|v| v.as_str()).unwrap_or("");
        let expected_otp = doc.get_str("delivery_otp").unwrap_or("");
        let is_manager = sess.has_any_role(&["admin", "manager"]);
        if !expected_otp.is_empty() && !is_manager && !constant_time_eq(provided_otp, expected_otp) {
            return Err(AppError::bad_request("Invalid delivery OTP."));
        }
    }

    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut updates = Map::new();
    updates.insert("status".into(), json!(new_status));
    updates.insert("updated_at".into(), json!(now));

    let folio_posted = doc.get_bool("folio_posted") == Some(true);
    if new_status == "delivered" && !folio_posted && doc.get_str("payment_method") == Some("room_charge") {
        let mut tx = Map::new();
        tx.insert("transaction_id".into(), json!(format!("txn_rc_{}", &order_id)));
        tx.insert("user_email".into(), json!(owner));
        tx.insert("amount".into(), json!(doc.get_f64("total").unwrap_or(0.0)));
        tx.insert("category".into(), json!("room_charge"));
        tx.insert("order_id".into(), json!(order_id));
        tx.insert("reference_no".into(), json!(doc.get_str("order_no").unwrap_or(&order_id)));
        tx.insert("payment_method".into(), json!("room_charge"));
        tx.insert("status".into(), json!("paid"));
        tx.insert("payment_status".into(), json!("paid"));
        tx.insert("created_at".into(), json!(now));
        let _ = state.db.add_doc("transactions", tx).await;
        updates.insert("folio_posted".into(), json!(true));
    }

    let updated = state
        .db
        .update_doc("orders", &doc.id, updates)
        .await
        .map_err(AppError::internal)?
        .unwrap_or(doc);

    state.sync.publish("kitchen", "order_status_updated", json!({
        "order_id": updated.id,
        "status": new_status
    }));
    Ok(api_success(updated.into_value_with_id()))
}

async fn kitchen_orders_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "chef", "kitchen"], state.db.as_ref(), "/api/kitchen/orders").await?;
    let mut docs = state.db.stream("orders").await.map_err(AppError::internal)?;
    docs.retain(|d| matches!(d.get_str("status").unwrap_or(""), "received" | "preparing" | "ready"));
    docs.sort_by(|a, b| safe_sort_key(a.data.get("created_at")).cmp(&safe_sort_key(b.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn tables_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let _ = require_user(&sess)?;
    let mut tables = state.db.stream("restaurant_tables").await.map_err(AppError::internal)?;
    tables.sort_by(|a, b| safe_sort_key(a.data.get("table_no")).cmp(&safe_sort_key(b.data.get("table_no"))));
    let out: Vec<Value> = tables.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn tables_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(
        &sess,
        &["admin", "manager", "waiter", "cashier", "front_desk"],
        state.db.as_ref(),
        "/api/dining/tables",
    )
    .await?;
    let table_id = body.get("table_id").and_then(|v| v.as_str()).unwrap_or("").trim();
    if table_id.is_empty() {
        return Err(AppError::bad_request("table_id is required."));
    }
    let mut upd = Map::new();
    for k in ["status", "guest_name", "guest_email", "assigned_guest_name", "order_id", "active_order_id"] {
        if let Some(v) = body.get(k) {
            upd.insert(k.into(), v.clone());
        }
    }
    let updated = state
        .db
        .update_doc("restaurant_tables", table_id, upd)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Table not found"))?;
    Ok(api_success(updated.into_value_with_id()))
}

async fn table_status_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(table_id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(
        &sess,
        &["admin", "manager", "waiter", "cashier", "housekeeping", "front_desk"],
        state.db.as_ref(),
        "/api/dining/tables/status",
    )
    .await?;

    let tdoc = state
        .db
        .get_doc("restaurant_tables", &table_id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Table not found"))?;
    let table_no = tdoc
        .get_str("table_no")
        .or_else(|| tdoc.get_str("table_number"))
        .unwrap_or(&table_id)
        .to_string();
    let new_status = body
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("available")
        .trim()
        .to_ascii_lowercase();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let guest_name = body
        .get("guest_name")
        .and_then(|v| v.as_str())
        .or_else(|| tdoc.get_str("guest_name"))
        .unwrap_or("Guest")
        .to_string();

    let mut updates = Map::new();
    updates.insert("status".into(), json!(new_status));
    updates.insert("updated_at".into(), json!(now));

    if matches!(new_status.as_str(), "busing" | "needs_cleaning") {
        let task_id = format!("tsk_tbl_{}_{}", table_no, Utc::now().timestamp());
        let mut hk = Map::new();
        hk.insert("task_id".into(), json!(task_id));
        hk.insert("room_number".into(), json!(format!("Table {table_no}")));
        hk.insert("table_number".into(), json!(table_no));
        hk.insert("table_id".into(), json!(table_id));
        hk.insert("category".into(), json!("dining_table"));
        hk.insert("type".into(), json!("Table Turnover & Sanitization"));
        hk.insert("priority".into(), json!("urgent"));
        hk.insert("status".into(), json!("pending"));
        hk.insert("guest_name".into(), json!(guest_name));
        hk.insert("created_at".into(), json!(now));
        let _ = state.db.set_doc("housekeeping_tasks", &task_id, hk).await;

        let mut notif = Map::new();
        notif.insert("title".into(), json!(format!("Turnover Alert: Table {table_no} Needs Cleaning")));
        notif.insert("message".into(), json!(format!("Guest {guest_name} departed Table {table_no}.")));
        notif.insert("target_role".into(), json!("housekeeping"));
        notif.insert("is_read".into(), json!(false));
        notif.insert("created_at".into(), json!(now));
        let _ = state.db.add_doc("notifications", notif).await;

        state.sync.publish("housekeeping", "table_needs_cleaning", json!({
            "table_no": table_no,
            "table_id": table_id,
            "task_id": task_id,
        }));
    } else if new_status == "available" {
        updates.insert("guest_name".into(), json!(""));
        updates.insert("assigned_guest_name".into(), json!(""));
        updates.insert("order_id".into(), json!(""));
        updates.insert("order_status".into(), json!(""));
        updates.insert("cleaned_at".into(), json!(now));

        if let Ok(hk_docs) = state
            .db
            .query("housekeeping_tasks", vec![Filter::eq("table_number", table_no.clone())], None)
            .await
        {
            for d in hk_docs {
                if matches!(d.get_str("status").unwrap_or(""), "pending" | "in_progress") {
                    let mut close = Map::new();
                    close.insert("status".into(), json!("done"));
                    close.insert("completed_at".into(), json!(now));
                    let _ = state.db.update_doc("housekeeping_tasks", &d.id, close).await;
                }
            }
        }
    }

    let _ = state.db.update_doc("restaurant_tables", &table_id, updates).await;
    state.sync.publish("pos", "table_status_updated", json!({
        "table_id": table_id,
        "table_no": table_no,
        "status": new_status
    }));

    Ok(api_success(json!({
        "table_id": table_id,
        "table_no": table_no,
        "status": new_status,
        "message": format!("Table {table_no} status updated to {new_status}")
    })))
}

async fn resolve_guest_order(state: &AppState, order_ref: &str, email: &str) -> Option<Document> {
    if order_ref.is_empty() || order_ref == "active" {
        let mut docs = state
            .db
            .query("orders", vec![Filter::eq("user_email", email.to_string())], None)
            .await
            .unwrap_or_default();
        if docs.is_empty() {
            docs = state
                .db
                .query("orders", vec![Filter::eq("guest_email", email.to_string())], None)
                .await
                .unwrap_or_default();
        }
        docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
        return docs
            .iter()
            .find(|o| {
                matches!(
                    o.get_str("status").unwrap_or("").to_ascii_lowercase().as_str(),
                    "received" | "preparing" | "ready" | "delivering" | "delivered" | "bill_pending" | "active"
                )
            })
            .cloned()
            .or_else(|| docs.into_iter().next());
    }

    if let Ok(Some(d)) = state.db.get_doc("orders", order_ref).await {
        return Some(d);
    }
    state
        .db
        .query("orders", vec![Filter::eq("order_no", order_ref.to_string())], Some(1))
        .await
        .ok()
        .and_then(|mut v| v.pop())
}

async fn order_detail_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(order_ref): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let is_staff = sess.has_any_role(DINING_STAFF) || sess.has_any_role(&["cashier", "super_admin"]);

    let doc = resolve_guest_order(&state, &order_ref, email)
        .await
        .ok_or_else(|| AppError::not_found("Order not found"))?;
    let owner = doc
        .get_str("guest_email")
        .or_else(|| doc.get_str("user_email"))
        .unwrap_or("");
    if !is_staff && !owner.is_empty() && !owner.eq_ignore_ascii_case(email) {
        return Err(AppError::forbidden("You are not authorized to view this order."));
    }

    let mut val = doc.to_value_with_id();
    let st = doc.get_str("status").unwrap_or("");
    if val.get("payment_status").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
        val["payment_status"] = json!(if st == "paid" { "paid" } else { "pending" });
    }
    Ok(api_success(val))
}

async fn order_pay_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(order_ref): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let doc = resolve_guest_order(&state, &order_ref, &email)
        .await
        .ok_or_else(|| AppError::not_found("Order not found"))?;

    let total = doc.get_f64("total").or_else(|| doc.get_f64("subtotal")).unwrap_or(500.0);
    let payment_method = body.get("payment_method").and_then(|v| v.as_str()).unwrap_or("card");
    let phone = body.get("phone").and_then(|v| v.as_str()).or(sess.user_phone.as_deref()).unwrap_or("9876543210");
    let now = Utc::now();
    let now_iso = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let txn_id = format!("txn_dining_{}_{}", now.timestamp(), rand::thread_rng().gen_range(100..=999));
    let dynamic_otp = format!("{:06}", rand::thread_rng().gen_range(100000..=999999));
    let order_no = doc.get_str("order_no").unwrap_or(&doc.id).to_string();

    let mut tdoc = Map::new();
    tdoc.insert("transaction_id".into(), json!(txn_id));
    tdoc.insert("user_email".into(), json!(email));
    tdoc.insert("phone".into(), json!(phone));
    tdoc.insert("amount".into(), json!(total));
    tdoc.insert("total".into(), json!(total));
    tdoc.insert("category".into(), json!("dining"));
    tdoc.insert("order_id".into(), json!(doc.id));
    tdoc.insert("reference_no".into(), json!(order_no));
    tdoc.insert("table_number".into(), json!(doc.get_str("table_number").unwrap_or("T-01")));
    tdoc.insert("payment_method".into(), json!(payment_method));
    tdoc.insert("payment_status".into(), json!("pending"));
    tdoc.insert("status".into(), json!("pending"));
    tdoc.insert("otp".into(), json!(dynamic_otp));
    tdoc.insert("created_at".into(), json!(now_iso));
    state.db.set_doc("transactions", &txn_id, tdoc).await.map_err(AppError::internal)?;

    let mut oupd = Map::new();
    oupd.insert("txn_id".into(), json!(txn_id));
    oupd.insert("payment_status".into(), json!("pending"));
    let _ = state.db.update_doc("orders", &doc.id, oupd).await;

    let mut resp = json!({
        "txn_id": txn_id,
        "order_id": doc.id,
        "order_no": order_no,
        "amount": total,
        "redirect_url": format!("/pay/{txn_id}/otp"),
        "next_url": format!("/pay/{txn_id}"),
    });
    if state.config.demo_mode && state.config.env_name != "production" {
        resp["otp_code"] = json!(dynamic_otp);
    }
    Ok(api_success(resp))
}

async fn minibar_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let mut doc = Map::new();
    doc.insert("user_email".into(), json!(email));
    doc.insert("room_number".into(), json!(body.get("room_number").and_then(|v| v.as_str()).unwrap_or("101")));
    doc.insert("items".into(), body.get("items").cloned().unwrap_or_else(|| json!([])));
    doc.insert("status".into(), json!("billed"));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("mini_bar_orders", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Mini bar items logged and added to room folio." })))
}

async fn inventory_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "chef", "kitchen"], state.db.as_ref(), "/api/dining/inventory").await?;
    let docs = state.db.stream("inventory").await.unwrap_or_default();
    if docs.is_empty() {
        return Ok(api_success(json!([
            {"id": "inv_1", "name": "Basmati Rice", "category": "Grains", "stock": 45, "unit": "kg", "reorder_level": 20},
            {"id": "inv_2", "name": "Olive Oil", "category": "Condiments", "stock": 8, "unit": "liters", "reorder_level": 15, "low_stock": true},
            {"id": "inv_3", "name": "Chicken Breast", "category": "Meat", "stock": 25, "unit": "kg", "reorder_level": 10},
            {"id": "inv_4", "name": "Coffee Beans", "category": "Beverages", "stock": 4, "unit": "kg", "reorder_level": 10, "low_stock": true}
        ])));
    }
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn inventory_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "chef", "kitchen"], state.db.as_ref(), "/api/dining/inventory").await?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if name.is_empty() {
        return Err(AppError::bad_request("Item name required."));
    }
    let mut doc = Map::new();
    doc.insert("name".into(), json!(name));
    doc.insert("category".into(), json!(body.get("category").and_then(|v| v.as_str()).unwrap_or("Dry Goods")));
    doc.insert("stock".into(), json!(body.get("stock").and_then(|v| v.as_f64()).unwrap_or(10.0)));
    doc.insert("unit".into(), json!(body.get("unit").and_then(|v| v.as_str()).unwrap_or("kg")));
    doc.insert("reorder_level".into(), json!(body.get("reorder_level").and_then(|v| v.as_f64()).unwrap_or(10.0)));
    let id = state.db.add_doc("inventory", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Inventory updated." })))
}
