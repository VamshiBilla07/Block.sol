use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Config {
    pub backend_dir: PathBuf,
    pub demo_mode: bool,
    pub llm_disabled: bool,
    pub llm_providers: Vec<String>,
    pub ai_gateway_api_key: Option<String>,
    pub ai_gateway_model: String,
    pub groq_api_key: Option<String>,
    pub groq_model: String,
    pub openrouter_api_key: Option<String>,
    pub openrouter_model: String,
    pub anthropic_api_key: Option<String>,
    pub anthropic_model: String,
    pub llm_timeout_s: f64,
    pub tts_enabled: bool,
    pub tts_timeout_s: f64,
    pub db_path: PathBuf,
    pub cache_dir: PathBuf,
    pub artifacts_dir: PathBuf,
    pub static_dir: PathBuf,
    pub audio_dir: PathBuf,
    pub cors_origins: Vec<String>,
    pub cooloff_seconds: i64,
    pub default_median_amount: f64,
    pub host: String,
    pub port: u16,
    pub frontend_dist: Option<PathBuf>,
}

fn parse_bool(val: Option<String>, default: bool) -> bool {
    match val {
        None => default,
        Some(s) if s.trim().is_empty() => default,
        Some(s) => matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"),
    }
}

fn resolve_path(backend_dir: &Path, val: Option<String>, default: PathBuf) -> PathBuf {
    match val {
        Some(s) if !s.trim().is_empty() => {
            let p = PathBuf::from(s.trim());
            if p.is_absolute() { p } else { backend_dir.join(p) }
        }
        _ => default,
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

impl Config {
    pub fn discover_backend_dir() -> PathBuf {
        if let Ok(explicit) = std::env::var("BACKEND_DIR") {
            let p = PathBuf::from(explicit);
            if p.exists() {
                return p;
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            if cwd.join("Cargo.toml").exists() && cwd.join("ml").exists() {
                return cwd;
            }
            if cwd.join("backend").join("Cargo.toml").exists() {
                return cwd.join("backend");
            }
        }
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    pub fn from_env() -> Self {
        let backend_dir = Self::discover_backend_dir();
        let env_path = backend_dir.join(".env");
        if env_path.exists() {
            let _ = dotenvy::from_path(&env_path);
        } else {
            let _ = dotenvy::dotenv();
        }

        let providers_raw =
            non_empty_env("LLM_PROVIDERS").unwrap_or_else(|| "groq,openrouter".to_string());
        let llm_providers = providers_raw
            .split(',')
            .map(|p| p.trim().to_ascii_lowercase())
            .filter(|p| !p.is_empty())
            .collect();

        let mut cors_origins = vec![
            "http://localhost:5173".to_string(),
            "http://127.0.0.1:5173".to_string(),
            "http://localhost:5174".to_string(),
            "http://127.0.0.1:5174".to_string(),
            "https://*.vercel.app".to_string(),
        ];
        if let Some(extra) = non_empty_env("CORS_ORIGINS") {
            for origin in extra.split(',').map(|o| o.trim().to_string()).filter(|o| !o.is_empty()) {
                if !cors_origins.contains(&origin) {
                    cors_origins.push(origin);
                }
            }
        }

        let static_dir = resolve_path(
            &backend_dir,
            non_empty_env("STATIC_DIR"),
            backend_dir.join("static"),
        );
        let audio_dir = static_dir.join("audio");

        let frontend_dist = non_empty_env("FRONTEND_DIST")
            .map(PathBuf::from)
            .or_else(|| {
                let candidate = backend_dir.parent().map(|p| p.join("frontend").join("dist"));
                candidate.filter(|p| p.join("index.html").exists())
            });

        Self {
            demo_mode: parse_bool(non_empty_env("DEMO_MODE"), true),
            llm_disabled: parse_bool(non_empty_env("LLM_DISABLED"), false),
            llm_providers,
            ai_gateway_api_key: non_empty_env("AI_GATEWAY_API_KEY")
                .or_else(|| non_empty_env("VERCEL_OIDC_TOKEN")),
            ai_gateway_model: non_empty_env("AI_GATEWAY_MODEL")
                .unwrap_or_else(|| "google/gemini-2.5-flash-lite".to_string()),
            groq_api_key: non_empty_env("GROQ_API_KEY"),
            groq_model: non_empty_env("GROQ_MODEL").unwrap_or_else(|| "openai/gpt-oss-120b".to_string()),
            openrouter_api_key: non_empty_env("OPENROUTER_API_KEY"),
            openrouter_model: non_empty_env("OPENROUTER_MODEL")
                .unwrap_or_else(|| "google/gemma-4-31b-it:free".to_string()),
            anthropic_api_key: non_empty_env("ANTHROPIC_API_KEY"),
            anthropic_model: non_empty_env("ANTHROPIC_MODEL")
                .or_else(|| non_empty_env("LLM_MODEL"))
                .unwrap_or_else(|| "claude-haiku-5-5".to_string()),
            llm_timeout_s: non_empty_env("LLM_TIMEOUT_S")
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(4.0),
            tts_enabled: parse_bool(non_empty_env("TTS_ENABLED"), true),
            tts_timeout_s: non_empty_env("TTS_TIMEOUT_S")
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(4.0),
            db_path: resolve_path(
                &backend_dir,
                non_empty_env("DB_PATH"),
                backend_dir.join("data").join("scamshield.db"),
            ),
            cache_dir: resolve_path(
                &backend_dir,
                non_empty_env("CACHE_DIR"),
                backend_dir.join("cache"),
            ),
            artifacts_dir: resolve_path(
                &backend_dir,
                non_empty_env("ARTIFACTS_DIR"),
                backend_dir.join("ml").join("artifacts"),
            ),
            static_dir,
            audio_dir,
            cors_origins,
            cooloff_seconds: non_empty_env("COOLOFF_SECONDS")
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(30),
            default_median_amount: non_empty_env("DEFAULT_MEDIAN_AMOUNT")
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(500.0),
            host: non_empty_env("HOST").unwrap_or_else(|| "0.0.0.0".to_string()),
            port: non_empty_env("PORT").and_then(|s| s.parse::<u16>().ok()).unwrap_or(8000),
            frontend_dist,
            backend_dir,
        }
    }
}
