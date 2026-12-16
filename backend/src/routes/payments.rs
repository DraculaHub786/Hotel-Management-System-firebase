use crate::auth::{log_audit_denied, require_roles, require_user};
use crate::db::{safe_sort_key, Filter};
use crate::error::{api_success, AppError};
use crate::services::pricing::round2;
use crate::services::qr::generate_qr_data_uri;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Map, Value};

const STAFF_SETTLE_ROLES: &[&str] = &[
    "admin",
    "super_admin",
    "manager",
    "front_desk",
    "accountant",
    "cashier",
];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/payment/create-qr", post(create_qr_api))
        .route("/api/transactions/:txn_id/status", get(txn_status_api))
        .route("/api/transactions/:txn_id/simulate-pay", post(simulate_pay_api))
        .route("/api/process-payment", post(process_payment_api))
        .route("/api/receipt/:txn_id", get(receipt_api))
        .route("/api/accounts/ledger", get(ledger_api))
        .route("/api/accounts/invoices/:booking_id", get(invoice_api))
        .route("/api/accounts/qr-verify", get(qr_verify_api))
        .route("/api/admin/refunds", get(refunds_list_api))
        .route("/api/admin/refunds/:id/approve", post(refund_approve_api))
        .route("/api/accounts/settlement", get(settlement_api))
        .route("/api/accounts/taxes", get(taxes_api))
}

async fn create_qr_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let _ = require_user(&sess)?;

    let vpa = if !state.config.upi_payee_vpa.is_empty() {
        state.config.upi_payee_vpa.as_str()
    } else if state.config.demo_mode {
        "hotel@icici"
    } else {
        return Err(AppError::service_unavailable(
            "UPI payment gateway is not configured (UPI_PAYEE_VPA missing).",
        ));
    };

    let txn_id = body.get("txn_id").and_then(|v| v.as_str()).unwrap_or("TXN_NEW");
    let mut amount = body.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0);
    if amount <= 0.0 {
        if let Ok(Some(doc)) = state.db.get_doc("transactions", txn_id).await {
            amount = doc.get_f64("amount").or_else(|| doc.get_f64("total")).unwrap_or(0.0);
        }
    }
    if amount <= 0.0 {
        amount = 100.0;
    }

    let upi_uri = format!(
        "upi://pay?pa={}&pn={}&tr={}&am={:.2}&cu=INR&tn=Hotel+Stay+Payment",
        urlencoding::encode(vpa),
        urlencoding::encode(&state.config.upi_payee_name),
        urlencoding::encode(txn_id),
        amount
    );
    let qr_data = generate_qr_data_uri(&upi_uri);

    Ok(api_success(json!({
        "txn_id": txn_id,
        "amount": round2(amount),
        "upi_vpa": vpa,
        "upi_uri": upi_uri,
        "qr_code": qr_data,
        "currency": "INR"
    })))
}

