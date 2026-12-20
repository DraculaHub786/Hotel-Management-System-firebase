use super::{DbBackend, Filter};
use crate::auth::{hash_password, is_valid_staff_password};
use crate::config::AppConfig;
use chrono::Utc;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use tracing::{error, info, warn};

pub const MENU_JSON: &str = include_str!("../../data/menu_items.json");
pub const ROOMS_JSON: &str = include_str!("../../data/rooms.json");
pub const TABLES_JSON: &str = include_str!("../../data/tables.json");
pub const FACILITIES_JSON: &str = include_str!("../../data/facilities.json");
pub const CHATBOT_KB_JSON: &str = include_str!("../../data/chatbot_kb.json");

#[derive(Clone, Debug)]
pub struct CatalogData {
    pub menu_items: Vec<Value>,
    pub rooms: Vec<Value>,
    pub tables: Vec<Value>,
    pub facility_sections: Vec<Value>,
    pub facilities_catalog: HashMap<String, Value>,
    pub seeder_facilities: Vec<Value>,
}

impl CatalogData {
    pub fn load() -> Self {
        let menu_items: Vec<Value> = serde_json::from_str(MENU_JSON).unwrap_or_default();
        let rooms: Vec<Value> = serde_json::from_str(ROOMS_JSON).unwrap_or_default();
        let tables: Vec<Value> = serde_json::from_str(TABLES_JSON).unwrap_or_default();
        let fac_val: Value = serde_json::from_str(FACILITIES_JSON).unwrap_or_else(|_| json!({}));
        let facility_sections = fac_val
            .get("sections")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let facilities_catalog = fac_val
            .get("facilities")
            .and_then(|v| v.as_object())
            .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        let seeder_facilities = fac_val
            .get("seeder_facilities")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        Self {
            menu_items,
            rooms,
            tables,
            facility_sections,
            facilities_catalog,
            seeder_facilities,
        }
    }
}

pub async fn seed_demo_data(db: &dyn DbBackend, cfg: &AppConfig, catalog: &CatalogData) {
    if !cfg.demo_mode || !db.is_memory() {
        return;
    }
    seed_demo_records(db, &cfg.demo_password, catalog).await;
}

