use crate::db::seed::{CatalogData, CHATBOT_KB_JSON};
use chrono::Utc;
use rand::seq::SliceRandom;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::env;
use std::time::Duration;
use tracing::warn;

#[derive(Clone)]
struct IntentRule {
    name: String,
    keywords: Vec<String>,
    patterns: Vec<Regex>,
    responses: Vec<String>,
    suggestions: Vec<String>,
}

#[derive(Clone)]
pub struct ChatbotEngine {
    greetings: Vec<String>,
    fallback_responses: Vec<String>,
    rules: Vec<IntentRule>,
}

fn tokenize(s: &str) -> Vec<String> {
    s.to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 2)
        .map(str::to_string)
        .collect()
}

/// Remove raw markdown asterisks and legacy navigation labels so replies render cleanly.
fn clean_chat_text(raw: &str) -> String {
    raw.replace("**", "")
        .replace('*', "")
        .replace("'NEW BOOKING'", "Rooms")
        .replace("NEW BOOKING", "Rooms")
        .replace("'MY BOOKINGS'", "My Bookings")
        .replace("MY BOOKINGS", "My Bookings")
        .replace("Spa & Facilities", "Spa & Wellness")
}

fn char_bigrams(s: &str) -> Vec<(u8, u8)> {
    let b = s.as_bytes();
    if b.len() < 2 {
        return Vec::new();
    }
    b.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Dice-coefficient bigram similarity (0.0..=1.0) to tolerate spelling typos cleanly.
fn fuzzy_ratio(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.len() < 3 || b.len() < 3 {
        return 0.0;
    }
    let ba = char_bigrams(a);
    let mut bb = char_bigrams(b);
    let mut hits = 0usize;
    for bg in &ba {
        if let Some(pos) = bb.iter().position(|x| x == bg) {
            hits += 1;
            bb.swap_remove(pos);
        }
    }
    (2.0 * hits as f64) / ((ba.len() + char_bigrams(b).len()) as f64)
}

fn default_suggestions_for(intent: &str) -> Vec<String> {
    if intent.contains("spa") {
        vec![
            "Spa treatments & rates".into(),
            "Heated rooftop pool hours".into(),
            "Book Ayurvedic massage".into(),
        ]
    } else if intent.contains("pool") {
        vec![
            "Book a private cabana".into(),
            "Spa treatments & rates".into(),
            "Fitness center hours".into(),
        ]
    } else if intent.contains("dining") || intent.contains("menu") || intent.contains("food") {
        vec![
            "Show vegetarian starters".into(),
            "Breakfast & room service hours".into(),
            "Tell me about room rates".into(),
        ]
    } else {
        vec![
            "Tell me about room rates".into(),
            "What are your Spa treatments and rates?".into(),
            "What are check-in and check-out times?".into(),
        ]
    }
}

impl ChatbotEngine {
    pub fn load() -> Self {
        let val: Value = serde_json::from_str(CHATBOT_KB_JSON).unwrap_or_else(|_| json!({}));
        let greetings = val
            .get("greetings")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_else(|| {
                vec!["Namaste! Welcome to Nur-e-Haya Digital Concierge. How may I assist you?".into()]
            });
        let fallback_responses = val
            .get("fallback_responses")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_else(|| {
                vec!["I can help you explore rooms, dining dishes, spa & wellness sanctuaries, or check-in/booking policies. What would you like to check?".into()]
            });

        let mut rules = Vec::new();
        if let Some(kb) = val.get("knowledge_base").and_then(|v| v.as_object()) {
            for (name, obj) in kb {
                let keywords = obj
                    .get("keywords")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_ascii_lowercase())).collect())
                    .unwrap_or_default();
                let patterns = obj
                    .get("patterns")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str())
                            .filter_map(|pat| Regex::new(&format!("(?i){pat}")).ok())
                            .collect()
                    })
                    .unwrap_or_default();
                let responses: Vec<String> = obj
                    .get("responses")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                let suggestions: Vec<String> = obj
                    .get("suggestions")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                    .unwrap_or_else(|| default_suggestions_for(name));

                if !responses.is_empty() {
                    rules.push(IntentRule {
                        name: name.clone(),
                        keywords,
                        patterns,
                        responses,
                        suggestions,
                    });
                }
            }
        }

        Self {
            greetings,
            fallback_responses,
            rules,
        }
    }

    pub fn respond(&self, message: &str) -> Value {
        self.respond_with_catalog(message, None)
    }

    pub async fn respond_smart(
        &self,
        message: &str,
        catalog: &CatalogData,
        http: &reqwest::Client,
    ) -> Value {
        let local = self.respond_with_catalog(message, Some(catalog));
        let intent = local.get("intent").and_then(|v| v.as_str()).unwrap_or("");
        let conf = local.get("confidence").and_then(|v| v.as_f64()).unwrap_or(0.0);

        // If an external LLM is explicitly configured and the user asks an open-ended question
        // (or wants nuanced assistance), query it with live hotel context before using local reply.
        if let Some(ai_text) = self.try_external_llm(message, catalog, http).await {
            let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            return json!({
                "response": clean_chat_text(&ai_text),
                "intent": if intent.is_empty() || intent == "clarify" { "ai_concierge" } else { intent },
                "confidence": conf.max(0.92),
                "model": "external_llm",
                "suggest_transfer": false,
                "suggestions": local["suggestions"],
                "timestamp": now_iso,
            });
        }

        local
    }

    async fn try_external_llm(
        &self,
        message: &str,
        catalog: &CatalogData,
        http: &reqwest::Client,
    ) -> Option<String> {
        let trimmed = message.trim();
        if trimmed.is_empty() {
            return None;
        }

        let sys_prompt = format!(
            "You are the Nur-e-Haya Luxury Heritage Hotel Digital Concierge (Kolhapur). Be concise, warm, and accurate. Facts: {} rooms (Single ₹2,500, Double ₹4,000, Suite ₹5,000, Luxury ₹8,000), {} dining dishes, {} spa/wellness experiences. Check-in 2:00 PM, check-out 11:00 AM. Support phone: +91 80105 72845.",
            catalog.rooms.len(),
            catalog.menu_items.len(),
            catalog.seeder_facilities.len()
        );

        // 1. Google Gemini API (if GEMINI_API_KEY is set)
        if let Ok(key) = env::var("GEMINI_API_KEY") {
            let k = key.trim();
            if !k.is_empty() {
                let model = env::var("GEMINI_MODEL").unwrap_or_else(|_| "gemini-2.0-flash".into());
                let url = format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={k}"
                );
                let payload = json!({
                    "systemInstruction": { "parts": [{ "text": sys_prompt }] },
                    "contents": [{ "role": "user", "parts": [{ "text": trimmed }] }],
                    "generationConfig": { "temperature": 0.4, "maxOutputTokens": 320 }
                });
                match http.post(url).timeout(Duration::from_secs(6)).json(&payload).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(v) = resp.json::<Value>().await {
                            if let Some(txt) = v["candidates"][0]["content"]["parts"][0]["text"].as_str() {
                                if !txt.trim().is_empty() {
                                    return Some(txt.trim().to_string());
                                }
                            }
                        }
                    }
                    Ok(resp) => warn!("Gemini returned HTTP {}, using local concierge engine", resp.status()),
                    Err(e) => warn!("Gemini request failed ({e}), using local concierge engine"),
                }
            }
        }

        // 2. OpenAI / Groq / Compatible Chat Completions (if OPENAI_API_KEY is set)
        if let Ok(key) = env::var("OPENAI_API_KEY") {
            let k = key.trim();
            if !k.is_empty() {
                let base = env::var("OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com/v1".into());
                let model = env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into());
                let url = format!("{}/chat/completions", base.trim_end_matches('/'));
                let payload = json!({
                    "model": model,
                    "messages": [
                        { "role": "system", "content": sys_prompt },
                        { "role": "user", "content": trimmed }
                    ],
                    "temperature": 0.4,
                    "max_tokens": 320
                });
                match http
                    .post(url)
                    .bearer_auth(k)
                    .timeout(Duration::from_secs(6))
                    .json(&payload)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(v) = resp.json::<Value>().await {
                            if let Some(txt) = v["choices"][0]["message"]["content"].as_str() {
                                if !txt.trim().is_empty() {
                                    return Some(txt.trim().to_string());
                                }
                            }
                        }
                    }
                    Ok(resp) => warn!("OpenAI API returned HTTP {}, using local concierge engine", resp.status()),
                    Err(e) => warn!("OpenAI request failed ({e}), using local concierge engine"),
                }
            }
        }

        // 3. Optional local Ollama endpoint (only if OLLAMA_URL is explicitly configured)
        if let Ok(ollama_url) = env::var("OLLAMA_URL") {
            let base = ollama_url.trim().trim_end_matches('/');
            if !base.is_empty() {
                let model = env::var("OLLAMA_MODEL").unwrap_or_else(|_| "llama3.2".into());
                let payload = json!({
                    "model": model,
                    "stream": false,
                    "messages": [
                        { "role": "system", "content": sys_prompt },
                        { "role": "user", "content": trimmed }
                    ]
                });
                if let Ok(resp) = http
                    .post(format!("{base}/api/chat"))
                    .timeout(Duration::from_secs(6))
                    .json(&payload)
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(v) = resp.json::<Value>().await {
                            if let Some(txt) = v["message"]["content"].as_str() {
                                if !txt.trim().is_empty() {
                                    return Some(txt.trim().to_string());
                                }
                            }
                        }
                    }
                }
            }
        }

        None
    }

    pub fn respond_with_catalog(&self, message: &str, catalog: Option<&CatalogData>) -> Value {
        let now_iso = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let msg = message.trim();
        let lower = msg.to_ascii_lowercase();
        let tokens = tokenize(&lower);
        let mut rng = rand::thread_rng();

        if msg.is_empty() {
            return json!({
                "response": "I didn't catch that. Could you please type your question?",
                "intent": null,
                "confidence": 0.0,
                "model": "nur_e_haya_concierge_v2",
                "suggest_transfer": false,
                "suggestions": self.suggestions(),
                "timestamp": now_iso,
            });
        }

        // 1. Explicit human concierge transfer intent
        if [
            "talk to human",
            "speak to human",
            "live agent",
            "real person",
            "speak to staff",
            "connect me to",
            "human support",
            "transfer to concierge",
        ]
        .iter()
        .any(|p| lower.contains(p))
        {
            return json!({
                "response": "I can connect you straight to our 24/7 Front Desk & Concierge team. Tap \"Escalate to Human\" above or call +91 80105 72845 anytime.",
                "intent": "human_transfer",
                "confidence": 0.99,
                "model": "nur_e_haya_concierge_v2",
                "suggest_transfer": true,
                "suggestions": ["Escalation ready", "Tell me about room rates", "What are check-in times?"],
                "timestamp": now_iso,
            });
        }

        // 2. Identity & capabilities
        if ["who are you", "what are you", "your name", "what can you do", "are you a bot", "are you ai"]
            .iter()
            .any(|p| lower.contains(p))
        {
            return json!({
                "response": "I am the Nur-e-Haya Digital Concierge — your instant assistant for our 34 suites & rooms, 151 gourmet dishes, 22 spa & wellness sanctuaries, bookings, and stay timings.",
                "intent": "identity",
                "confidence": 0.98,
                "model": "nur_e_haya_concierge_v2",
                "suggest_transfer": false,
                "suggestions": ["Tell me about room rates", "What are your Spa treatments and rates?", "Show vegetarian starters"],
                "timestamp": now_iso,
            });
        }

        // 3. Wellbeing
        if ["how are you", "how are u", "how's it going", "how do you do"]
            .iter()
            .any(|p| lower.contains(p))
        {
            return json!({
                "response": "Doing wonderfully, thank you for asking! How may I make your stay at Nur-e-Haya effortless today?",
                "intent": "wellbeing",
                "confidence": 0.96,
                "model": "nur_e_haya_concierge_v2",
                "suggest_transfer": false,
                "suggestions": self.suggestions(),
                "timestamp": now_iso,
            });
        }

        // 4. Greetings (covers short casual greetings including yo, hey, namaste, etc.)
        let greet_words = [
            "hi", "hii", "hello", "helo", "hey", "heyy", "yo", "sup",
            "namaste", "namaskar", "hola", "greetings",
        ];
        if (tokens.len() <= 3 && tokens.iter().any(|t| greet_words.contains(&t.as_str())))
            || ["good morning", "good afternoon", "good evening"]
                .iter()
                .any(|p| lower.starts_with(p) && tokens.len() <= 4)
        {
            let reply = clean_chat_text(&self.greetings.choose(&mut rng).cloned().unwrap_or_default());
            return json!({
                "response": reply,
                "intent": "greeting",
                "confidence": 1.0,
                "model": "nur_e_haya_concierge_v2",
                "suggest_transfer": false,
                "suggestions": ["What are your Spa treatments and rates?", "Tell me about room rates", "What are check-in and check-out times?"],
                "timestamp": now_iso,
            });
        }

        // 5. Gratitude & Goodbye
        if ["thank", "thanks", "thx", "appreciate"].iter().any(|w| lower.contains(w)) {
            return json!({
                "response": "You're very welcome! Let me know if there is anything else I can arrange for your stay at Nur-e-Haya.",
                "intent": "thanks",
                "confidence": 1.0,
                "model": "nur_e_haya_concierge_v2",
                "suggest_transfer": false,
                "suggestions": self.suggestions(),
                "timestamp": now_iso,
            });
        }
        if ["bye", "goodbye", "see you", "good night"].iter().any(|w| lower == *w || tokens.contains(&(*w).to_string())) {
            return json!({
                "response": "Warm regards from Nur-e-Haya! Reach out anytime — we are here 24/7 whenever you need assistance.",
                "intent": "farewell",
                "confidence": 0.99,
                "model": "nur_e_haya_concierge_v2",
                "suggest_transfer": false,
                "suggestions": ["Tell me about room rates", "Explore Dining Menu"],
                "timestamp": now_iso,
            });
        }

        // 6. Live catalog search (dishes, spa facilities, specific rooms)
        let catalog_hit = catalog.and_then(|cat| self.lookup_catalog(&lower, &tokens, cat));

        // 7. Regex + keyword + typo-tolerant fuzzy match across KB intents
        let mut best_idx: Option<usize> = None;
        let mut best_score = 0.0_f64;
        let filler_kw: HashSet<&str> = [
            "about", "what", "huh", "time", "info", "information", "tell me about", "what is", "hotel",
        ]
        .into_iter()
        .collect();
        let meta_query = ["owner", "founder", "partnership", "collaborate", "company history", "about the hotel"]
            .iter()
            .any(|p| lower.contains(p));

        for (idx, rule) in self.rules.iter().enumerate() {
            if !meta_query
                && matches!(
                    rule.name.as_str(),
                    "business_introduction"
                        | "confusion_help"
                        | "owner_info"
                        | "business_partnership"
                        | "owner_inquiry"
                        | "about_hotel"
                        | "partnership_inquiry"
                )
            {
                continue;
            }
            let mut score = 0.0;
            for pat in &rule.patterns {
                if pat.is_match(&lower) {
                    score += 3.5;
                }
            }
            for kw in &rule.keywords {
                if kw.is_empty() || filler_kw.contains(kw.as_str()) {
                    continue;
                }
                if lower.contains(kw) {
                    let word_bonus = if !kw.contains(' ') && tokens.iter().any(|t| t == kw) { 0.6 } else { 0.0 };
                    score += 1.2 + word_bonus + (kw.len() as f64 * 0.05);
                } else if kw.len() >= 4 && !kw.contains(' ') {
                    for tok in &tokens {
                        let sim = fuzzy_ratio(tok, kw);
                        if sim >= 0.76 {
                            score += sim * 1.1;
                            break;
                        }
                    }
                }
            }
            if score > best_score {
                best_score = score;
                best_idx = Some(idx);
            }
        }

        // Prefer highly specific catalog item matches when guest names a dish/spa/room directly
        if let Some((cat_score, cat_intent, cat_reply, cat_sugg)) = catalog_hit {
            if cat_score >= best_score || best_score < 2.5 {
                let conf = (0.76 + (cat_score * 0.05)).min(0.98);
                return json!({
                    "response": clean_chat_text(&cat_reply),
                    "intent": cat_intent,
                    "confidence": (conf * 100.0).round() / 100.0,
                    "model": "nur_e_haya_concierge_v2",
                    "suggest_transfer": false,
                    "suggestions": cat_sugg,
                    "timestamp": now_iso,
                });
            }
        }

        if let Some(idx) = best_idx {
            if best_score >= 0.9 {
                let rule = &self.rules[idx];
                let reply = clean_chat_text(&rule.responses.choose(&mut rng).cloned().unwrap_or_default());
                let conf = (0.68 + (best_score * 0.07)).min(0.99);
                return json!({
                    "response": reply,
                    "intent": rule.name,
                    "confidence": (conf * 100.0).round() / 100.0,
                    "model": "nur_e_haya_concierge_v2",
                    "suggest_transfer": false,
                    "suggestions": rule.suggestions,
                    "timestamp": now_iso,
                });
            }
        }

        // 8. Clear help/fallback without raw asterisks or dead-ending to human phone
        let _ = &self.fallback_responses;
        json!({
            "response": "Here is what I can help with right away:\n• Rooms & Suites: Rates from ₹2,500/night (Heritage, Royal, Skyline Wings)\n• Dining: Browse 151 Veg & Non-Veg dishes or order to your room\n• Spa & Wellness: Reserve Abhyanga, Shirodhara, Sound Bath, Sauna & Pool slots\n• Stays & Policies: Check-in 2:00 PM, Check-out 11:00 AM, 48h free cancellation\n\nAsk me about any dish, room type, spa treatment, or booking step!",
            "intent": "clarify",
            "confidence": 0.60,
            "model": "nur_e_haya_concierge_v2",
            "suggest_transfer": false,
            "suggestions": [
                "Tell me about room rates",
                "What are your Spa treatments and rates?",
                "What are check-in and check-out times?"
            ],
            "timestamp": now_iso,
        })
    }

    fn lookup_catalog(
        &self,
        lower: &str,
        tokens: &[String],
        catalog: &CatalogData,
    ) -> Option<(f64, String, String, Vec<String>)> {
        let stop: HashSet<&str> = [
            "the", "and", "for", "with", "have", "what", "tell", "about", "you", "any", "are",
            "your", "can", "room", "rooms", "menu", "food", "spa", "much", "cost", "price", "rates",
            "show", "give", "want", "please", "from", "how",
        ]
        .into_iter()
        .collect();
        let query_terms: Vec<&str> = tokens
            .iter()
            .map(String::as_str)
            .filter(|t| t.len() >= 3 && !stop.contains(t))
            .collect();

        if query_terms.is_empty() {
            return None;
        }

        // Match Facilities
        let mut fac_hits: Vec<(f64, &Value)> = Vec::new();
        for f in &catalog.seeder_facilities {
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let cat = f.get("category").and_then(|v| v.as_str()).unwrap_or("");
            let desc = f.get("description").and_then(|v| v.as_str()).unwrap_or("");
            let name_lc = name.to_ascii_lowercase();
            let hay = format!("{} {} {}", name, cat, desc).to_ascii_lowercase();
            let mut s = 0.0;
            let mut has_name_hit = false;
            for term in &query_terms {
                if hay.contains(term) {
                    if name_lc.contains(term) {
                        s += 3.5;
                        has_name_hit = true;
                    } else {
                        s += 1.1;
                    }
                }
            }
            if has_name_hit && s >= 3.5 {
                s += 6.0;
            }
            if s >= 2.0 {
                fac_hits.push((s, f));
            }
        }
        fac_hits.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        if let Some((top_s, _)) = fac_hits.first() {
            if *top_s >= 2.2 {
                let lines: Vec<String> = fac_hits
                    .iter()
                    .take(3)
                    .map(|(_, f)| {
                        let name = f["name"].as_str().unwrap_or("Sanctuary");
                        let dur = f["duration"].as_str().unwrap_or("60 mins");
                        let price = f["price"].as_i64().unwrap_or(0);
                        let p_txt = if price > 0 { format!("₹{price}") } else { "Complimentary".into() };
                        format!("• {name} ({dur} · {p_txt})")
                    })
                    .collect();
                return Some((
                    *top_s + 0.8,
                    "catalog_facilities".into(),
                    format!(
                        "Here are matching Royal Sanctuaries experiences:\n{}\n\nOpen Spa & Wellness to pick a date and reserve a slot.",
                        lines.join("\n")
                    ),
                    vec!["What are your Spa treatments and rates?".into(), "Heated rooftop pool hours".into()],
                ));
            }
        }

        // Match Menu Dishes
        let veg_only = lower.contains("vegetarian") || tokens.contains(&"veg".to_string());
        let mut dish_hits: Vec<(f64, &Value)> = Vec::new();
        for m in &catalog.menu_items {
            if veg_only && !m.get("is_veg").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            let name = m.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let desc = m.get("desc").and_then(|v| v.as_str()).unwrap_or("");
            let cat = m.get("category").and_then(|v| v.as_str()).unwrap_or("");
            let name_lc = name.to_ascii_lowercase();
            let hay = format!("{} {} {}", name, cat, desc).to_ascii_lowercase();
            let mut s = if veg_only { 1.0 } else { 0.0 };
            let mut has_name_hit = false;
            for term in &query_terms {
                if hay.contains(term) {
                    if name_lc.contains(term) {
                        s += 3.5;
                        has_name_hit = true;
                    } else {
                        s += 1.2;
                    }
                }
            }
            if has_name_hit && s >= 3.5 {
                s += 6.0;
            }
            if s >= 2.2 {
                dish_hits.push((s, m));
            }
        }
        dish_hits.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        if let Some((top_s, _)) = dish_hits.first() {
            let lines: Vec<String> = dish_hits
                .iter()
                .take(4)
                .map(|(_, m)| {
                    let name = m["name"].as_str().unwrap_or("Dish");
                    let price = m["price"].as_i64().unwrap_or(0);
                    let tag = if m["is_veg"].as_bool().unwrap_or(true) { "Veg" } else { "Non-veg" };
                    format!("• {name} — ₹{price} ({tag})")
                })
                .collect();
            return Some((
                *top_s + 0.8,
                "catalog_dining".into(),
                format!(
                    "From our Kitchen & Dining Menu:\n{}\n\nVisit Dining to customize quantities or order straight to your room.",
                    lines.join("\n")
                ),
                vec!["Breakfast & room service hours".into(), "Tell me about room rates".into()],
            ));
        }

        // Match Rooms
        let mut room_hits: Vec<(f64, &Value)> = Vec::new();
        for r in &catalog.rooms {
            let rtype = r.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let wing = r.get("wing").and_then(|v| v.as_str()).unwrap_or("");
            let hay = format!("{} {} {}", rtype, wing, r.get("description").and_then(|v| v.as_str()).unwrap_or("")).to_ascii_lowercase();
            let mut s = 0.0;
            for term in &query_terms {
                if hay.contains(term) {
                    s += 2.0;
                }
            }
            if s >= 2.0 {
                room_hits.push((s, r));
            }
        }
        if let Some((top_s, _)) = room_hits.first() {
            let lines: Vec<String> = room_hits
                .iter()
                .take(3)
                .map(|(_, r)| {
                    let num = r["number"].as_str().unwrap_or("101");
                    let rtype = r["type"].as_str().unwrap_or("Suite");
                    let price = r["price"].as_i64().unwrap_or(3500);
                    let status = r["status"].as_str().unwrap_or("available");
                    format!("• Room {num} ({rtype}): ₹{price}/night ({status})")
                })
                .collect();
            return Some((
                *top_s,
                "catalog_rooms".into(),
                format!(
                    "Matching Rooms & Suites at Nur-e-Haya:\n{}\n\nVisit Rooms to pick dates and reserve instantly.",
                    lines.join("\n")
                ),
                vec!["What are check-in and check-out times?".into(), "What is your cancellation policy?".into()],
            ));
        }

        None
    }

    pub fn suggestions(&self) -> Vec<String> {
        vec![
            "What are your Spa treatments and rates?".into(),
            "What are check-in and check-out times?".into(),
            "Tell me about room rates".into(),
            "Show vegetarian starters".into(),
        ]
    }
}
