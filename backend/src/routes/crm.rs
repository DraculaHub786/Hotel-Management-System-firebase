use crate::auth::{require_roles, require_user, sha256_hex};
use crate::db::{safe_sort_key, Filter};
use crate::error::{api_success, AppError};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde_json::{json, Map, Value};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/crm/loyalty", get(loyalty_get_api))
        .route("/api/crm/loyalty/redeem", post(loyalty_redeem_api))
        .route("/api/crm/loyalty/adjust", post(loyalty_adjust_api))
        .route("/api/crm/memberships", get(memberships_get_api))
        .route("/api/crm/memberships/tier", post(membership_tier_api))
        .route("/api/crm/reviews", get(reviews_get_api).post(reviews_post_api))
        .route("/api/reviews/:id/moderate", post(moderate_review_api))
        .route("/api/admin/newsletter", get(newsletter_get_api).post(newsletter_add_api))
        .route("/api/newsletter/subscribe", post(newsletter_subscribe_api))
        .route("/api/newsletter/:id", delete(newsletter_delete_api))
        .route("/api/admin/newsletter/export", get(newsletter_export_api))
}

async fn loyalty_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let docs = state.db.query("users", vec![Filter::eq("email", email.to_string())], Some(1)).await.unwrap_or_default();
    let points = docs.first().and_then(|d| d.data.get("loyalty_points").and_then(|v| v.as_i64())).unwrap_or(0);
    let tier = docs.first().and_then(|d| d.get_str("membership_tier")).unwrap_or("Silver");
    Ok(api_success(json!({ "points": points, "tier": tier })))
}

async fn loyalty_redeem_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?.to_string();
    let pts = body.get("points").and_then(|v| v.as_i64()).unwrap_or(500);
    let docs = state.db.query("users", vec![Filter::eq("email", email.clone())], Some(1)).await.map_err(AppError::internal)?;
    let doc = docs.into_iter().next().ok_or_else(|| AppError::not_found("User account not found"))?;
    let cur = doc.data.get("loyalty_points").and_then(|v| v.as_i64()).unwrap_or(0);
    if cur < pts {
        return Err(AppError::bad_request(format!("Insufficient balance. You currently have {cur} points.")));
    }
    let mut upd = Map::new();
    upd.insert("loyalty_points".into(), json!(cur - pts));
    let _ = state.db.update_doc("users", &doc.id, upd).await;
    Ok(api_success(json!({ "message": format!("Successfully redeemed {pts} points!"), "new_balance": cur - pts })))
}

async fn loyalty_adjust_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/crm/loyalty/adjust").await?;
    let email = body.get("email").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
    let delta = body.get("delta").and_then(|v| v.as_i64()).unwrap_or(0);
    let docs = state.db.query("users", vec![Filter::eq("email", email)], Some(1)).await.map_err(AppError::internal)?;
    let doc = docs.into_iter().next().ok_or_else(|| AppError::not_found("Guest not found"))?;
    let cur = doc.data.get("loyalty_points").and_then(|v| v.as_i64()).unwrap_or(0);
    let new_bal = (cur + delta).max(0);
    let mut upd = Map::new();
    upd.insert("loyalty_points".into(), json!(new_bal));
    let _ = state.db.update_doc("users", &doc.id, upd).await;
    Ok(api_success(json!({ "new_balance": new_bal, "message": "Points adjusted cleanly" })))
}

async fn memberships_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "front_desk"], state.db.as_ref(), "/api/crm/memberships").await?;
    let docs = state.db.query("users", vec![Filter::eq("role", "member")], None).await.unwrap_or_default();
    let out: Vec<Value> = docs.iter().map(crate::auth::sanitize_user_doc).collect();
    Ok(api_success(out))
}

async fn membership_tier_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/crm/memberships/tier").await?;
    let email = body.get("email").and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
    let tier = body.get("tier").and_then(|v| v.as_str()).unwrap_or("Gold");
    let docs = state.db.query("users", vec![Filter::eq("email", email)], Some(1)).await.map_err(AppError::internal)?;
    let doc = docs.into_iter().next().ok_or_else(|| AppError::not_found("Member not found"))?;
    let mut upd = Map::new();
    upd.insert("membership_tier".into(), json!(tier));
    upd.insert("role".into(), json!("member"));
    upd.insert("discount_percent".into(), json!(if tier == "Platinum" { 10.0 } else { 5.0 }));
    let _ = state.db.update_doc("users", &doc.id, upd).await;
    Ok(api_success(json!({ "message": format!("Membership upgraded to {tier}") })))
}