async fn mark_transaction_paid(state: &AppState, txn_id: &str, method: Option<&str>) -> Result<Value, AppError> {
    let doc = state
        .db
        .get_doc("transactions", txn_id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Transaction not found"))?;

    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut upd = Map::new();
    upd.insert("status".into(), json!("paid"));
    upd.insert("payment_status".into(), json!("paid"));
    upd.insert("paid_at".into(), json!(now));
    if let Some(m) = method {
        upd.insert("payment_method".into(), json!(m));
    }
    let updated = state
        .db
        .update_doc("transactions", &doc.id, upd)
        .await
        .map_err(AppError::internal)?
        .unwrap_or(doc.clone());

    if let Some(bid) = doc.get_str("booking_id") {
        let mut bupd = Map::new();
        bupd.insert("payment_status".into(), json!("paid"));
        bupd.insert("status".into(), json!("confirmed"));
        bupd.insert("paid_at".into(), json!(now));
        let _ = state.db.update_doc("bookings", bid, bupd).await;
    }
    if let Some(oid) = doc.get_str("order_id") {
        let mut oupd = Map::new();
        oupd.insert("payment_status".into(), json!("paid"));
        oupd.insert("paid_at".into(), json!(now));
        let _ = state.db.update_doc("orders", oid, oupd).await;
    }

    state.sync.publish("front_desk", "payment_received", json!({
        "txn_id": updated.id,
        "amount": updated.get_f64("amount").unwrap_or(0.0),
        "booking_id": updated.get_str("booking_id"),
    }));
    Ok(updated.into_value_with_id())
}

async fn txn_status_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(txn_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let doc = state
        .db
        .get_doc("transactions", &txn_id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Transaction not found"))?;
    let owner = doc.get_str("user_email").unwrap_or("");
    if !sess.has_any_role(STAFF_SETTLE_ROLES) && !owner.eq_ignore_ascii_case(email) {
        return Err(AppError::forbidden("Not authorized to view this transaction."));
    }
    Ok(api_success(doc.into_value_with_id()))
}

async fn simulate_pay_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(txn_id): Path<String>,
    Json(body): Json<Option<Value>>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    if !state.config.demo_mode && !sess.has_any_role(STAFF_SETTLE_ROLES) {
        log_audit_denied(
            state.db.as_ref(),
            email,
            &sess.effective_role(),
            "/api/transactions/simulate-pay",
            "Attempted simulated payment outside demo mode without settle privileges",
        )
        .await;
        return Err(AppError::forbidden(
            "Simulated payment is disabled outside demo mode; staff settlement required.",
        ));
    }
    let method = body
        .as_ref()
        .and_then(|v| v.get("payment_method").and_then(|m| m.as_str()));
    let paid = mark_transaction_paid(&state, &txn_id, method).await?;
    Ok(api_success(json!({
        "transaction": paid,
        "status": "paid",
        "message": "Payment settled successfully."
    })))
}

async fn process_payment_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let _email = require_user(&sess)?;
    if !state.config.demo_mode && !sess.has_any_role(STAFF_SETTLE_ROLES) {
        return Err(AppError::forbidden(
            "Direct payment processing requires staff settlement role outside demo mode.",
        ));
    }
    let txn_id = body
        .get("txn_id")
        .or_else(|| body.get("transaction_id"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if txn_id.is_empty() {
        return Err(AppError::bad_request("txn_id is required."));
    }
    let method = body.get("payment_method").and_then(|v| v.as_str());
    let paid = mark_transaction_paid(&state, txn_id, method).await?;
    Ok(api_success(json!({
        "transaction": paid,
        "status": "paid",
        "message": "Payment confirmed!"
    })))
}

async fn receipt_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(txn_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let doc = state
        .db
        .get_doc("transactions", &txn_id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Receipt not found"))?;
    let owner = doc.get_str("user_email").unwrap_or("");
    if !sess.has_any_role(STAFF_SETTLE_ROLES) && !owner.eq_ignore_ascii_case(email) {
        return Err(AppError::forbidden("Not authorized to view this receipt."));
    }
    let qr = generate_qr_data_uri(&format!("RECEIPT:{}:{}:{}", doc.id, doc.get_f64("amount").unwrap_or(0.0), owner));
    let mut val = doc.to_value_with_id();
    val["qr_code"] = json!(qr);
    Ok(api_success(val))
}

async fn ledger_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "accountant", "cashier"], state.db.as_ref(), "/api/accounts/ledger").await?;
    let mut txns = state.db.stream("transactions").await.map_err(AppError::internal)?;
    txns.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let total_revenue: f64 = txns
        .iter()
        .filter(|t| matches!(t.get_str("status").unwrap_or(""), "paid" | "settled" | "completed"))
        .map(|t| t.get_f64("amount").unwrap_or(0.0))
        .sum();
    let pending_total: f64 = txns
        .iter()
        .filter(|t| t.get_str("status").unwrap_or("") == "pending")
        .map(|t| t.get_f64("amount").unwrap_or(0.0))
        .sum();
    let items: Vec<Value> = txns.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(json!({
        "transactions": items,
        "total_revenue": round2(total_revenue),
        "pending_total": round2(pending_total),
    })))
}

