use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;

use crate::app::AppState;
use crate::db;
use crate::engine::templates::{self, ComplaintTxnInfo};
use crate::engine::mule;
use crate::errors::{ApiError, AppJson};
use crate::ids;
use crate::schemas::{
    ComplaintList, ComplaintRequest, ComplaintResponse, ComplaintStatus, Evidence, ScamType,
    TxnType,
};
use crate::timeutil::{format_when_text, now_iso, parse_local_time};

#[derive(Deserialize)]
pub struct ListComplaintsQuery {
    user_id: Option<String>,
}

fn row_to_complaint(
    complaint_id: String,
    status: String,
    draft_text: String,
    evidence_json: String,
    next_steps_json: String,
    created_at: String,
) -> Result<ComplaintResponse, ApiError> {
    let evidence: Evidence = serde_json::from_str(&evidence_json)
        .map_err(|e| ApiError::internal(format!("Invalid evidence JSON: {e}")))?;
    let next_steps: Vec<String> = serde_json::from_str(&next_steps_json)
        .map_err(|e| ApiError::internal(format!("Invalid next_steps JSON: {e}")))?;

    Ok(ComplaintResponse {
        complaint_id,
        status: ComplaintStatus::from_str_lossy(&status),
        draft_text,
        evidence,
        next_steps,
        created_at,
    })
}

pub async fn create_complaint(
    State(state): State<AppState>,
    AppJson(req): AppJson<ComplaintRequest>,
) -> Result<(StatusCode, Json<ComplaintResponse>), ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;

    #[allow(clippy::type_complexity)]
    let check_row: Option<(
        String,
        String,
        Option<String>,
        f64,
        String,
        String,
        i64,
        String,
    )> = conn
        .query_row(
            "SELECT user_id, payee_vpa, payee_name, amount, txn_type, scam_type, risk_score, local_time
             FROM checks WHERE txn_id = ?1",
            rusqlite::params![req.txn_id],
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
                ))
            },
        )
        .ok();

    let Some((
        user_id,
        payee_vpa,
        payee_name,
        amount,
        txn_type_str,
        scam_type_str,
        risk_score,
        local_time,
    )) = check_row
    else {
        return Err(ApiError::not_found(
            "TXN_NOT_FOUND",
            format!("No payment check with id {}", req.txn_id),
        ));
    };

    let txn_type = if txn_type_str == "collect" {
        TxnType::Collect
    } else {
        TxnType::Send
    };
    let scam_type = ScamType::from_str_lossy(&scam_type_str);
    let when_dt = parse_local_time(Some(&local_time));
    let when_text = format_when_text(&when_dt);

    let txn_info = ComplaintTxnInfo {
        txn_id: &req.txn_id,
        payee_vpa: &payee_vpa,
        payee_name: payee_name.as_deref(),
        amount,
        txn_type,
        scam_type,
        when_text: &when_text,
    };

    // DPDP: the victim's statement goes to an external LLM only with consent;
    // otherwise the complaint is drafted from the on-server template.
    let draft_text = if db::user_consent(&state.config.db_path, &user_id) {
        state
            .llm
            .draft_complaint(&txn_info, &local_time, &req.victim_statement, req.language)
            .await
    } else {
        templates::fallback_complaint(&txn_info, &req.victim_statement, req.language)
    };

    let report_count = mule::report_count(&state.config.db_path, &payee_vpa).unwrap_or(0);
    let evidence = Evidence {
        txn_id: req.txn_id.clone(),
        payee_vpa,
        amount,
        timestamp: local_time,
        risk_score,
        scam_type,
        payee_report_count: report_count,
    };
    let next_steps = templates::next_steps(req.language);
    let complaint_id = ids::complaint_id();
    let created_at = now_iso();
    let status = ComplaintStatus::Draft;

    let evidence_json = serde_json::to_string(&evidence)
        .map_err(|e| ApiError::internal(format!("Serialize evidence error: {e}")))?;
    let next_steps_json = serde_json::to_string(&next_steps)
        .map_err(|e| ApiError::internal(format!("Serialize next_steps error: {e}")))?;

    conn.execute(
        "INSERT INTO complaints (
            complaint_id, txn_id, user_id, victim_statement, language, status,
            draft_text, evidence_json, next_steps_json, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, 'draft', ?6, ?7, ?8, ?9)",
        rusqlite::params![
            complaint_id,
            req.txn_id,
            user_id,
            req.victim_statement,
            req.language.as_str(),
            draft_text,
            evidence_json,
            next_steps_json,
            created_at
        ],
    )
    .map_err(|e| ApiError::internal(format!("Insert complaint error: {e}")))?;

    Ok((
        StatusCode::CREATED,
        Json(ComplaintResponse {
            complaint_id,
            status,
            draft_text,
            evidence,
            next_steps,
            created_at,
        }),
    ))
}

pub async fn get_complaint(
    State(state): State<AppState>,
    Path(complaint_id): Path<String>,
) -> Result<Json<ComplaintResponse>, ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;

    let row: Option<(String, String, String, String, String, String)> = conn
        .query_row(
            "SELECT complaint_id, status, draft_text, evidence_json, next_steps_json, created_at
             FROM complaints WHERE complaint_id = ?1",
            rusqlite::params![complaint_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .ok();

    let Some((cid, status, draft_text, evidence_json, next_steps_json, created_at)) = row else {
        return Err(ApiError::not_found(
            "COMPLAINT_NOT_FOUND",
            format!("No complaint with id {complaint_id}"),
        ));
    };

    Ok(Json(row_to_complaint(
        cid,
        status,
        draft_text,
        evidence_json,
        next_steps_json,
        created_at,
    )?))
}

pub async fn list_complaints(
    State(state): State<AppState>,
    Query(query): Query<ListComplaintsQuery>,
) -> Result<Json<ComplaintList>, ApiError> {
    let Some(user_id) = query.user_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return Err(ApiError::validation("user_id query parameter is required"));
    };

    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;

    let mut stmt = conn
        .prepare(
            "SELECT complaint_id, status, draft_text, evidence_json, next_steps_json, created_at
             FROM complaints WHERE user_id = ?1 ORDER BY created_at DESC, complaint_id DESC",
        )
        .map_err(|e| ApiError::internal(format!("Query prepare error: {e}")))?;

    let rows = stmt
        .query_map(rusqlite::params![user_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .map_err(|e| ApiError::internal(format!("Query map error: {e}")))?;

    let mut items = Vec::new();
    for row in rows {
        let (cid, status, draft, ev, steps, created_at) =
            row.map_err(|e| ApiError::internal(format!("Row error: {e}")))?;
        items.push(row_to_complaint(cid, status, draft, ev, steps, created_at)?);
    }

    Ok(Json(ComplaintList { items }))
}
