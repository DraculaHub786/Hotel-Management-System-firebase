use crate::auth::{
    clear_cookie_header, constant_time_eq, get_role_redirect, hash_password, is_valid_password,
    is_valid_staff_password, sanitize_user_doc, session_set_cookie_header, verify_password,
    SessionData,
};
use crate::db::Filter;
use crate::error::{api_error_fields, api_success, AppError};
use crate::state::{AppState, OtpRecord};
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use rand::Rng;
use serde_json::{json, Map, Value};
use tracing::{info, warn};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/auth/session", get(get_session_info))
        .route("/api/auth/login", post(login_api))
        .route("/api/login", post(login_api))
        .route("/api/auth/demo-login", post(demo_login_api))
        .route("/api/demo-login", post(demo_login_api))
        .route("/api/auth/register", post(register_api))
        .route("/api/register", post(register_api))
        .route("/api/auth/google", post(google_auth_api))
        .route("/api/google-auth", post(google_auth_api))
        .route("/api/auth/logout", post(logout_api))
        .route("/api/auth/verify-otp", post(verify_otp_api))
        .route("/api/auth/resend-otp", post(resend_otp_api))
        .route("/api/otp/resend", post(resend_otp_api))
        .route("/api/auth/forgot-password", post(forgot_password_api))
        .route("/api/auth/forgot", post(forgot_password_api))
        .route("/api/auth/reset-password", post(reset_password_api))
        .route("/api/auth/reset", post(reset_password_api))
        .route("/api/invite/:token", get(get_invite_api))
        .route("/api/invite/:token/accept", post(accept_invite_api))
        .route("/api/auth/invite/accept", post(accept_invite_body_api))
}

fn with_cookie(sess: &SessionData, state: &AppState, body: Value) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(header::SET_COOKIE, session_set_cookie_header(sess, &state.config));
    if let Ok(hv) = HeaderValue::from_str(&sess.csrf_token) {
        headers.insert("X-CSRF-Token", hv);
    }
    (StatusCode::OK, headers, Json(body)).into_response()
}

async fn get_session_info(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let mut sess = state.session(&headers);
    let csrf = sess.ensure_csrf();
    let user_val = if let Some(ref email) = sess.user_email {
        match state.db.query("users", vec![Filter::eq("email", email.clone())], Some(1)).await {
            Ok(docs) if !docs.is_empty() => Some(sanitize_user_doc(&docs[0])),
            _ => Some(json!({
                "email": email,
                "name": sess.user_name,
                "role": sess.effective_role(),
                "staff_role": sess.staff_role,
                "property_id": sess.property_id,
            })),
        }
    } else {
        None
    };

    let demo_pw = if state.config.demo_mode {
        Some(state.config.demo_password.clone())
    } else {
        None
    };

    let role = sess.effective_role();
    let body = json!({
        "ok": true,
        "data": {
            "authenticated": sess.user_email.is_some(),
            "user": user_val,
            "role": role,
            "redirect_url": if sess.user_email.is_some() { get_role_redirect(&role) } else { "/" },
            "csrf_token": csrf,
            "read_only": sess.read_only,
            "demo_mode": state.config.demo_mode,
            "demo_password": demo_pw,
            "google_client_id": state.config.google_client_id,
            "support_email": state.config.support_email,
            "support_phone": state.config.support_phone,
        }
    });
    with_cookie(&sess, &state, body)
}

