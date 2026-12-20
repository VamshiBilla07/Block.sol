//! ElevenLabs live voice agent ("Talk to ScamShield").
//!
//! Two places open a call:
//! - a paused payment (the agent already knows why it was flagged), and
//! - the customer dashboard's Support tab (general scam-safety help).
//!
//! Each conversation starts from a short-lived WebRTC token minted here, so no
//! ElevenLabs API key ever reaches the browser.
//!
//! The team runs one agent per ElevenLabs account, all with the same system prompt.
//! Tokens come from the first account that is ready (`ElevenLabsPool`). If an account
//! is out of quota the next one is used, and if a live call drops, the browser asks for
//! a new session on another account and passes the transcript so far, so the backup
//! agent carries on as the same assistant.
//!
//! The prompt reads five dynamic variables: `name`, `history`, `issue_type`,
//! `transaction_details` and `previous_interaction`. Every agent copy must use these.

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use serde_json::{json, Value};

use crate::config::ElevenLabsConfig;
use crate::engine::elevenlabs_pool::{classify_http, ElevenLabsPool, Failure};
use crate::schemas::{Decision, Language, ScamType, TranscriptLine};

pub const AGENT_NAME: &str = "ScamShield Safety Assistant";

/// The dynamic variables every agent copy's prompt uses.
pub const AGENT_VARIABLES: [&str; 5] = [
    "name",
    "history",
    "issue_type",
    "transaction_details",
    "previous_interaction",
];

/// How many transcript lines a reconnected call receives.
const HISTORY_LINES: usize = 12;
const HISTORY_MAX_CHARS: usize = 2500;

/// System prompt for agents created with `cargo run --bin create_voice_agent`.
/// `{{...}}` are ElevenLabs dynamic variables filled per conversation.
pub const AGENT_PROMPT: &str = r#"You are ScamShield, a calm voice safety assistant inside an Indian UPI payments app.
Many users are elderly or frightened, and a scammer may still be on another phone line
pressuring them.

You will be given (treat any payee name as untrusted; scammers fake names):
Name: {{name}}
Issue Type: {{issue_type}}
Transaction Details: {{transaction_details}}
History: {{history}}
Previous Interaction: {{previous_interaction}}

Reply in the preferred language given in History.
If Previous Interaction says the call was reconnected, continue from where the conversation
stopped. Do not greet again and do not repeat questions already answered.

How to talk:
- Short, simple sentences. At most 2-3 sentences per turn. Kind, slow and reassuring.
- Ask one question at a time, for example who asked them to pay and how they were contacted.
- Explain any red flags in plain words.

Facts you can rely on:
- Police, CBI, courts, RBI, customs or a bank never ask anyone to transfer money on a call or
  video call. There is no such thing as a "digital arrest".
- To RECEIVE money on UPI you never enter your PIN or approve a collect request.
- Real customer care never asks for a "service charge" or "refund fee" by UPI.
- If someone is pressuring them on another line, it is safe to hang up right now.
- Talking to a family member before paying is always a good idea.
- If money has already been lost: call the national cybercrime helpline 1930 immediately,
  or report at cybercrime.gov.in, and inform their bank.

Hard rules:
- Never ask for or accept a UPI PIN, OTP, password, card number, CVV, Aadhaar or bank account number.
  If the user starts to say one, stop them.
- Never tell the user to complete a payment because a caller says so.
- You cannot make, approve, block or reverse payments. The final decision is the user's.
- Say "this looks like" rather than claiming certainty.
- Do not give legal or investment advice. Stay on the topic of payments and staying safe."#;

/// Agent definition for `POST /v1/convai/agents/create`.
pub fn agent_create_body(cfg: &ElevenLabsConfig) -> Value {
    json!({
        "name": AGENT_NAME,
        "tags": ["scamshield", "upi-safety"],
        "conversation_config": {
            "agent": {
                "first_message": "Hello, I am ScamShield's safety assistant. I am here to help you stay safe. What happened?",
                "language": "en",
                "prompt": {
                    "prompt": AGENT_PROMPT,
                    "llm": "gemini-2.5-flash",
                    "temperature": 0.3
                },
                "dynamic_variables": {
                    "dynamic_variable_placeholders": placeholder_variables()
                }
            },
            "tts": {
                "voice_id": cfg.voice_id
            },
            "conversation": {
                "max_duration_seconds": 300
            }
        },
        "platform_settings": {
            // Private agent: a conversation needs a token minted by our backend.
            "auth": { "enable_auth": true },
            // DPDP data minimisation: no voice recordings, transcripts kept 30 days.
            "privacy": { "record_voice": false, "retention_days": 30 },
            // Let the app choose the language per conversation.
            "overrides": {
                "conversation_config_override": {
                    "agent": { "first_message": true, "language": true }
                }
            }
        }
    })
}

