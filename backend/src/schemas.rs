use serde::{Deserialize, Serialize};

use crate::errors::Validate;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TxnType {
    Send,
    Collect,
}

impl TxnType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TxnType::Send => "send",
            TxnType::Collect => "collect",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    En,
    Hi,
    Mr,
}

impl Default for Language {
    fn default() -> Self {
        Language::En
    }
}

impl Language {
    pub fn as_str(&self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Hi => "hi",
            Language::Mr => "mr",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "hi" => Language::Hi,
            "mr" => Language::Mr,
            _ => Language::En,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Pass,
    Warn,
    HardStop,
}

impl Decision {
    pub fn as_str(&self) -> &'static str {
        match self {
            Decision::Pass => "pass",
            Decision::Warn => "warn",
            Decision::HardStop => "hard_stop",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScamType {
    CollectRequestScam,
    FakeCustomerCare,
    KycScam,
    DigitalArrest,
    Impersonation,
    None,
    Unknown,
}

impl ScamType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ScamType::CollectRequestScam => "collect_request_scam",
            ScamType::FakeCustomerCare => "fake_customer_care",
            ScamType::KycScam => "kyc_scam",
            ScamType::DigitalArrest => "digital_arrest",
            ScamType::Impersonation => "impersonation",
            ScamType::None => "none",
            ScamType::Unknown => "unknown",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "collect_request_scam" => ScamType::CollectRequestScam,
            "fake_customer_care" => ScamType::FakeCustomerCare,
            "kyc_scam" => ScamType::KycScam,
            "digital_arrest" => ScamType::DigitalArrest,
            "impersonation" => ScamType::Impersonation,
            "none" => ScamType::None,
            _ => ScamType::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserAction {
    Cancelled,
    Proceeded,
}

impl UserAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            UserAction::Cancelled => "cancelled",
            UserAction::Proceeded => "proceeded",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackOutcome {
    Scam,
    Legit,
}

impl FeedbackOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            FeedbackOutcome::Scam => "scam",
            FeedbackOutcome::Legit => "legit",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComplaintStatus {
    Draft,
    SubmittedByUser,
    InReview,
    Resolved,
}

impl ComplaintStatus {
    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "submitted_by_user" => ComplaintStatus::SubmittedByUser,
            "in_review" => ComplaintStatus::InReview,
            "resolved" => ComplaintStatus::Resolved,
            _ => ComplaintStatus::Draft,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReasonCode {
    CollectRequest,
    NewPayee,
    OnCall,
    HighAmount,
    OddHour,
    Rushed,
    ReportedPayee,
    MuleAccount,
    ScamText,
}

impl ReasonCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReasonCode::CollectRequest => "COLLECT_REQUEST",
            ReasonCode::NewPayee => "NEW_PAYEE",
            ReasonCode::OnCall => "ON_CALL",
            ReasonCode::HighAmount => "HIGH_AMOUNT",
            ReasonCode::OddHour => "ODD_HOUR",
            ReasonCode::Rushed => "RUSHED",
            ReasonCode::ReportedPayee => "REPORTED_PAYEE",
            ReasonCode::MuleAccount => "MULE_ACCOUNT",
            ReasonCode::ScamText => "SCAM_TEXT",
        }
    }
}

// ---------- 1. check-payment ----------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PaymentContext {
    #[serde(default)]
    pub on_active_call: bool,
    #[serde(default)]
    pub local_time: Option<String>,
    #[serde(default)]
    pub time_to_confirm_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckPaymentRequest {
    pub user_id: String,
    pub payee_vpa: String,
    #[serde(default)]
    pub payee_name: Option<String>,
    pub amount: f64,
    pub txn_type: TxnType,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub shared_message: Option<String>,
    #[serde(default)]
    pub context: PaymentContext,
    #[serde(default)]
    pub language: Language,
}

impl Validate for CheckPaymentRequest {
    fn validate(&self) -> Result<(), String> {
        if self.user_id.trim().is_empty() {
            return Err("user_id: String should have at least 1 character".to_string());
        }
        if self.payee_vpa.trim().len() < 3 {
            return Err("payee_vpa: String should have at least 3 characters".to_string());
        }
        if !self.amount.is_finite() || self.amount <= 0.0 {
            return Err("amount: Input should be greater than 0".to_string());
        }
        if let Some(ttc) = self.context.time_to_confirm_ms {
            if ttc < 0 {
                return Err("context.time_to_confirm_ms: Input should be greater than or equal to 0".to_string());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reason {
    pub code: ReasonCode,
    pub label: String,
    pub weight: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Warning {
    pub title: String,
    pub message: String,
    pub language: Language,
    pub audio_url: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckPaymentResponse {
    pub txn_id: String,
    pub risk_score: i64,
    pub decision: Decision,
    pub scam_type: ScamType,
    pub reasons: Vec<Reason>,
    pub warning: Option<Warning>,
    pub cooloff_seconds: i64,
    pub llm_used: bool,
    pub latency_ms: i64,
}

// ---------- 2/3. action + feedback ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionRequest {
    pub action: UserAction,
}

impl Validate for ActionRequest {
    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FeedbackRequest {
    pub txn_id: String,
    pub outcome: FeedbackOutcome,
}

impl Validate for FeedbackRequest {
    fn validate(&self) -> Result<(), String> {
        if self.txn_id.trim().is_empty() {
            return Err("txn_id: String should have at least 1 character".to_string());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OkResponse {
    pub ok: bool,
}

impl Default for OkResponse {
    fn default() -> Self {
        Self { ok: true }
    }
}

// ---------- 4. complaints ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComplaintRequest {
    pub txn_id: String,
    pub victim_statement: String,
    #[serde(default)]
    pub language: Language,
}

impl Validate for ComplaintRequest {
    fn validate(&self) -> Result<(), String> {
        if self.txn_id.trim().is_empty() {
            return Err("txn_id: String should have at least 1 character".to_string());
        }
        if self.victim_statement.trim().is_empty() {
            return Err("victim_statement: String should have at least 1 character".to_string());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Evidence {
    pub txn_id: String,
    pub payee_vpa: String,
    pub amount: f64,
    pub timestamp: String,
    pub risk_score: i64,
    pub scam_type: ScamType,
    pub payee_report_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComplaintResponse {
    pub complaint_id: String,
    pub status: ComplaintStatus,
    pub draft_text: String,
    pub evidence: Evidence,
    pub next_steps: Vec<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComplaintList {
    pub items: Vec<ComplaintResponse>,
}

// ---------- 5. metrics ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thresholds {
    pub warn: i64,
    pub hard_stop: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelMetrics {
    pub test_set_size: i64,
    pub catch_rate: f64,
    pub false_positive_rate: f64,
    pub precision: f64,
    pub thresholds: Thresholds,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ByDecision {
    pub pass: i64,
    pub warn: i64,
    pub hard_stop: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LiveMetrics {
    pub total_checks: i64,
    pub by_decision: ByDecision,
    pub cancelled_after_warning: i64,
    pub proceeded_after_warning: i64,
    pub avg_latency_ms: i64,
    pub llm_call_rate: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MetricsResponse {
    pub model: ModelMetrics,
    pub live: LiveMetrics,
    pub mule_accounts_flagged: i64,
}

// ---------- 6. demo ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DemoScenario {
    pub id: String,
    pub title: String,
    pub description: String,
    pub expected_decision: Decision,
    pub payload: CheckPaymentRequest,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DemoScenarioList {
    pub items: Vec<DemoScenario>,
}

// ---------- 7. health & errors ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HealthResponse {
    pub ok: bool,
    pub model_loaded: bool,
    pub llm_available: bool,
    pub demo_mode: bool,
    /// ElevenLabs natural voice is configured for warnings.
    pub elevenlabs_tts: bool,
    /// The ElevenLabs live voice agent is configured.
    pub voice_agent_available: bool,
    /// ElevenLabs accounts configured, and how many are not resting after a quota error.
    #[serde(default)]
    pub elevenlabs_accounts: usize,
    #[serde(default)]
    pub elevenlabs_accounts_ready: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EraseResponse {
    pub ok: bool,
    pub deleted_rows: usize,
}

/// One line of the live call, sent back when the call moves to a backup account so the
/// new agent can carry on where the last one stopped.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TranscriptLine {
    /// `agent` or `user`.
    pub role: String,
    pub text: String,
}

pub const MAX_TRANSCRIPT_LINES: usize = 20;
pub const MAX_TRANSCRIPT_LINE_CHARS: usize = 600;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AgentSessionRequest {
    #[serde(default)]
    pub language: Option<Language>,
    /// Customer dashboard only; defaults to the demo customer.
    #[serde(default)]
    pub user_id: Option<String>,
    /// Set when the previous call dropped: the account it ran on (from the earlier
    /// response) and the error the browser saw. That account is skipped this time.
    #[serde(default)]
    pub failed_account: Option<usize>,
    #[serde(default)]
    pub failure: Option<String>,
    /// The call so far, when reconnecting after a drop.
    #[serde(default)]
    pub history: Vec<TranscriptLine>,
}

impl Validate for AgentSessionRequest {
    fn validate(&self) -> Result<(), String> {
        if self.history.len() > MAX_TRANSCRIPT_LINES {
            return Err(format!("history: at most {MAX_TRANSCRIPT_LINES} lines"));
        }
        if self.history.iter().any(|l| l.text.chars().count() > MAX_TRANSCRIPT_LINE_CHARS) {
            return Err(format!("history: each line at most {MAX_TRANSCRIPT_LINE_CHARS} characters"));
        }
        if self.failure.as_deref().is_some_and(|f| f.chars().count() > 500) {
            return Err("failure: at most 500 characters".to_string());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentSessionResponse {
    /// Short-lived WebRTC token from ElevenLabs. The API key never reaches the browser.
    pub conversation_token: String,
    pub server_location: String,
    pub language: Language,
    pub first_message: String,
    /// Whether the browser should send `first_message` as an override. Off unless every
    /// agent copy allows it (ElevenLabs rejects disallowed overrides).
    #[serde(default)]
    pub override_first_message: bool,
    /// Context for the agent prompt (no user id, no message text).
    pub dynamic_variables: std::collections::BTreeMap<String, serde_json::Value>,
    /// Which account (0-based) minted the token. Send it back as `failed_account` if the
    /// call drops, so the next session uses a different account.
    pub account: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: ErrorBody,
}

// ---------- 8. additive endpoints for full frontend integration ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentDecisionItem {
    pub txn_id: String,
    pub user_id: String,
    pub payee_vpa: String,
    pub payee_name: Option<String>,
    pub amount: f64,
    pub txn_type: TxnType,
    pub risk_score: i64,
    pub decision: Decision,
    pub scam_type: ScamType,
    pub top_reason: String,
    pub user_action: Option<UserAction>,
    pub feedback_outcome: Option<FeedbackOutcome>,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentDecisionList {
    pub items: Vec<RecentDecisionItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConsentRequest {
    pub user_id: String,
    pub consent: bool,
}

impl Validate for ConsentRequest {
    fn validate(&self) -> Result<(), String> {
        if self.user_id.trim().is_empty() {
            return Err("user_id: String should have at least 1 character".to_string());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocalizeWarningResponse {
    pub txn_id: String,
    pub warning: Option<Warning>,
    pub reasons: Vec<Reason>,
}
