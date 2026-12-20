use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::Duration as ChronoDuration;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::app::AppState;
use crate::db;
use crate::demo_data::DEMO_USER;
use crate::errors::ApiError;
use crate::timeutil::{now_iso, now_ist};

#[derive(Deserialize)]
pub struct CustomerQuery {
    pub user_id: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct LinkedAccountItem {
    pub account_id: String,
    pub bank_name: String,
    pub masked_account: String,
    pub upi_id: String,
    pub ifsc: String,
    pub balance: f64,
    pub daily_limit: f64,
    pub daily_used: f64,
    pub is_primary: bool,
    pub status: String,
}

#[derive(Serialize, Clone)]
pub struct AutoPayMandateItem {
    pub mandate_id: String,
    pub merchant_name: String,
    pub merchant_vpa: String,
    pub category: String,
    pub max_amount: f64,
    pub frequency: String,
    pub next_debit_date: String,
    pub enabled: bool,
    pub last_updated: String,
}

#[derive(Serialize, Clone)]
pub struct TicketMessageItem {
    pub id: i64,
    pub ticket_id: String,
    pub sender_role: String,
    pub sender_name: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct SupportTicketItem {
    pub ticket_id: String,
    pub user_id: String,
    pub txn_id: Option<String>,
    pub category: String,
    pub subject: String,
    pub message: String,
    pub status: String,
    pub channel: String,
    pub assigned_agent: Option<String>,
    pub sla_deadline: String,
    pub created_at: String,
    pub messages: Vec<TicketMessageItem>,
}

#[derive(Serialize)]
pub struct PaymentSummary {
    pub total_count: usize,
    pub genuine_count: usize,
    pub flagged_count: usize,
    pub blocked_count: usize,
    pub total_amount: f64,
    pub genuine_amount: f64,
    pub protected_amount: f64,
}

#[derive(Serialize, Clone)]
pub struct SpamMessageItem {
    pub msg_id: String,
    pub sender: String,
    pub channel: String,
    pub content: String,
    pub detected_category: String,
    pub risk_score: i64,
    pub action_status: String,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct DashboardTxnItem {
    pub txn_id: String,
    pub user_id: String,
    pub payee_vpa: String,
    pub payee_name: Option<String>,
    pub amount: f64,
    pub txn_type: String,
    pub note: Option<String>,
    pub shared_message: Option<String>,
    pub on_active_call: bool,
    pub model_score: i64,
    pub risk_score: i64,
    pub decision: String,
    pub scam_type: String,
    pub cooloff_seconds: i64,
    pub latency_ms: i64,
    pub reasons: Vec<serde_json::Value>,
    pub guardrails: Vec<String>,
    pub features: serde_json::Value,
    pub last_action: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct RbiControls {
    pub dpdp_consent: bool,
    pub daily_upi_cap: f64,
    pub per_txn_cap: f64,
    pub block_collect_requests: bool,
    pub international_upi_enabled: bool,
    pub cooling_off_new_payee_hours: i64,
    pub zero_liability_window_days: i64,
    pub cyber_helpline: String,
    pub ombudsman_escalation_days: i64,
}

#[derive(Serialize)]
pub struct CustomerOverviewResponse {
    pub user_id: String,
    pub accounts: Vec<LinkedAccountItem>,
    pub total_balance: f64,
    pub total_daily_limit: f64,
    pub total_daily_used: f64,
    pub autopay_mandates: Vec<AutoPayMandateItem>,
    pub payment_summary: PaymentSummary,
    pub transactions: Vec<DashboardTxnItem>,
    pub spam_messages: Vec<SpamMessageItem>,
    pub support_tickets: Vec<SupportTicketItem>,
    pub rbi_controls: RbiControls,
}

#[derive(Serialize)]
pub struct MuleWatchItem {
    pub vpa: String,
    pub name: Option<String>,
    pub mule_flag: bool,
    pub mule_reason: Option<String>,
    pub flagged_at: Option<String>,
    pub report_count: i64,
}

#[derive(Serialize)]
pub struct AlgorithmSignalCount {
    pub signal: String,
    pub count: usize,
}

#[derive(Serialize, Clone)]
pub struct AdminPolicyItem {
    pub warn_threshold: i64,
    pub block_threshold: i64,
    pub high_value_threshold: f64,
    pub auto_block_active_call_new_payee: bool,
    pub updated_by: String,
    pub updated_at: String,
}

#[derive(Serialize, Clone)]
pub struct AuditLogItem {
    pub id: i64,
    pub actor: String,
    pub action: String,
    pub target_id: String,
    pub details: String,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct AdminOverviewResponse {
    pub total_checked: usize,
    pub total_blocked: usize,
    pub total_warned: usize,
    pub total_passed: usize,
    pub total_protected_amount: f64,
    pub avg_latency_ms: f64,
    pub live_transactions: Vec<DashboardTxnItem>,
    pub mule_watch: Vec<MuleWatchItem>,
    pub algorithm_breakdown: Vec<AlgorithmSignalCount>,
    pub support_queue: Vec<SupportTicketItem>,
    pub policy: AdminPolicyItem,
    pub audit_logs: Vec<AuditLogItem>,
    pub complaint_count: i64,
}

#[derive(Deserialize)]
pub struct ToggleAutoPayRequest {
    pub enabled: bool,
}

#[derive(Deserialize)]
pub struct CreateAutoPayRequest {
    pub user_id: Option<String>,
    pub merchant_name: String,
    pub merchant_vpa: String,
    pub category: String,
    pub max_amount: f64,
    pub frequency: String,
}

#[derive(Deserialize)]
pub struct LinkAccountRequest {
    pub user_id: Option<String>,
    pub bank_name: String,
    pub last4: String,
    pub upi_id: String,
    pub ifsc: String,
    pub initial_balance: Option<f64>,
}

#[derive(Deserialize)]
pub struct AccountActionRequest {
    pub action: String, // CHECK_BALANCE | SET_PRIMARY | FREEZE | UNFREEZE
}

#[derive(Deserialize)]
pub struct CreateTicketRequest {
    pub user_id: Option<String>,
    pub txn_id: Option<String>,
    pub category: String,
    pub subject: String,
    pub message: String,
    pub channel: Option<String>,
}

#[derive(Deserialize)]
pub struct PostTicketMessageRequest {
    pub sender_role: String, // CUSTOMER | COMPANY_AGENT
    pub sender_name: Option<String>,
    pub body: String,
}

#[derive(Deserialize)]
pub struct ReportSpamRequest {
    pub user_id: Option<String>,
    pub sender: String,
    pub channel: String,
    pub content: String,
}

#[derive(Deserialize)]
pub struct SpamActionRequest {
    pub action_status: String, // BLOCKED_SENDER | CONFIRMED_SPAM | MARKED_SAFE
}

#[derive(Deserialize)]
pub struct UpdateRbiSettingsRequest {
    pub user_id: Option<String>,
    pub daily_upi_cap: f64,
    pub per_txn_cap: f64,
    pub block_collect_requests: bool,
    pub international_upi_enabled: bool,
}

#[derive(Deserialize)]
pub struct FlagPayeeRequest {
    pub vpa: String,
    pub name: Option<String>,
    pub mule_flag: bool,
    pub mule_reason: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdateTicketStatusRequest {
    pub status: String,
    pub assigned_agent: Option<String>,
}

#[derive(Deserialize)]
pub struct TxnOverrideRequest {
    pub action: String, // HOLD_SETTLEMENT | CONFIRM_FRAUD_BLOCK_VPA | APPROVE_GENUINE
    pub reason: Option<String>,
    pub agent_name: Option<String>,
}

#[derive(Deserialize)]
pub struct UpdatePolicyRequest {
    pub warn_threshold: i64,
    pub block_threshold: i64,
    pub high_value_threshold: f64,
    pub auto_block_active_call_new_payee: bool,
    pub updated_by: Option<String>,
}

#[derive(Deserialize)]
pub struct AdminLoginRequest {
    pub agent_id: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct AdminLoginResponse {
    pub ok: bool,
    pub role: String,
    pub agent_id: String,
    pub agent_name: String,
    pub department: String,
    pub session_token: String,
}

#[derive(Deserialize)]
pub struct CustomerOtpRequest {
    pub mobile: String,
    pub account_number: String,
}

#[derive(Serialize)]
pub struct CustomerOtpResponse {
    pub ok: bool,
    pub masked_mobile: String,
    pub masked_account: String,
    pub demo_otp: String,
    pub expires_in_seconds: i64,
}

#[derive(Deserialize)]
pub struct CustomerVerifyRequest {
    pub mobile: String,
    pub account_number: String,
    pub otp: String,
}

#[derive(Serialize)]
pub struct CustomerVerifyResponse {
    pub ok: bool,
    pub role: String,
    pub user_id: String,
    pub customer_name: String,
    pub masked_mobile: String,
    pub masked_account: String,
    pub session_token: String,
}

fn log_audit(conn: &Connection, actor: &str, action: &str, target_id: &str, details: &str) {
    let _ = conn.execute(
        "INSERT INTO audit_logs (actor, action, target_id, details, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![actor, action, target_id, details, now_iso()],
    );
}

fn ensure_dashboard_tables_and_seed(conn: &Connection, user_id: &str) -> Result<(), rusqlite::Error> {
    conn.execute_batch(db::SCHEMA)?;
    let ts = now_iso();

    let acc_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM linked_accounts WHERE user_id = ?1",
        params![user_id],
        |r| r.get(0),
    )?;
    if acc_count == 0 {
        let seed_accs = [
            ("1", "HDFC Bank", "XXXX-XXXX-4821", "arjun.mehta@paytm", "HDFC0001204", 148250.75, 100000.0, 18450.0, 1),
            ("2", "ICICI Bank", "XXXX-XXXX-9014", "arjun.savings@okicici", "ICIC0000391", 64200.00, 50000.0, 4200.0, 0),
            ("3", "State Bank of India", "XXXX-XXXX-3317", "arjun.sbi@ybl", "SBIN0004521", 31890.40, 50000.0, 0.0, 0),
        ];
        for (suffix, bank, masked, upi, ifsc, bal, lim, used, prim) in seed_accs {
            conn.execute(
                "INSERT OR IGNORE INTO linked_accounts
                 (account_id, user_id, bank_name, masked_account, upi_id, ifsc, balance, daily_limit, daily_used, is_primary, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'ACTIVE')",
                params![format!("acc_{user_id}_{suffix}"), user_id, bank, masked, upi, ifsc, bal, lim, used, prim],
            )?;
        }
    }

    let mp_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM autopay_mandates WHERE user_id = ?1",
        params![user_id],
        |r| r.get(0),
    )?;
    if mp_count == 0 {
        let next_month = (now_ist() + ChronoDuration::days(12)).format("%Y-%m-%d").to_string();
        let next_week = (now_ist() + ChronoDuration::days(5)).format("%Y-%m-%d").to_string();
        let next_bill = (now_ist() + ChronoDuration::days(18)).format("%Y-%m-%d").to_string();
        let defaults = [
            ("ap_sip_01", "Nifty 50 Index SIP", "cams.mf@paytm", "Mutual Fund SIP", 5000.0, "MONTHLY", next_month.as_str(), 1),
            ("ap_elec_02", "Tata Power Electricity", "tatapower.bbps@paytm", "Utility Bill", 3500.0, "MONTHLY", next_bill.as_str(), 1),
            ("ap_ott_03", "StreamBox Family Plan", "streambox@hdfcbank", "Subscription", 649.0, "MONTHLY", next_week.as_str(), 1),
            ("ap_ins_04", "Term Life Insurance", "hdfclife.autopay@paytm", "Insurance", 1850.0, "MONTHLY", next_month.as_str(), 0),
        ];
        for (id, name, vpa, cat, max_amt, freq, next_dt, enabled) in defaults {
            conn.execute(
                "INSERT OR IGNORE INTO autopay_mandates
                 (mandate_id, user_id, merchant_name, merchant_vpa, category, max_amount, frequency, next_debit_date, enabled, last_updated)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![id, user_id, name, vpa, cat, max_amt, freq, next_dt, enabled, ts],
            )?;
        }
    }

    let spam_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM spam_messages WHERE user_id = ?1",
        params![user_id],
        |r| r.get(0),
    )?;
    if spam_count == 0 {
        let seed_spam = [
            (
                "MSG-901",
                "+91-98XXX-44120",
                "SMS",
                "Dear customer, your Paytm KYC will expire in 2 hours. Update PAN immediately at bit.ly/kyc-verify-now to avoid account block.",
                "KYC_PHISHING",
                94,
                "FLAGGED",
            ),
            (
                "MSG-902",
                "VM-ELECTR",
                "SMS",
                "URGENT: Your electricity power will be disconnected tonight at 9:30 PM due to unpaid bill. Call officer 91234XXXXX immediately.",
                "UTILITY_DISCONNECT_SCAM",
                91,
                "BLOCKED_SENDER",
            ),
            (
                "MSG-903",
                "WhatsApp +91-70XXX-11809",
                "WHATSAPP",
                "CBI Cyber Cell Notice: Aadhaar linked to money laundering parcel. Stay on video call for digital verification.",
                "DIGITAL_ARREST_COERCION",
                98,
                "FLAGGED",
            ),
        ];
        for (id, sender, chan, content, cat, risk, status) in seed_spam {
            conn.execute(
                "INSERT OR IGNORE INTO spam_messages
                 (msg_id, user_id, sender, channel, content, detected_category, risk_score, action_status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, user_id, sender, chan, content, cat, risk, status, ts],
            )?;
        }
    }

    let tkt_count: i64 = conn.query_row("SELECT COUNT(*) FROM support_tickets", [], |r| r.get(0))?;
    if tkt_count == 0 {
        let sla = (now_ist() + ChronoDuration::hours(24)).to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO support_tickets
             (ticket_id, user_id, txn_id, category, subject, message, status, channel, assigned_agent, sla_deadline, created_at)
             VALUES (?1, ?2, NULL, 'SUSPICIOUS_SMS', 'Fake KYC expiry SMS received',
                     'Received SMS claiming Paytm KYC expires tonight with unknown link. Please confirm if genuine.',
                     'IN_REVIEW', 'HUMAN_CHAT', 'Priya Nair (Fraud Desk)', ?3, ?4)",
            params!["TKT-1042", user_id, sla, ts],
        )?;
        conn.execute(
            "INSERT INTO ticket_messages (ticket_id, sender_role, sender_name, body, created_at)
             VALUES (?1, 'CUSTOMER', 'Arjun Mehta', 'Received SMS claiming KYC expires tonight with a bit.ly link. Should I ignore it?', ?2)",
            params!["TKT-1042", ts],
        )?;
        conn.execute(
            "INSERT INTO ticket_messages (ticket_id, sender_role, sender_name, body, created_at)
             VALUES (?1, 'COMPANY_AGENT', 'Priya Nair (Fraud Desk)', 'Confirmed phishing attempt. Do NOT click the link. We have added the sender to our spam blocklist and confirmed your KYC is verified.', ?2)",
            params!["TKT-1042", ts],
        )?;
    }

    conn.execute(
        "INSERT OR IGNORE INTO rbi_user_settings
         (user_id, daily_upi_cap, per_txn_cap, block_collect_requests, international_upi_enabled, new_payee_cooloff_hours, updated_at)
         VALUES (?1, 100000.0, 50000.0, 0, 0, 24, ?2)",
        params![user_id, ts],
    )?;

    conn.execute(
        "INSERT OR IGNORE INTO admin_policies
         (policy_id, warn_threshold, block_threshold, high_value_threshold, auto_block_active_call_new_payee, updated_by, updated_at)
         VALUES ('default', 40, 75, 25000.0, 1, 'System Chief Risk Officer', ?1)",
        params![ts],
    )?;

    let audit_count: i64 = conn.query_row("SELECT COUNT(*) FROM audit_logs", [], |r| r.get(0))?;
    if audit_count == 0 {
        log_audit(
            conn,
            "System Risk Engine",
            "POLICY_INIT",
            "default",
            "Initialized RBI Digital Payment Security Controls & ML anomaly thresholds (WARN>=40, BLOCK>=75)",
        );
    }

    Ok(())
}

fn fetch_transactions(conn: &Connection, user_filter: Option<&str>, limit: i64) -> Result<Vec<DashboardTxnItem>, rusqlite::Error> {
    let sql_all = "SELECT
        c.txn_id, c.user_id, c.payee_vpa, c.payee_name, c.amount, c.txn_type,
        c.note, c.shared_message, c.on_active_call, c.model_score, c.risk_score,
        c.decision, c.scam_type, c.cooloff_seconds, c.latency_ms,
        c.reasons_json, c.guardrails_json, c.features_json, c.created_at,
        (SELECT a.action FROM actions a WHERE a.txn_id = c.txn_id ORDER BY a.id DESC LIMIT 1) AS last_action
        FROM checks c
        ORDER BY c.created_at DESC, c.txn_id DESC
        LIMIT ?1";

    let sql_user = "SELECT
        c.txn_id, c.user_id, c.payee_vpa, c.payee_name, c.amount, c.txn_type,
        c.note, c.shared_message, c.on_active_call, c.model_score, c.risk_score,
        c.decision, c.scam_type, c.cooloff_seconds, c.latency_ms,
        c.reasons_json, c.guardrails_json, c.features_json, c.created_at,
        (SELECT a.action FROM actions a WHERE a.txn_id = c.txn_id ORDER BY a.id DESC LIMIT 1) AS last_action
        FROM checks c
        WHERE c.user_id = ?1
        ORDER BY c.created_at DESC, c.txn_id DESC
        LIMIT ?2";

    let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<DashboardTxnItem> {
        let reasons_str: String = r.get(15)?;
        let guardrails_str: String = r.get(16)?;
        let features_str: String = r.get(17)?;
        let raw_decision: String = r.get(11)?;
        let raw_scam: String = r.get(12)?;
        let reasons: Vec<serde_json::Value> = serde_json::from_str(&reasons_str).unwrap_or_default();
        let guardrails: Vec<String> = serde_json::from_str(&guardrails_str).unwrap_or_default();
        let features: serde_json::Value = serde_json::from_str(&features_str).unwrap_or(serde_json::json!({}));

        Ok(DashboardTxnItem {
            txn_id: r.get(0)?,
            user_id: r.get(1)?,
            payee_vpa: r.get(2)?,
            payee_name: r.get(3)?,
            amount: r.get(4)?,
            txn_type: r.get(5)?,
            note: r.get(6)?,
            shared_message: r.get(7)?,
            on_active_call: r.get::<_, i64>(8)? != 0,
            model_score: r.get(9)?,
            risk_score: r.get(10)?,
            decision: raw_decision.trim().to_uppercase(),
            scam_type: raw_scam.trim().to_uppercase(),
            cooloff_seconds: r.get(13)?,
            latency_ms: r.get(14)?,
            reasons,
            guardrails,
            features,
            created_at: r.get(18)?,
            last_action: r.get(19)?,
        })
    };

    let mut items = Vec::new();
    if let Some(uid) = user_filter {
        let mut stmt = conn.prepare(sql_user)?;
        let rows = stmt.query_map(params![uid, limit], map_row)?;
        for row in rows {
            items.push(row?);
        }
    } else {
        let mut stmt = conn.prepare(sql_all)?;
        let rows = stmt.query_map(params![limit], map_row)?;
        for row in rows {
            items.push(row?);
        }
    }
    Ok(items)
}

fn fetch_ticket_messages(conn: &Connection, ticket_id: &str) -> Vec<TicketMessageItem> {
    let Ok(mut stmt) = conn.prepare(
        "SELECT id, ticket_id, sender_role, sender_name, body, created_at
         FROM ticket_messages WHERE ticket_id = ?1 ORDER BY id ASC",
    ) else {
        return Vec::new();
    };
    stmt.query_map(params![ticket_id], |r| {
        Ok(TicketMessageItem {
            id: r.get(0)?,
            ticket_id: r.get(1)?,
            sender_role: r.get(2)?,
            sender_name: r.get(3)?,
            body: r.get(4)?,
            created_at: r.get(5)?,
        })
    })
    .map(|rows| rows.filter_map(Result::ok).collect())
    .unwrap_or_default()
}

fn fetch_tickets(conn: &Connection, user_filter: Option<&str>) -> Result<Vec<SupportTicketItem>, rusqlite::Error> {
    let mut items = Vec::new();
    let sql = if user_filter.is_some() {
        "SELECT ticket_id, user_id, txn_id, category, subject, message, status, channel, assigned_agent, sla_deadline, created_at
         FROM support_tickets WHERE user_id = ?1 ORDER BY created_at DESC"
    } else {
        "SELECT ticket_id, user_id, txn_id, category, subject, message, status, channel, assigned_agent, sla_deadline, created_at
         FROM support_tickets ORDER BY created_at DESC"
    };
    let mut stmt = conn.prepare(sql)?;
    let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<SupportTicketItem> {
        let tid: String = r.get(0)?;
        Ok(SupportTicketItem {
            ticket_id: tid,
            user_id: r.get(1)?,
            txn_id: r.get(2)?,
            category: r.get(3)?,
            subject: r.get(4)?,
            message: r.get(5)?,
            status: r.get(6)?,
            channel: r.get(7)?,
            assigned_agent: r.get(8)?,
            sla_deadline: r.get(9)?,
            created_at: r.get(10)?,
            messages: Vec::new(),
        })
    };
    if let Some(uid) = user_filter {
        let rows = stmt.query_map(params![uid], map_row)?;
        for row in rows {
            items.push(row?);
        }
    } else {
        let rows = stmt.query_map([], map_row)?;
        for row in rows {
            items.push(row?);
        }
    }
    for item in &mut items {
        item.messages = fetch_ticket_messages(conn, &item.ticket_id);
    }
    Ok(items)
}

pub async fn customer_overview(
    State(state): State<AppState>,
    Query(query): Query<CustomerQuery>,
) -> Result<Json<CustomerOverviewResponse>, ApiError> {
    let user_id = query.user_id.unwrap_or_else(|| DEMO_USER.to_string());
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, &user_id)
        .map_err(|e| ApiError::internal(format!("Dashboard seed error: {e}")))?;