async fn login_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let password = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
    let portal = body
        .get("portal")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if email.is_empty() || password.is_empty() {
        return Err(AppError::bad_request("Email and password are required."));
    }

    if let Err(mins) = state.rate_limiter.check_login(&email) {
        return Err(AppError::too_many_requests(format!(
            "Too many failed login attempts. Try again in {mins} minute(s)."
        )));
    }

    let docs = state
        .db
        .query("users", vec![Filter::eq("email", email.clone())], Some(1))
        .await
        .map_err(AppError::internal)?;

    let Some(user_doc) = docs.into_iter().next() else {
        state.rate_limiter.record_failed_login(&email);
        return Err(AppError::unauthorized("Invalid email or password."));
    };

    let stored_hash = user_doc.get_str("password").unwrap_or("");
    if stored_hash.is_empty() || !verify_password(password, stored_hash) {
        state.rate_limiter.record_failed_login(&email);
        return Err(AppError::unauthorized("Invalid email or password."));
    }

    if user_doc.get_bool("is_active") == Some(false) {
        return Err(AppError::forbidden("This account is disabled. Contact administrator."));
    }

    let role = user_doc.get_str("role").unwrap_or("guest").to_string();
    let staff_role = user_doc.get_str("staff_role").map(str::to_string);
    let is_guest_role = matches!(role.as_str(), "guest" | "user" | "member");

    if portal == "staff" && is_guest_role {
        return Err(AppError::forbidden(
            "Guest accounts must sign in using the Guest Sign In tab.",
        ));
    }
    if portal == "guest" && !is_guest_role {
        return Err(AppError::forbidden(
            "Staff accounts must sign in using the Staff Portal tab.",
        ));
    }

    state.rate_limiter.clear_failed_login(&email);

    let mut sess = state.session(&headers);
    sess.ensure_csrf();
    let name = user_doc
        .get_str("name")
        .or_else(|| user_doc.get_str("username"))
        .unwrap_or(&email)
        .to_string();
    sess.user_email = Some(email.clone());
    sess.user_name = Some(name.clone());
    sess.user_role = Some(role.clone());
    sess.staff_role = staff_role.clone();
    sess.property_id = user_doc
        .get_str("property_id")
        .map(str::to_string)
        .or_else(|| Some("prop_1".to_string()));
    sess.user_phone = user_doc.get_str("phone").map(str::to_string);
    sess.read_only = false;
    sess.exp = Utc::now().timestamp() + 86400 * 7;

    let redirect_url = get_role_redirect(&role);
    let payload = json!({
        "ok": true,
        "data": {
            "user": sanitize_user_doc(&user_doc),
            "role": role,
            "staff_role": staff_role,
            "read_only": false,
            "redirect": redirect_url,
            "redirect_url": redirect_url,
            "csrf_token": sess.csrf_token,
            "message": format!("Welcome back, {name}!")
        }
    });
    Ok(with_cookie(&sess, &state, payload))
}

/// Signs into an isolated, strictly read-only fake-data sandbox session.
/// Works safely even when production Firebase is enabled (`DEMO_MODE=false`),
/// because the session can never read real DB records or execute any mutations.
async fn demo_login_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let portal = body
        .get("portal")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let default_email = if portal == "staff" {
        "frontdesk@nur-e-haya.com"
    } else {
        "user@nur-e-haya.com"
    };
    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_email)
        .to_ascii_lowercase();

    let docs = state
        .demo_sandbox
        .query("users", vec![Filter::eq("email", email.clone())], Some(1))
        .await
        .map_err(AppError::internal)?;

    let Some(user_doc) = docs.into_iter().next() else {
        return Err(AppError::bad_request("Unknown demo preview account."));
    };

    let role = user_doc.get_str("role").unwrap_or("guest").to_string();
    let staff_role = user_doc.get_str("staff_role").map(str::to_string);
    let mut sess = state.session(&headers);
    sess.ensure_csrf();
    let name = user_doc
        .get_str("name")
        .or_else(|| user_doc.get_str("username"))
        .unwrap_or(&email)
        .to_string();
    sess.user_email = Some(email.clone());
    sess.user_name = Some(name.clone());
    sess.user_role = Some(role.clone());
    sess.staff_role = staff_role.clone();
    sess.property_id = Some("prop_1".to_string());
    sess.user_phone = user_doc.get_str("phone").map(str::to_string);
    sess.read_only = true;
    sess.exp = Utc::now().timestamp() + 86400 * 7;

    let redirect_url = get_role_redirect(&role);
    let payload = json!({
        "ok": true,
        "data": {
            "user": sanitize_user_doc(&user_doc),
            "role": role,
            "staff_role": staff_role,
            "read_only": true,
            "redirect": redirect_url,
            "redirect_url": redirect_url,
            "csrf_token": sess.csrf_token,
            "message": format!("Entered read-only demo view as {name} (no edits allowed).")
        }
    });
    Ok(with_cookie(&sess, &state, payload))
}