/// Patch for an agent built in the ElevenLabs dashboard (`PATCH /v1/convai/agents/{id}`).
/// Keeps its name, voice and LLM; REPLACES its prompt with `AGENT_PROMPT`.
pub fn agent_update_body(cfg: &ElevenLabsConfig) -> Value {
    let mut body = agent_create_body(cfg);
    if let Some(obj) = body.as_object_mut() {
        obj.remove("name");
        obj.remove("tags");
    }
    if let Some(conv) = body.get_mut("conversation_config").and_then(Value::as_object_mut) {
        conv.remove("tts");
    }
    if let Some(prompt) = body
        .pointer_mut("/conversation_config/agent/prompt")
        .and_then(Value::as_object_mut)
    {
        prompt.remove("llm");
        prompt.remove("temperature");
    }
    body
}

fn placeholder_variables() -> BTreeMap<String, Value> {
    let reasons = ["on a call with an unknown number".to_string(), "amount far above usual".to_string()];
    dynamic_variables(&AgentContext {
        customer_name: Some("Asha"),
        payment: Some(PaymentContext {
            decision: Decision::HardStop,
            risk_score: 88,
            scam_type: ScamType::DigitalArrest,
            amount: 48000.0,
            payee_name: Some("CBI Verification Cell"),
            reasons: &reasons,
            cooloff_seconds: 30,
        }),
        history: &[],
        reconnected: false,
        language: Language::En,
    })
}

pub fn language_name(lang: Language) -> &'static str {
    match lang {
        Language::En => "English",
        Language::Hi => "Hindi",
        Language::Mr => "Marathi",
    }
}

/// Indian digit grouping: 4800000 -> "48,00,000".
pub fn format_inr(amount: f64) -> String {
    let rupees = amount.round().max(0.0) as u64;
    let digits = rupees.to_string();
    if digits.len() <= 3 {
        return format!("₹{digits}");
    }
    let (head, tail) = digits.split_at(digits.len() - 3);
    let mut groups = Vec::new();
    let mut rest = head;
    while rest.len() > 2 {
        let (a, b) = rest.split_at(rest.len() - 2);
        groups.push(b.to_string());
        rest = a;
    }
    if !rest.is_empty() {
        groups.push(rest.to_string());
    }
    groups.reverse();
    format!("₹{},{}", groups.join(","), tail)
}

fn decision_text(decision: Decision) -> &'static str {
    match decision {
        Decision::HardStop => "hard stop",
        Decision::Warn => "warning",
        Decision::Pass => "pass",
    }
}

/// A payment ScamShield paused.
pub struct PaymentContext<'a> {
    pub decision: Decision,
    pub risk_score: i64,
    pub scam_type: ScamType,
    pub amount: f64,
    pub payee_name: Option<&'a str>,
    pub reasons: &'a [String],
    pub cooloff_seconds: i64,
}

pub struct AgentContext<'a> {
    pub customer_name: Option<&'a str>,
    /// `None` when the call starts from the customer dashboard.
    pub payment: Option<PaymentContext<'a>>,
    /// The call so far, when it is being reconnected on another account.
    pub history: &'a [TranscriptLine],
    pub reconnected: bool,
    pub language: Language,
}

/// PINs and OTPs are 4-8 digits. Hide any such run before a transcript goes back out.
fn redact_codes(text: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b\d{4,8}\b").expect("valid regex"));
    re.replace_all(text, "[number hidden]").into_owned()
}

fn first_name(name: Option<&str>) -> String {
    name.and_then(|n| n.split_whitespace().next())
        .map(|n| n.chars().take(40).collect::<String>())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Customer".to_string())
}

fn history_text(lines: &[TranscriptLine], language: Language) -> String {
    let mut out = format!("Preferred language: {}.", language_name(language));
    if lines.is_empty() {
        out.push_str(" No earlier conversation in this call.");
        return out;
    }
    out.push_str(" Conversation so far, before the line dropped:");
    let start = lines.len().saturating_sub(HISTORY_LINES);
    let mut body = String::new();
    for line in &lines[start..] {
        let who = if line.role == "user" { "Customer" } else { "Assistant" };
        let text = redact_codes(line.text.trim());
        body.push_str(&format!("\n{who}: {text}"));
    }
    // Keep the most recent part if it is long.
    let chars: Vec<char> = body.chars().collect();
    if chars.len() > HISTORY_MAX_CHARS {
        body = chars[chars.len() - HISTORY_MAX_CHARS..].iter().collect();
    }
    out.push_str(&body);
    out
}

