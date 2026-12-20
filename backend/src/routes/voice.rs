use axum::{extract::State, Json};

use crate::app::AppState;
use crate::engine::voice_guard::{
    evaluate_voice_coercion, VoiceInterveneRequest, VoiceInterveneResponse,
};
use crate::errors::ApiError;

pub async fn intervene(
    State(state): State<AppState>,
    Json(req): Json<VoiceInterveneRequest>,
) -> Result<Json<VoiceInterveneResponse>, ApiError> {
    if req.amount <= 0.0 {
        return Err(ApiError::validation("amount must be greater than 0"));
    }

    let (coercion_score, detected_scam_vector, intervention_action, signals_triggered, reply_text) =
        evaluate_voice_coercion(&req);

    let audio_url = state
        .tts
        .audio_url(&reply_text, req.language, true)
        .await;

    Ok(Json(VoiceInterveneResponse {
        txn_id: req.txn_id,
        coercion_score,
        detected_scam_vector,
        intervention_action,
        reply_text,
        audio_url,
        signals_triggered,
    }))
}
