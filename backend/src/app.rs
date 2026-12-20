use std::fs;
use std::sync::Arc;

use axum::{
    extract::{Path as AxumPath, State},
    http::{header, header::HeaderValue, Method, StatusCode},
    response::IntoResponse,
    routing::{delete, get, post},
    Router,
};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};

use crate::config::Config;
use crate::engine::elevenlabs_pool::ElevenLabsPool;
use crate::engine::llm::LlmClient;
use crate::engine::model::ModelEngine;
use crate::engine::tts::TtsClient;
use crate::errors::ApiError;
use crate::routes;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub model: Arc<ModelEngine>,
    pub llm: Arc<LlmClient>,
    pub tts: Arc<TtsClient>,
    /// ElevenLabs accounts shared by voice warnings and the voice assistant.
    pub elevenlabs: Arc<ElevenLabsPool>,
}

impl AppState {
    pub fn from_config(cfg: Config) -> Self {
        Self::with_components(cfg, None)
    }

    pub fn with_components(cfg: Config, custom_llm: Option<LlmClient>) -> Self {
        let _ = fs::create_dir_all(&cfg.audio_dir);
        let model = ModelEngine::from_artifacts(&cfg.artifacts_dir);
        let llm = custom_llm.unwrap_or_else(|| LlmClient::from_config(&cfg));
        let elevenlabs = Arc::new(ElevenLabsPool::new(&cfg.elevenlabs));
        let tts = TtsClient::new(cfg.audio_dir.clone(), cfg.tts_enabled, cfg.tts_timeout_s)
            .with_elevenlabs_pool(&cfg.elevenlabs, Arc::clone(&elevenlabs));
        Self {
            config: Arc::new(cfg),
            model: Arc::new(model),
            llm: Arc::new(llm),
            tts: Arc::new(tts),
            elevenlabs,
        }
    }
}

async fn api_not_found() -> ApiError {
    ApiError::not_found("NOT_FOUND", "Not found")
}

async fn api_method_not_allowed() -> ApiError {
    ApiError::new(
        StatusCode::METHOD_NOT_ALLOWED,
        "METHOD_NOT_ALLOWED",
        "Method Not Allowed",
    )
}

async fn serve_audio_file(
    State(state): State<AppState>,
    AxumPath(filename): AxumPath<String>,
) -> Result<impl IntoResponse, ApiError> {
    if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
        return Err(ApiError::not_found("NOT_FOUND", "Not found"));
    }
    let Some(path) = state.tts.find_existing(&filename) else {
        return Err(ApiError::not_found("NOT_FOUND", "Audio file not found"));
    };
    let bytes = fs::read(&path).map_err(|_| ApiError::not_found("NOT_FOUND", "Audio file not found"))?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "audio/mpeg"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        bytes,
    ))
}

pub fn build_router(state: AppState) -> Router {
    let allow_all_cors = state.config.cors_origins.iter().any(|o| o == "*");
    let allowed_origins = state.config.cors_origins.clone();

    let cors = if allow_all_cors || allowed_origins.is_empty() {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any)
    } else {
        CorsLayer::new()
            .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
                let Ok(origin_str) = origin.to_str() else {
                    return false;
                };
                allowed_origins.iter().any(|pattern| {
                    if let Some(suffix) = pattern.strip_prefix("https://*.") {
                        origin_str.starts_with("https://") && origin_str.ends_with(&format!(".{suffix}"))
                    } else if let Some(suffix) = pattern.strip_prefix("http://*.") {
                        origin_str.starts_with("http://") && origin_str.ends_with(&format!(".{suffix}"))
                    } else {
                        origin_str == pattern
                    }
                })
            }))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers(Any)
    };

    let api_router = Router::new()
        .route("/health", get(routes::health::health))
        .route("/auth/admin-login", post(routes::dashboards::admin_login))
        .route("/auth/customer-otp", post(routes::dashboards::customer_send_otp))
        .route("/auth/customer-verify", post(routes::dashboards::customer_verify_otp))
        .route("/demo/scenarios", get(routes::demo::scenarios))
        .route("/check-payment", post(routes::payments::check_payment))
        .route("/voice/intervene", post(routes::voice::intervene))
        .route("/voice/coercion-check", post(routes::voice::intervene))
        .route(
            "/payments/{txn_id}/action",
            post(routes::payments::record_action),
        )
        .route("/feedback", post(routes::feedback::submit_feedback))
        .route(
            "/complaints",
            post(routes::complaints::create_complaint).get(routes::complaints::list_complaints),
        )
        .route(
            "/complaints/{complaint_id}",
            get(routes::complaints::get_complaint),
        )
        .route("/metrics", get(routes::metrics::metrics))
        .route("/checks", get(routes::checks::list_recent_checks))
        .route(
            "/checks/{txn_id}/warning",
            get(routes::checks::localize_warning),
        )
        .route(
            "/checks/{txn_id}/agent-session",
            post(routes::voice_agent::start_agent_session),
        )
        .route("/consent", post(routes::checks::set_consent))
        .route(
            "/customer/agent-session",
            post(routes::voice_agent::start_customer_agent_session),
        )
        .route("/customer/overview", get(routes::dashboards::customer_overview))
        .route("/customer/accounts", post(routes::dashboards::link_account))
        .route(
            "/customer/accounts/{account_id}/action",
            post(routes::dashboards::account_action),
        )
        .route("/customer/autopay", post(routes::dashboards::create_autopay))
        .route(
            "/customer/autopay/{mandate_id}/toggle",
            post(routes::dashboards::toggle_autopay),
        )
        .route(
            "/customer/autopay/{mandate_id}",
            delete(routes::dashboards::delete_autopay),
        )
        .route("/customer/spam/report", post(routes::dashboards::report_spam))
        .route(
            "/customer/spam/{msg_id}/action",
            post(routes::dashboards::update_spam_action),
        )
        .route(
            "/customer/rbi-settings",
            post(routes::dashboards::update_rbi_settings),
        )
        .route(
            "/customer/support/tickets",
            post(routes::dashboards::create_support_ticket),
        )
        .route(
            "/support/tickets/{ticket_id}/messages",
            post(routes::dashboards::post_ticket_message),
        )
        .route("/admin/overview", get(routes::dashboards::admin_overview))
        .route("/admin/payees/flag", post(routes::dashboards::flag_payee))
        .route("/admin/policies", post(routes::dashboards::update_admin_policy))
        .route(
            "/admin/transactions/{txn_id}/override",
            post(routes::dashboards::override_transaction),
        )
        .route(
            "/admin/tickets/{ticket_id}/status",
            post(routes::dashboards::update_ticket_status),
        )
        .route(
            "/users/{user_id}/data",
            axum::routing::delete(routes::checks::erase_user_data),
        )
        .fallback(api_not_found)
        .method_not_allowed_fallback(api_method_not_allowed);

    let static_service = ServeDir::new(&state.config.static_dir);

    let mut router = Router::new()
        .nest("/api/v1", api_router)
        .route("/static/audio/{filename}", get(serve_audio_file))
        .nest_service("/static", static_service);

    if let Some(dist_dir) = &state.config.frontend_dist {
        if dist_dir.join("index.html").exists() {
            let spa = ServeDir::new(dist_dir)
                .fallback(ServeFile::new(dist_dir.join("index.html")));
            router = router.fallback_service(spa);
        } else {
            router = router.fallback(api_not_found);
        }
    } else {
        router = router.fallback(api_not_found);
    }

    router.layer(cors).with_state(state)
}
