use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use nur_e_haya_backend::config::AppConfig;
use nur_e_haya_backend::db::memory::MemoryDb;
use nur_e_haya_backend::db::DbBackend;
use nur_e_haya_backend::routes::build_router;
use nur_e_haya_backend::state::AppState;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

fn test_config(demo_mode: bool) -> AppConfig {
    AppConfig {
        env_name: "testing".into(),
        secret_key: "test-secret-key-for-hmac-signing".into(),
        host: "127.0.0.1".into(),
        port: 5000,
        demo_mode,
        demo_password: "Hotel@123".into(),
        firebase_credentials_json: None,
        firebase_credentials_base64: None,
        firebase_credentials_path: "__nonexistent_test__.json".into(),
        allowed_origins: vec!["http://localhost:5000".into()],
        google_client_id: String::new(),
        upi_payee_vpa: if demo_mode { String::new() } else { String::new() },
        upi_payee_name: "Nur-e-Haya".into(),
        support_email: "support@nur-e-haya.com".into(),
        support_phone: "+91 80105 72845".into(),
        bootstrap_admin_email: None,
        bootstrap_admin_password: None,
        static_dir: "__nonexistent_static__".into(),
        frontend_dist_dir: "__nonexistent_dist__".into(),
        session_cookie_secure: false,
    }
}

async fn make_app(demo_mode: bool, csrf_bypass: bool) -> (axum::Router, AppState) {
    let db = Arc::new(MemoryDb::new());
    let state = AppState::init_with_db(test_config(demo_mode), db, csrf_bypass)
        .await
        .expect("Failed to initialize test state");
    let app = build_router(state.clone());
    (app, state)
}

async fn read_json(resp: axum::response::Response) -> (StatusCode, Vec<String>, Value) {
    let status = resp.status();
    let cookies: Vec<String> = resp
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_string))
        .collect();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }));
    (status, cookies, val)
}

fn cookie_header_from(set_cookies: &[String]) -> String {
    set_cookies
        .iter()
        .filter_map(|c| c.split(';').next())
        .collect::<Vec<_>>()
        .join("; ")
}

