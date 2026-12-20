use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;

use crate::app::AppState;
use crate::db;
use crate::engine::templates;
use crate::errors::{ApiError, AppJson};
use crate::schemas::{
    ConsentRequest, Decision, EraseResponse, FeedbackOutcome, Language, LocalizeWarningResponse, OkResponse,
    Reason, RecentDecisionItem, RecentDecisionList, ScamType, TxnType, UserAction, Warning,
};
use crate::timeutil::now_iso;

#[derive(Deserialize)]
pub struct RecentQuery {
    limit: Option<i64>,
}

#[derive(Deserialize)]
pub struct LocalizeQuery {
    language: Option<Language>,
}

pub async fn list_recent_checks(
    State(state): State<AppState>,
    Query(query): Query<RecentQuery>,
) -> Result<Json<RecentDecisionList>, ApiError> {
    let limit = query.limit.unwrap_or(12).clamp(1, 50);
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;

    let mut stmt = conn
        .prepare(
            "SELECT
                c.txn_id,
                c.user_id,
                c.payee_vpa,
                c.payee_name,
                c.amount,
                c.txn_type,
                c.risk_score,
                c.decision,
                c.scam_type,
                c.reasons_json,
                c.created_at,
                (SELECT a.action FROM actions a WHERE a.txn_id = c.txn_id ORDER BY a.id DESC LIMIT 1) AS last_action,
                (SELECT f.outcome FROM feedback f WHERE f.txn_id = c.txn_id ORDER BY f.id DESC LIMIT 1) AS last_feedback
             FROM checks c
             ORDER BY c.created_at DESC, c.txn_id DESC
             LIMIT ?1",
        )
        .map_err(|e| ApiError::internal(format!("Query prepare error: {e}")))?;

    let rows = stmt
        .query_map(rusqlite::params![limit], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
                r.get::<_, Option<String>>(11)?,
                r.get::<_, Option<String>>(12)?,
            ))
        })
        .map_err(|e| ApiError::internal(format!("Query map error: {e}")))?;

    let mut items = Vec::new();
    for row in rows {
        let (
            txn_id,
            user_id,
            payee_vpa,
            payee_name,
            amount,
            txn_type_s,
            risk_score,
            decision_s,
            scam_type_s,
            reasons_json,
            created_at,
            action_s,
            feedback_s,
        ) = row.map_err(|e| ApiError::internal(format!("Row error: {e}")))?;

        let reasons: Vec<Reason> = serde_json::from_str(&reasons_json).unwrap_or_default();
        let top_reason = reasons
            .first()
            .map(|r| r.label.clone())
            .unwrap_or_else(|| "Evaluated by Rust ML + Rules engine".to_string());

        let decision = match decision_s.as_str() {
            "warn" => Decision::Warn,
            "hard_stop" => Decision::HardStop,
            _ => Decision::Pass,
        };
        let txn_type = if txn_type_s == "collect" {
            TxnType::Collect
        } else {
            TxnType::Send
        };
        let user_action = action_s.as_deref().and_then(|s| match s {
            "cancelled" => Some(UserAction::Cancelled),
            "proceeded" => Some(UserAction::Proceeded),
            _ => None,
        });
        let feedback_outcome = feedback_s.as_deref().and_then(|s| match s {
            "scam" => Some(FeedbackOutcome::Scam),
            "legit" => Some(FeedbackOutcome::Legit),
            _ => None,
        });

        items.push(RecentDecisionItem {
            txn_id,
            user_id,
            payee_vpa,
            payee_name,
            amount,
            txn_type,
            risk_score,
            decision,
            scam_type: ScamType::from_str_lossy(&scam_type_s),
            top_reason,
            user_action,
            feedback_outcome,
            created_at,
        });
    }

    Ok(Json(RecentDecisionList { items }))
}

