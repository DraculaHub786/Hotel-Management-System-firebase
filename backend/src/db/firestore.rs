use super::{matches_filters, DbBackend, Document, Filter};
use crate::config::AppConfig;
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use dashmap::DashMap;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::fs;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Deserialize)]
struct ServiceAccount {
    project_id: String,
    private_key: String,
    client_email: String,
    #[serde(default)]
    token_uri: Option<String>,
}

#[derive(Serialize)]
struct JwtClaims<'a> {
    iss: &'a str,
    sub: &'a str,
    aud: &'a str,
    scope: &'a str,
    iat: usize,
    exp: usize,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

struct CachedToken {
    token: String,
    expires_at: Instant,
}

struct CachedCollection {
    docs: Vec<Document>,
    fetched_at: Instant,
}

pub struct FirestoreDb {
    client: reqwest::Client,
    sa: ServiceAccount,
    token_cache: Mutex<Option<CachedToken>>,
    collection_cache: DashMap<String, CachedCollection>,
    cache_ttl: Duration,
}

impl FirestoreDb {
    pub fn from_config(cfg: &AppConfig) -> Result<Self, String> {
        let raw_json = if let Some(ref j) = cfg.firebase_credentials_json {
            j.clone()
        } else if let Some(ref b64) = cfg.firebase_credentials_base64 {
            let bytes = B64
                .decode(b64.trim())
                .map_err(|e| format!("Failed to decode FIREBASE_CREDENTIALS_BASE64: {e}"))?;
            String::from_utf8(bytes)
                .map_err(|e| format!("Invalid UTF-8 in FIREBASE_CREDENTIALS_BASE64: {e}"))?
        } else {
            fs::read_to_string(&cfg.firebase_credentials_path).map_err(|e| {
                format!(
                    "Failed to read Firebase credentials at '{}': {e}",
                    cfg.firebase_credentials_path
                )
            })?
        };

        let sa: ServiceAccount = serde_json::from_str(&raw_json)
            .map_err(|e| format!("Invalid Firebase service account JSON: {e}"))?;

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

        Ok(Self {
            client,
            sa,
            token_cache: Mutex::new(None),
            collection_cache: DashMap::new(),
            cache_ttl: Duration::from_secs(60),
        })
    }

    fn base_url(&self) -> String {
        format!(
            "https://firestore.googleapis.com/v1/projects/{}/databases/(default)/documents",
            self.sa.project_id
        )
    }

    async fn access_token(&self) -> Result<String, String> {
        let mut guard = self.token_cache.lock().await;
        if let Some(ref cached) = *guard {
            if Instant::now() + Duration::from_secs(60) < cached.expires_at {
                return Ok(cached.token.clone());
            }
        }

        let now = chrono::Utc::now().timestamp() as usize;
        let aud = self
            .sa
            .token_uri
            .as_deref()
            .unwrap_or("https://oauth2.googleapis.com/token");
        let claims = JwtClaims {
            iss: &self.sa.client_email,
            sub: &self.sa.client_email,
            aud,
            scope: "https://www.googleapis.com/auth/datastore",
            iat: now,
            exp: now + 3500,
        };

        let key = EncodingKey::from_rsa_pem(self.sa.private_key.as_bytes())
            .map_err(|e| format!("Invalid RSA private key in service account: {e}"))?;
        let jwt = encode(&Header::new(Algorithm::RS256), &claims, &key)
            .map_err(|e| format!("Failed to sign JWT: {e}"))?;

        let resp = self
            .client
            .post(aud)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", &jwt),
            ])
            .send()
            .await
            .map_err(|e| format!("OAuth token request failed: {e}"))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("OAuth token error: {body}"));
        }

        let tr: TokenResponse = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse OAuth token JSON: {e}"))?;

        let token = tr.access_token.clone();
        *guard = Some(CachedToken {
            token: tr.access_token,
            expires_at: Instant::now() + Duration::from_secs(tr.expires_in),
        });
        Ok(token)
    }

    fn invalidate(&self, col: &str) {
        self.collection_cache.remove(col);
    }

    async fn fetch_collection_uncached(&self, col: &str) -> Result<Vec<Document>, String> {
        let token = self.access_token().await?;
        let mut docs = Vec::new();
        let mut page_token: Option<String> = None;

        loop {
            let mut url = format!("{}/{}?pageSize=300", self.base_url(), urlencoding::encode(col));
            if let Some(ref pt) = page_token {
                url.push_str("&pageToken=");
                url.push_str(&urlencoding::encode(pt));
            }
            let resp = self
                .client
                .get(&url)
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|e| format!("Firestore list failed for {col}: {e}"))?;

            if resp.status() == reqwest::StatusCode::NOT_FOUND {
                break;
            }
            if !resp.status().is_success() {
                let txt = resp.text().await.unwrap_or_default();
                return Err(format!("Firestore list error ({col}): {txt}"));
            }

            let val: Value = resp
                .json()
                .await
                .map_err(|e| format!("Firestore JSON decode error: {e}"))?;

            if let Some(arr) = val.get("documents").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(doc) = parse_firestore_doc(item) {
                        docs.push(doc);
                    }
                }
            }

            page_token = val
                .get("nextPageToken")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            if page_token.is_none() {
                break;
            }
        }
        Ok(docs)
    }
}

