use std::collections::HashMap;
use std::time::Instant;

use crate::config::Config;
use crate::db;
use crate::engine::features::{self, RawFeatures};
use crate::engine::llm::{LlmClient, TextVerdict};
use crate::engine::model::ModelEngine;
use crate::engine::tts::TtsClient;
use crate::engine::{guardrails, mule, templates};
use crate::errors::ApiError;
use crate::ids;
use crate::schemas::{
    CheckPaymentRequest, CheckPaymentResponse, Decision, Language, Reason, ReasonCode, ScamType,
    Warning,
};
use crate::timeutil::now_iso;

const LLM_BAND: (i64, i64) = (40, 70);
const MODEL_WEIGHT: f64 = 0.6;
const LLM_WEIGHT: f64 = 0.4;
const MIN_REASON_WEIGHT: f64 = 0.03;
const MIN_CONTRIBUTION: f64 = 0.01;

fn infer_scam_type(raw: &RawFeatures) -> ScamType {
    if raw.is_collect_request {
        ScamType::CollectRequestScam
    } else if raw.on_active_call && raw.amount_ratio >= 20.0 {
        ScamType::DigitalArrest
    } else if raw.on_active_call {
        ScamType::FakeCustomerCare
    } else {
        ScamType::Unknown
    }
}

pub fn build_reasons(
    contrib: &HashMap<&'static str, f64>,
    text: Option<&TextVerdict>,
    model_share: f64,
    fired: &[&'static str],
    language: Language,
) -> Vec<Reason> {
    let mut filtered: Vec<(&'static str, f64)> = Vec::new();
    let mut total = 0.0;
    for (&feat, &c) in contrib {
        if c >= MIN_CONTRIBUTION {
            filtered.push((feat, c));
            total += c;
        }
    }

    let mut weights: HashMap<ReasonCode, f64> = HashMap::new();
    if total > 0.0 {
        for (feat, c) in filtered {
            let code = features::feature_reason(feat);
            *weights.entry(code).or_insert(0.0) += model_share * c / total;
        }
    }

    if let Some(t) = text {
        if t.is_scam_text {
            *weights.entry(ReasonCode::ScamText).or_insert(0.0) += (1.0 - model_share) * t.confidence;
        }
    }

    if fired.contains(&"MULE_FLOOR") {
        let entry = weights.entry(ReasonCode::MuleAccount).or_insert(0.0);
        if *entry < 0.25 {
            *entry = 0.25;
        }
    }
    if fired.contains(&"COLLECT_PROMISES_MONEY") {
        let entry = weights.entry(ReasonCode::CollectRequest).or_insert(0.0);
        if *entry < 0.25 {
            *entry = 0.25;
        }
    }

    let mut ranked: Vec<(ReasonCode, f64)> = weights
        .into_iter()
        .filter(|(_, w)| *w >= MIN_REASON_WEIGHT)
        .collect();
    ranked.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.as_str().cmp(b.0.as_str()))
    });
    ranked.truncate(4);

    ranked
        .into_iter()
        .map(|(code, w)| Reason {
            code,
            label: templates::reason_label(code, language).to_string(),
            weight: (w * 100.0).round() / 100.0,
        })
        .collect()
}