    let mut acc_stmt = conn
        .prepare(
            "SELECT account_id, bank_name, masked_account, upi_id, ifsc, balance, daily_limit, daily_used, is_primary, status
             FROM linked_accounts WHERE user_id = ?1 ORDER BY is_primary DESC, bank_name ASC",
        )
        .map_err(|e| ApiError::internal(format!("Account query error: {e}")))?;
    let accounts: Vec<LinkedAccountItem> = acc_stmt
        .query_map(params![user_id], |r| {
            Ok(LinkedAccountItem {
                account_id: r.get(0)?,
                bank_name: r.get(1)?,
                masked_account: r.get(2)?,
                upi_id: r.get(3)?,
                ifsc: r.get(4)?,
                balance: r.get(5)?,
                daily_limit: r.get(6)?,
                daily_used: r.get(7)?,
                is_primary: r.get::<_, i64>(8)? != 0,
                status: r.get(9)?,
            })
        })
        .map_err(|e| ApiError::internal(format!("Account map error: {e}")))?
        .filter_map(Result::ok)
        .collect();

    let total_balance: f64 = accounts.iter().map(|a| a.balance).sum();
    let total_daily_limit: f64 = accounts.iter().map(|a| a.daily_limit).sum();
    let total_daily_used: f64 = accounts.iter().map(|a| a.daily_used).sum();