#[async_trait]
impl DbBackend for FirestoreDb {
    fn is_memory(&self) -> bool {
        false
    }

    async fn get_doc(&self, col: &str, id: &str) -> Result<Option<Document>, String> {
        if let Some(cached) = self.collection_cache.get(col) {
            if cached.fetched_at.elapsed() < self.cache_ttl {
                return Ok(cached.docs.iter().find(|d| d.id == id).cloned());
            }
        }
        let token = self.access_token().await?;
        let url = format!(
            "{}/{}/{}",
            self.base_url(),
            urlencoding::encode(col),
            urlencoding::encode(id)
        );
        let resp = self
            .client
            .get(&url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("Firestore get failed: {e}"))?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(format!("Firestore get error: {txt}"));
        }
        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("Firestore doc JSON decode error: {e}"))?;
        Ok(parse_firestore_doc(&val))
    }

    async fn set_doc(&self, col: &str, id: &str, data: Map<String, Value>) -> Result<(), String> {
        let token = self.access_token().await?;
        let url = format!(
            "{}/{}/{}",
            self.base_url(),
            urlencoding::encode(col),
            urlencoding::encode(id)
        );
        let payload = json!({ "fields": map_to_firestore_fields(&data) });
        let resp = self
            .client
            .patch(&url)
            .bearer_auth(&token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Firestore set failed: {e}"))?;
        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(format!("Firestore set error: {txt}"));
        }
        self.invalidate(col);
        Ok(())
    }

    async fn update_doc(
        &self,
        col: &str,
        id: &str,
        updates: Map<String, Value>,
    ) -> Result<Option<Document>, String> {
        if updates.is_empty() {
            return self.get_doc(col, id).await;
        }
        let token = self.access_token().await?;
        let mut url = format!(
            "{}/{}/{}?",
            self.base_url(),
            urlencoding::encode(col),
            urlencoding::encode(id)
        );
        let mut first = true;
        for k in updates.keys() {
            if !first {
                url.push('&');
            }
            first = false;
            url.push_str("updateMask.fieldPaths=");
            url.push_str(&urlencoding::encode(&format!("`{k}`")));
        }

        let payload = json!({ "fields": map_to_firestore_fields(&updates) });
        let resp = self
            .client
            .patch(&url)
            .bearer_auth(&token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Firestore update failed: {e}"))?;

        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(format!("Firestore update error: {txt}"));
        }
        self.invalidate(col);
        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("Firestore update JSON decode error: {e}"))?;
        Ok(parse_firestore_doc(&val))
    }

    async fn add_doc(&self, col: &str, mut data: Map<String, Value>) -> Result<String, String> {
        let id = Uuid::new_v4().simple().to_string()[..20].to_string();
        data.entry("id".to_string())
            .or_insert_with(|| Value::String(id.clone()));
        self.set_doc(col, &id, data).await?;
        Ok(id)
    }

    async fn delete_doc(&self, col: &str, id: &str) -> Result<bool, String> {
        let token = self.access_token().await?;
        let url = format!(
            "{}/{}/{}",
            self.base_url(),
            urlencoding::encode(col),
            urlencoding::encode(id)
        );
        let resp = self
            .client
            .delete(&url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("Firestore delete failed: {e}"))?;
        self.invalidate(col);
        Ok(resp.status().is_success())
    }

    async fn stream(&self, col: &str) -> Result<Vec<Document>, String> {
        if let Some(cached) = self.collection_cache.get(col) {
            if cached.fetched_at.elapsed() < self.cache_ttl {
                return Ok(cached.docs.clone());
            }
        }
        let docs = self.fetch_collection_uncached(col).await?;
        self.collection_cache.insert(
            col.to_string(),
            CachedCollection {
                docs: docs.clone(),
                fetched_at: Instant::now(),
            },
        );
        Ok(docs)
    }

    async fn query(
        &self,
        col: &str,
        filters: Vec<Filter>,
        limit: Option<usize>,
    ) -> Result<Vec<Document>, String> {
        let docs = self.stream(col).await?;
        let mut out = Vec::new();
        for doc in docs {
            if matches_filters(&doc, &filters) {
                out.push(doc);
                if let Some(lim) = limit {
                    if out.len() >= lim {
                        break;
                    }
                }
            }
        }
        Ok(out)
    }
}

