use std::env;
use std::path::Path;

const TRUE_VALS: &[&str] = &["1", "true", "yes", "on"];
pub const DEFAULT_DEMO_PASSWORD: &str = "Hotel@123";

fn is_truthy(val: &str) -> bool {
    let lower = val.trim().to_ascii_lowercase();
    TRUE_VALS.contains(&lower.as_str())
}

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub env_name: String,
    pub secret_key: String,
    pub host: String,
    pub port: u16,
    pub demo_mode: bool,
    pub demo_password: String,
    pub firebase_credentials_json: Option<String>,
    pub firebase_credentials_base64: Option<String>,
    pub firebase_credentials_path: String,
    pub allowed_origins: Vec<String>,
    pub google_client_id: String,
    pub upi_payee_vpa: String,
    pub upi_payee_name: String,
    pub support_email: String,
    pub support_phone: String,
    pub bootstrap_admin_email: Option<String>,
    pub bootstrap_admin_password: Option<String>,
    pub static_dir: String,
    pub frontend_dist_dir: String,
    pub session_cookie_secure: bool,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let env_name = env::var("FLASK_ENV")
            .or_else(|_| env::var("APP_ENV"))
            .unwrap_or_else(|_| "development".to_string())
            .trim()
            .to_ascii_lowercase();

        let secret_key = env::var("SECRET_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if env_name == "production" {
                    String::new()
                } else {
                    "nur-e-haya-dev-secret-key-change-in-production".to_string()
                }
            });

        if env_name == "production" && secret_key.is_empty() {
            return Err("SECRET_KEY must be set in production".to_string());
        }

        let firebase_credentials_json = env::var("FIREBASE_CREDENTIALS_JSON")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let firebase_credentials_base64 = env::var("FIREBASE_CREDENTIALS_BASE64")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let firebase_credentials_path = env::var("FIREBASE_CREDENTIALS_PATH")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "firebase-credentials.json".to_string());

        let fb_configured = firebase_credentials_json.is_some()
            || firebase_credentials_base64.is_some()
            || Path::new(&firebase_credentials_path).exists();

        let requested_demo = env::var("DEMO_MODE")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(|s| is_truthy(&s));

        let demo_mode = match requested_demo {
            Some(v) => v,
            None => (env_name == "development" || env_name == "testing") && !fb_configured,
        };

        if demo_mode && fb_configured {
            return Err("DEMO_MODE is on while Firebase credentials are configured. Set DEMO_MODE=false, or remove Firebase credentials.".to_string());
        }

        if demo_mode && env_name == "production" {
            let allow_prod = env::var("ALLOW_DEMO_IN_PROD")
                .map(|s| is_truthy(&s))
                .unwrap_or(false);
            if !allow_prod {
                return Err("Demo mode is not allowed in production without ALLOW_DEMO_IN_PROD=true.".to_string());
            }
        }

        let demo_password = env::var("DEMO_PASSWORD")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_DEMO_PASSWORD.to_string());

        let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = env::var("PORT")
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(5000);

        let allowed_origins = env::var("ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let allowed_origins = if allowed_origins.is_empty() {
            vec![
                "http://localhost:5000".to_string(),
                "http://127.0.0.1:5000".to_string(),
                "http://localhost:5173".to_string(),
                "http://127.0.0.1:5173".to_string(),
                "https://nur-e-haya.onrender.com".to_string(),
            ]
        } else {
            allowed_origins
        };

        let static_dir = env::var("STATIC_DIR").unwrap_or_else(|_| {
            if Path::new("static").exists() {
                "static".to_string()
            } else {
                "../static".to_string()
            }
        });
        let frontend_dist_dir = env::var("FRONTEND_DIST_DIR").unwrap_or_else(|_| {
            if Path::new("frontend/dist/index.html").exists() {
                "frontend/dist".to_string()
            } else {
                "../frontend/dist".to_string()
            }
        });

        let session_cookie_secure = env::var("SESSION_COOKIE_SECURE")
            .map(|s| is_truthy(&s))
            .unwrap_or(env_name == "production");

        Ok(Self {
            env_name,
            secret_key,
            host,
            port,
            demo_mode,
            demo_password,
            firebase_credentials_json,
            firebase_credentials_base64,
            firebase_credentials_path,
            allowed_origins,
            google_client_id: env::var("GOOGLE_CLIENT_ID").unwrap_or_default(),
            upi_payee_vpa: env::var("UPI_PAYEE_VPA").unwrap_or_default(),
            upi_payee_name: env::var("UPI_PAYEE_NAME")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Nur-e-Haya Heritage Hotel".to_string()),
            support_email: env::var("SUPPORT_EMAIL")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "support@nur-e-haya.com".to_string()),
            support_phone: env::var("SUPPORT_PHONE")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "+91 80105 72845".to_string()),
            bootstrap_admin_email: env::var("BOOTSTRAP_ADMIN_EMAIL")
                .ok()
                .filter(|s| !s.trim().is_empty()),
            bootstrap_admin_password: env::var("BOOTSTRAP_ADMIN_PASSWORD")
                .ok()
                .filter(|s| !s.is_empty()),
            static_dir,
            frontend_dist_dir,
            session_cookie_secure,
        })
    }

    pub fn firebase_configured(&self) -> bool {
        self.firebase_credentials_json.is_some()
            || self.firebase_credentials_base64.is_some()
            || Path::new(&self.firebase_credentials_path).exists()
    }
}
