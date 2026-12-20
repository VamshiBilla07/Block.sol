//! Tests for the DPDP fixes (consent-gated LLM use, retention, erasure) and the
//! ElevenLabs integrations (TTS + live voice agent). ElevenLabs is replaced by a
//! local mock HTTP server, so no real API calls are made.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::{
    body::Body,
    extract::{Path as AxumPath, Query},
    http::{HeaderMap, Method, Request, StatusCode},
    routing::{get, post},
    Json, Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use scamshield_backend::app::{build_router, AppState};
use scamshield_backend::config::{Config, ElevenLabsConfig};
use scamshield_backend::db;
use scamshield_backend::demo_data;
use scamshield_backend::engine::llm::LlmClient;
use scamshield_backend::engine::tts::TtsClient;
use scamshield_backend::schemas::Language;

fn backend_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn tmp_dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "scamshield-el-{name}-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    ));
    fs::create_dir_all(&p).unwrap();
    p
}

fn base_config(tmp: &PathBuf) -> Config {
    let root = backend_root();
    let mut cfg = Config::from_env();
    cfg.backend_dir = root.clone();
    cfg.llm_disabled = true;
    cfg.tts_enabled = false;
    cfg.elevenlabs = ElevenLabsConfig::default();
    cfg.db_path = tmp.join("test.db");
    cfg.cache_dir = tmp.join("cache");
    cfg.artifacts_dir = root.join("ml").join("artifacts");
    cfg.static_dir = tmp.join("static");
    cfg.audio_dir = tmp.join("static").join("audio");
    cfg.frontend_dist = None;
    cfg
}