/// Seeds isolated in-memory collections with synthetic demo records for both Demo Mode
/// and read-only preview sessions. Strictly refuses non-memory backends.
pub async fn seed_demo_records(db: &dyn DbBackend, demo_password: &str, catalog: &CatalogData) {
    if !db.is_memory() {
        return;
    }

    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    // 1. Rooms
    for item in &catalog.rooms {
        if let Some(mut map) = item.as_object().cloned() {
            let num = map
                .get("number")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .or_else(|| map.get("number").and_then(|v| v.as_i64()).map(|n| n.to_string()))
                .unwrap_or_else(|| "101".to_string());
            let doc_id = map
                .get("id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("room_{num}"));
            let price = map
                .get("price")
                .and_then(|v| v.as_f64())
                .or_else(|| map.get("price_per_night").and_then(|v| v.as_f64()))
                .unwrap_or(3500.0);
            map.entry("id".to_string()).or_insert_with(|| json!(doc_id));
            map.entry("price".to_string()).or_insert_with(|| json!(price));
            map.entry("price_per_night".to_string()).or_insert_with(|| json!(price));
            map.entry("status".to_string()).or_insert_with(|| json!("available"));
            let _ = db.set_doc("rooms", &doc_id, map).await;
        }
    }

    // 2. Menu Items
    for (idx, item) in catalog.menu_items.iter().enumerate() {
        if let Some(mut map) = item.as_object().cloned() {
            let doc_id = map
                .get("id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("menu_{idx}"));
            map.entry("id".to_string()).or_insert_with(|| json!(doc_id));
            map.entry("available".to_string()).or_insert_with(|| json!(true));
            map.entry("is_available".to_string()).or_insert_with(|| json!(true));
            let _ = db.set_doc("menu_items", &doc_id, map).await;
        }
    }

    // 3. Restaurant Tables
    for (idx, item) in catalog.tables.iter().enumerate() {
        if let Some(mut map) = item.as_object().cloned() {
            let tbl_no = map
                .get("table_no")
                .or_else(|| map.get("table_number"))
                .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_i64().map(|n| n.to_string())))
                .unwrap_or_else(|| format!("T-{:02}", idx + 1));
            let doc_id = map
                .get("id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("tbl_{}", idx + 1));
            map.entry("id".to_string()).or_insert_with(|| json!(doc_id));
            map.entry("table_no".to_string()).or_insert_with(|| json!(tbl_no));
            map.entry("table_number".to_string()).or_insert_with(|| json!(tbl_no));
            map.entry("status".to_string()).or_insert_with(|| json!("available"));
            let _ = db.set_doc("restaurant_tables", &doc_id, map).await;
        }
    }

    // 4. Facilities
    for (idx, item) in catalog.seeder_facilities.iter().enumerate() {
        if let Some(mut map) = item.as_object().cloned() {
            let doc_id = map
                .get("id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("fac_{idx}"));
            map.entry("id".to_string()).or_insert_with(|| json!(doc_id));
            map.entry("status".to_string()).or_insert_with(|| json!("active"));
            let _ = db.set_doc("facilities", &doc_id, map).await;
        }
    }

    // 5. Demo Users (21 accounts)
    let demo_users = [
        ("admin@nur-e-haya.com", "System Administrator", "admin", None, 0.0, 0),
        ("superadmin@nur-e-haya.com", "Super Administrator", "super_admin", None, 0.0, 0),
        ("test1@gmail.com", "Admin Tester", "admin", None, 0.0, 0),
        ("manager@nur-e-haya.com", "General Manager", "manager", None, 0.0, 0),
        ("frontdesk@nur-e-haya.com", "Front Desk Officer", "front_desk", Some("front_desk"), 0.0, 0),
        ("cleaning@nur-e-haya.com", "Housekeeping Lead", "housekeeping", Some("housekeeping"), 0.0, 0),
        ("chef@nur-e-haya.com", "Head Chef", "chef", Some("chef"), 0.0, 0),
        ("waiter@nur-e-haya.com", "Captain Waiter", "waiter", Some("waiter"), 0.0, 0),
        ("laundry@nur-e-haya.com", "Laundry Specialist", "laundry", Some("laundry"), 0.0, 0),
        ("maintenance@nur-e-haya.com", "Chief Engineer", "maintenance", Some("maintenance"), 0.0, 0),
        ("security@nur-e-haya.com", "Chief Security Officer", "security", Some("security"), 0.0, 0),
        ("concierge@nur-e-haya.com", "Chief Concierge", "concierge", Some("concierge"), 0.0, 0),
        ("accountant@nur-e-haya.com", "Senior Accountant", "accountant", None, 0.0, 0),
        ("kitchen@nur-e-haya.com", "Kitchen Specialist", "kitchen", Some("kitchen"), 0.0, 0),
        ("roomservice@nur-e-haya.com", "Room Service Attendant", "room_service", Some("room_service"), 0.0, 0),
        ("cashier@nur-e-haya.com", "Dining Cashier", "cashier", Some("cashier"), 0.0, 0),
        ("bellhop@nur-e-haya.com", "Lead Bellhop", "bellhop", Some("bellhop"), 0.0, 0),
        ("spa@nur-e-haya.com", "Spa & Wellness Attendant", "spa", Some("spa"), 0.0, 0),
        ("valet@nur-e-haya.com", "Valet Attendant", "valet", Some("valet"), 0.0, 0),
        ("member@nur-e-haya.com", "VIP Club Member", "member", None, 5.0, 100),
        ("user@nur-e-haya.com", "Guest Traveler", "guest", None, 0.0, 0),
    ];

    let pw_hash = hash_password(demo_password);
    for (email, name, role, staff_role, discount, points) in demo_users {
        let mut u = Map::new();
        u.insert("email".into(), json!(email));
        u.insert("name".into(), json!(name));
        u.insert("username".into(), json!(name));
        u.insert("password".into(), json!(pw_hash));
        u.insert("role".into(), json!(role));
        u.insert("staff_role".into(), match staff_role { Some(r) => json!(r), None => Value::Null });
        u.insert("property_id".into(), json!("prop_1"));
        u.insert("created_at".into(), json!(now));
        u.insert("google_auth".into(), json!(false));
        u.insert("is_active".into(), json!(true));
        u.insert("discount_percent".into(), json!(discount));
        u.insert("loyalty_points".into(), json!(points));
        u.insert("membership_tier".into(), json!(if role == "member" { "Gold" } else { "Silver" }));
        let _ = db.set_doc("users", email, u).await;
    }

    // 6. Demo Bookings, Orders, Transactions, Spa, Operational items
    let today = Utc::now().date_naive();
    let tomorrow = (today + chrono::Duration::days(2)).format("%Y-%m-%d").to_string();
    let today_s = today.format("%Y-%m-%d").to_string();

    let b_demo = json!({
        "id": "b_demo_8812",
        "booking_no": "NH-2026-8812",
        "user_email": "user@nur-e-haya.com",
        "guest_name": "Guest Traveler",
        "phone": "9876543210",
        "room_id": "room_101",
        "room_number": "101",
        "room_type": "Single Room",
        "check_in": today_s,
        "check_out": tomorrow,
        "nights": 2,
        "guests": 1,
        "total_price": 5375.0,
        "status": "checked_in",
        "payment_status": "paid",
        "txn_id": "txn_demo_init_01",
        "created_at": now,
    });
    let _ = db.set_doc("bookings", "b_demo_8812", b_demo.as_object().unwrap().clone()).await;

    let ord_demo = json!({
        "id": "ord_demo_5521",
        "order_no": "ORD5521",
        "user_email": "user@nur-e-haya.com",
        "guest_email": "user@nur-e-haya.com",
        "guest_name": "Guest Traveler",
        "room_number": "101",
        "table_number": "T-02",
        "items": [
            {"name": "Kashmiri Kahwa", "qty": 2, "price": 240.0, "line_total": 480.0},
            {"name": "Paneer Lababdar", "qty": 1, "price": 580.0, "line_total": 580.0}
        ],
        "subtotal": 1060.0,
        "tax": 53.0,
        "service_charge": 26.5,
        "total": 1139.5,
        "status": "preparing",
        "payment_status": "pending",
        "payment_method": "card",
        "delivery_otp": "742819",
        "created_at": now,
    });
    let _ = db.set_doc("orders", "ord_demo_5521", ord_demo.as_object().unwrap().clone()).await;

    let txn_demo = json!({
        "id": "txn_demo_init_01",
        "transaction_id": "txn_demo_init_01",
        "user_email": "user@nur-e-haya.com",
        "phone": "9876543210",
        "amount": 5375.0,
        "total": 5375.0,
        "category": "room",
        "booking_id": "b_demo_8812",
        "reference_no": "NH-2026-8812",
        "payment_method": "upi",
        "payment_status": "paid",
        "status": "paid",
        "phone_verified": true,
        "created_at": now,
    });
    let _ = db.set_doc("transactions", "txn_demo_init_01", txn_demo.as_object().unwrap().clone()).await;

    let spa_demo = json!({
        "id": "spa_demo_9901",
        "facility_id": "royal_spa",
        "facility_name": "Nur-e-Haya Royal Hammam & Spa",
        "user_email": "user@nur-e-haya.com",
        "guest_name": "Guest Traveler",
        "date": tomorrow,
        "slot_time": "04:00 PM",
        "guests": 1,
        "status": "confirmed",
        "created_at": now,
    });
    let _ = db.set_doc("spa_bookings", "spa_demo_9901", spa_demo.as_object().unwrap().clone()).await;

    let ann = json!({
        "id": "ann_seed_01",
        "title": "Monsoon Jazz & Kebabs Evenings",
        "message": "Live acoustic strings at Courtyard Lounge from 7:30 PM nightly. Complimentary Kashmiri Kahwa for in-house VIPs.",
        "target_role": "all",
        "priority": "normal",
        "posted_by": "General Manager",
        "created_at": now,
    });
    let _ = db.set_doc("announcements", "ann_seed_01", ann.as_object().unwrap().clone()).await;

    let hk = json!({
        "id": "hk_seed_01",
        "room_number": "104",
        "type": "Turn-down Service",
        "priority": "normal",
        "status": "pending",
        "assigned_to": "cleaning@nur-e-haya.com",
        "notes": "Prepare fresh lavender pillow mist and bottled spring water.",
        "created_at": now,
    });
    let _ = db.set_doc("housekeeping_tasks", "hk_seed_01", hk.as_object().unwrap().clone()).await;

    let mt = json!({
        "id": "mt_seed_01",
        "room_number": "204",
        "issue_type": "HVAC Thermostat Calibration",
        "description": "Smart thermostat sensor showing 2C offset.",
        "priority": "medium",
        "status": "open",
        "location": "Room 204",
        "created_at": now,
    });
    let _ = db.set_doc("maintenance_tickets", "mt_seed_01", mt.as_object().unwrap().clone()).await;

    let conc = json!({
        "id": "conc_seed_01",
        "guest_email": "user@nur-e-haya.com",
        "guest_name": "Guest Traveler",
        "room_number": "101",
        "request_type": "Airport Chauffeur Transfer",
        "notes": "Sedan pickup from GOI Terminal at 06:00 PM",
        "status": "pending",
        "priority": "high",
        "created_at": now,
    });
    let _ = db.set_doc("concierge_requests", "conc_seed_01", conc.as_object().unwrap().clone()).await;

    // 7. Pre-seeded Demo Staff Invite Token, Laundry, Expenses, Refund Candidate, Banquet Enquiry
    let exp_inv = (today + chrono::Duration::days(7))
        .and_hms_opt(23, 59, 59)
        .unwrap()
        .and_utc()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let demo_inv = json!({
        "id": "inv_demo_hsk_123",
        "token": "inv_demo_hsk_123",
        "email": "new.housekeeping@nur-e-haya.com",
        "name": "Asha Nair",
        "role": "housekeeping",
        "staff_role": "housekeeping",
        "department_id": "dept_hsk",
        "property_id": "prop_1",
        "used": false,
        "expires_at": exp_inv,
        "created_at": now,
    });
    let _ = db.set_doc("staff_invites", "inv_demo_hsk_123", demo_inv.as_object().unwrap().clone()).await;

    let laundry_seed = json!({
        "id": "lnd_seed_01",
        "room_guest": "Room 101 — Guest Traveler",
        "items": [{"name": "Linen Suit Press", "qty": 1}, {"name": "Cotton Kurta Steam", "qty": 2}],
        "pickup_time": "10:30 AM",
        "delivery_time": "05:00 PM",
        "status": "washing",
        "created_at": now,
    });
    let _ = db.set_doc("laundry_tasks", "lnd_seed_01", laundry_seed.as_object().unwrap().clone()).await;

    let exp1 = json!({
        "id": "EXP-101",
        "expense_id": "EXP-101",
        "department": "Kitchen",
        "item": "Imported Olive Oil & Kashmiri Saffron",
        "amount": 4200.0,
        "status": "pending",
        "created_at": now,
    });
    let _ = db.set_doc("expenses", "EXP-101", exp1.as_object().unwrap().clone()).await;

    let refund_seed = json!({
        "id": "txn_demo_refund_01",
        "transaction_id": "txn_demo_refund_01",
        "user_email": "member@nur-e-haya.com",
        "amount": 2687.5,
        "category": "room",
        "reference_no": "NH-2026-8401",
        "payment_method": "upi",
        "status": "refund_pending",
        "payment_status": "refund_pending",
        "reason": "Early departure adjustment (-1 night)",
        "created_at": now,
    });
    let _ = db.set_doc("transactions", "txn_demo_refund_01", refund_seed.as_object().unwrap().clone()).await;

    let enq_seed = json!({
        "id": "enq_demo_01",
        "hall_name": "Grand Kohinoor Ballroom",
        "event_type": "Executive Leadership Retreat",
        "event_date": tomorrow,
        "guest_count": 140,
        "user_email": "events.client@example.com",
        "guest_name": "Meera Deshmukh",
        "notes": "Requires dual projector setup & vegetarian heritage thali dinner.",
        "status": "enquiry",
        "created_at": now,
    });
    let _ = db.set_doc("banquet_bookings", "enq_demo_01", enq_seed.as_object().unwrap().clone()).await;

    let chef_prop = json!({
        "id": "prop_chef_demo_01",
        "proposal_type": "menu",
        "name": "Kolhapuri Pandhra Rassa Thali",
        "category": "Mains",
        "price": 680.0,
        "prep": "25 mins",
        "is_veg": false,
        "description": "Traditional aromatic white coconut-cashew broth served with slow-cooked heritage cuts and bhakri.",
        "recipe_notes": "Coconut paste, cashew emulsion, cardamom, cloves, slow-simmered 45 mins.",
        "image": "https://images.unsplash.com/photo-1504674900247-0877df9cc836?auto=format&fit=crop&w=600&q=80",
        "image_url": "https://images.unsplash.com/photo-1504674900247-0877df9cc836?auto=format&fit=crop&w=600&q=80",
        "status": "pending",
        "submitted_by": "chef@nur-e-haya.com",
        "submitted_by_name": "Head Chef",
        "submitted_role": "chef",
        "created_at": now,
    });
    let _ = db.set_doc("catalog_proposals", "prop_chef_demo_01", chef_prop.as_object().unwrap().clone()).await;

    let spa_prop = json!({
        "id": "prop_spa_demo_01",
        "proposal_type": "facility",
        "name": "Maratha Royal Ubtan & Rose Hydro Ritual",
        "category": "Ayurvedic Spa & Wellness",
        "price": 4600.0,
        "duration": "90 mins",
        "location": "Floor 3, Royal Sanctuary",
        "slots": ["10:00 AM", "01:30 PM", "05:00 PM"],
        "description": "Exfoliating chickpea-sandalwood ubtan wrap followed by warm damask rose petal hydrotherapy.",
        "image": "https://images.unsplash.com/photo-1544161515-4ab6ce6db874?auto=format&fit=crop&w=800&q=80",
        "image_url": "https://images.unsplash.com/photo-1544161515-4ab6ce6db874?auto=format&fit=crop&w=800&q=80",
        "status": "pending",
        "submitted_by": "spa@nur-e-haya.com",
        "submitted_by_name": "Spa & Wellness Attendant",
        "submitted_role": "spa",
        "created_at": now,
    });
    let _ = db.set_doc("catalog_proposals", "prop_spa_demo_01", spa_prop.as_object().unwrap().clone()).await;

    info!("Demo database seeded cleanly (21 users, {} rooms, {} menu items, {} tables)", catalog.rooms.len(), catalog.menu_items.len(), catalog.tables.len());
}

pub async fn bootstrap_admin(db: &dyn DbBackend, cfg: &AppConfig) {
    let (Some(email), Some(pw)) = (&cfg.bootstrap_admin_email, &cfg.bootstrap_admin_password) else {
        return;
    };
    let email_lower = email.trim().to_ascii_lowercase();
    if !is_valid_staff_password(pw) {
        error!("BOOTSTRAP_ADMIN_PASSWORD rejected: needs 10+ characters with a digit and a symbol.");
        return;
    }
    match db.query("users", vec![Filter::eq("email", email_lower.clone())], Some(1)).await {
        Ok(existing) if !existing.is_empty() => {}
        Ok(_) => {
            let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            let mut u = Map::new();
            u.insert("email".into(), json!(email_lower));
            u.insert("name".into(), json!("Super Administrator"));
            u.insert("password".into(), json!(hash_password(pw)));
            u.insert("role".into(), json!("super_admin"));
            u.insert("staff_role".into(), Value::Null);
            u.insert("property_id".into(), json!("prop_1"));
            u.insert("created_at".into(), json!(now));
            u.insert("google_auth".into(), json!(false));
            u.insert("is_active".into(), json!(true));
            u.insert("discount_percent".into(), json!(0.0));
            u.insert("loyalty_points".into(), json!(0));
            let _ = db.add_doc("users", u).await;
            warn!("Bootstrap super admin created for {email_lower}. Remove BOOTSTRAP_ADMIN_* variables.");
        }
        Err(e) => error!("Bootstrap admin lookup failed: {e}"),
    }
}