async fn login_as(app: &axum::Router, email: &str, password: &str) -> (String, String, StatusCode, Value) {
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "email": email, "password": password }).to_string()))
        .unwrap();
    let (status, cookies, body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    let cookie = cookie_header_from(&cookies);
    let csrf = body
        .get("data")
        .and_then(|d| d.get("csrf_token"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    (cookie, csrf, status, body)
}

#[tokio::test]
async fn health_and_seed_check() {
    let (app, state) = make_app(true, false).await;
    let req = Request::builder().uri("/api/health").body(Body::empty()).unwrap();
    let (status, _, body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["status"], "healthy");

    let rooms = state.db.stream("rooms").await.unwrap();
    let menu = state.db.stream("menu_items").await.unwrap();
    let users = state.db.stream("users").await.unwrap();
    assert!(rooms.len() >= 30, "expected >=30 seeded rooms, got {}", rooms.len());
    assert!(menu.len() >= 150, "expected >=150 seeded menu items, got {}", menu.len());
    assert_eq!(users.len(), 21);

    // Pre-seeded demo invite token is available in Demo Mode
    let req = Request::builder().uri("/api/invite/inv_demo_hsk_123").body(Body::empty()).unwrap();
    let (status, _, inv_body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(inv_body["data"]["role"], "housekeeping");
}

#[tokio::test]
async fn csrf_and_rbac_enforcement() {
    let (app, state) = make_app(true, false).await;

    // 1. Unauthenticated access to protected API returns 401
    let req = Request::builder().uri("/api/user/bookings").body(Body::empty()).unwrap();
    let (status, _, _) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 2. Guest login + CSRF enforcement
    let (guest_cookie, guest_csrf, st, _) = login_as(&app, "user@nur-e-haya.com", "Hotel@123").await;
    assert_eq!(st, StatusCode::OK);
    assert!(!guest_csrf.is_empty());

    // Missing CSRF token on state-changing POST -> 403
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/concierge/requests")
        .header(header::COOKIE, &guest_cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "request_type": "Extra Pillows" }).to_string()))
        .unwrap();
    let (status, _, body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body["message"].as_str().unwrap().contains("CSRF"));

    // Valid CSRF token -> 200
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/concierge/requests")
        .header(header::COOKIE, &guest_cookie)
        .header("X-CSRF-Token", &guest_csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "request_type": "Extra Pillows", "room_number": "101" }).to_string()))
        .unwrap();
    let (status, _, _) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);

    // Guest attempting admin room write -> 403 + writes audit_log
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/admin/rooms")
        .header(header::COOKIE, &guest_cookie)
        .header("X-CSRF-Token", &guest_csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "number": "999", "price": 1 }).to_string()))
        .unwrap();
    let (status, _, _) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let audits = state.db.stream("audit_logs").await.unwrap();
    assert!(audits.iter().any(|a| a.get_str("action") == Some("permission_denied")));

    // Portal enforcement: guest cannot log into staff portal
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "email": "user@nur-e-haya.com", "password": "Hotel@123", "portal": "staff" }).to_string()))
        .unwrap();
    let (status, _, _) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn server_pricing_checkout_and_room_automation() {
    let (app, state) = make_app(true, true).await;

    // Member login for 5% discount pricing check
    let (member_cookie, _, st, _) = login_as(&app, "member@nur-e-haya.com", "Hotel@123").await;
    assert_eq!(st, StatusCode::OK);

    // Tampered client price should be completely ignored; server uses catalog price
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/cart/checkout")
        .header(header::COOKIE, &member_cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({
            "items": [{ "type": "room", "id": "room_101", "nights": 2, "qty": 1, "unit_price": 1.0 }],
            "payment_method": "upi"
        }).to_string()))
        .unwrap();
    let (status, _, body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    let total = body["data"]["total"].as_f64().unwrap();
    assert!(total > 4000.0, "expected server catalog rate with GST, got {total}");
    assert!(body["data"]["order_summary"]["discount"].as_f64().unwrap() > 0.0);

    let booking_id = body["data"]["booking_id"].as_str().unwrap().to_string();

    // Front desk checkout triggers cleaning room state + housekeeping task
    let (fd_cookie, _, _, _) = login_as(&app, "frontdesk@nur-e-haya.com", "Hotel@123").await;
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/front-desk/checkout")
        .header(header::COOKIE, &fd_cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "booking_id": booking_id, "room_number": "101" }).to_string()))
        .unwrap();
    let (status, _, co_body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(co_body["data"]["room_status"], "cleaning");
    let hk_id = co_body["data"]["housekeeping_task_id"].as_str().unwrap().to_string();

    // Housekeeping reports issue -> blocks room in maintenance
    let (hk_cookie, _, _, _) = login_as(&app, "cleaning@nur-e-haya.com", "Hotel@123").await;
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/housekeeping/tasks/{hk_id}/report-issue"))
        .header(header::COOKIE, &hk_cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "issue_type": "Plumbing", "description": "Leaky tap" }).to_string()))
        .unwrap();
    let (status, _, iss_body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(iss_body["data"]["room_blocked"], true);
    let ticket_id = iss_body["data"]["maintenance_ticket_id"].as_str().unwrap().to_string();

    // Maintenance resolve without note -> 400; with note -> 200 & room available
    let (mt_cookie, _, _, _) = login_as(&app, "maintenance@nur-e-haya.com", "Hotel@123").await;
    let req = Request::builder()
        .method(Method::PATCH)
        .uri(format!("/api/maintenance/tickets/{ticket_id}"))
        .header(header::COOKIE, &mt_cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "status": "resolved", "resolution_note": "" }).to_string()))
        .unwrap();
    let (status, _, _) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let req = Request::builder()
        .method(Method::PATCH)
        .uri(format!("/api/maintenance/tickets/{ticket_id}"))
        .header(header::COOKIE, &mt_cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "status": "resolved", "resolution_note": "Replaced washer" }).to_string()))
        .unwrap();
    let (status, _, res_body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(res_body["data"]["room_unblocked"], true);
    let rm = state.db.get_doc("rooms", "room_101").await.unwrap().unwrap();
    assert_eq!(rm.get_str("status"), Some("available"));
}