fn parse_firestore_doc(item: &Value) -> Option<Document> {
    let name = item.get("name")?.as_str()?;
    let id = name.rsplit('/').next()?.to_string();
    let fields = item
        .get("fields")
        .and_then(|f| f.as_object())
        .cloned()
        .unwrap_or_default();
    let mut data = Map::new();
    for (k, v) in fields {
        data.insert(k, from_firestore_value(&v));
    }
    Some(Document { id, data })
}

fn from_firestore_value(v: &Value) -> Value {
    let Some(obj) = v.as_object() else {
        return Value::Null;
    };
    if let Some(s) = obj.get("stringValue").and_then(|x| x.as_str()) {
        return Value::String(s.to_string());
    }
    if let Some(b) = obj.get("booleanValue").and_then(|x| x.as_bool()) {
        return Value::Bool(b);
    }
    if let Some(i) = obj.get("integerValue") {
        if let Some(num) = i.as_i64() {
            return Value::Number(num.into());
        }
        if let Some(s) = i.as_str().and_then(|s| s.parse::<i64>().ok()) {
            return Value::Number(s.into());
        }
    }
    if let Some(d) = obj.get("doubleValue").and_then(|x| x.as_f64()) {
        if let Some(n) = serde_json::Number::from_f64(d) {
            return Value::Number(n);
        }
    }
    if let Some(ts) = obj.get("timestampValue").and_then(|x| x.as_str()) {
        return Value::String(ts.to_string());
    }
    if obj.contains_key("nullValue") {
        return Value::Null;
    }
    if let Some(arr) = obj.get("arrayValue").and_then(|a| a.get("values")).and_then(|v| v.as_array()) {
        return Value::Array(arr.iter().map(from_firestore_value).collect());
    }
    if let Some(map) = obj.get("mapValue").and_then(|m| m.get("fields")).and_then(|f| f.as_object()) {
        let mut out = Map::new();
        for (k, val) in map {
            out.insert(k.clone(), from_firestore_value(val));
        }
        return Value::Object(out);
    }
    Value::Null
}

fn map_to_firestore_fields(map: &Map<String, Value>) -> Map<String, Value> {
    let mut fields = Map::new();
    for (k, v) in map {
        fields.insert(k.clone(), to_firestore_value(v));
    }
    fields
}

fn to_firestore_value(v: &Value) -> Value {
    match v {
        Value::Null => json!({ "nullValue": null }),
        Value::Bool(b) => json!({ "booleanValue": b }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                json!({ "integerValue": i.to_string() })
            } else if let Some(f) = n.as_f64() {
                json!({ "doubleValue": f })
            } else {
                json!({ "nullValue": null })
            }
        }
        Value::String(s) => json!({ "stringValue": s }),
        Value::Array(arr) => {
            let vals: Vec<Value> = arr.iter().map(to_firestore_value).collect();
            json!({ "arrayValue": { "values": vals } })
        }
        Value::Object(obj) => {
            json!({ "mapValue": { "fields": map_to_firestore_fields(obj) } })
        }
    }
}