    let mut ap_stmt = conn
        .prepare(
            "SELECT mandate_id, merchant_name, merchant_vpa, category, max_amount, frequency, next_debit_date, enabled, last_updated
             FROM autopay_mandates WHERE user_id = ?1 ORDER BY merchant_name ASC",
        )
        .map_err(|e| ApiError::internal(format!("AutoPay query error: {e}")))?;
    let autopay_mandates: Vec<AutoPayMandateItem> = ap_stmt
        .query_map(params![user_id], |r| {
            Ok(AutoPayMandateItem {
                mandate_id: r.get(0)?,
                merchant_name: r.get(1)?,
                merchant_vpa: r.get(2)?,
                category: r.get(3)?,
                max_amount: r.get(4)?,
                frequency: r.get(5)?,
                next_debit_date: r.get(6)?,
                enabled: r.get::<_, i64>(7)? != 0,
                last_updated: r.get(8)?,
            })
        })
        .map_err(|e| ApiError::internal(format!("AutoPay map error: {e}")))?
        .filter_map(Result::ok)
        .collect();

    let mut transactions = fetch_transactions(&conn, Some(&user_id), 80)
        .map_err(|e| ApiError::internal(format!("Transactions query error: {e}")))?;
    if transactions.is_empty() {
        transactions = fetch_transactions(&conn, None, 80)
            .map_err(|e| ApiError::internal(format!("Transactions fallback error: {e}")))?;
    }