#[tokio::test]
async fn payment_hardening_outside_demo_mode_and_chatbot() {
    // Seed a non-demo user into MemoryDb
    let db = Arc::new(MemoryDb::new());
    let mut cfg = test_config(false);
    cfg.upi_payee_vpa = String::new();
    let state = AppState::init_with_db(cfg, db.clone(), true).await.unwrap();

    let mut guest = serde_json::Map::new();
    guest.insert("email".into(), json!("realguest@example.com"));
    guest.insert("name".into(), json!("Real Guest"));
    guest.insert("password".into(), json!(nur_e_haya_backend::auth::hash_password("StrongPass1!")));
    guest.insert("role".into(), json!("guest"));
    guest.insert("is_active".into(), json!(true));
    db.set_doc("users", "realguest@example.com", guest).await.unwrap();

    let app = build_router(state.clone());
    let (cookie, _, st, _) = login_as(&app, "realguest@example.com", "StrongPass1!").await;
    assert_eq!(st, StatusCode::OK);

    // Without UPI_PAYEE_VPA in non-demo mode -> 503
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/payment/create-qr")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "txn_id": "t_1", "amount": 500 }).to_string()))
        .unwrap();
    let (status, _, _) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

    // Guest cannot simulate payment outside demo mode -> 403
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/transactions/t_1/simulate-pay")
        .header(header::COOKIE, &cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({}).to_string()))
        .unwrap();
    let (status, _, _) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Chatbot responds cleanly across KB, typos, casual greetings, catalog lookup, and identity (without asterisks)
    for (msg, expected_substr) in [
        ("Yo", "Nur-e-Haya"),
        ("What time is check in?", "2:00 PM"),
        ("Tell me about room rates", "2,500"),
        ("chekin timing", "2:00 PM"),
        ("Who are you?", "Nur-e-Haya Digital Concierge"),
        ("Tell me about Galouti Kebab", "Galouti"),
        ("Tell me about Abhyanga massage", "Abhyanga"),
    ] {
        let req = Request::builder()
            .method(Method::POST)
            .uri("/api/chatbot")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "message": msg }).to_string()))
            .unwrap();
        let (status, _, body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["success"], true);
        let reply = body["response"].as_str().unwrap_or("");
        assert!(
            !reply.contains('*'),
            "Unexpected markdown asterisk in reply for '{msg}': {reply}"
        );
        assert!(
            reply.contains(expected_substr),
            "Expected '{expected_substr}' in reply for '{msg}', got: {reply}"
        );
        assert_eq!(body["suggest_transfer"], false);
    }

    // Read-only demo login works even when DEMO_MODE=false: reads fake sandbox data, rejects writes with 403
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/auth/demo-login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "email": "admin@nur-e-haya.com", "portal": "staff" }).to_string()))
        .unwrap();
    let (status, demo_cookies, demo_body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(demo_body["data"]["read_only"], true);
    let demo_cookie = cookie_header_from(&demo_cookies);
    let demo_csrf = demo_body["data"]["csrf_token"].as_str().unwrap().to_string();

    // Reads fake seeded admin metrics cleanly
    let req = Request::builder()
        .uri("/api/admin/dashboard")
        .header(header::COOKIE, &demo_cookie)
        .body(Body::empty())
        .unwrap();
    let (status, _, adm_body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert!(adm_body["data"]["total_rooms"].as_u64().unwrap_or(0) >= 30);

    // Any write mutation is rejected with 403 Forbidden
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/admin/rooms")
        .header(header::COOKIE, &demo_cookie)
        .header("X-CSRF-Token", &demo_csrf)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "number": "999", "price": 5000 }).to_string()))
        .unwrap();
    let (status, _, mut_body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(mut_body["message"].as_str().unwrap_or("").contains("read-only"));

    // Real primary DB stays untouched
    assert!(state.db.get_doc("rooms", "room_999").await.unwrap().is_none());

    // Unknown API returns structured 404 JSON
    let req = Request::builder().uri("/api/unknown-route").body(Body::empty()).unwrap();
    let (status, _, body) = read_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["ok"], false);
}