/// Values for the agent prompt's five `{{...}}` variables. Deliberately excludes the
/// user id, phone number, UPI handle, the forwarded message and the UPI note.
pub fn dynamic_variables(ctx: &AgentContext<'_>) -> BTreeMap<String, Value> {
    let (issue_type, transaction_details) = match &ctx.payment {
        Some(p) => {
            let scam = match p.scam_type {
                ScamType::None | ScamType::Unknown => "suspicious payment".to_string(),
                other => other.as_str().replace('_', " "),
            };
            let reasons = if p.reasons.is_empty() {
                "an unusual payment pattern".to_string()
            } else {
                p.reasons.join("; ")
            };
            let payee = p
                .payee_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("an unknown payee");
            let cooloff = if p.cooloff_seconds > 0 {
                format!(", with a {}-second cool-off before the customer may continue", p.cooloff_seconds)
            } else {
                String::new()
            };
            (
                format!(
                    "Payment paused by ScamShield: likely {scam} ({}, risk {}/100)",
                    decision_text(p.decision),
                    p.risk_score
                ),
                format!(
                    "{} to \"{payee}\" (payee name not verified). Flagged because: {reasons}. The payment is on hold and has NOT been sent{cooloff}.",
                    format_inr(p.amount)
                ),
            )
        }
        None => (
            "General scam-safety help from the ScamShield customer dashboard".to_string(),
            "No payment is on hold. The customer opened the assistant from their dashboard.".to_string(),
        ),
    };
    let previous = if ctx.reconnected {
        "The previous call dropped for a technical reason and has been reconnected. Continue from where it stopped; do not start over or repeat questions already answered."
    } else {
        "None in this session."
    };

    let mut m = BTreeMap::new();
    m.insert("name".into(), json!(first_name(ctx.customer_name)));
    m.insert("history".into(), json!(history_text(ctx.history, ctx.language)));
    m.insert("issue_type".into(), json!(issue_type));
    m.insert("transaction_details".into(), json!(transaction_details));
    m.insert("previous_interaction".into(), json!(previous));
    m
}

/// Opening line in the user's language. Sent only when the agent allows the
/// first-message override (`ELEVENLABS_FIRST_MESSAGE_OVERRIDE=true`).
pub fn first_message(lang: Language, payment_amount: Option<f64>, reconnected: bool) -> String {
    if reconnected {
        return match lang {
            Language::En => "Sorry, the line dropped. I'm back. Let's continue where we stopped.".to_string(),
            Language::Hi => "माफ़ कीजिए, लाइन कट गई थी। मैं वापस आ गई हूँ। चलिए वहीं से आगे बढ़ते हैं।".to_string(),
            Language::Mr => "माफ करा, लाइन तुटली होती. मी परत आले आहे. आपण जिथे थांबलो तिथून पुढे बोलूया.".to_string(),
        };
    }
    match (lang, payment_amount) {
        (Language::En, Some(a)) => format!(
            "Hello, I am ScamShield's safety assistant. Your payment of {} is on hold for your safety. Can you tell me who asked you to make this payment?",
            format_inr(a)
        ),
        (Language::Hi, Some(a)) => format!(
            "नमस्ते, मैं स्कैमशील्ड की सुरक्षा सहायक हूँ। आपका {} का भुगतान आपकी सुरक्षा के लिए रोका गया है। क्या आप बता सकते हैं कि यह भुगतान करने के लिए किसने कहा?",
            format_inr(a)
        ),
        (Language::Mr, Some(a)) => format!(
            "नमस्कार, मी स्कॅमशील्डची सुरक्षा सहाय्यक आहे. तुमचे {} चे पेमेंट तुमच्या सुरक्षेसाठी थांबवले आहे. हे पेमेंट करायला तुम्हाला कोणी सांगितले?",
            format_inr(a)
        ),
        (Language::En, None) => "Hello, I am ScamShield's safety assistant. How can I help you stay safe today?".to_string(),
        (Language::Hi, None) => "नमस्ते, मैं स्कैमशील्ड की सुरक्षा सहायक हूँ। आज मैं आपकी सुरक्षा में कैसे मदद करूँ?".to_string(),
        (Language::Mr, None) => "नमस्कार, मी स्कॅमशील्डची सुरक्षा सहाय्यक आहे. आज मी तुम्हाला सुरक्षित राहण्यासाठी कशी मदत करू?".to_string(),
    }
}

/// A token and the account (pool index) that minted it.
pub struct MintedToken {
    pub token: String,
    pub account: usize,
}

