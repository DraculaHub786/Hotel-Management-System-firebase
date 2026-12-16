use crate::db::{DbBackend, Document, Filter};
use crate::db::seed::CatalogData;
use chrono::NaiveDate;
use serde_json::{json, Value};

pub fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    let trimmed = s.trim();
    if trimmed.len() < 10 {
        return None;
    }
    NaiveDate::parse_from_str(&trimmed[..10], "%Y-%m-%d").ok()
}

pub async fn resolve_room_doc(db: &dyn DbBackend, room_ref: &str) -> Option<Document> {
    let clean = room_ref.trim();
    if clean.is_empty() {
        return None;
    }
    let num_part = clean.rsplit('-').next().unwrap_or(clean);
    let candidates = [
        clean.to_string(),
        format!("room_{clean}"),
        format!("rm_{clean}"),
        format!("room_{num_part}"),
        format!("rm_{num_part}"),
    ];
    for key in &candidates {
        if let Ok(Some(doc)) = db.get_doc("rooms", key).await {
            return Some(doc);
        }
    }
    for field in ["number", "flat_code", "flat_no"] {
        if let Ok(mut list) = db.query("rooms", vec![Filter::eq(field, clean)], Some(1)).await {
            if !list.is_empty() {
                return Some(list.remove(0));
            }
        }
        if num_part != clean {
            if let Ok(mut list) = db.query("rooms", vec![Filter::eq(field, num_part)], Some(1)).await {
                if !list.is_empty() {
                    return Some(list.remove(0));
                }
            }
        }
    }
    None
}

#[derive(Debug)]
pub struct PricedResult {
    pub items: Vec<Value>,
    pub subtotal: f64,
    pub discount_percent: f64,
    pub discount_amount: f64,
    pub discounted_subtotal: f64,
    pub gst: f64,
    pub gst_percent: f64,
    pub service_charge: f64,
    pub service_charge_percent: f64,
    pub total: f64,
    pub currency: &'static str,
}

