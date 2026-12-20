use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use crate::app::AppState;
use crate::db;
use crate::demo_data::DEMO_USER;
use crate::engine::elevenlabs_pool::classify_text;
use crate::engine::templates;
use crate::engine::voice_agent::{self, AgentContext, PaymentContext};
use crate::errors::{ApiError, AppJson};
use crate::schemas::{AgentSessionRequest, AgentSessionResponse, Decision, Language, Reason, ScamType};

fn not_configured() -> ApiError {
    ApiError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "VOICE_AGENT_NOT_CONFIGURED",
        "Set ELEVENLABS_API_KEY and ELEVENLABS_AGENT_ID to enable the voice assistant",
    )
}

fn consent_required() -> ApiError {
    ApiError::new(
        StatusCode::FORBIDDEN,
        "CONSENT_REQUIRED",
        "The voice assistant sends your voice to ElevenLabs. Allow AI processing in the privacy prompt to use it.",
    )
}

fn customer_name(state: &AppState, user_id: &str) -> Option<String> {
    let conn = db::connect(&state.config.db_path).ok()?;
    conn.query_row(
        "SELECT name FROM users WHERE user_id = ?1",
        rusqlite::params![user_id],
        |r| r.get::<_, Option<String>>(0),
    )
    .ok()
    .flatten()
}

/// Mints a token (moving past accounts that are out of quota) and builds the response.
async fn mint_session(
    state: &AppState,
    req: &AgentSessionRequest,
    ctx: AgentContext<'_>,
    payment_amount: Option<f64>,
) -> Result<AgentSessionResponse, ApiError> {
    let el = &state.config.elevenlabs;
    let pool = &state.elevenlabs;

    // The browser reports the account a dropped call ran on; rest it and skip it now.
    let mut skip = Vec::new();
    if let Some(idx) = req.failed_account.filter(|i| *i < pool.len()) {
        pool.record_failure(idx, classify_text(req.failure.as_deref().unwrap_or("")));
        skip.push(idx);
    }

    let language = ctx.language;
    let reconnected = ctx.reconnected;
    let dynamic_variables = voice_agent::dynamic_variables(&ctx);

    let minted = voice_agent::conversation_token(state.llm.http_client(), el, pool, &skip)
        .await
        .map_err(|e| {
            tracing::warn!("voice agent token failed on every account: {e}");
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                "VOICE_AGENT_UNAVAILABLE",
                "Could not reach the voice assistant. Please try again.",
            )
        })?;
    if let Some(acc) = pool.account(minted.account) {
        tracing::info!("voice assistant session on ElevenLabs {}", acc.label);
    }

    Ok(AgentSessionResponse {
        conversation_token: minted.token,
        server_location: el.server_location.clone(),
        language,
        first_message: voice_agent::first_message(language, payment_amount, reconnected),
        override_first_message: el.first_message_override,
        dynamic_variables,
        account: minted.account,
    })
}

/// `POST /api/v1/checks/{txn_id}/agent-session`
///
/// Starts a live voice conversation about a paused payment.
pub async fn start_agent_session(
    State(state): State<AppState>,
    Path(txn_id): Path<String>,
    AppJson(req): AppJson<AgentSessionRequest>,
) -> Result<Json<AgentSessionResponse>, ApiError> {
    if !state.elevenlabs.has_agent() {
        return Err(not_configured());
    }

    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    #[allow(clippy::type_complexity)]
    let row: Option<(String, Option<String>, f64, String, String, String, i64, i64, String)> = conn
        .query_row(
            "SELECT user_id, payee_name, amount, decision, scam_type, reasons_json, risk_score,
                    cooloff_seconds, language
             FROM checks WHERE txn_id = ?1",
            rusqlite::params![txn_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            },
        )
        .ok();
    drop(conn);

    let Some((user_id, payee_name, amount, decision_s, scam_type_s, reasons_json, risk_score, cooloff, lang_s)) =
        row
    else {
        return Err(ApiError::not_found(
            "TXN_NOT_FOUND",
            format!("No payment check with id {txn_id}"),
        ));
    };

    // DPDP: the user's voice is processed by ElevenLabs, so this needs consent.
    if !db::user_consent(&state.config.db_path, &user_id) {
        return Err(consent_required());
    }

    let decision = match decision_s.as_str() {
        "hard_stop" => Decision::HardStop,
        "warn" => Decision::Warn,
        _ => Decision::Pass,
    };
    let language = req.language.unwrap_or(match lang_s.as_str() {
        "hi" => Language::Hi,
        "mr" => Language::Mr,
        _ => Language::En,
    });
    let reasons: Vec<String> = serde_json::from_str::<Vec<Reason>>(&reasons_json)
        .unwrap_or_default()
        .into_iter()
        .map(|r| templates::reason_label(r.code, language).to_string())
        .collect();
    let name = customer_name(&state, &user_id);

    let ctx = AgentContext {
        customer_name: name.as_deref(),
        payment: Some(PaymentContext {
            decision,
            risk_score,
            scam_type: ScamType::from_str_lossy(&scam_type_s),
            amount,
            payee_name: payee_name.as_deref(),
            reasons: &reasons,
            cooloff_seconds: cooloff,
        }),
        history: &req.history,
        reconnected: req.failed_account.is_some(),
        language,
    };
    mint_session(&state, &req, ctx, Some(amount)).await.map(Json)
}

/// `POST /api/v1/customer/agent-session`
///
/// Starts a live voice conversation from the customer dashboard (no payment on hold).
pub async fn start_customer_agent_session(
    State(state): State<AppState>,
    AppJson(req): AppJson<AgentSessionRequest>,
) -> Result<Json<AgentSessionResponse>, ApiError> {
    if !state.elevenlabs.has_agent() {
        return Err(not_configured());
    }
    let user_id = req
        .user_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEMO_USER)
        .to_string();
    if !db::user_consent(&state.config.db_path, &user_id) {
        return Err(consent_required());
    }
    let name = customer_name(&state, &user_id);
    let ctx = AgentContext {
        customer_name: name.as_deref(),
        payment: None,
        history: &req.history,
        reconnected: req.failed_account.is_some(),
        language: req.language.unwrap_or(Language::En),
    };
    mint_session(&state, &req, ctx, None).await.map(Json)
}
