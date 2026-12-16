use nur_e_haya_backend::config::AppConfig;
use nur_e_haya_backend::routes::build_router;
use nur_e_haya_backend::state::AppState;
use std::net::SocketAddr;
use tracing::{error, info};

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cfg = match AppConfig::from_env() {
        Ok(c) => c,
        Err(e) => {
            error!("Configuration error: {e}");
            std::process::exit(1);
        }
    };

    let addr_str = format!("{}:{}", cfg.host, cfg.port);
    let mode_label = if cfg.demo_mode { "DEMO IN-MEMORY" } else { "FIREBASE FIRESTORE" };
    let state = match AppState::init(cfg).await {
        Ok(s) => s,
        Err(e) => {
            error!("Backend initialization error: {e}");
            std::process::exit(1);
        }
    };

    let app = build_router(state);
    let addr: SocketAddr = addr_str.parse().expect("Invalid bind address");
    info!("Nur-e-Haya Rust OS listening on http://{addr} [{mode_label}]");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");
    axum::serve(listener, app)
        .await
        .expect("Server terminated with error");
}
