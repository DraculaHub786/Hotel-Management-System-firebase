use crate::auth::{extract_session, RateLimiter, SessionData};
use crate::config::AppConfig;
use crate::db::firestore::FirestoreDb;
use crate::db::memory::MemoryDb;
use crate::db::seed::{bootstrap_admin, seed_demo_data, seed_demo_records, CatalogData};
use crate::db::{RoutingDb, SharedDb};
use crate::services::chatbot::ChatbotEngine;
use crate::sync::SyncHub;
use axum::http::HeaderMap;
use dashmap::DashMap;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct OtpRecord {
    pub code: String,
    pub purpose: String,
    pub expires_at: i64,
    pub verified: bool,
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: SharedDb,
    pub demo_sandbox: SharedDb,
    pub sync: Arc<SyncHub>,
    pub catalog: Arc<CatalogData>,
    pub chatbot: Arc<ChatbotEngine>,
    pub rate_limiter: Arc<RateLimiter>,
    pub otp_store: Arc<DashMap<String, OtpRecord>>,
    pub http: reqwest::Client,
    pub csrf_bypass_for_tests: bool,
}

impl AppState {
    pub async fn init(config: AppConfig) -> Result<Self, String> {
        let db: SharedDb = if config.firebase_configured() {
            let fs = FirestoreDb::from_config(&config)?;
            Arc::new(fs)
        } else {
            Arc::new(MemoryDb::new())
        };
        Self::init_with_db(config, db, false).await
    }

    pub async fn init_with_db(
        config: AppConfig,
        db: SharedDb,
        csrf_bypass_for_tests: bool,
    ) -> Result<Self, String> {
        let catalog = Arc::new(CatalogData::load());
        if config.demo_mode && db.is_memory() {
            seed_demo_data(db.as_ref(), &config, &catalog).await;
        }
        bootstrap_admin(db.as_ref(), &config).await;

        let demo_sandbox: SharedDb = Arc::new(MemoryDb::new());
        seed_demo_records(demo_sandbox.as_ref(), &config.demo_password, &catalog).await;
        let routing_db: SharedDb = Arc::new(RoutingDb::new(db, demo_sandbox.clone()));

        Ok(Self {
            config: Arc::new(config),
            db: routing_db,
            demo_sandbox,
            sync: Arc::new(SyncHub::new()),
            catalog,
            chatbot: Arc::new(ChatbotEngine::load()),
            rate_limiter: Arc::new(RateLimiter::new()),
            otp_store: Arc::new(DashMap::new()),
            http: reqwest::Client::new(),
            csrf_bypass_for_tests,
        })
    }

    pub fn session(&self, headers: &HeaderMap) -> SessionData {
        extract_session(headers, &self.config.secret_key)
    }
}