pub async fn check_payment(
    cfg: &Config,
    model: &ModelEngine,
    llm: &LlmClient,
    tts: &TtsClient,
    req: CheckPaymentRequest,
) -> Result<CheckPaymentResponse, ApiError> {
    let t0 = Instant::now();
    let ctx = &req.context;

    let raw = features::build(
        &cfg.db_path,
        cfg.default_median_amount,
        &req.user_id,
        &req.payee_vpa,
        req.amount,
        req.txn_type,
        ctx.on_active_call,
        ctx.local_time.as_deref(),
        ctx.time_to_confirm_ms,
    )
    .map_err(|e| ApiError::internal(format!("Database read error: {e}")))?;

    // 1. ML model + exact Shapley values
    let (p_scam, contrib) = model
        .score_with_contributions(&raw)
        .map_err(ApiError::internal)?;
    let model_score = model.risk_score(p_scam);

    // 2. LLM reads free text when there is text, or when the model is unsure
    let has_text = req
        .note
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || req
            .shared_message
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());

    let mut text: Option<TextVerdict> = None;
    let mut final_score = model_score as f64;
    let mut model_share = 1.0;

    // DPDP: free text (UPI note, forwarded SMS/WhatsApp, payee name) goes to an external
    // LLM provider only if the user consented. Without consent it is read on our server
    // by the keyword reader / local cache and never leaves it.
    let consent = db::user_consent(&cfg.db_path, &req.user_id);

    if has_text || (model_score >= LLM_BAND.0 && model_score <= LLM_BAND.1) {
        let verdict = if consent {
            llm.classify_text(
                req.note.as_deref(),
                req.shared_message.as_deref(),
                req.payee_name.as_deref(),
            )
            .await
        } else {
            llm.classify_text_local(
                req.note.as_deref(),
                req.shared_message.as_deref(),
                req.payee_name.as_deref(),
            )
        };
        let text_score = if verdict.is_scam_text {
            verdict.confidence * 100.0
        } else {
            0.0
        };
        final_score = MODEL_WEIGHT * (model_score as f64) + LLM_WEIGHT * text_score;
        model_share = MODEL_WEIGHT;
        text = Some(verdict);
    }

    // 3. Guardrails (can only raise)
    let llm_flags: Vec<String> = text
        .as_ref()
        .map(|t| t.red_flags.clone())
        .unwrap_or_default();
    let (final_score, fired) = guardrails::apply(
        final_score,
        raw.mule_flag,
        req.txn_type,
        req.note.as_deref(),
        req.shared_message.as_deref(),
        &llm_flags,
    );

    let risk_score = (final_score.round() as i64).clamp(0, 100);
    let decision = model.decide(risk_score);

    let scam_type = if let Some(t) = &text {
        if t.is_scam_text && t.scam_type != ScamType::None {
            t.scam_type
        } else if decision == Decision::Pass {
            ScamType::None
        } else {
            infer_scam_type(&raw)
        }
    } else if decision == Decision::Pass {
        ScamType::None
    } else {
        infer_scam_type(&raw)
    };

    let reasons = build_reasons(&contrib, text.as_ref(), model_share, &fired, req.language);

    // 4. Intervention text + voice
    let mut warning: Option<Warning> = None;
    let mut warning_source: Option<String> = None;

    if decision != Decision::Pass {
        let reason_codes: Vec<ReasonCode> = reasons.iter().map(|r| r.code).collect();
        let w = llm
            .write_warning(
                scam_type,
                &reason_codes,
                req.language,
                req.amount,
                req.payee_name.as_deref(),
                decision == Decision::HardStop,
            )
            .await;
        warning_source = Some(w.source.clone());
        let spoken = format!("{}. {}", w.title, w.message);
        let audio = tts.audio_url(&spoken, req.language, true).await;
        warning = Some(Warning {
            title: w.title,
            message: w.message,
            language: req.language,
            audio_url: audio,
        });
    }

    let llm_used = text
        .as_ref()
        .is_some_and(|t| t.source == "llm" || t.source == "cache")
        || warning_source
            .as_deref()
            .is_some_and(|s| s == "llm" || s == "cache");

    let cooloff_seconds = if decision == Decision::HardStop {
        cfg.cooloff_seconds
    } else {
        0
    };
    let txn_id = ids::txn_id();
    let latency_ms = t0.elapsed().as_millis() as i64;
    let created_at = now_iso();
    let local_time_str = ctx.local_time.clone().unwrap_or_else(|| created_at.clone());

    // 5. Log check (shared_message stored only with user's DPDP consent)
    let conn = db::connect(&cfg.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;

    let stored_message = if consent {
        req.shared_message.clone()
    } else {
        None
    };

    let features_json = serde_json::to_string(&raw).unwrap_or_else(|_| "{}".to_string());
    let llm_json = text
        .as_ref()
        .and_then(|t| serde_json::to_string(t).ok());
    let reasons_json = serde_json::to_string(&reasons).unwrap_or_else(|_| "[]".to_string());
    let warning_json = warning
        .as_ref()
        .and_then(|w| serde_json::to_string(w).ok());
    let guardrails_json = serde_json::to_string(&fired).unwrap_or_else(|_| "[]".to_string());

    conn.execute(
        "INSERT INTO checks (
            txn_id, user_id, payee_vpa, payee_name, amount, txn_type, note, shared_message,
            on_active_call, local_time, time_to_confirm_ms, language, features_json,
            model_score, llm_json, risk_score, decision, scam_type, reasons_json,
            warning_json, guardrails_json, cooloff_seconds, llm_used, latency_ms, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)",
        rusqlite::params![
            txn_id,
            req.user_id,
            req.payee_vpa,
            req.payee_name,
            req.amount,
            req.txn_type.as_str(),
            req.note,
            stored_message,
            if ctx.on_active_call { 1 } else { 0 },
            local_time_str,
            ctx.time_to_confirm_ms,
            req.language.as_str(),
            features_json,
            model_score,
            llm_json,
            risk_score,
            decision.as_str(),
            scam_type.as_str(),
            reasons_json,
            warning_json,
            guardrails_json,
            cooloff_seconds,
            if llm_used { 1 } else { 0 },
            latency_ms,
            created_at
        ],
    )
    .map_err(|e| ApiError::internal(format!("Failed to persist check: {e}")))?;

    if risk_score >= mule::VICTIM_SCORE {
        let _ = mule::recompute(&cfg.db_path, &req.payee_vpa);
    }

    Ok(CheckPaymentResponse {
        txn_id,
        risk_score,
        decision,
        scam_type,
        reasons,
        warning,
        cooloff_seconds,
        llm_used,
        latency_ms,
    })
}
