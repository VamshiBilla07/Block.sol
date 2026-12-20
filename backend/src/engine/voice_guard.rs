use serde::{Deserialize, Serialize};

use crate::schemas::Language;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum InterventionAction {
    SafeToProceed,
    CoolingOff60s,
    HardBlockAndReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VoiceScamVector {
    None,
    DigitalArrest,
    KycUrgency,
    RemoteAccessCoercion,
    QrCollectTrap,
    GeneralCoercion,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VoiceInterveneRequest {
    pub txn_id: Option<String>,
    pub amount: f64,
    pub payee_vpa: String,
    #[serde(default)]
    pub language: Language,
    pub transcript: String,
    #[serde(default)]
    pub active_call: bool,
    #[serde(default)]
    pub screen_share_active: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceInterveneResponse {
    pub txn_id: Option<String>,
    pub coercion_score: u8,
    pub detected_scam_vector: VoiceScamVector,
    pub intervention_action: InterventionAction,
    pub reply_text: String,
    pub audio_url: Option<String>,
    pub signals_triggered: Vec<String>,
}

/// Evaluates live STT transcript + session telemetry (active call, screen-share)
/// to detect psychological coercion or APP scam scripts before UPI PIN entry.
pub fn evaluate_voice_coercion(req: &VoiceInterveneRequest) -> (u8, VoiceScamVector, InterventionAction, Vec<String>, String) {
    let text = req.transcript.to_lowercase();
    let mut score: i32 = 0;
    let mut signals = Vec::new();
    let mut vector = VoiceScamVector::None;

    let digital_arrest_terms = [
        "cbi", "police", "trai", "customs", "narcotics", "arrest", "warrant",
        "money laundering", "giraftar", "thanedaar", "digital arrest", "case",
    ];
    let kyc_terms = [
        "kyc", "block", "freeze", "suspend", "band ho jayega", "pan card",
        "aadhaar", "account band", "expire",
    ];
    let remote_terms = [
        "anydesk", "teamviewer", "quicksupport", "rustdesk", "screen share",
        "remote", "app download",
    ];
    let qr_terms = [
        "refund", "cashback", "qr", "pin", "receive", "collect", "paise aayenge",
    ];
    let urgency_terms = [
        "urgent", "jaldi", "secret", "batao mat", "don't tell", "kisi ko mat",
        "forced", "abhi bhejo", "immediately",
    ];

    if digital_arrest_terms.iter().any(|t| text.contains(t)) {
        score += 65;
        vector = VoiceScamVector::DigitalArrest;
        signals.push("authority_impersonation_or_digital_arrest".to_string());
    }
    if remote_terms.iter().any(|t| text.contains(t)) || req.screen_share_active {
        score += 60;
        if vector == VoiceScamVector::None {
            vector = VoiceScamVector::RemoteAccessCoercion;
        }
        signals.push("remote_access_or_screen_share_detected".to_string());
    }
    if kyc_terms.iter().any(|t| text.contains(t)) {
        score += 45;
        if vector == VoiceScamVector::None {
            vector = VoiceScamVector::KycUrgency;
        }
        signals.push("kyc_or_account_freeze_urgency".to_string());
    }
    if qr_terms.iter().any(|t| text.contains(t)) {
        score += 40;
        if vector == VoiceScamVector::None {
            vector = VoiceScamVector::QrCollectTrap;
        }
        signals.push("qr_or_refund_pin_trap".to_string());
    }
    if urgency_terms.iter().any(|t| text.contains(t)) {
        score += 25;
        if vector == VoiceScamVector::None {
            vector = VoiceScamVector::GeneralCoercion;
        }
        signals.push("psychological_urgency_or_secrecy".to_string());
    }
    if req.active_call {
        score += 25;
        signals.push("active_unknown_call_during_payment".to_string());
    }
    if req.amount >= 25_000.0 && score > 0 {
        score += 10;
        signals.push("high_value_transfer_under_coercion".to_string());
    }

    let clamped = score.clamp(0, 100) as u8;
    let action = if clamped >= 70 {
        InterventionAction::HardBlockAndReport
    } else if clamped >= 35 {
        InterventionAction::CoolingOff60s
    } else {
        InterventionAction::SafeToProceed
    };

    let reply_text = build_vernacular_reply(&req.language, &action, &vector, req.amount, &req.payee_vpa);
    (clamped, vector, action, signals, reply_text)
}

fn build_vernacular_reply(
    lang: &Language,
    action: &InterventionAction,
    vector: &VoiceScamVector,
    amount: f64,
    payee_vpa: &str,
) -> String {
    match (lang, action) {
        (Language::Hi, InterventionAction::HardBlockAndReport) => format!(
            "Rukhiye! Yeh ₹{amount:.0} ka transfer ({payee_vpa}) ek gambhir scam ho sakta hai ({vector:?}). Koi bhi police, CBI ya bank aapse phone par paise nahi mangta. Humne yeh payment suraksha ke liye rok diya hai."
        ),
        (Language::Hi, InterventionAction::CoolingOff60s) => format!(
            "Savdhaan! ₹{amount:.0} bhejne se pehle 60 second rukhein. Kya aap kisi anjaan call par hain? Pehli baar {payee_vpa} ko paise bhejne se pehle verify zaroor karein."
        ),
        (Language::Hi, InterventionAction::SafeToProceed) => {
            "Sab theek lag raha hai. Aap surakshit tarike se apna UPI PIN daal kar payment poora kar sakte hain.".to_string()
        }
        (_, InterventionAction::HardBlockAndReport) => format!(
            "Stop! This ₹{amount:.0} transfer to {payee_vpa} shows strong signs of a {vector:?} scam. No government agency, police, or bank will ever ask you to transfer money on a call. We have blocked this payment to protect your account."
        ),
        (_, InterventionAction::CoolingOff60s) => format!(
            "Hold on! Before sending ₹{amount:.0} to {payee_vpa}, please take 60 seconds to verify. Never enter your UPI PIN while on an unknown call or to receive a refund."
        ),
        (_, InterventionAction::SafeToProceed) => {
            "No coercion signals detected. You may safely proceed with your payment.".to_string()
        }
    }
}