pub async fn localize_warning(
    State(state): State<AppState>,
    Path(txn_id): Path<String>,
    Query(query): Query<LocalizeQuery>,
) -> Result<Json<LocalizeWarningResponse>, ApiError> {
    let language = query.language.unwrap_or(Language::En);
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;

    #[allow(clippy::type_complexity)]
    let row: Option<(Option<String>, f64, String, String, String)> = conn
        .query_row(
            "SELECT payee_name, amount, decision, scam_type, reasons_json FROM checks WHERE txn_id = ?1",
            rusqlite::params![txn_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .ok();

    let Some((payee_name, amount, decision, scam_type_s, reasons_json)) = row else {
        return Err(ApiError::not_found(
            "TXN_NOT_FOUND",
            format!("No payment check with id {txn_id}"),
        ));
    };

    let mut reasons: Vec<Reason> = serde_json::from_str(&reasons_json).unwrap_or_default();
    for r in &mut reasons {
        r.label = templates::reason_label(r.code, language).to_string();
    }

    if decision == "pass" {
        return Ok(Json(LocalizeWarningResponse {
            txn_id,
            warning: None,
            reasons,
        }));
    }

    let scam_type = ScamType::from_str_lossy(&scam_type_s);
    let codes: Vec<_> = reasons.iter().map(|r| r.code).collect();
    let w = state
        .llm
        .write_warning(
            scam_type,
            &codes,
            language,
            amount,
            payee_name.as_deref(),
            decision == "hard_stop",
        )
        .await;
    let spoken = format!("{}. {}", w.title, w.message);
    let audio_url = state.tts.audio_url(&spoken, language, true).await;

    Ok(Json(LocalizeWarningResponse {
        txn_id,
        warning: Some(Warning {
            title: w.title,
            message: w.message,
            language,
            audio_url,
        }),
        reasons,
    }))
}

pub async fn set_consent(
    State(state): State<AppState>,
    AppJson(req): AppJson<ConsentRequest>,
) -> Result<Json<OkResponse>, ApiError> {
    let mut conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;

    let tx = conn
        .transaction()
        .map_err(|e| ApiError::internal(format!("Transaction error: {e}")))?;
    let consent_int = if req.consent { 1 } else { 0 };
    let now_s = now_iso();

    tx.execute(
        "INSERT INTO users (user_id, name, consent, created_at) VALUES (?1, ?1, ?2, ?3)
         ON CONFLICT(user_id) DO UPDATE SET consent = excluded.consent",
        rusqlite::params![req.user_id, consent_int, now_s],
    )
    .map_err(|e| ApiError::internal(format!("Upsert consent error: {e}")))?;

    // Per PRIVACY.md: when the user withdraws consent, stored shared_message values are deleted.
    // The LLM verdict's red flags may quote a few words of the message, so they go too.
    if !req.consent {
        tx.execute(
            "UPDATE checks SET shared_message = NULL,
                 llm_json = CASE WHEN llm_json IS NULL THEN NULL
                                 ELSE json_set(llm_json, '$.red_flags', json('[]')) END
             WHERE user_id = ?1",
            rusqlite::params![req.user_id],
        )
        .map_err(|e| ApiError::internal(format!("Clear shared_message error: {e}")))?;
    }

    tx.commit()
        .map_err(|e| ApiError::internal(format!("Commit error: {e}")))?;

    Ok(Json(OkResponse::default()))
}

/// DPDP right to erasure: `DELETE /api/v1/users/{user_id}/data`.
pub async fn erase_user_data(
    State(state): State<AppState>,
    Path(user_id): Path<String>,
) -> Result<Json<EraseResponse>, ApiError> {
    let user_id = user_id.trim().to_string();
    if user_id.is_empty() || user_id.len() > 64 {
        return Err(ApiError::validation("user_id must be 1-64 characters"));
    }
    let deleted = db::erase_user_data(&state.config.db_path, &user_id)
        .map_err(|e| ApiError::internal(format!("Erase error: {e}")))?;
    Ok(Json(EraseResponse { ok: true, deleted_rows: deleted }))
}