    let genuine_count = transactions.iter().filter(|t| t.decision == "PASS").count();
    let flagged_count = transactions.iter().filter(|t| t.decision == "WARN").count();
    let blocked_count = transactions.iter().filter(|t| t.decision == "BLOCK").count();
    let total_amount: f64 = transactions.iter().map(|t| t.amount).sum();
    let genuine_amount: f64 = transactions
        .iter()
        .filter(|t| t.decision == "PASS")
        .map(|t| t.amount)
        .sum();
    let protected_amount: f64 = transactions
        .iter()
        .filter(|t| t.decision == "BLOCK" || t.decision == "WARN")
        .map(|t| t.amount)
        .sum();

    let mut spam_stmt = conn
        .prepare(
            "SELECT msg_id, sender, channel, content, detected_category, risk_score, action_status, created_at
             FROM spam_messages WHERE user_id = ?1 ORDER BY created_at DESC",
        )
        .map_err(|e| ApiError::internal(format!("Spam query error: {e}")))?;
    let spam_messages: Vec<SpamMessageItem> = spam_stmt
        .query_map(params![user_id], |r| {
            Ok(SpamMessageItem {
                msg_id: r.get(0)?,
                sender: r.get(1)?,
                channel: r.get(2)?,
                content: r.get(3)?,
                detected_category: r.get(4)?,
                risk_score: r.get(5)?,
                action_status: r.get(6)?,
                created_at: r.get(7)?,
            })
        })
        .map_err(|e| ApiError::internal(format!("Spam map error: {e}")))?
        .filter_map(Result::ok)
        .collect();

    let support_tickets = fetch_tickets(&conn, Some(&user_id))
        .map_err(|e| ApiError::internal(format!("Tickets query error: {e}")))?;

    let dpdp_consent: bool = conn
        .query_row(
            "SELECT consent FROM users WHERE user_id = ?1",
            params![user_id],
            |r| r.get::<_, i64>(0),
        )
        .map(|c| c != 0)
        .unwrap_or(false);

    let (daily_upi_cap, per_txn_cap, block_collect_requests, international_upi_enabled, cooling_off_new_payee_hours) = conn
        .query_row(
            "SELECT daily_upi_cap, per_txn_cap, block_collect_requests, international_upi_enabled, new_payee_cooloff_hours
             FROM rbi_user_settings WHERE user_id = ?1",
            params![user_id],
            |r| {
                Ok((
                    r.get::<_, f64>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, i64>(2)? != 0,
                    r.get::<_, i64>(3)? != 0,
                    r.get::<_, i64>(4)?,
                ))
            },
        )
        .unwrap_or((100_000.0, 50_000.0, false, false, 24));

    Ok(Json(CustomerOverviewResponse {
        user_id,
        accounts,
        total_balance,
        total_daily_limit,
        total_daily_used,
        autopay_mandates,
        payment_summary: PaymentSummary {
            total_count: transactions.len(),
            genuine_count,
            flagged_count,
            blocked_count,
            total_amount,
            genuine_amount,
            protected_amount,
        },
        transactions,
        spam_messages,
        support_tickets,
        rbi_controls: RbiControls {
            dpdp_consent,
            daily_upi_cap,
            per_txn_cap,
            block_collect_requests,
            international_upi_enabled,
            cooling_off_new_payee_hours,
            zero_liability_window_days: 3,
            cyber_helpline: "1930".to_string(),
            ombudsman_escalation_days: 30,
        },
    }))
}

pub async fn link_account(
    State(state): State<AppState>,
    Json(req): Json<LinkAccountRequest>,
) -> Result<Json<LinkedAccountItem>, ApiError> {
    if req.bank_name.trim().is_empty() || req.upi_id.trim().is_empty() || !req.upi_id.contains('@') {
        return Err(ApiError::validation("Valid bank_name and upi_id are required"));
    }
    let user_id = req.user_id.unwrap_or_else(|| DEMO_USER.to_string());
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, &user_id)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let code: u32 = rand::Rng::gen_range(&mut rand::thread_rng(), 1000..9999);
    let account_id = format!("acc_{user_id}_{code}");
    let last4: String = req.last4.chars().filter(|c| c.is_ascii_digit()).take(4).collect();
    let masked_account = format!("XXXX-XXXX-{}", if last4.is_empty() { "7788" } else { &last4 });
    let balance = req.initial_balance.unwrap_or(25000.0).max(0.0);

    conn.execute(
        "INSERT INTO linked_accounts
         (account_id, user_id, bank_name, masked_account, upi_id, ifsc, balance, daily_limit, daily_used, is_primary, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 50000.0, 0.0, 0, 'ACTIVE')",
        params![account_id, user_id, req.bank_name.trim(), masked_account, req.upi_id.trim(), req.ifsc.trim().to_uppercase(), balance],
    )
    .map_err(|e| ApiError::internal(format!("Insert account error: {e}")))?;

    log_audit(&conn, &user_id, "ACCOUNT_LINKED", &account_id, &format!("Linked {} ({})", req.bank_name, masked_account));

    Ok(Json(LinkedAccountItem {
        account_id,
        bank_name: req.bank_name,
        masked_account,
        upi_id: req.upi_id,
        ifsc: req.ifsc.to_uppercase(),
        balance,
        daily_limit: 50000.0,
        daily_used: 0.0,
        is_primary: false,
        status: "ACTIVE".to_string(),
    }))
}

pub async fn account_action(
    State(state): State<AppState>,
    Path(account_id): Path<String>,
    Json(req): Json<AccountActionRequest>,
) -> Result<Json<LinkedAccountItem>, ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, DEMO_USER)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    match req.action.as_str() {
        "SET_PRIMARY" => {
            conn.execute("UPDATE linked_accounts SET is_primary = 0 WHERE user_id = (SELECT user_id FROM linked_accounts WHERE account_id = ?1)", params![account_id])
                .map_err(|e| ApiError::internal(format!("Primary reset error: {e}")))?;
            conn.execute("UPDATE linked_accounts SET is_primary = 1 WHERE account_id = ?1", params![account_id])
                .map_err(|e| ApiError::internal(format!("Set primary error: {e}")))?;
        }
        "FREEZE" => {
            conn.execute("UPDATE linked_accounts SET status = 'FROZEN' WHERE account_id = ?1", params![account_id])
                .map_err(|e| ApiError::internal(format!("Freeze error: {e}")))?;
            log_audit(&conn, "Customer", "ACCOUNT_UPI_FROZEN", &account_id, "Customer froze UPI debits on account");
        }
        "UNFREEZE" => {
            conn.execute("UPDATE linked_accounts SET status = 'ACTIVE' WHERE account_id = ?1", params![account_id])
                .map_err(|e| ApiError::internal(format!("Unfreeze error: {e}")))?;
            log_audit(&conn, "Customer", "ACCOUNT_UPI_UNFROZEN", &account_id, "Customer re-enabled UPI on account");
        }
        _ => {}
    }

    let item = conn
        .query_row(
            "SELECT account_id, bank_name, masked_account, upi_id, ifsc, balance, daily_limit, daily_used, is_primary, status
             FROM linked_accounts WHERE account_id = ?1",
            params![account_id],
            |r| {
                Ok(LinkedAccountItem {
                    account_id: r.get(0)?,
                    bank_name: r.get(1)?,
                    masked_account: r.get(2)?,
                    upi_id: r.get(3)?,
                    ifsc: r.get(4)?,
                    balance: r.get(5)?,
                    daily_limit: r.get(6)?,
                    daily_used: r.get(7)?,
                    is_primary: r.get::<_, i64>(8)? != 0,
                    status: r.get(9)?,
                })
            },
        )
        .map_err(|_| ApiError::not_found("NOT_FOUND", "Account not found"))?;
    Ok(Json(item))
}