async fn req_json(router: &Router, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            builder = builder.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = router.clone().oneshot(builder.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Starts a mock HTTP server on 127.0.0.1 and returns its base URL.
async fn spawn_mock(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    format!("http://{addr}")
}

/// Bodies of every LLM request the mock transport saw.
type Seen = Arc<Mutex<Vec<String>>>;

fn recording_llm(cfg: &Config, seen: Seen) -> LlmClient {
    LlmClient::from_config(cfg).with_mock_transport(Arc::new(move |_provider, _url, body| {
        seen.lock().unwrap().push(body.to_string());
        Ok((
            200,
            json!({"choices": [{"message": {"content":
                "{\"is_scam_text\": true, \"scam_type\": \"digital_arrest\", \"confidence\": 0.9, \"red_flags\": [\"arrest threat\"], \"title\": \"Stop\", \"message\": \"Do not pay.\", \"draft_text\": \"x\"}"
            }, "finish_reason": "stop"}]}),
        ))
    }))
}

#[tokio::test]
async fn message_text_never_reaches_llm_without_consent() {
    let tmp = tmp_dir("consent");
    let mut cfg = base_config(&tmp);
    cfg.llm_disabled = false;
    cfg.llm_providers = vec!["groq".to_string()];
    cfg.groq_api_key = Some("test".to_string());
    db::seed_database(&cfg.db_path, true).unwrap();

    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let state = AppState::with_components(cfg.clone(), Some(recording_llm(&cfg, Arc::clone(&seen))));
    let router = build_router(state);

    let marker = "UNIQUE-MARKER-7731 stay on the video call and pay";
    let mut req = serde_json::to_value(&demo_data::scenarios()[2].payload).unwrap();
    req["user_id"] = json!("u_new_user");
    req["shared_message"] = json!(marker);

    // No consent recorded for this user: text must not be sent anywhere.
    let (s, chk) = req_json(&router, Method::POST, "/api/v1/check-payment", Some(req.clone())).await;
    assert_eq!(s, StatusCode::OK);
    assert!(
        !seen.lock().unwrap().iter().any(|b| b.contains("UNIQUE-MARKER-7731")),
        "shared message leaked to LLM without consent"
    );
    // Still scored: keyword reader flags the text.
    assert_ne!(chk["decision"], "pass");

    // Complaint statement is also kept on the server without consent.
    let txn = chk["txn_id"].as_str().unwrap().to_string();
    let (s, _) = req_json(
        &router,
        Method::POST,
        "/api/v1/complaints",
        Some(json!({"txn_id": txn, "victim_statement": "STATEMENT-MARKER-5512 the caller said he was CBI", "language": "en"})),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    assert!(!seen.lock().unwrap().iter().any(|b| b.contains("STATEMENT-MARKER-5512")));

    // After consent, the LLM is used.
    let (s, _) = req_json(&router, Method::POST, "/api/v1/consent", Some(json!({"user_id": "u_new_user", "consent": true}))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = req_json(&router, Method::POST, "/api/v1/check-payment", Some(req)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(seen.lock().unwrap().iter().any(|b| b.contains("UNIQUE-MARKER-7731")));

    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn consent_withdrawal_clears_message_and_quoted_red_flags() {
    let tmp = tmp_dir("withdraw");
    let cfg = base_config(&tmp);
    db::seed_database(&cfg.db_path, true).unwrap();
    let router = build_router(AppState::from_config(cfg.clone()));

    let arrest = serde_json::to_value(&demo_data::scenarios()[2].payload).unwrap();
    let (_, chk) = req_json(&router, Method::POST, "/api/v1/check-payment", Some(arrest)).await;
    let txn = chk["txn_id"].as_str().unwrap().to_string();

    let conn = db::connect(&cfg.db_path).unwrap();
    let flags_before: Option<String> = conn
        .query_row("SELECT json_extract(llm_json, '$.red_flags') FROM checks WHERE txn_id = ?1", [&txn], |r| r.get(0))
        .unwrap();
    assert!(flags_before.is_some_and(|f| f != "[]"), "scenario should have red flags");

    req_json(&router, Method::POST, "/api/v1/consent", Some(json!({"user_id": "u_demo_1", "consent": false}))).await;

    let (msg, flags): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT shared_message, json_extract(llm_json, '$.red_flags') FROM checks WHERE txn_id = ?1",
            [&txn],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(msg.is_none());
    assert_eq!(flags.as_deref(), Some("[]"));
    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn retention_redacts_and_deletes_old_records() {
    let tmp = tmp_dir("retention");
    let cfg = base_config(&tmp);
    db::seed_database(&cfg.db_path, true).unwrap();
    let router = build_router(AppState::from_config(cfg.clone()));

    let mut kirana = serde_json::to_value(&demo_data::scenarios()[3].payload).unwrap();
    kirana["note"] = json!("Milk and groceries");
    let arrest = serde_json::to_value(&demo_data::scenarios()[2].payload).unwrap();
    let (_, pass_old) = req_json(&router, Method::POST, "/api/v1/check-payment", Some(kirana.clone())).await;
    let (_, stop_old) = req_json(&router, Method::POST, "/api/v1/check-payment", Some(arrest)).await;
    let (_, pass_new) = req_json(&router, Method::POST, "/api/v1/check-payment", Some(kirana)).await;
    let (pass_old, stop_old, pass_new) = (
        pass_old["txn_id"].as_str().unwrap().to_string(),
        stop_old["txn_id"].as_str().unwrap().to_string(),
        pass_new["txn_id"].as_str().unwrap().to_string(),
    );

    let conn = db::connect(&cfg.db_path).unwrap();
    conn.execute("UPDATE checks SET created_at = '2026-10-01T10:00:00+05:30' WHERE txn_id = ?1", [&pass_old]).unwrap();
    conn.execute("UPDATE checks SET created_at = '2026-01-01T10:00:00+05:30' WHERE txn_id = ?1", [&stop_old]).unwrap();

    let changed = db::apply_retention(&cfg.db_path).unwrap();
    assert!(changed >= 2);

    let note_old: Option<String> = conn.query_row("SELECT note FROM checks WHERE txn_id = ?1", [&pass_old], |r| r.get(0)).unwrap();
    let note_new: Option<String> = conn.query_row("SELECT note FROM checks WHERE txn_id = ?1", [&pass_new], |r| r.get(0)).unwrap();
    let stop_rows: i64 = conn.query_row("SELECT COUNT(*) FROM checks WHERE txn_id = ?1", [&stop_old], |r| r.get(0)).unwrap();
    assert!(note_old.is_none(), "30-day-old passed check keeps no free text");
    assert!(note_new.is_some(), "recent check untouched");
    assert_eq!(stop_rows, 0, "180-day-old record deleted");
    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn erase_endpoint_removes_all_user_data() {
    let tmp = tmp_dir("erase");
    let cfg = base_config(&tmp);
    db::seed_database(&cfg.db_path, true).unwrap();
    let router = build_router(AppState::from_config(cfg.clone()));

    let mut req = serde_json::to_value(&demo_data::scenarios()[2].payload).unwrap();
    req["user_id"] = json!("u_demo_2");
    let (_, chk) = req_json(&router, Method::POST, "/api/v1/check-payment", Some(req)).await;
    let txn = chk["txn_id"].as_str().unwrap();
    req_json(&router, Method::POST, "/api/v1/feedback", Some(json!({"txn_id": txn, "outcome": "scam"}))).await;

    let (s, body) = req_json(&router, Method::DELETE, "/api/v1/users/u_demo_2/data", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(body["deleted_rows"].as_u64().unwrap() > 0);

    let conn = db::connect(&cfg.db_path).unwrap();
    for table_sql in [
        "SELECT COUNT(*) FROM checks WHERE user_id = 'u_demo_2'",
        "SELECT COUNT(*) FROM payment_history WHERE user_id = 'u_demo_2'",
        "SELECT COUNT(*) FROM reports WHERE reporter_id = 'u_demo_2'",
        "SELECT COUNT(*) FROM users WHERE user_id = 'u_demo_2'",
    ] {
        let n: i64 = conn.query_row(table_sql, [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0, "{table_sql}");
    }
    // Other users untouched.
    let others: i64 = conn.query_row("SELECT COUNT(*) FROM payment_history WHERE user_id = 'u_demo_1'", [], |r| r.get(0)).unwrap();
    assert!(others > 0);
    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn elevenlabs_tts_generates_and_caches_mp3() {
    let tmp = tmp_dir("tts");
    let hits: Arc<Mutex<Vec<(String, Value, Option<String>)>>> = Arc::new(Mutex::new(Vec::new()));
    let hits_ref = Arc::clone(&hits);
    let mock = Router::new().route(
        "/v1/text-to-speech/{voice}",
        post(move |AxumPath(voice): AxumPath<String>, headers: HeaderMap, Json(body): Json<Value>| {
            let hits = Arc::clone(&hits_ref);
            async move {
                let key = headers.get("xi-api-key").and_then(|v| v.to_str().ok()).map(str::to_string);
                hits.lock().unwrap().push((voice, body, key));
                ([("content-type", "audio/mpeg")], vec![0x49u8, 0x44, 0x33, 0x04])
            }
        }),
    );
    let base = spawn_mock(mock).await;

    let el = ElevenLabsConfig {
        base_url: base,
        voice_id: "voice123".to_string(),
        ..ElevenLabsConfig::default()
    }
    .with_account("el-test-key", None);
    let tts = TtsClient::new(tmp.join("audio"), true, 4.0).with_elevenlabs(&el);
    assert!(tts.elevenlabs_enabled());

    let url = tts.audio_url("थांबा! ही फसवणूक असू शकते.", Language::Mr, true).await.unwrap();
    assert!(url.starts_with("/static/audio/el_") && url.ends_with(".mp3"), "{url}");
    let filename = url.rsplit('/').next().unwrap();
    assert!(tts.find_existing(filename).is_some());

    {
        let calls = hits.lock().unwrap();
        assert_eq!(calls.len(), 1);
        let (voice, body, key) = &calls[0];
        assert_eq!(voice, "voice123");
        assert_eq!(key.as_deref(), Some("el-test-key"));
        assert_eq!(body["language_code"], "mr");
        assert_eq!(body["model_id"], "eleven_v4_turbo");
        assert!(body["voice_settings"]["speed"].as_f64().unwrap() < 1.0);
    }

    // Second request is served from disk.
    let again = tts.audio_url("थांबा! ही फसवणूक असू शकते.", Language::Mr, true).await.unwrap();
    assert_eq!(again, url);
    assert_eq!(hits.lock().unwrap().len(), 1);
    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn voice_agent_session_requires_config_and_consent() {
    let tmp = tmp_dir("agent");
    let seen_agent: Arc<Mutex<Vec<(String, Option<String>)>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_ref = Arc::clone(&seen_agent);
    let mock = Router::new().route(
        "/v1/convai/conversation/token",
        get(move |Query(q): Query<std::collections::HashMap<String, String>>, headers: HeaderMap| {
            let seen = Arc::clone(&seen_ref);
            async move {
                let key = headers.get("xi-api-key").and_then(|v| v.to_str().ok()).map(str::to_string);
                seen.lock().unwrap().push((q.get("agent_id").cloned().unwrap_or_default(), key));
                Json(json!({"token": "tok_live_123"}))
            }
        }),
    );
    let base = spawn_mock(mock).await;

    // 1. Not configured -> 503
    let cfg = base_config(&tmp);
    db::seed_database(&cfg.db_path, true).unwrap();
    let router = build_router(AppState::from_config(cfg.clone()));
    let arrest = serde_json::to_value(&demo_data::scenarios()[2].payload).unwrap();
    let (_, chk) = req_json(&router, Method::POST, "/api/v1/check-payment", Some(arrest.clone())).await;
    let txn = chk["txn_id"].as_str().unwrap().to_string();
    let uri = format!("/api/v1/checks/{txn}/agent-session");
    let (s, body) = req_json(&router, Method::POST, &uri, Some(json!({"language": "hi"}))).await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "VOICE_AGENT_NOT_CONFIGURED");

    let (_, health) = req_json(&router, Method::GET, "/api/v1/health", None).await;
    assert_eq!(health["voice_agent_available"], false);

    // 2. Configured
    let mut cfg2 = cfg.clone();
    cfg2.elevenlabs = ElevenLabsConfig {
        base_url: base,
        ..ElevenLabsConfig::default()
    }
    .with_account("el-key", Some("agent_abc"));
    let router = build_router(AppState::from_config(cfg2));
    let (_, health) = req_json(&router, Method::GET, "/api/v1/health", None).await;
    assert_eq!(health["voice_agent_available"], true);

    // Unknown txn -> 404
    let (s, _) = req_json(&router, Method::POST, "/api/v1/checks/t_nope/agent-session", Some(json!({}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Consent (seeded demo user has it) -> token + context
    let (s, body) = req_json(&router, Method::POST, &uri, Some(json!({"language": "hi"}))).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    assert_eq!(body["conversation_token"], "tok_live_123");
    assert_eq!(body["language"], "hi");
    assert_eq!(body["account"], 0);
    assert_eq!(body["override_first_message"], false);
    let vars = &body["dynamic_variables"];
    assert!(vars["history"].as_str().unwrap().starts_with("Preferred language: Hindi."));
    assert!(vars["transaction_details"].as_str().unwrap().contains("₹48,000"));
    assert!(body["first_message"].as_str().unwrap().contains("₹48,000"));
    assert!(vars.get("user_id").is_none());
    assert_eq!(vars.as_object().unwrap().len(), 5);
    assert_eq!(
        *seen_agent.lock().unwrap(),
        vec![("agent_abc".to_string(), Some("el-key".to_string()))]
    );

    // Consent withdrawn -> 403, no token minted
    req_json(&router, Method::POST, "/api/v1/consent", Some(json!({"user_id": "u_demo_1", "consent": false}))).await;
    let (s, body) = req_json(&router, Method::POST, &uri, Some(json!({}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "CONSENT_REQUIRED");
    assert_eq!(seen_agent.lock().unwrap().len(), 1);

    let _ = fs::remove_dir_all(&tmp);
}

/// Mock ElevenLabs that answers per API key: `quota` keys get the real quota error,
/// others get a token named after their agent. Records (agent_id, key) per call.
type AgentCalls = Arc<Mutex<Vec<(String, String)>>>;

async fn spawn_multi_account_mock(calls: AgentCalls) -> String {
    let mock = Router::new()
        .route(
            "/v1/convai/conversation/token",
            get(move |Query(q): Query<std::collections::HashMap<String, String>>, headers: HeaderMap| {
                let calls = Arc::clone(&calls);
                async move {
                    let key = headers.get("xi-api-key").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                    let agent = q.get("agent_id").cloned().unwrap_or_default();
                    calls.lock().unwrap().push((agent.clone(), key.clone()));
                    if key.contains("quota") {
                        (
                            StatusCode::UNAUTHORIZED,
                            Json(json!({"detail": {"status": "quota_exceeded", "message": "This request exceeds your quota of 10000."}})),
                        )
                    } else {
                        (StatusCode::OK, Json(json!({"token": format!("tok_{agent}")})))
                    }
                }
            }),
        )
        .route(
            "/v1/text-to-speech/{voice}",
            post(move |headers: HeaderMap| async move {
                let key = headers.get("xi-api-key").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                if key.contains("quota") {
                    (
                        StatusCode::UNAUTHORIZED,
                        [("content-type", "application/json")],
                        br#"{"detail":{"status":"quota_exceeded"}}"#.to_vec(),
                    )
                } else {
                    (StatusCode::OK, [("content-type", "audio/mpeg")], vec![0x49u8, 0x44, 0x33, 0x04])
                }
            }),
        );
    spawn_mock(mock).await
}

#[tokio::test]
async fn voice_agent_moves_to_backup_account_when_quota_runs_out() {
    let tmp = tmp_dir("failover");
    let calls: AgentCalls = Arc::new(Mutex::new(Vec::new()));
    let base = spawn_multi_account_mock(Arc::clone(&calls)).await;

    let mut cfg = base_config(&tmp);
    cfg.elevenlabs = ElevenLabsConfig { base_url: base, ..ElevenLabsConfig::default() }
        .with_account("key-1-quota", Some("agent_one"))
        .with_account("key-2", Some("agent_two"))
        .with_account("key-3", Some("agent_three"));
    db::seed_database(&cfg.db_path, true).unwrap();
    let router = build_router(AppState::from_config(cfg));

    // Account 1 is out of quota -> the token comes from account 2 in the same request.
    let (s, body) = req_json(&router, Method::POST, "/api/v1/customer/agent-session", Some(json!({"language": "mr"}))).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    assert_eq!(body["conversation_token"], "tok_agent_two");
    assert_eq!(body["account"], 1);
    assert!(body["dynamic_variables"]["transaction_details"].as_str().unwrap().contains("No payment is on hold"));
    assert_eq!(calls.lock().unwrap().len(), 2);

    // Account 1 now rests: the next session goes straight to account 2.
    let (_, health) = req_json(&router, Method::GET, "/api/v1/health", None).await;
    assert_eq!(health["elevenlabs_accounts"], 3);
    assert_eq!(health["elevenlabs_accounts_ready"], 2);
    calls.lock().unwrap().clear();
    let (_, body) = req_json(&router, Method::POST, "/api/v1/customer/agent-session", Some(json!({}))).await;
    assert_eq!(body["conversation_token"], "tok_agent_two");
    assert_eq!(*calls.lock().unwrap(), vec![("agent_two".to_string(), "key-2".to_string())]);

    // The live call on account 2 drops with a quota error -> reconnect on account 3,
    // carrying the conversation so far (without the OTP the user read out).
    calls.lock().unwrap().clear();
    let (s, body) = req_json(
        &router,
        Method::POST,
        "/api/v1/customer/agent-session",
        Some(json!({
            "language": "en",
            "failed_account": 1,
            "failure": "Agent ended: quota exceeded",
            "history": [
                {"role": "agent", "text": "Who asked you to pay?"},
                {"role": "user", "text": "A bank officer, he wanted OTP 482910"}
            ]
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{body}");
    assert_eq!(body["conversation_token"], "tok_agent_three");
    assert_eq!(body["account"], 2);
    let vars = &body["dynamic_variables"];
    let history = vars["history"].as_str().unwrap();
    assert!(history.contains("Customer: A bank officer"));
    assert!(!history.contains("482910"));
    assert!(vars["previous_interaction"].as_str().unwrap().contains("reconnected"));
    assert_eq!(*calls.lock().unwrap(), vec![("agent_three".to_string(), "key-3".to_string())]);

    // Every account resting -> they are still tried as a last resort, then 502.
    let (s, body) = req_json(
        &router,
        Method::POST,
        "/api/v1/customer/agent-session",
        Some(json!({"failed_account": 2, "failure": "quota"})),
    )
    .await;
    // Account 2 (index 1) is the soonest back and quota-free in the mock, so it serves.
    assert_eq!(s, StatusCode::OK, "{body}");
    assert_eq!(body["account"], 1);

    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn voice_warnings_use_backup_account_when_quota_runs_out() {
    let tmp = tmp_dir("tts-failover");
    let calls: AgentCalls = Arc::new(Mutex::new(Vec::new()));
    let base = spawn_multi_account_mock(calls).await;
    let el = ElevenLabsConfig { base_url: base, ..ElevenLabsConfig::default() }
        .with_account("key-1-quota", None)
        .with_account("key-2", None);
    let tts = TtsClient::new(tmp.join("audio"), true, 4.0).with_elevenlabs(&el);
    let url = tts.audio_url("Stop! This may be a scam.", Language::En, true).await;
    assert!(url.is_some_and(|u| u.starts_with("/static/audio/el_")));
    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn customer_agent_session_needs_consent() {
    let tmp = tmp_dir("cust-consent");
    let calls: AgentCalls = Arc::new(Mutex::new(Vec::new()));
    let base = spawn_multi_account_mock(Arc::clone(&calls)).await;
    let mut cfg = base_config(&tmp);
    cfg.elevenlabs = ElevenLabsConfig { base_url: base, ..ElevenLabsConfig::default() }
        .with_account("key-1", Some("agent_one"));
    db::seed_database(&cfg.db_path, true).unwrap();
    let router = build_router(AppState::from_config(cfg));
    req_json(&router, Method::POST, "/api/v1/consent", Some(json!({"user_id": "u_demo_1", "consent": false}))).await;
    let (s, body) = req_json(&router, Method::POST, "/api/v1/customer/agent-session", Some(json!({}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "CONSENT_REQUIRED");
    assert!(calls.lock().unwrap().is_empty());
    let _ = fs::remove_dir_all(&tmp);
}