async fn register_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let password = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
    let name = body
        .get("name")
        .or_else(|| body.get("username"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let phone = body
        .get("phone")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let mut errs = Map::new();
    if email.is_empty() || !email.contains('@') {
        errs.insert("email".into(), json!("Valid email address is required."));
    }
    if !is_valid_password(password) {
        errs.insert("password".into(), json!("Password must be at least 8 characters."));
    }
    if !errs.is_empty() {
        return Ok(api_error_fields(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Please fix validation errors.",
            errs,
        )
        .into_response());
    }

    let existing = state
        .db
        .query("users", vec![Filter::eq("email", email.clone())], Some(1))
        .await
        .map_err(AppError::internal)?;
    if !existing.is_empty() {
        return Err(AppError {
            status: StatusCode::CONFLICT,
            message: "An account with this email already exists.".into(),
            errors: None,
        });
    }

    let display_name = if name.is_empty() {
        email.split('@').next().unwrap_or("Guest").to_string()
    } else {
        name
    };
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let mut user_map = Map::new();
    user_map.insert("email".into(), json!(email));
    user_map.insert("name".into(), json!(display_name));
    user_map.insert("username".into(), json!(display_name));
    user_map.insert("password".into(), json!(hash_password(password)));
    user_map.insert("phone".into(), json!(phone));
    user_map.insert("role".into(), json!("guest"));
    user_map.insert("staff_role".into(), Value::Null);
    user_map.insert("property_id".into(), json!("prop_1"));
    user_map.insert("is_active".into(), json!(true));
    user_map.insert("google_auth".into(), json!(false));
    user_map.insert("loyalty_points".into(), json!(50));
    user_map.insert("discount_percent".into(), json!(0.0));
    user_map.insert("created_at".into(), json!(now));

    let uid = state
        .db
        .add_doc("users", user_map.clone())
        .await
        .map_err(AppError::internal)?;

    let mut sess = state.session(&headers);
    sess.ensure_csrf();
    sess.user_email = Some(email.clone());
    sess.user_name = Some(display_name.clone());
    sess.user_role = Some("guest".to_string());
    sess.staff_role = None;
    sess.property_id = Some("prop_1".to_string());
    sess.user_phone = Some(phone);
    sess.exp = Utc::now().timestamp() + 86400 * 7;

    user_map.remove("password");
    user_map.insert("id".into(), json!(uid));

    let payload = json!({
        "ok": true,
        "data": {
            "user": Value::Object(user_map),
            "role": "guest",
            "redirect": "/dashboard",
            "redirect_url": "/dashboard",
            "csrf_token": sess.csrf_token,
            "message": "Welcome to Nur-e-Haya! Your account has been created."
        }
    });
    Ok(with_cookie(&sess, &state, payload))
}

async fn google_auth_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let token = body
        .get("id_token")
        .or_else(|| body.get("credential"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if token.is_empty() {
        return Err(AppError::bad_request("Google ID token is required."));
    }
    if state.config.google_client_id.is_empty() {
        return Err(AppError::service_unavailable(
            "Google Sign-In is not configured on this server.",
        ));
    }

    let url = format!(
        "https://oauth2.googleapis.com/tokeninfo?id_token={}",
        urlencoding::encode(token)
    );
    let resp = state
        .http
        .get(&url)
        .send()
        .await
        .map_err(|_| AppError::unauthorized("Unable to verify Google token."))?;
    if !resp.status().is_success() {
        return Err(AppError::unauthorized("Invalid Google ID token."));
    }
    let info: Value = resp
        .json()
        .await
        .map_err(|_| AppError::unauthorized("Invalid Google token response."))?;

    let aud = info.get("aud").and_then(|v| v.as_str()).unwrap_or("");
    if aud != state.config.google_client_id {
        return Err(AppError::unauthorized("Token audience mismatch."));
    }

    let email = info
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if email.is_empty() {
        return Err(AppError::unauthorized("Email missing in Google token."));
    }
    let name = info
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Guest")
        .to_string();

    let docs = state
        .db
        .query("users", vec![Filter::eq("email", email.clone())], Some(1))
        .await
        .map_err(AppError::internal)?;

    let user_doc = if let Some(d) = docs.into_iter().next() {
        d
    } else {
        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let mut u = Map::new();
        u.insert("email".into(), json!(email));
        u.insert("name".into(), json!(name));
        u.insert("username".into(), json!(name));
        u.insert("role".into(), json!("guest"));
        u.insert("staff_role".into(), Value::Null);
        u.insert("property_id".into(), json!("prop_1"));
        u.insert("google_auth".into(), json!(true));
        u.insert("is_active".into(), json!(true));
        u.insert("created_at".into(), json!(now));
        let id = state.db.add_doc("users", u.clone()).await.map_err(AppError::internal)?;
        crate::db::Document { id, data: u }
    };

    let role = user_doc.get_str("role").unwrap_or("guest").to_string();
    let mut sess = state.session(&headers);
    sess.ensure_csrf();
    sess.user_email = Some(email);
    sess.user_name = Some(user_doc.get_str("name").unwrap_or(&name).to_string());
    sess.user_role = Some(role.clone());
    sess.staff_role = user_doc.get_str("staff_role").map(str::to_string);
    sess.exp = Utc::now().timestamp() + 86400 * 7;

    let redirect_url = get_role_redirect(&role);
    let payload = json!({
        "ok": true,
        "data": {
            "user": sanitize_user_doc(&user_doc),
            "role": role,
            "redirect_url": redirect_url,
            "csrf_token": sess.csrf_token
        }
    });
    Ok(with_cookie(&sess, &state, payload))
}

async fn logout_api(State(state): State<AppState>) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(header::SET_COOKIE, clear_cookie_header(&state.config));
    (
        StatusCode::OK,
        headers,
        Json(json!({ "ok": true, "data": { "message": "Signed out cleanly." } })),
    )
        .into_response()
}

async fn verify_otp_api(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let code = body
        .get("otp")
        .or_else(|| body.get("code"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let txn_id = body
        .get("txn_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    if !txn_id.is_empty() {
        if code.is_empty() {
            let mut errs = Map::new();
            errs.insert("otp".into(), json!("OTP code is required."));
            return Ok(api_error_fields(StatusCode::BAD_REQUEST, "Verification code required.", errs).into_response());
        }

        let mut tdoc = state.db.get_doc("transactions", &txn_id).await.map_err(AppError::internal)?;
        if tdoc.is_none() {
            tdoc = state
                .db
                .query("transactions", vec![Filter::eq("transaction_id", txn_id.clone())], Some(1))
                .await
                .map_err(AppError::internal)?
                .into_iter()
                .next();
        }

        let expected_otp = tdoc
            .as_ref()
            .and_then(|d| d.get_str("otp"))
            .map(str::trim)
            .unwrap_or("");
        let demo_valid = state.config.demo_mode && constant_time_eq(&code, "482913");
        let match_expected = !expected_otp.is_empty() && constant_time_eq(&code, expected_otp);

        if !demo_valid && !match_expected {
            warn!("Payment OTP verification failed for txn={txn_id}");
            let mut errs = Map::new();
            errs.insert("otp".into(), json!("Incorrect verification code."));
            return Ok(api_error_fields(StatusCode::BAD_REQUEST, "Incorrect verification code.", errs).into_response());
        }

        let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let mut booking_id = "bk_5521".to_string();
        let mut conf_code = format!(
            "HTL-{}",
            txn_id.chars().rev().take(6).collect::<String>().chars().rev().collect::<String>().to_ascii_uppercase()
        );

        if let Some(doc) = tdoc {
            let mut upd = Map::new();
            upd.insert("phone_verified".into(), json!(true));
            upd.insert("verified_at".into(), json!(now));
            let _ = state.db.update_doc("transactions", &doc.id, upd).await;

            if let Some(bid) = doc.get_str("booking_id").or_else(|| doc.get_str("reference_no")) {
                booking_id = bid.to_string();
                let mut bdoc = state.db.get_doc("bookings", &booking_id).await.ok().flatten();
                if bdoc.is_none() {
                    bdoc = state
                        .db
                        .query("bookings", vec![Filter::eq("booking_no", booking_id.clone())], Some(1))
                        .await
                        .ok()
                        .and_then(|mut v| v.pop());
                }
                if let Some(bd) = bdoc {
                    let mut bupd = Map::new();
                    bupd.insert("phone_verified".into(), json!(true));
                    let _ = state.db.update_doc("bookings", &bd.id, bupd).await;
                    if let Some(bno) = bd.get_str("booking_no") {
                        conf_code = bno.to_string();
                    }
                    booking_id = bd.id;
                }
            }
        }

        return Ok(api_success(json!({
            "booking_id": booking_id,
            "confirmation_code": conf_code,
            "next_url": format!("/pay/{txn_id}"),
            "receipt_url": format!("/api/receipt/{txn_id}"),
            "message": "Phone number verified successfully! Proceed to QR payment."
        }))
        .into_response());
    }

    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let purpose = body
        .get("purpose")
        .and_then(|v| v.as_str())
        .unwrap_or("register");
    if email.is_empty() || code.is_empty() {
        return Err(AppError::bad_request("Email and OTP code are required."));
    }

    let key = format!("{email}:{purpose}");
    if let Some(mut entry) = state.otp_store.get_mut(&key) {
        if Utc::now().timestamp() > entry.expires_at {
            return Err(AppError::bad_request("OTP has expired."));
        }
        if !constant_time_eq(&entry.code, &code) {
            return Err(AppError::bad_request("Invalid OTP code."));
        }
        entry.verified = true;
        return Ok(api_success(json!({ "message": "OTP verified successfully." })).into_response());
    }
    Err(AppError::bad_request("Invalid or expired OTP."))
}

async fn resend_otp_api(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let txn_id = body.get("txn_id").and_then(|v| v.as_str()).unwrap_or("").trim();
    if !txn_id.is_empty() {
        let otp = format!("{:06}", rand::thread_rng().gen_range(100000..=999999));
        if let Ok(Some(doc)) = state.db.get_doc("transactions", txn_id).await {
            let mut upd = Map::new();
            upd.insert("otp".into(), json!(otp));
            let _ = state.db.update_doc("transactions", &doc.id, upd).await;
        }
        let mut payload = json!({ "message": "New verification code generated." });
        if state.config.demo_mode && state.config.env_name != "production" {
            payload["dev_otp"] = json!(otp);
        }
        return Ok(api_success(payload).into_response());
    }

    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let purpose = body.get("purpose").and_then(|v| v.as_str()).unwrap_or("register");
    if email.is_empty() {
        return Err(AppError::bad_request("Email is required."));
    }
    if let Err(m) = state.rate_limiter.check_otp(&email) {
        return Err(AppError::too_many_requests(format!("Wait {m} minute(s) before requesting another code.")));
    }
    state.rate_limiter.record_otp(&email);
    let otp = format!("{:06}", rand::thread_rng().gen_range(100000..=999999));
    state.otp_store.insert(
        format!("{email}:{purpose}"),
        OtpRecord {
            code: otp.clone(),
            purpose: purpose.to_string(),
            expires_at: Utc::now().timestamp() + 600,
            verified: false,
        },
    );
    let mut payload = json!({ "message": "Verification code sent." });
    if state.config.demo_mode && state.config.env_name != "production" {
        payload["dev_otp"] = json!(otp);
    }
    Ok(api_success(payload).into_response())
}

async fn forgot_password_api(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if email.is_empty() {
        return Err(AppError::bad_request("Email is required."));
    }
    if let Err(mins) = state.rate_limiter.check_otp(&email) {
        return Err(AppError::too_many_requests(format!(
            "Too many password reset requests. Please wait {mins} minute(s)."
        )));
    }
    state.rate_limiter.record_otp(&email);

    let code = format!("{:06}", rand::thread_rng().gen_range(100000..=999999));
    state.otp_store.insert(
        format!("{email}:reset"),
        OtpRecord {
            code: code.clone(),
            purpose: "reset".into(),
            expires_at: Utc::now().timestamp() + 900,
            verified: false,
        },
    );

    info!("Generated password reset OTP for {email}");
    let mut resp = json!({ "message": "Password reset code sent to your email." });
    if state.config.demo_mode && state.config.env_name != "production" {
        resp["dev_otp"] = json!(code);
    }
    Ok(api_success(resp).into_response())
}

async fn reset_password_api(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let otp = body
        .get("otp")
        .or_else(|| body.get("token"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let new_password = body
        .get("new_password")
        .or_else(|| body.get("password"))
        .and_then(|v| v.as_str())
        .unwrap_or("");

    if email.is_empty() || otp.is_empty() || new_password.is_empty() {
        return Err(AppError::bad_request(
            "Email, reset code, and new password are required.",
        ));
    }
    if !is_valid_password(new_password) {
        return Ok(api_error_fields(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Password must be at least 8 characters long.",
            Map::new(),
        )
        .into_response());
    }

    let key = format!("{email}:reset");
    let valid = state
        .otp_store
        .get(&key)
        .map(|rec| rec.purpose == "reset" && Utc::now().timestamp() <= rec.expires_at && constant_time_eq(&rec.code, otp))
        .unwrap_or(false);
    if !valid {
        return Err(AppError::bad_request("Invalid or expired reset code."));
    }
    state.otp_store.remove(&key);

    let docs = state
        .db
        .query("users", vec![Filter::eq("email", email.clone())], Some(1))
        .await
        .map_err(AppError::internal)?;
    let Some(user_doc) = docs.into_iter().next() else {
        return Err(AppError::not_found("User not found."));
    };
    let mut upd = Map::new();
    upd.insert("password".into(), json!(hash_password(new_password)));
    state
        .db
        .update_doc("users", &user_doc.id, upd)
        .await
        .map_err(AppError::internal)?;

    Ok(api_success(json!({
        "message": "Password reset successfully! You may now sign in."
    }))
    .into_response())
}

async fn get_invite_api(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    let doc = state
        .db
        .get_doc("staff_invites", &token)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Invitation token not found."))?;
    if doc.get_bool("used") == Some(true) {
        return Err(AppError::bad_request("This invitation token has already been used."));
    }
    Ok(api_success(json!({
        "token": token,
        "email": doc.get_str("email").unwrap_or(""),
        "name": doc.get_str("name").unwrap_or(""),
        "role": doc.get_str("role").unwrap_or("staff"),
        "department_id": doc.get_str("department_id").unwrap_or(""),
        "expires_at": doc.get_str("expires_at").unwrap_or(""),
    }))
    .into_response())
}

async fn accept_invite_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(token): Path<String>,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    accept_invite_impl(state, headers, Some(token), body).await
}

async fn accept_invite_body_api(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    accept_invite_impl(state, headers, None, body).await
}

async fn accept_invite_impl(
    state: AppState,
    headers: HeaderMap,
    path_token: Option<String>,
    body: Value,
) -> Result<Response, AppError> {
    let token = path_token
        .unwrap_or_else(|| body.get("token").and_then(|v| v.as_str()).unwrap_or("").to_string())
        .trim()
        .to_string();
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let password = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
    let confirm = body.get("confirm_password").and_then(|v| v.as_str()).unwrap_or("");

    if token.is_empty() || name.is_empty() || password.is_empty() {
        return Err(AppError::bad_request("Token, name, and password are required."));
    }
    if !confirm.is_empty() && password != confirm {
        let mut errs = Map::new();
        errs.insert("confirm_password".into(), json!("Passwords do not match."));
        return Err(AppError::unprocessable("Password mismatch.", errs));
    }
    if !is_valid_staff_password(password) {
        let mut errs = Map::new();
        errs.insert("password".into(), json!("Password must be at least 10 characters and contain at least 1 number and 1 special symbol."));
        return Err(AppError::unprocessable("Password does not meet staff security requirements.", errs));
    }

    let doc = state
        .db
        .get_doc("staff_invites", &token)
        .await
        .map_err(AppError::internal)?
        .ok_or_else(|| AppError::not_found("Invalid invitation token."))?;

    if doc.get_bool("used") == Some(true) {
        return Err(AppError::bad_request("This invitation token has already been used."));
    }
    if let Some(exp_s) = doc.get_str("expires_at") {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(exp_s) {
            if Utc::now() > dt {
                return Err(AppError::bad_request("This invitation link has expired — ask your admin to resend it."));
            }
        }
    }

    let email = doc.get_str("email").unwrap_or("").trim().to_ascii_lowercase();
    let role = doc.get_str("role").unwrap_or("housekeeping").to_string();
    let dept_id = doc
        .get_str("department_id")
        .map(str::to_string)
        .unwrap_or_else(|| format!("dept_{role}"));
    let prop_id = doc
        .get_str("property_id")
        .map(str::to_string)
        .unwrap_or_else(|| "prop_1".to_string());
    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    let mut user_payload = Map::new();
    user_payload.insert("email".into(), json!(email));
    user_payload.insert("name".into(), json!(name));
    user_payload.insert("username".into(), json!(name));
    user_payload.insert("password".into(), json!(hash_password(password)));
    user_payload.insert("role".into(), json!(role));
    user_payload.insert("staff_role".into(), json!(doc.get_str("staff_role").unwrap_or(&role)));
    user_payload.insert("department_id".into(), json!(dept_id));
    user_payload.insert("property_id".into(), json!(prop_id));
    user_payload.insert("is_active".into(), json!(true));
    user_payload.insert("created_at".into(), json!(now));

    state
        .db
        .set_doc("users", &email, user_payload)
        .await
        .map_err(AppError::internal)?;

    let mut inv_upd = Map::new();
    inv_upd.insert("used".into(), json!(true));
    inv_upd.insert("accepted_at".into(), json!(now));
    let _ = state.db.update_doc("staff_invites", &token, inv_upd).await;

    let mut sess = state.session(&headers);
    sess.ensure_csrf();
    sess.user_email = Some(email.clone());
    sess.user_name = Some(name);
    sess.user_role = Some(role.clone());
    sess.staff_role = Some(role.clone());
    sess.property_id = Some(prop_id);
    sess.exp = Utc::now().timestamp() + 86400 * 7;

    let redirect_url = get_role_redirect(&role);
    let payload = json!({
        "ok": true,
        "data": {
            "user": {
                "uid": email,
                "role": role,
                "department_id": dept_id,
            },
            "role": role,
            "redirect": redirect_url,
            "redirect_url": redirect_url,
            "csrf_token": sess.csrf_token,
            "message": "Staff account activated successfully!"
        }
    });
    Ok(with_cookie(&sess, &state, payload))
}