async fn reviews_get_api(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let mut docs = state.db.stream("reviews").await.unwrap_or_default();
    if docs.is_empty() {
        return Ok(api_success(json!([
            {"id": "rev_1", "guest": "Aarav Sharma", "rating": 5, "comment": "Impeccable sea view from the Heritage Suite and phenomenal Kashmiri Kahwa at sunrise.", "status": "approved"},
            {"id": "rev_2", "guest": "Priya Nair", "rating": 4, "comment": "Very quiet property with genuinely attentive staff. Poolside lounge was relaxing.", "status": "approved"},
            {"id": "rev_3", "guest": "Rohan Kapoor", "rating": 5, "comment": "Seamless digital check-in and wonderful Ayurvedic spa afternoon.", "status": "approved"}
        ])));
    }
    docs.sort_by(|a, b| safe_sort_key(b.data.get("created_at")).cmp(&safe_sort_key(a.data.get("created_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn reviews_post_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    let email = require_user(&sess)?;
    let rating = body.get("rating").and_then(|v| v.as_i64()).unwrap_or(5).clamp(1, 5);
    let comment = body.get("comment").and_then(|v| v.as_str()).unwrap_or("").trim();
    if comment.is_empty() {
        return Err(AppError::bad_request("Review comment is required."));
    }
    let mut doc = Map::new();
    doc.insert("guest".into(), json!(sess.user_name.clone().unwrap_or_else(|| email.to_string())));
    doc.insert("user_email".into(), json!(email));
    doc.insert("rating".into(), json!(rating));
    doc.insert("comment".into(), json!(comment));
    doc.insert("status".into(), json!("approved"));
    doc.insert("created_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    let id = state.db.add_doc("reviews", doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": id, "message": "Thank you for sharing your review!" })))
}

async fn moderate_review_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager"], state.db.as_ref(), "/api/reviews/moderate").await?;
    let mut upd = Map::new();
    upd.insert("status".into(), json!(body.get("status").and_then(|v| v.as_str()).unwrap_or("approved")));
    let _ = state.db.update_doc("reviews", &id, upd).await;
    Ok(api_success(json!({ "id": id, "message": "Review status updated" })))
}

async fn newsletter_get_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "super_admin"], state.db.as_ref(), "/api/admin/newsletter").await?;
    let mut docs = state.db.stream("newsletter_subscribers").await.unwrap_or_default();
    docs.sort_by(|a, b| safe_sort_key(b.data.get("subscribed_at")).cmp(&safe_sort_key(a.data.get("subscribed_at"))));
    let out: Vec<Value> = docs.into_iter().map(|d| d.into_value_with_id()).collect();
    Ok(api_success(out))
}

async fn newsletter_add_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "super_admin"], state.db.as_ref(), "/api/admin/newsletter").await?;
    save_subscriber(&state, &body).await
}

async fn newsletter_subscribe_api(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    save_subscriber(&state, &body).await
}

async fn save_subscriber(state: &AppState, body: &Value) -> Result<(StatusCode, Json<Value>), AppError> {
    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if email.is_empty() || !email.contains('@') {
        return Err(AppError::bad_request("Valid email address required."));
    }
    let sub_id = sha256_hex(&email)[..24].to_string();
    let mut doc = Map::new();
    doc.insert("id".into(), json!(sub_id));
    doc.insert("email".into(), json!(email));
    doc.insert("name".into(), json!(body.get("name").and_then(|v| v.as_str()).unwrap_or("")));
    doc.insert("source".into(), json!(body.get("source").and_then(|v| v.as_str()).unwrap_or("website")));
    doc.insert("status".into(), json!("subscribed"));
    doc.insert("subscribed_at".into(), json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    state.db.set_doc("newsletter_subscribers", &sub_id, doc).await.map_err(AppError::internal)?;
    Ok(api_success(json!({ "id": sub_id, "message": "Subscribed successfully!" })))
}

async fn newsletter_delete_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "super_admin"], state.db.as_ref(), "/api/newsletter/delete").await?;
    let _ = state.db.delete_doc("newsletter_subscribers", &id).await;
    Ok(api_success(json!({ "message": "Subscriber removed." })))
}

async fn newsletter_export_api(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let sess = state.session(&headers);
    require_roles(&sess, &["admin", "manager", "super_admin"], state.db.as_ref(), "/api/admin/newsletter/export").await?;
    let docs = state.db.stream("newsletter_subscribers").await.unwrap_or_default();
    let mut csv = String::from("Email,Name,Source,Subscribed At\n");
    for d in docs {
        let cells = [
            d.get_str("email").unwrap_or(""),
            d.get_str("name").unwrap_or(""),
            d.get_str("source").unwrap_or(""),
            d.get_str("subscribed_at").unwrap_or(""),
        ];
        let line = cells
            .iter()
            .map(|c| {
                let safe = if c.starts_with(['=', '+', '-', '@', '\t', '\r']) {
                    format!("'{c}")
                } else {
                    c.to_string()
                };
                format!("\"{}\"", safe.replace('"', "\"\""))
            })
            .collect::<Vec<_>>()
            .join(",");
        csv.push_str(&line);
        csv.push('\n');
    }
    let mut hdrs = HeaderMap::new();
    hdrs.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    hdrs.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment;filename=newsletter_subscribers.csv"),
    );
    Ok((StatusCode::OK, hdrs, csv))
}
