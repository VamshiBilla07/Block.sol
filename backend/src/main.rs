use std::net::SocketAddr;

use tracing_subscriber::EnvFilter;

use scamshield_backend::app::{build_router, AppState};
use scamshield_backend::config::Config;
use scamshield_backend::db;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let mut cfg = Config::from_env();
    if std::env::var("VERCEL").is_ok() && std::env::var("DB_PATH").is_err() {
        cfg.db_path = std::path::PathBuf::from("/tmp/scamshield.db");
    }
    if let Err(err) = db::ensure_seeded_if_empty(&cfg.db_path) {
        let fallback_db = std::path::PathBuf::from("/tmp/scamshield.db");
        tracing::warn!(
            "SQLite path {} unavailable ({err}); falling back to {}",
            cfg.db_path.display(),
            fallback_db.display()
        );
        cfg.db_path = fallback_db;
        if let Err(err2) = db::ensure_seeded_if_empty(&cfg.db_path) {
            tracing::error!("Failed to initialize SQLite DB at {}: {err2}", cfg.db_path.display());
            std::process::exit(1);
        }
    }

    // DPDP retention (see PRIVACY.md): run now, then every 6 hours.
    let retention_db = cfg.db_path.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(6 * 3600));
        loop {
            tick.tick().await;
            let path = retention_db.clone();
            match tokio::task::spawn_blocking(move || db::apply_retention(&path)).await {
                Ok(Ok(n)) if n > 0 => tracing::info!("retention: {n} rows removed or redacted"),
                Ok(Err(e)) => tracing::warn!("retention failed: {e}"),
                _ => {}
            }
        }
    });

    let addr_str = format!("{}:{}", cfg.host, cfg.port);
    let addr: SocketAddr = addr_str.parse().unwrap_or_else(|_| SocketAddr::from(([0, 0, 0, 0], 8000)));
    let model_loaded = AppState::from_config(cfg.clone());
    tracing::info!(
        "ScamShield Rust backend listening on http://{} (model_loaded={}, demo_mode={}, elevenlabs_tts={}, voice_agent={}, db={})",
        addr,
        model_loaded.model.is_loaded(),
        cfg.demo_mode,
        cfg.elevenlabs.tts_enabled(),
        cfg.elevenlabs.agent_enabled(),
        cfg.db_path.display()
    );

    let router = build_router(model_loaded);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind TCP listener");
    axum::serve(listener, router)
        .await
        .expect("serve HTTP");
}
