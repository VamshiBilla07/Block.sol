use axum::{extract::State, Json};

use crate::app::AppState;
use crate::schemas::HealthResponse;

pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        ok: true,
        model_loaded: state.model.is_loaded(),
        llm_available: state.llm.is_available(),
        demo_mode: state.config.demo_mode,
        elevenlabs_tts: state.tts.elevenlabs_enabled(),
        voice_agent_available: state.elevenlabs.has_agent(),
        elevenlabs_accounts: state.elevenlabs.len(),
        elevenlabs_accounts_ready: state.elevenlabs.ready_count(),
    })
}