pub async fn create_autopay(
    State(state): State<AppState>,
    Json(req): Json<CreateAutoPayRequest>,
) -> Result<Json<AutoPayMandateItem>, ApiError> {
    if req.merchant_name.trim().is_empty() || !req.merchant_vpa.contains('@') || req.max_amount <= 0.0 {
        return Err(ApiError::validation("Valid merchant_name, merchant_vpa, and max_amount > 0 are required"));
    }
    let user_id = req.user_id.unwrap_or_else(|| DEMO_USER.to_string());
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, &user_id)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let code: u32 = rand::Rng::gen_range(&mut rand::thread_rng(), 1000..9999);
    let mandate_id = format!("ap_{code}");
    let next_debit_date = (now_ist() + ChronoDuration::days(30)).format("%Y-%m-%d").to_string();
    let ts = now_iso();

    conn.execute(
        "INSERT INTO autopay_mandates
         (mandate_id, user_id, merchant_name, merchant_vpa, category, max_amount, frequency, next_debit_date, enabled, last_updated)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9)",
        params![
            mandate_id,
            user_id,
            req.merchant_name.trim(),
            req.merchant_vpa.trim(),
            req.category.trim(),
            req.max_amount,
            req.frequency.trim().to_uppercase(),
            next_debit_date,
            ts
        ],
    )
    .map_err(|e| ApiError::internal(format!("Insert AutoPay error: {e}")))?;

    log_audit(&conn, &user_id, "AUTOPAY_CREATED", &mandate_id, &format!("Authorized {} up to ₹{:.0}", req.merchant_name, req.max_amount));

    Ok(Json(AutoPayMandateItem {
        mandate_id,
        merchant_name: req.merchant_name,
        merchant_vpa: req.merchant_vpa,
        category: req.category,
        max_amount: req.max_amount,
        frequency: req.frequency.to_uppercase(),
        next_debit_date,
        enabled: true,
        last_updated: ts,
    }))
}

pub async fn toggle_autopay(
    State(state): State<AppState>,
    Path(mandate_id): Path<String>,
    Json(req): Json<ToggleAutoPayRequest>,
) -> Result<Json<AutoPayMandateItem>, ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, DEMO_USER)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;
    let ts = now_iso();
    let updated = conn
        .execute(
            "UPDATE autopay_mandates SET enabled = ?1, last_updated = ?2 WHERE mandate_id = ?3",
            params![if req.enabled { 1 } else { 0 }, ts, mandate_id],
        )
        .map_err(|e| ApiError::internal(format!("Update AutoPay error: {e}")))?;
    if updated == 0 {
        return Err(ApiError::not_found("NOT_FOUND", "AutoPay mandate not found"));
    }

    log_audit(
        &conn,
        "Customer",
        if req.enabled { "AUTOPAY_ENABLED" } else { "AUTOPAY_PAUSED" },
        &mandate_id,
        "Customer toggled UPI AutoPay mandate",
    );

    let item = conn
        .query_row(
            "SELECT mandate_id, merchant_name, merchant_vpa, category, max_amount, frequency, next_debit_date, enabled, last_updated
             FROM autopay_mandates WHERE mandate_id = ?1",
            params![mandate_id],
            |r| {
                Ok(AutoPayMandateItem {
                    mandate_id: r.get(0)?,
                    merchant_name: r.get(1)?,
                    merchant_vpa: r.get(2)?,
                    category: r.get(3)?,
                    max_amount: r.get(4)?,
                    frequency: r.get(5)?,
                    next_debit_date: r.get(6)?,
                    enabled: r.get::<_, i64>(7)? != 0,
                    last_updated: r.get(8)?,
                })
            },
        )
        .map_err(|e| ApiError::internal(format!("Fetch AutoPay error: {e}")))?;
    Ok(Json(item))
}

pub async fn delete_autopay(
    State(state): State<AppState>,
    Path(mandate_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    let deleted = conn
        .execute("DELETE FROM autopay_mandates WHERE mandate_id = ?1", params![mandate_id])
        .map_err(|e| ApiError::internal(format!("Delete AutoPay error: {e}")))?;
    if deleted == 0 {
        return Err(ApiError::not_found("NOT_FOUND", "AutoPay mandate not found"));
    }
    log_audit(&conn, "Customer", "AUTOPAY_REVOKED", &mandate_id, "Customer permanently revoked mandate");
    Ok(Json(serde_json::json!({ "ok": true, "mandate_id": mandate_id })))
}

fn classify_spam_rule_based(content: &str) -> (&'static str, i64) {
    let lower = content.to_lowercase();
    if ["cbi", "police", "digital arrest", "warrant", "narcotics", "customs"]
        .iter()
        .any(|k| lower.contains(k))
    {
        return ("DIGITAL_ARREST_COERCION", 96);
    }
    if ["kyc", "pan", "aadhaar", "expire", "blocked", "suspend", "bit.ly", "tinyurl", "apk"]
        .iter()
        .any(|k| lower.contains(k))
    {
        return ("KYC_OR_LINK_PHISHING", 92);
    }
    if ["electricity", "disconnect", "power cut", "bill pending"]
        .iter()
        .any(|k| lower.contains(k))
    {
        return ("UTILITY_DISCONNECT_SCAM", 89);
    }
    if ["lottery", "prize", "cashback", "won", "claim", "qr"]
        .iter()
        .any(|k| lower.contains(k))
    {
        return ("REWARD_OR_QR_TRAP", 84);
    }
    ("SUSPICIOUS_SOLICITATION", 62)
}

pub async fn report_spam(
    State(state): State<AppState>,
    Json(req): Json<ReportSpamRequest>,
) -> Result<Json<SpamMessageItem>, ApiError> {
    if req.sender.trim().is_empty() || req.content.trim().is_empty() {
        return Err(ApiError::validation("sender and content are required"));
    }
    let user_id = req.user_id.unwrap_or_else(|| DEMO_USER.to_string());
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, &user_id)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let code: u32 = rand::Rng::gen_range(&mut rand::thread_rng(), 100..999);
    let msg_id = format!("MSG-{code}");
    let (cat, risk) = classify_spam_rule_based(&req.content);
    let ts = now_iso();

    conn.execute(
        "INSERT INTO spam_messages
         (msg_id, user_id, sender, channel, content, detected_category, risk_score, action_status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'FLAGGED', ?8)",
        params![msg_id, user_id, req.sender.trim(), req.channel.trim().to_uppercase(), req.content.trim(), cat, risk, ts],
    )
    .map_err(|e| ApiError::internal(format!("Insert spam error: {e}")))?;

    Ok(Json(SpamMessageItem {
        msg_id,
        sender: req.sender,
        channel: req.channel.to_uppercase(),
        content: req.content,
        detected_category: cat.to_string(),
        risk_score: risk,
        action_status: "FLAGGED".to_string(),
        created_at: ts,
    }))
}

pub async fn update_spam_action(
    State(state): State<AppState>,
    Path(msg_id): Path<String>,
    Json(req): Json<SpamActionRequest>,
) -> Result<Json<SpamMessageItem>, ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    let updated = conn
        .execute(
            "UPDATE spam_messages SET action_status = ?1 WHERE msg_id = ?2",
            params![req.action_status, msg_id],
        )
        .map_err(|e| ApiError::internal(format!("Update spam error: {e}")))?;
    if updated == 0 {
        return Err(ApiError::not_found("NOT_FOUND", "Spam message not found"));
    }
    let item = conn
        .query_row(
            "SELECT msg_id, sender, channel, content, detected_category, risk_score, action_status, created_at
             FROM spam_messages WHERE msg_id = ?1",
            params![msg_id],
            |r| {
                Ok(SpamMessageItem {
                    msg_id: r.get(0)?,
                    sender: r.get(1)?,
                    channel: r.get(2)?,
                    content: r.get(3)?,
                    detected_category: r.get(4)?,
                    risk_score: r.get(5)?,
                    action_status: r.get(6)?,
                    created_at: r.get(7)?,
                })
            },
        )
        .map_err(|e| ApiError::internal(format!("Fetch spam error: {e}")))?;
    Ok(Json(item))
}