pub async fn calculate_order_pricing(
    db: &dyn DbBackend,
    catalog: &CatalogData,
    raw_items: &[Value],
    user_role: &str,
) -> Result<PricedResult, String> {
    let rooms = db.stream("rooms").await.unwrap_or_default();
    let facilities = db.stream("facilities").await.unwrap_or_default();
    let menu = db.stream("menu_items").await.unwrap_or_default();

    let mut itemized = Vec::new();
    let mut subtotal = 0.0_f64;

    for raw in raw_items {
        let Some(obj) = raw.as_object() else {
            return Err("Invalid item payload".into());
        };
        let qty = obj
            .get("qty")
            .or_else(|| obj.get("quantity"))
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
            .unwrap_or(1);
        if qty <= 0 || qty > 25 {
            return Err("Quantity must be between 1 and 25.".into());
        }

        let item_type = obj
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("room")
            .to_ascii_lowercase();
        let item_id = obj
            .get("id")
            .or_else(|| obj.get("item_id"))
            .or_else(|| obj.get("room_id"))
            .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_i64().map(|n| n.to_string())))
            .unwrap_or_default();
        let item_name = obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();

        let mut unit_price: Option<f64> = None;
        let mut display_name = item_name.clone();
        let mut nights = obj.get("nights").and_then(|v| v.as_i64()).unwrap_or(0);

        if nights <= 0 {
            if let (Some(ci), Some(co)) = (
                obj.get("check_in").and_then(|v| v.as_str()).and_then(parse_date),
                obj.get("check_out").and_then(|v| v.as_str()).and_then(parse_date),
            ) {
                nights = std::cmp::max(1, (co - ci).num_days());
            } else {
                nights = 1;
            }
        }

        if item_type == "room" {
            let room_match = rooms.iter().find(|r| {
                r.id == item_id
                    || r.get_str("number") == Some(&item_id)
                    || r.get_str("id") == Some(&item_id)
            });
            if let Some(rm) = room_match {
                unit_price = rm
                    .get_f64("price_per_night")
                    .or_else(|| rm.get_f64("price"))
                    .or_else(|| rm.get_f64("rate"));
                if display_name.is_empty() {
                    let num = rm.get_str("number").unwrap_or("101");
                    let ty = rm.get_str("type").unwrap_or("Room");
                    display_name = format!("Room {num} — {ty}");
                }
            } else if let Some(cat_rm) = catalog.rooms.iter().find(|r| {
                r.get("id").and_then(|v| v.as_str()) == Some(&item_id)
                    || r.get("number").and_then(|v| v.as_str()) == Some(&item_id)
            }) {
                unit_price = cat_rm
                    .get("price_per_night")
                    .or_else(|| cat_rm.get("price"))
                    .and_then(|v| v.as_f64());
                if display_name.is_empty() {
                    display_name = format!(
                        "Room {} — {}",
                        cat_rm.get("number").and_then(|v| v.as_str()).unwrap_or("101"),
                        cat_rm.get("type").and_then(|v| v.as_str()).unwrap_or("Room")
                    );
                }
            }
        } else if matches!(item_type.as_str(), "dining" | "food" | "menu") {
            let name_lower = item_name.to_ascii_lowercase();
            if let Some(md) = menu.iter().find(|m| {
                (!item_id.is_empty() && (m.id == item_id || m.get_str("id") == Some(&item_id)))
                    || (!name_lower.is_empty()
                        && m.get_str("name").map(|n| n.to_ascii_lowercase()) == Some(name_lower.clone()))
            }) {
                if md.get_bool("available") == Some(false) || md.get_bool("is_available") == Some(false) {
                    return Err(format!("'{}' is currently unavailable.", md.get_str("name").unwrap_or(&display_name)));
                }
                unit_price = md.get_f64("price");
                if display_name.is_empty() {
                    display_name = md.get_str("name").unwrap_or("Dining Item").to_string();
                }
            }
        } else if matches!(item_type.as_str(), "facility" | "spa" | "event") {
            let name_lower = item_name.to_ascii_lowercase();
            if let Some(fd) = facilities.iter().find(|f| {
                (!item_id.is_empty() && (f.id == item_id || f.get_str("id") == Some(&item_id)))
                    || (!name_lower.is_empty()
                        && f.get_str("name").map(|n| n.to_ascii_lowercase()) == Some(name_lower.clone()))
            }) {
                unit_price = fd.get_f64("price");
                if display_name.is_empty() {
                    display_name = fd.get_str("name").unwrap_or("Facility").to_string();
                }
            }
        }

        let price = unit_price.ok_or_else(|| format!("Unknown catalog item: {}", if display_name.is_empty() { item_id.clone() } else { display_name.clone() }))?;
        let mult = if item_type == "room" { qty * nights } else { qty };
        let line_total = round2(price * mult as f64);
        subtotal += line_total;

        itemized.push(json!({
            "id": item_id,
            "type": item_type,
            "name": if display_name.is_empty() { "Service".to_string() } else { display_name },
            "qty": qty,
            "nights": if item_type == "room" { nights } else { 1 },
            "unit_price": round2(price),
            "line_total": line_total,
        }));
    }

    subtotal = round2(subtotal);
    let discount_pct = if matches!(user_role, "member" | "vip") { 5.0 } else { 0.0 };
    let discount_amount = round2(subtotal * (discount_pct / 100.0));
    let discounted_subtotal = round2(subtotal - discount_amount);
    let gst_percent = 5.0;
    let service_charge_percent = 2.5;
    let gst = round2(discounted_subtotal * 0.05);
    let service_charge = round2(discounted_subtotal * 0.025);
    let total = round2(discounted_subtotal + gst + service_charge);

    Ok(PricedResult {
        items: itemized,
        subtotal,
        discount_percent: discount_pct,
        discount_amount,
        discounted_subtotal,
        gst,
        gst_percent,
        service_charge,
        service_charge_percent,
        total,
        currency: "INR",
    })
}
