use crate::config::AppConfig;
use crate::db::{DbBackend, Document};
use crate::error::AppError;
use axum::http::{header, HeaderMap, HeaderValue};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use dashmap::DashMap;
use hmac::{Hmac, Mac};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

pub const SESSION_COOKIE_NAME: &str = "nh_session";

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SessionData {
    #[serde(default)]
    pub user_email: Option<String>,
    #[serde(default)]
    pub user_name: Option<String>,
    #[serde(default)]
    pub user_role: Option<String>,
    #[serde(default)]
    pub staff_role: Option<String>,
    #[serde(default)]
    pub room_number: Option<String>,
    #[serde(default)]
    pub user_phone: Option<String>,
    #[serde(default)]
    pub property_id: Option<String>,
    #[serde(default)]
    pub csrf_token: String,
    #[serde(default)]
    pub chat_session_id: Option<String>,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub exp: i64,
}

impl SessionData {
    pub fn ensure_csrf(&mut self) -> String {
        if self.csrf_token.is_empty() {
            self.csrf_token = random_hex(24);
        }
        self.csrf_token.clone()
    }

    pub fn effective_role(&self) -> String {
        self.user_role
            .clone()
            .unwrap_or_else(|| "guest".to_string())
    }

    pub fn has_any_role(&self, allowed: &[&str]) -> bool {
        let ur = self.user_role.as_deref().unwrap_or("");
        let sr = self.staff_role.as_deref().unwrap_or("");
        if allowed.contains(&ur) || (!sr.is_empty() && allowed.contains(&sr)) {
            return true;
        }
        if allowed.contains(&"admin") && ur == "super_admin" {
            return true;
        }
        false
    }
}

pub fn random_hex(bytes_len: usize) -> String {
    let mut bytes = vec![0u8; bytes_len];
    rand::thread_rng().fill(bytes.as_mut_slice());
    hex::encode(bytes)
}

pub fn sign_session(sess: &SessionData, secret: &str) -> String {
    let mut payload = sess.clone();
    if payload.exp == 0 {
        payload.exp = Utc::now().timestamp() + 86400 * 7;
    }
    let json_bytes = serde_json::to_vec(&payload).unwrap_or_default();
    let b64 = URL_SAFE_NO_PAD.encode(&json_bytes);
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key");
    mac.update(b64.as_bytes());
    let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    format!("{b64}.{sig}")
}

pub fn verify_session(cookie_val: &str, secret: &str) -> Option<SessionData> {
    let (b64, sig) = cookie_val.split_once('.')?;
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(b64.as_bytes());
    let expected = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    if expected.as_bytes().ct_eq(sig.as_bytes()).unwrap_u8() != 1 {
        return None;
    }
    let raw = URL_SAFE_NO_PAD.decode(b64).ok()?;
    let data: SessionData = serde_json::from_slice(&raw).ok()?;
    if data.exp > 0 && Utc::now().timestamp() > data.exp {
        return None;
    }
    Some(data)
}

pub fn extract_session(headers: &HeaderMap, secret: &str) -> SessionData {
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(&format!("{SESSION_COOKIE_NAME}=")) {
                if let Some(sess) = verify_session(val.trim(), secret) {
                    return sess;
                }
            }
        }
    }
    let mut fresh = SessionData::default();
    fresh.ensure_csrf();
    fresh
}