pub async fn update_rbi_settings(
    State(state): State<AppState>,
    Json(req): Json<UpdateRbiSettingsRequest>,
) -> Result<Json<RbiControls>, ApiError> {
    if req.daily_upi_cap <= 0.0 || req.daily_upi_cap > 100_000.0 || req.per_txn_cap <= 0.0 || req.per_txn_cap > req.daily_upi_cap {
        return Err(ApiError::validation("NPCI caps must satisfy 0 < per_txn_cap <= daily_upi_cap <= 100000"));
    }
    let user_id = req.user_id.unwrap_or_else(|| DEMO_USER.to_string());
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, &user_id)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let ts = now_iso();
    conn.execute(
        "INSERT INTO rbi_user_settings
         (user_id, daily_upi_cap, per_txn_cap, block_collect_requests, international_upi_enabled, new_payee_cooloff_hours, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 24, ?6)
         ON CONFLICT(user_id) DO UPDATE SET
           daily_upi_cap = excluded.daily_upi_cap,
           per_txn_cap = excluded.per_txn_cap,
           block_collect_requests = excluded.block_collect_requests,
           international_upi_enabled = excluded.international_upi_enabled,
           updated_at = excluded.updated_at",
        params![
            user_id,
            req.daily_upi_cap,
            req.per_txn_cap,
            if req.block_collect_requests { 1 } else { 0 },
            if req.international_upi_enabled { 1 } else { 0 },
            ts
        ],
    )
    .map_err(|e| ApiError::internal(format!("Update RBI settings error: {e}")))?;

    log_audit(
        &conn,
        &user_id,
        "RBI_CONTROLS_UPDATED",
        &user_id,
        &format!(
            "daily_cap=₹{:.0}, per_txn_cap=₹{:.0}, block_collect={}, intl_upi={}",
            req.daily_upi_cap, req.per_txn_cap, req.block_collect_requests, req.international_upi_enabled
        ),
    );

    let dpdp_consent: bool = conn
        .query_row("SELECT consent FROM users WHERE user_id = ?1", params![user_id], |r| r.get::<_, i64>(0))
        .map(|c| c != 0)
        .unwrap_or(false);

    Ok(Json(RbiControls {
        dpdp_consent,
        daily_upi_cap: req.daily_upi_cap,
        per_txn_cap: req.per_txn_cap,
        block_collect_requests: req.block_collect_requests,
        international_upi_enabled: req.international_upi_enabled,
        cooling_off_new_payee_hours: 24,
        zero_liability_window_days: 3,
        cyber_helpline: "1930".to_string(),
        ombudsman_escalation_days: 30,
    }))
}

pub async fn create_support_ticket(
    State(state): State<AppState>,
    Json(req): Json<CreateTicketRequest>,
) -> Result<Json<SupportTicketItem>, ApiError> {
    if req.subject.trim().is_empty() || req.message.trim().is_empty() {
        return Err(ApiError::validation("subject and message are required"));
    }
    let user_id = req.user_id.unwrap_or_else(|| DEMO_USER.to_string());
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, &user_id)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let code: u32 = rand::Rng::gen_range(&mut rand::thread_rng(), 100_000..999_999);
    let ticket_id = format!("TKT-{code}");
    let channel = req.channel.unwrap_or_else(|| "HUMAN_CHAT".to_string());
    let ts = now_iso();
    let sla_hours = if req.category.to_uppercase().contains("FRAUD") { 4 } else { 24 };
    let sla_deadline = (now_ist() + ChronoDuration::hours(sla_hours)).to_rfc3339();

    conn.execute(
        "INSERT INTO support_tickets
         (ticket_id, user_id, txn_id, category, subject, message, status, channel, assigned_agent, sla_deadline, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'OPEN', ?7, NULL, ?8, ?9)",
        params![ticket_id, user_id, req.txn_id, req.category, req.subject, req.message, channel, sla_deadline, ts],
    )
    .map_err(|e| ApiError::internal(format!("Insert ticket error: {e}")))?;

    conn.execute(
        "INSERT INTO ticket_messages (ticket_id, sender_role, sender_name, body, created_at)
         VALUES (?1, 'CUSTOMER', 'Customer', ?2, ?3)",
        params![ticket_id, req.message, ts],
    )
    .map_err(|e| ApiError::internal(format!("Insert initial message error: {e}")))?;

    let messages = fetch_ticket_messages(&conn, &ticket_id);
    Ok(Json(SupportTicketItem {
        ticket_id,
        user_id,
        txn_id: req.txn_id,
        category: req.category,
        subject: req.subject,
        message: req.message,
        status: "OPEN".to_string(),
        channel,
        assigned_agent: None,
        sla_deadline,
        created_at: ts,
        messages,
    }))
}

pub async fn post_ticket_message(
    State(state): State<AppState>,
    Path(ticket_id): Path<String>,
    Json(req): Json<PostTicketMessageRequest>,
) -> Result<Json<TicketMessageItem>, ApiError> {
    if req.body.trim().is_empty() {
        return Err(ApiError::validation("message body cannot be empty"));
    }
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    let exists: i64 = conn
        .query_row("SELECT COUNT(*) FROM support_tickets WHERE ticket_id = ?1", params![ticket_id], |r| r.get(0))
        .unwrap_or(0);
    if exists == 0 {
        return Err(ApiError::not_found("NOT_FOUND", "Support ticket not found"));
    }
    let sender_role = if req.sender_role == "COMPANY_AGENT" { "COMPANY_AGENT" } else { "CUSTOMER" };
    let sender_name = req.sender_name.unwrap_or_else(|| {
        if sender_role == "COMPANY_AGENT" {
            "Fraud Ops Specialist".to_string()
        } else {
            "Customer".to_string()
        }
    });
    let ts = now_iso();
    conn.execute(
        "INSERT INTO ticket_messages (ticket_id, sender_role, sender_name, body, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![ticket_id, sender_role, sender_name, req.body.trim(), ts],
    )
    .map_err(|e| ApiError::internal(format!("Insert chat message error: {e}")))?;
    let id = conn.last_insert_rowid();

    if sender_role == "COMPANY_AGENT" {
        let _ = conn.execute(
            "UPDATE support_tickets SET status = CASE WHEN status = 'OPEN' THEN 'IN_REVIEW' ELSE status END, assigned_agent = COALESCE(assigned_agent, ?1) WHERE ticket_id = ?2",
            params![sender_name, ticket_id],
        );
    }

    Ok(Json(TicketMessageItem {
        id,
        ticket_id,
        sender_role: sender_role.to_string(),
        sender_name,
        body: req.body,
        created_at: ts,
    }))
}