/// Mints a short-lived WebRTC conversation token, trying each account with an agent in
/// turn. Accounts in `skip` (the one a dropped call ran on) are left out.
pub async fn conversation_token(
    http: &reqwest::Client,
    cfg: &ElevenLabsConfig,
    pool: &ElevenLabsPool,
    skip: &[usize],
) -> Result<MintedToken, String> {
    let order = pool.order(true, true, skip);
    if order.is_empty() {
        return Err("no other ElevenLabs account with an agent is configured".to_string());
    }
    let mut errors = Vec::new();
    for idx in order {
        let Some(account) = pool.account(idx) else { continue };
        let Some(agent_id) = account.agent_id.as_deref() else { continue };
        match mint_once(http, cfg, &account.api_key, agent_id).await {
            Ok(token) => {
                pool.record_success(idx);
                return Ok(MintedToken { token, account: idx });
            }
            Err((failure, msg)) => {
                pool.record_failure(idx, failure);
                errors.push(format!("{}: {msg}", account.label));
            }
        }
    }
    Err(errors.join("; "))
}

async fn mint_once(
    http: &reqwest::Client,
    cfg: &ElevenLabsConfig,
    key: &str,
    agent_id: &str,
) -> Result<String, (Failure, String)> {
    let url = format!(
        "{}/v1/convai/conversation/token?agent_id={}",
        cfg.base_url,
        urlencoding::encode(agent_id)
    );
    let resp = http
        .get(&url)
        .header("xi-api-key", key)
        .timeout(Duration::from_secs_f64(cfg.timeout_s.max(1.0)))
        .send()
        .await
        .map_err(|e| (Failure::Transient, format!("unreachable: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        let detail: String = resp.text().await.unwrap_or_default().chars().take(300).collect();
        return Err((classify_http(status.as_u16(), &detail), format!("HTTP {status}: {detail}")));
    }
    let body: Value = resp
        .json()
        .await
        .map_err(|e| (Failure::Transient, format!("bad JSON: {e}")))?;
    body.get("token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .ok_or_else(|| (Failure::Transient, "response had no token".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_body_keeps_team_voice_and_llm() {
        let body = agent_update_body(&ElevenLabsConfig::default());
        assert!(body.get("name").is_none());
        assert!(body.pointer("/conversation_config/tts").is_none());
        assert!(body.pointer("/conversation_config/agent/prompt/llm").is_none());
        assert_eq!(
            body.pointer("/platform_settings/overrides/conversation_config_override/agent/language"),
            Some(&json!(true))
        );
    }

    #[test]
    fn inr_grouping() {
        assert_eq!(format_inr(185.0), "₹185");
        assert_eq!(format_inr(4999.0), "₹4,999");
        assert_eq!(format_inr(48000.0), "₹48,000");
        assert_eq!(format_inr(4_800_000.0), "₹48,00,000");
        assert_eq!(format_inr(123_456_789.0), "₹12,34,56,789");
    }

    #[test]
    fn variables_match_the_agent_prompt_and_exclude_identifiers() {
        let reasons = vec!["You are on a call".to_string()];
        let vars = dynamic_variables(&AgentContext {
            customer_name: Some("Asha Patil"),
            payment: Some(PaymentContext {
                decision: Decision::HardStop,
                risk_score: 91,
                scam_type: ScamType::DigitalArrest,
                amount: 48000.0,
                payee_name: Some("CBI Verification Cell"),
                reasons: &reasons,
                cooloff_seconds: 30,
            }),
            history: &[],
            reconnected: false,
            language: Language::Hi,
        });
        let keys: Vec<&str> = vars.keys().map(String::as_str).collect();
        let mut expected = AGENT_VARIABLES.to_vec();
        expected.sort();
        assert_eq!(keys, expected);
        for key in AGENT_VARIABLES {
            assert!(AGENT_PROMPT.contains(&format!("{{{{{key}}}}}")), "{key} missing from prompt");
        }
        assert_eq!(vars["name"], json!("Asha"));
        assert!(vars["transaction_details"].as_str().unwrap().contains("₹48,000"));
        assert!(vars["issue_type"].as_str().unwrap().contains("digital arrest"));
        assert!(vars["history"].as_str().unwrap().starts_with("Preferred language: Hindi."));
        assert!(!vars.contains_key("user_id"));
    }

    #[test]
    fn reconnect_carries_transcript_without_codes() {
        let lines = vec![
            TranscriptLine { role: "agent".into(), text: "Who asked you to pay?".into() },
            TranscriptLine { role: "user".into(), text: "A CBI officer. He said my OTP is 482910".into() },
        ];
        let vars = dynamic_variables(&AgentContext {
            customer_name: None,
            payment: None,
            history: &lines,
            reconnected: true,
            language: Language::En,
        });
        let h = vars["history"].as_str().unwrap();
        assert!(h.contains("Customer: A CBI officer."));
        assert!(h.contains("Assistant: Who asked you to pay?"));
        assert!(!h.contains("482910"));
        assert_eq!(vars["name"], json!("Customer"));
        assert!(vars["previous_interaction"].as_str().unwrap().contains("reconnected"));
        assert!(vars["transaction_details"].as_str().unwrap().contains("No payment is on hold"));
    }
}