pub fn session_set_cookie_header(sess: &SessionData, cfg: &AppConfig) -> HeaderValue {
    let token = sign_session(sess, &cfg.secret_key);
    let mut cookie = format!(
        "{SESSION_COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=604800"
    );
    if cfg.session_cookie_secure {
        cookie.push_str("; Secure");
    }
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

pub fn clear_cookie_header(cfg: &AppConfig) -> HeaderValue {
    let mut cookie = format!(
        "{SESSION_COOKIE_NAME}=deleted; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"
    );
    if cfg.session_cookie_secure {
        cookie.push_str("; Secure");
    }
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

pub fn hash_password(password: &str) -> String {
    bcrypt::hash(password, 10).unwrap_or_default()
}

pub fn verify_password(password: &str, hashed: &str) -> bool {
    if hashed.starts_with("$2b$") || hashed.starts_with("$2a$") || hashed.starts_with("$2y$") {
        bcrypt::verify(password, hashed).unwrap_or(false)
    } else if hashed.starts_with("scrypt:") || hashed.starts_with("pbkdf2:") {
        false
    } else {
        constant_time_eq(password, hashed)
    }
}

pub fn is_valid_password(pw: &str) -> bool {
    pw.chars().count() >= 8
}

pub fn is_valid_staff_password(pw: &str) -> bool {
    pw.chars().count() >= 10
        && pw.chars().any(|c| c.is_ascii_digit())
        && pw.chars().any(|c| !c.is_alphanumeric())
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn get_role_redirect(role: &str) -> &'static str {
    match role {
        "super_admin" | "admin" => "/admin",
        "manager" => "/manager",
        "front_desk" => "/staff/front-desk",
        "kitchen" | "chef" => "/staff/kitchen",
        "housekeeping" => "/staff/housekeeping",
        "laundry" => "/staff/laundry",
        "maintenance" => "/staff/maintenance",
        "concierge" | "bellhop" => "/staff/concierge",
        "security" | "valet" => "/staff/security",
        "accountant" => "/accounts/ledger",
        "waiter" | "cashier" => "/dining/tables",
        "room_service" => "/staff/room-service",
        "spa" => "/wellness/spa",
        "guest" | "user" | "member" => "/dashboard",
        _ => "/dashboard",
    }
}

pub fn require_user(sess: &SessionData) -> Result<&str, AppError> {
    sess.user_email
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::unauthorized("Authentication required."))
}

pub async fn require_roles(
    sess: &SessionData,
    allowed: &[&str],
    db: &dyn DbBackend,
    target: &str,
) -> Result<(), AppError> {
    let email = require_user(sess)?;
    if sess.has_any_role(allowed) {
        return Ok(());
    }
    log_audit_denied(db, email, &sess.effective_role(), target, "Insufficient role privileges").await;
    Err(AppError::forbidden("You do not have permission to perform this action."))
}

pub fn validate_csrf_for_json(sess: &SessionData, headers: &HeaderMap, body: Option<&Value>) -> Result<(), AppError> {
    if sess.user_email.is_none() {
        return Ok(());
    }
    let hdr_tok = headers
        .get("x-csrf-token")
        .or_else(|| headers.get("X-CSRF-Token"))
        .and_then(|v| v.to_str().ok());
    let body_tok = body
        .and_then(|v| v.get("csrf_token"))
        .and_then(|v| v.as_str());
    let token = hdr_tok.or(body_tok).unwrap_or("");
    if token.is_empty() || sess.csrf_token.is_empty() || !constant_time_eq(token, &sess.csrf_token) {
        return Err(AppError::forbidden("Invalid or missing CSRF token."));
    }
    Ok(())
}

pub async fn log_audit_denied(
    db: &dyn DbBackend,
    actor_id: &str,
    actor_role: &str,
    target: &str,
    details: &str,
) {
    let mut entry = Map::new();
    entry.insert(
        "timestamp".into(),
        json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
    );
    entry.insert("actor_id".into(), json!(actor_id));
    entry.insert("actor_role".into(), json!(actor_role));
    entry.insert("action".into(), json!("permission_denied"));
    entry.insert("target".into(), json!(target));
    entry.insert("outcome".into(), json!("denied"));
    entry.insert("details".into(), json!(details));
    let _ = db.add_doc("audit_logs", entry).await;
}

#[derive(Default)]
pub struct RateLimiter {
    login_failures: DashMap<String, Vec<Instant>>,
    otp_requests: DashMap<String, Vec<Instant>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check_login(&self, key: &str) -> Result<(), u64> {
        let now = Instant::now();
        let window = Duration::from_secs(600);
        if let Some(mut entry) = self.login_failures.get_mut(key) {
            entry.retain(|t| now.duration_since(*t) < window);
            if entry.len() >= 5 {
                let oldest = entry[0];
                let left = window.saturating_sub(now.duration_since(oldest)).as_secs();
                return Err(std::cmp::max(1, (left + 59) / 60));
            }
        }
        Ok(())
    }

    pub fn record_failed_login(&self, key: &str) {
        let mut entry = self.login_failures.entry(key.to_string()).or_default();
        entry.push(Instant::now());
    }

    pub fn clear_failed_login(&self, key: &str) {
        self.login_failures.remove(key);
    }

    pub fn check_otp(&self, key: &str) -> Result<(), u64> {
        let now = Instant::now();
        let window = Duration::from_secs(900);
        if let Some(mut entry) = self.otp_requests.get_mut(key) {
            entry.retain(|t| now.duration_since(*t) < window);
            if entry.len() >= 5 {
                let oldest = entry[0];
                let left = window.saturating_sub(now.duration_since(oldest)).as_secs();
                return Err(std::cmp::max(1, (left + 59) / 60));
            }
        }
        Ok(())
    }

    pub fn record_otp(&self, key: &str) {
        let mut entry = self.otp_requests.entry(key.to_string()).or_default();
        entry.push(Instant::now());
    }
}

pub fn sanitize_user_doc(doc: &Document) -> Value {
    let mut v = doc.data.clone();
    v.remove("password");
    v.insert("id".into(), json!(doc.id));
    Value::Object(v)
}