async fn invoice_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(booking_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let bdoc = state
        .db
        .get_doc("bookings", &booking_id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Invoice booking not found"))?;
    let owner = bdoc.get_str("user_email").unwrap_or("");
    if !sess.has_any_role(STAFF_SETTLE_ROLES) && !owner.eq_ignore_ascii_case(email) {
        return Err(AppError::forbidden("You are not authorized to access this invoice."));
    }
    let txns = state
        .db
        .query("transactions", vec![Filter::eq("booking_id", bdoc.id.clone())], None)
        .await
        .unwrap_or_default();
    let txn_list: Vec<Value> = txns.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(json!({
        "booking": bdoc.into_value_with_id(),
        "transactions": txn_list,
    })))
}

#[derive(Deserialize)]
struct QrVerifyParams {
    txn_id: Option<String>,
    q: Option<String>,
}

async fn qr_verify_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<QrVerifyParams>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, STAFF_SETTLE_ROLES, state.db.as_ref(), "/api/accounts/qr-verify").await?;
    let key = params.txn_id.or(params.q).unwrap_or_default().trim().to_string();
    if key.is_empty() {
        return Ok(api_success(json!({ "found": false, "transaction": null })));
    }
    let doc = state.db.get_doc("transactions", &key).await.ok().flatten();
    Ok(api_success(json!({
        "found": doc.is_some(),
        "transaction": doc.map(|d| d.into_value_with_id()),
    })))
}

async fn refunds_list_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "accountant"], state.db.as_ref(), "/api/admin/refunds").await?;
    let mut txns = state.db.stream("transactions").await.unwrap_or_default();
    txns.retain(|t| matches!(t.get_str("status").unwrap_or(""), "refund_pending" | "refunded" | "cancelled"));
    let out: Vec<Value> = txns.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn refund_approve_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(txn_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "accountant"], state.db.as_ref(), "/api/admin/refunds/approve").await?;
    let doc = state
        .db
        .get_doc("transactions", &txn_id)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Transaction not found"))?;
    let old_status = doc.get_str("status").unwrap_or("paid").to_string();
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut upd = Map::new();
    upd.insert("status".into(), json!("refunded"));
    upd.insert("payment_status".into(), json!("refunded"));
    upd.insert("refunded_at".into(), json!(now));
    upd.insert("refunded_by".into(), json!(sess.user_email));
    let _ = state.db.update_doc("transactions", &doc.id, upd).await;

    let mut alog = Map::new();
    alog.insert("timestamp".into(), json!(now));
    alog.insert("actor_id".into(), json!(sess.user_email));
    alog.insert("actor_role".into(), json!(sess.effective_role()));
    alog.insert("action".into(), json!("refund_approved"));
    alog.insert("target_id".into(), json!(doc.id));
    alog.insert("old_status".into(), json!(old_status));
    alog.insert("new_status".into(), json!("refunded"));
    let _ = state.db.add_doc("audit_logs", alog).await;

    Ok(api_success(json!({ "id": doc.id, "status": "refunded", "message": "Refund approved & recorded in audit log." })))
}

async fn settlement_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "accountant", "cashier"], state.db.as_ref(), "/api/accounts/settlement").await?;
    let txns = state.db.stream("transactions").await.unwrap_or_default();
    let mut by_method: Map<String, Value> = Map::new();
    for t in txns {
        if matches!(t.get_str("status").unwrap_or(""), "paid" | "settled") {
            let m = t.get_str("payment_method").unwrap_or("card").to_string();
            let amt = t.get_f64("amount").unwrap_or(0.0);
            let cur = by_method.get(&m).and_then(|v| v.as_f64()).unwrap_or(0.0);
            by_method.insert(m, json!(round2(cur + amt)));
        }
    }
    Ok(api_success(json!({ "settlement_by_method": by_method })))
}

async fn taxes_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "accountant"], state.db.as_ref(), "/api/accounts/taxes").await?;
    let txns = state.db.stream("transactions").await.unwrap_or_default();
    let gross: f64 = txns
        .iter()
        .filter(|t| matches!(t.get_str("status").unwrap_or(""), "paid" | "settled"))
        .map(|t| t.get_f64("amount").unwrap_or(0.0))
        .sum();
    let gst = round2(gross * 0.05 / 1.075);
    let service_charge = round2(gross * 0.025 / 1.075);
    Ok(api_success(json!({
        "gross_settled": round2(gross),
        "gst_collected": gst,
        "service_charge_collected": service_charge,
        "gst_rate": 5.0,
        "service_charge_rate": 2.5
    })))
}