pub async fn admin_overview(
    State(state): State<AppState>,
) -> Result<Json<AdminOverviewResponse>, ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, DEMO_USER)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let live_transactions = fetch_transactions(&conn, None, 100)
        .map_err(|e| ApiError::internal(format!("Live txns query error: {e}")))?;

    let total_checked = live_transactions.len();
    let total_blocked = live_transactions.iter().filter(|t| t.decision == "BLOCK").count();
    let total_warned = live_transactions.iter().filter(|t| t.decision == "WARN").count();
    let total_passed = live_transactions.iter().filter(|t| t.decision == "PASS").count();
    let total_protected_amount: f64 = live_transactions
        .iter()
        .filter(|t| t.decision == "BLOCK" || t.decision == "WARN")
        .map(|t| t.amount)
        .sum();
    let avg_latency_ms = if total_checked > 0 {
        live_transactions.iter().map(|t| t.latency_ms as f64).sum::<f64>() / total_checked as f64
    } else {
        0.0
    };

    let mut signal_counts: HashMap<String, usize> = HashMap::new();
    for txn in &live_transactions {
        if txn.decision != "PASS" {
            *signal_counts.entry(txn.scam_type.clone()).or_insert(0) += 1;
        }
        if txn.on_active_call {
            *signal_counts.entry("active_call_coercion".to_string()).or_insert(0) += 1;
        }
        for g in &txn.guardrails {
            *signal_counts.entry(g.clone()).or_insert(0) += 1;
        }
    }
    let mut algorithm_breakdown: Vec<AlgorithmSignalCount> = signal_counts
        .into_iter()
        .map(|(signal, count)| AlgorithmSignalCount { signal, count })
        .collect();
    algorithm_breakdown.sort_by(|a, b| b.count.cmp(&a.count));

    let mut m_stmt = conn
        .prepare(
            "SELECT p.vpa, p.name, p.mule_flag, p.mule_reason, p.flagged_at,
                    (SELECT COUNT(*) FROM reports r WHERE r.payee_vpa = p.vpa) AS report_count
             FROM payees p
             ORDER BY p.mule_flag DESC, report_count DESC, p.vpa ASC",
        )
        .map_err(|e| ApiError::internal(format!("Mule query error: {e}")))?;
    let mule_watch: Vec<MuleWatchItem> = m_stmt
        .query_map([], |r| {
            Ok(MuleWatchItem {
                vpa: r.get(0)?,
                name: r.get(1)?,
                mule_flag: r.get::<_, i64>(2)? != 0,
                mule_reason: r.get(3)?,
                flagged_at: r.get(4)?,
                report_count: r.get(5)?,
            })
        })
        .map_err(|e| ApiError::internal(format!("Mule map error: {e}")))?
        .filter_map(Result::ok)
        .collect();

    let support_queue = fetch_tickets(&conn, None)
        .map_err(|e| ApiError::internal(format!("Support queue error: {e}")))?;

    let policy = conn
        .query_row(
            "SELECT warn_threshold, block_threshold, high_value_threshold, auto_block_active_call_new_payee, updated_by, updated_at
             FROM admin_policies WHERE policy_id = 'default'",
            [],
            |r| {
                Ok(AdminPolicyItem {
                    warn_threshold: r.get(0)?,
                    block_threshold: r.get(1)?,
                    high_value_threshold: r.get(2)?,
                    auto_block_active_call_new_payee: r.get::<_, i64>(3)? != 0,
                    updated_by: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )
        .unwrap_or_else(|_| AdminPolicyItem {
            warn_threshold: 40,
            block_threshold: 75,
            high_value_threshold: 25000.0,
            auto_block_active_call_new_payee: true,
            updated_by: "System".to_string(),
            updated_at: now_iso(),
        });

    let mut a_stmt = conn
        .prepare("SELECT id, actor, action, target_id, details, created_at FROM audit_logs ORDER BY id DESC LIMIT 30")
        .map_err(|e| ApiError::internal(format!("Audit query error: {e}")))?;
    let audit_logs: Vec<AuditLogItem> = a_stmt
        .query_map([], |r| {
            Ok(AuditLogItem {
                id: r.get(0)?,
                actor: r.get(1)?,
                action: r.get(2)?,
                target_id: r.get(3)?,
                details: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| ApiError::internal(format!("Audit map error: {e}")))?
        .filter_map(Result::ok)
        .collect();

    let complaint_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM complaints", [], |r| r.get(0))
        .unwrap_or(0);

    Ok(Json(AdminOverviewResponse {
        total_checked,
        total_blocked,
        total_warned,
        total_passed,
        total_protected_amount,
        avg_latency_ms,
        live_transactions,
        mule_watch,
        algorithm_breakdown,
        support_queue,
        policy,
        audit_logs,
        complaint_count,
    }))
}

pub async fn override_transaction(
    State(state): State<AppState>,
    Path(txn_id): Path<String>,
    Json(req): Json<TxnOverrideRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT payee_vpa, decision FROM checks WHERE txn_id = ?1",
            params![txn_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    let Some((payee_vpa, _prev_decision)) = row else {
        return Err(ApiError::not_found("TXN_NOT_FOUND", "Transaction not found"));
    };

    let actor = req.agent_name.unwrap_or_else(|| "Fraud Ops Specialist".to_string());
    let reason = req.reason.unwrap_or_else(|| format!("Manual override: {}", req.action));
    let ts = now_iso();

    match req.action.as_str() {
        "HOLD_SETTLEMENT" => {
            conn.execute("UPDATE checks SET decision = 'block' WHERE txn_id = ?1", params![txn_id])
                .map_err(|e| ApiError::internal(format!("Update txn error: {e}")))?;
            conn.execute("INSERT INTO actions (txn_id, action, ts) VALUES (?1, 'agent_hold_settlement', ?2)", params![txn_id, ts])
                .map_err(|e| ApiError::internal(format!("Insert action error: {e}")))?;
        }
        "CONFIRM_FRAUD_BLOCK_VPA" => {
            conn.execute("UPDATE checks SET decision = 'block', risk_score = 98 WHERE txn_id = ?1", params![txn_id])
                .map_err(|e| ApiError::internal(format!("Update txn error: {e}")))?;
            conn.execute(
                "INSERT INTO payees (vpa, mule_flag, mule_reason, flagged_at) VALUES (?1, 1, ?2, ?3)
                 ON CONFLICT(vpa) DO UPDATE SET mule_flag = 1, mule_reason = excluded.mule_reason, flagged_at = excluded.flagged_at",
                params![payee_vpa, reason, ts],
            )
            .map_err(|e| ApiError::internal(format!("Flag payee error: {e}")))?;
            conn.execute("INSERT INTO actions (txn_id, action, ts) VALUES (?1, 'agent_blocked_fraud', ?2)", params![txn_id, ts])
                .map_err(|e| ApiError::internal(format!("Insert action error: {e}")))?;
        }
        "APPROVE_GENUINE" => {
            conn.execute("UPDATE checks SET decision = 'pass' WHERE txn_id = ?1", params![txn_id])
                .map_err(|e| ApiError::internal(format!("Update txn error: {e}")))?;
            conn.execute("INSERT INTO actions (txn_id, action, ts) VALUES (?1, 'agent_approved_genuine', ?2)", params![txn_id, ts])
                .map_err(|e| ApiError::internal(format!("Insert action error: {e}")))?;
        }
        _ => return Err(ApiError::validation("Unsupported override action")),
    }

    log_audit(&conn, &actor, &req.action, &txn_id, &format!("VPA={payee_vpa} | {reason}"));
    Ok(Json(serde_json::json!({ "ok": true, "txn_id": txn_id, "action": req.action })))
}

pub async fn update_admin_policy(
    State(state): State<AppState>,
    Json(req): Json<UpdatePolicyRequest>,
) -> Result<Json<AdminPolicyItem>, ApiError> {
    if req.warn_threshold < 10 || req.warn_threshold >= req.block_threshold || req.block_threshold > 99 {
        return Err(ApiError::validation("Thresholds must satisfy 10 <= warn_threshold < block_threshold <= 99"));
    }
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, DEMO_USER)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let updated_by = req.updated_by.unwrap_or_else(|| "Fraud Ops Admin".to_string());
    let ts = now_iso();
    conn.execute(
        "UPDATE admin_policies
         SET warn_threshold = ?1, block_threshold = ?2, high_value_threshold = ?3,
             auto_block_active_call_new_payee = ?4, updated_by = ?5, updated_at = ?6
         WHERE policy_id = 'default'",
        params![
            req.warn_threshold,
            req.block_threshold,
            req.high_value_threshold,
            if req.auto_block_active_call_new_payee { 1 } else { 0 },
            updated_by,
            ts
        ],
    )
    .map_err(|e| ApiError::internal(format!("Update policy error: {e}")))?;

    log_audit(
        &conn,
        &updated_by,
        "POLICY_UPDATED",
        "default",
        &format!(
            "warn>={}, block>={}, high_val>=₹{:.0}, auto_block_call_new_payee={}",
            req.warn_threshold, req.block_threshold, req.high_value_threshold, req.auto_block_active_call_new_payee
        ),
    );

    Ok(Json(AdminPolicyItem {
        warn_threshold: req.warn_threshold,
        block_threshold: req.block_threshold,
        high_value_threshold: req.high_value_threshold,
        auto_block_active_call_new_payee: req.auto_block_active_call_new_payee,
        updated_by,
        updated_at: ts,
    }))
}

pub async fn flag_payee(
    State(state): State<AppState>,
    Json(req): Json<FlagPayeeRequest>,
) -> Result<Json<MuleWatchItem>, ApiError> {
    let vpa = req.vpa.trim().to_lowercase();
    if vpa.is_empty() || !vpa.contains('@') {
        return Err(ApiError::validation("Valid UPI VPA (containing '@') is required"));
    }
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    let ts = now_iso();
    let flagged_at = if req.mule_flag { Some(ts.clone()) } else { None };
    conn.execute(
        "INSERT INTO payees (vpa, name, mule_flag, mule_reason, flagged_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(vpa) DO UPDATE SET
           name = COALESCE(excluded.name, payees.name),
           mule_flag = excluded.mule_flag,
           mule_reason = excluded.mule_reason,
           flagged_at = excluded.flagged_at",
        params![vpa, req.name, if req.mule_flag { 1 } else { 0 }, req.mule_reason, flagged_at],
    )
    .map_err(|e| ApiError::internal(format!("Flag payee error: {e}")))?;

    log_audit(
        &conn,
        "Fraud Ops Agent",
        if req.mule_flag { "VPA_FLAGGED_MULE" } else { "VPA_CLEARED" },
        &vpa,
        req.mule_reason.as_deref().unwrap_or("Manual watchlist update"),
    );

    let report_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM reports WHERE payee_vpa = ?1", params![vpa], |r| r.get(0))
        .unwrap_or(0);

    Ok(Json(MuleWatchItem {
        vpa,
        name: req.name,
        mule_flag: req.mule_flag,
        mule_reason: req.mule_reason,
        flagged_at,
        report_count,
    }))
}

pub async fn update_ticket_status(
    State(state): State<AppState>,
    Path(ticket_id): Path<String>,
    Json(req): Json<UpdateTicketStatusRequest>,
) -> Result<Json<SupportTicketItem>, ApiError> {
    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    let updated = conn
        .execute(
            "UPDATE support_tickets SET status = ?1, assigned_agent = COALESCE(?2, assigned_agent) WHERE ticket_id = ?3",
            params![req.status, req.assigned_agent, ticket_id],
        )
        .map_err(|e| ApiError::internal(format!("Update ticket error: {e}")))?;
    if updated == 0 {
        return Err(ApiError::not_found("NOT_FOUND", "Support ticket not found"));
    }

    log_audit(
        &conn,
        req.assigned_agent.as_deref().unwrap_or("Fraud Ops Specialist"),
        "TICKET_STATUS_UPDATED",
        &ticket_id,
        &format!("Status changed to {}", req.status),
    );

    let mut item = conn
        .query_row(
            "SELECT ticket_id, user_id, txn_id, category, subject, message, status, channel, assigned_agent, sla_deadline, created_at
             FROM support_tickets WHERE ticket_id = ?1",
            params![ticket_id],
            |r| {
                Ok(SupportTicketItem {
                    ticket_id: r.get(0)?,
                    user_id: r.get(1)?,
                    txn_id: r.get(2)?,
                    category: r.get(3)?,
                    subject: r.get(4)?,
                    message: r.get(5)?,
                    status: r.get(6)?,
                    channel: r.get(7)?,
                    assigned_agent: r.get(8)?,
                    sla_deadline: r.get(9)?,
                    created_at: r.get(10)?,
                    messages: Vec::new(),
                })
            },
        )
        .map_err(|e| ApiError::internal(format!("Fetch ticket error: {e}")))?;
    item.messages = fetch_ticket_messages(&conn, &item.ticket_id);
    Ok(Json(item))
}

pub async fn admin_login(
    State(state): State<AppState>,
    Json(req): Json<AdminLoginRequest>,
) -> Result<Json<AdminLoginResponse>, ApiError> {
    let agent_id = req.agent_id.trim();
    let password = req.password.trim();
    let valid = (agent_id.eq_ignore_ascii_case("AMEX-OPS-01") && password == "Amex@2026")
        || (agent_id.eq_ignore_ascii_case("admin") && password == "admin123")
        || (agent_id.eq_ignore_ascii_case("OPS-LEAD-09") && password == "PaytmOps@2026");
    if !valid {
        return Err(ApiError::new(
            axum::http::StatusCode::UNAUTHORIZED,
            "INVALID_CREDENTIALS",
            "Invalid Employee ID or Password. Try AMEX-OPS-01 / Amex@2026",
        ));
    }

    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, DEMO_USER)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let canonical_id = agent_id.to_uppercase();
    let agent_name = if canonical_id == "OPS-LEAD-09" {
        "Vikramaditya Rao (Fraud Lead)"
    } else {
        "Priya Nair (AVP Fraud Operations)"
    };
    log_audit(
        &conn,
        agent_name,
        "ADMIN_LOGIN",
        &canonical_id,
        "Authenticated to Company Fraud Operations Console",
    );

    let token_num: u64 = rand::Rng::gen_range(&mut rand::thread_rng(), 100_000_000..999_999_999);
    Ok(Json(AdminLoginResponse {
        ok: true,
        role: "ADMIN".to_string(),
        agent_id: canonical_id,
        agent_name: agent_name.to_string(),
        department: "Risk & Fraud Operations · RBI Desk".to_string(),
        session_token: format!("adm_{token_num}"),
    }))
}

pub async fn customer_send_otp(
    State(state): State<AppState>,
    Json(req): Json<CustomerOtpRequest>,
) -> Result<Json<CustomerOtpResponse>, ApiError> {
    let digits: String = req.mobile.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 10 {
        return Err(ApiError::validation("Enter a valid 10-digit mobile number"));
    }
    let acc_digits: String = req.account_number.chars().filter(|c| c.is_ascii_digit()).collect();
    if acc_digits.len() < 4 {
        return Err(ApiError::validation("Enter a valid bank account number (at least 4 digits)"));
    }

    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, DEMO_USER)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let last4_mob = &digits[digits.len() - 4..];
    let last4_acc = &acc_digits[acc_digits.len() - 4..];

    Ok(Json(CustomerOtpResponse {
        ok: true,
        masked_mobile: format!("+91-XXXXXX{last4_mob}"),
        masked_account: format!("XXXX-XXXX-{last4_acc}"),
        demo_otp: "482910".to_string(),
        expires_in_seconds: 180,
    }))
}

pub async fn customer_verify_otp(
    State(state): State<AppState>,
    Json(req): Json<CustomerVerifyRequest>,
) -> Result<Json<CustomerVerifyResponse>, ApiError> {
    let digits: String = req.mobile.chars().filter(|c| c.is_ascii_digit()).collect();
    let acc_digits: String = req.account_number.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 10 || acc_digits.len() < 4 {
        return Err(ApiError::validation("Invalid mobile or account number"));
    }
    if req.otp.trim() != "482910" && req.otp.trim() != "123456" {
        return Err(ApiError::new(
            axum::http::StatusCode::UNAUTHORIZED,
            "INVALID_OTP",
            "Invalid OTP. Enter the 6-digit OTP sent to your mobile (482910)",
        ));
    }

    let conn = db::connect(&state.config.db_path)
        .map_err(|e| ApiError::internal(format!("Database connect error: {e}")))?;
    ensure_dashboard_tables_and_seed(&conn, DEMO_USER)
        .map_err(|e| ApiError::internal(format!("Seed error: {e}")))?;

    let last4_mob = &digits[digits.len() - 4..];
    let last4_acc = &acc_digits[acc_digits.len() - 4..];
    log_audit(
        &conn,
        DEMO_USER,
        "CUSTOMER_OTP_LOGIN",
        &format!("XXXX-{last4_acc}"),
        &format!("Verified 2FA OTP login on +91-XXXXXX{last4_mob}"),
    );

    let token_num: u64 = rand::Rng::gen_range(&mut rand::thread_rng(), 100_000_000..999_999_999);
    Ok(Json(CustomerVerifyResponse {
        ok: true,
        role: "CUSTOMER".to_string(),
        user_id: DEMO_USER.to_string(),
        customer_name: "Arjun Mehta".to_string(),
        masked_mobile: format!("+91-XXXXXX{last4_mob}"),
        masked_account: format!("XXXX-XXXX-{last4_acc}"),
        session_token: format!("cst_{token_num}"),
    }))
}
