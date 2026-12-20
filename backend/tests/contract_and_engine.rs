use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use scamshield_backend::app::{build_router, AppState};
use scamshield_backend::config::{Config, ElevenLabsConfig};
use scamshield_backend::db;
use scamshield_backend::demo_data;
use scamshield_backend::engine::llm::{self, LlmClient};
use scamshield_backend::engine::{guardrails, mule};
use scamshield_backend::schemas::{Language, ReasonCode, ScamType, TxnType};

struct TestEnv {
    _tmp: PathBuf,
    cfg: Config,
    router: Router,
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self._tmp);
    }
}

fn backend_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn new_test_env(name: &str) -> TestEnv {
    let root = backend_root();
    let tmp = std::env::temp_dir().join(format!(
        "scamshield-rust-test-{}-{}-{}",
        name,
        std::process::id(),
        rand::random::<u64>()
    ));
    let _ = fs::create_dir_all(&tmp);

    let cfg = Config {
        backend_dir: root.clone(),
        demo_mode: true,
        llm_disabled: true,
        llm_providers: vec!["ai_gateway".to_string(), "groq".to_string(), "openrouter".to_string()],
        ai_gateway_api_key: None,
        ai_gateway_model: "google/gemini-2.5-flash-lite".to_string(),
        groq_api_key: None,
        groq_model: "openai/gpt-oss-120b".to_string(),
        openrouter_api_key: None,
        openrouter_model: "google/gemma-4-31b-it:free".to_string(),
        anthropic_api_key: None,
        anthropic_model: "claude-haiku-5-5".to_string(),
        llm_timeout_s: 4.0,
        tts_enabled: false,
        tts_timeout_s: 4.0,
        elevenlabs: ElevenLabsConfig::default(),
        db_path: tmp.join("test.db"),
        cache_dir: tmp.join("cache"),
        artifacts_dir: root.join("ml").join("artifacts"),
        static_dir: root.join("static"),
        audio_dir: root.join("static").join("audio"),
        cors_origins: vec!["http://localhost:5173".to_string()],
        cooloff_seconds: 30,
        default_median_amount: 500.0,
        host: "127.0.0.1".to_string(),
        port: 0,
        frontend_dist: None,
    };

    db::seed_database(&cfg.db_path, true).expect("seed test DB");
    let state = AppState::from_config(cfg.clone());
    let router = build_router(state);
    TestEnv {
        _tmp: tmp,
        cfg,
        router,
    }
}

async fn req_json(
    router: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            builder = builder.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .expect("router response");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json_val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json_val)
}

fn assert_error(status: StatusCode, body: &Value, expected_status: StatusCode, expected_code: Option<&str>) {
    assert_eq!(status, expected_status);
    let obj = body.as_object().expect("error body object");
    assert_eq!(obj.len(), 1);
    let err = obj.get("error").and_then(|e| e.as_object()).expect("error inner");
    assert!(err.contains_key("code") && err.contains_key("message") && err.len() == 2);
    if let Some(code) = expected_code {
        assert_eq!(err.get("code").and_then(|v| v.as_str()), Some(code));
    }
}

#[tokio::test]
async fn test_health() {
    let env = new_test_env("health");
    let (status, body) = req_json(&env.router, Method::GET, "/api/v1/health", None).await;
    assert_eq!(status, StatusCode::OK);
    let keys: HashSet<&str> = body.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        keys,
        HashSet::from([
            "ok",
            "model_loaded",
            "llm_available",
            "demo_mode",
            "elevenlabs_tts",
            "voice_agent_available",
            "elevenlabs_accounts",
            "elevenlabs_accounts_ready"
        ])
    );
    assert_eq!(body["ok"], true);
    assert_eq!(body["model_loaded"], true);
}

#[tokio::test]
async fn test_check_payment_shape_and_languages() {
    let env = new_test_env("shape");
    let kyc = serde_json::to_value(&demo_data::scenarios()[0].payload).unwrap();
    let (status, body) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(kyc.clone())).await;
    assert_eq!(status, StatusCode::OK);
    let keys: HashSet<&str> = body.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(
        keys,
        HashSet::from([
            "txn_id",
            "risk_score",
            "decision",
            "scam_type",
            "reasons",
            "warning",
            "cooloff_seconds",
            "llm_used",
            "latency_ms"
        ])
    );
    assert!(body["txn_id"].as_str().unwrap().starts_with("t_"));
    let reasons = body["reasons"].as_array().unwrap();
    assert!(reasons.len() <= 4);
    let weights: Vec<f64> = reasons.iter().map(|r| r["weight"].as_f64().unwrap()).collect();
    let mut sorted = weights.clone();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap());
    assert_eq!(weights, sorted);

    // Language labels in Hindi (Devanagari)
    let mut kyc_hi = kyc;
    kyc_hi["language"] = json!("hi");
    let (_, hi_body) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(kyc_hi)).await;
    let first_label = hi_body["reasons"][0]["label"].as_str().unwrap();
    assert!(first_label.chars().any(|c| ('\u{0900}'..='\u{097F}').contains(&c)));
}

#[tokio::test]
async fn test_pass_has_null_warning_and_nullable_fields() {
    let env = new_test_env("pass");
    let mut kirana = serde_json::to_value(&demo_data::scenarios()[3].payload).unwrap();
    let (status, body) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(kirana.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["decision"], "pass");
    assert!(body["warning"].is_null());
    assert_eq!(body["cooloff_seconds"], 0);

    kirana["note"] = Value::Null;
    kirana["shared_message"] = Value::Null;
    kirana["payee_name"] = Value::Null;
    let (status2, _) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(kirana)).await;
    assert_eq!(status2, StatusCode::OK);
}

#[tokio::test]
async fn test_validation_errors_use_contract_shape() {
    let env = new_test_env("validation");
    let kirana = serde_json::to_value(&demo_data::scenarios()[3].payload).unwrap();

    let (s, b) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(json!({"user_id": "u"}))).await;
    assert_error(s, &b, StatusCode::UNPROCESSABLE_ENTITY, Some("VALIDATION_ERROR"));

    let mut bad_type = kirana.clone();
    bad_type["txn_type"] = json!("steal");
    let (s, b) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(bad_type)).await;
    assert_error(s, &b, StatusCode::UNPROCESSABLE_ENTITY, Some("VALIDATION_ERROR"));

    let mut bad_lang = kirana.clone();
    bad_lang["language"] = json!("fr");
    let (s, b) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(bad_lang)).await;
    assert_error(s, &b, StatusCode::UNPROCESSABLE_ENTITY, Some("VALIDATION_ERROR"));

    let mut bad_amt = kirana;
    bad_amt["amount"] = json!(-5);
    let (s, b) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(bad_amt)).await;
    assert_error(s, &b, StatusCode::UNPROCESSABLE_ENTITY, Some("VALIDATION_ERROR"));

    let (s, b) = req_json(&env.router, Method::POST, "/api/v1/feedback", Some(json!({"txn_id": "x", "outcome": "maybe"}))).await;
    assert_error(s, &b, StatusCode::UNPROCESSABLE_ENTITY, Some("VALIDATION_ERROR"));

    let (s, b) = req_json(&env.router, Method::GET, "/api/v1/nope", None).await;
    assert_error(s, &b, StatusCode::NOT_FOUND, None);
}

#[tokio::test]
async fn test_action_feedback_and_complaints_flow() {
    let env = new_test_env("complaints");
    let kyc = serde_json::to_value(&demo_data::scenarios()[0].payload).unwrap();
    let (_, chk) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(kyc.clone())).await;
    let txn = chk["txn_id"].as_str().unwrap().to_string();

    let (s, b) = req_json(&env.router, Method::POST, &format!("/api/v1/payments/{txn}/action"), Some(json!({"action": "cancelled"}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b, json!({"ok": true}));

    let (s, b) = req_json(&env.router, Method::POST, "/api/v1/feedback", Some(json!({"txn_id": txn, "outcome": "scam"}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b, json!({"ok": true}));

    let (s, b) = req_json(&env.router, Method::POST, "/api/v1/payments/t_missing/action", Some(json!({"action": "cancelled"}))).await;
    assert_error(s, &b, StatusCode::NOT_FOUND, Some("TXN_NOT_FOUND"));

    let (s, b) = req_json(&env.router, Method::POST, "/api/v1/feedback", Some(json!({"txn_id": "t_missing", "outcome": "scam"}))).await;
    assert_error(s, &b, StatusCode::NOT_FOUND, None);

    let (s, c) = req_json(
        &env.router,
        Method::POST,
        "/api/v1/complaints",
        Some(json!({
            "txn_id": txn,
            "language": "en",
            "victim_statement": "Someone called saying my KYC is expiring and asked me to accept a request."
        })),
    ).await;
    assert_eq!(s, StatusCode::CREATED);
    assert!(c["complaint_id"].as_str().unwrap().starts_with("c_"));
    assert_eq!(c["status"], "draft");
    let draft = c["draft_text"].as_str().unwrap();
    assert!(draft.contains(&txn) && draft.contains("kycrefund@okaxis"));

    let cid = c["complaint_id"].as_str().unwrap();
    let (s, got) = req_json(&env.router, Method::GET, &format!("/api/v1/complaints/{cid}"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(got, c);

    let (s, list) = req_json(&env.router, Method::GET, "/api/v1/complaints?user_id=u_demo_1", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(list["items"].as_array().unwrap().iter().any(|i| i["complaint_id"] == cid));

    let (s, empty) = req_json(&env.router, Method::GET, "/api/v1/complaints?user_id=nobody", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(empty, json!({"items": []}));

    let (s, b) = req_json(&env.router, Method::GET, "/api/v1/complaints/c_missing", None).await;
    assert_error(s, &b, StatusCode::NOT_FOUND, Some("COMPLAINT_NOT_FOUND"));
}

#[tokio::test]
async fn test_metrics_cors_and_static_audio() {
    let env = new_test_env("metrics");
    let kyc = serde_json::to_value(&demo_data::scenarios()[0].payload).unwrap();
    let kirana = serde_json::to_value(&demo_data::scenarios()[3].payload).unwrap();

    let (s, before) = req_json(&env.router, Method::GET, "/api/v1/metrics", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(before["mule_accounts_flagged"], 3);
    assert_eq!(before["model"]["thresholds"], json!({"warn": 40, "hard_stop": 70}));

    let (_, chk) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(kyc)).await;
    let txn = chk["txn_id"].as_str().unwrap();
    req_json(&env.router, Method::POST, &format!("/api/v1/payments/{txn}/action"), Some(json!({"action": "cancelled"}))).await;
    req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(kirana)).await;

    let (_, after) = req_json(&env.router, Method::GET, "/api/v1/metrics", None).await;
    assert_eq!(
        after["live"]["total_checks"].as_i64().unwrap(),
        before["live"]["total_checks"].as_i64().unwrap() + 2
    );
    assert_eq!(
        after["live"]["by_decision"]["hard_stop"].as_i64().unwrap(),
        before["live"]["by_decision"]["hard_stop"].as_i64().unwrap() + 1
    );
    assert_eq!(
        after["live"]["cancelled_after_warning"].as_i64().unwrap(),
        before["live"]["cancelled_after_warning"].as_i64().unwrap() + 1
    );

    // CORS preflight (localhost + wildcard *.vercel.app)
    let cors_req = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/v1/check-payment")
        .header("Origin", "http://localhost:5173")
        .header("Access-Control-Request-Method", "POST")
        .body(Body::empty())
        .unwrap();
    let cors_resp = env.router.clone().oneshot(cors_req).await.unwrap();
    assert_eq!(
        cors_resp.headers().get("access-control-allow-origin").and_then(|v| v.to_str().ok()),
        Some("http://localhost:5173")
    );

    let mut vercel_cfg = env.cfg.clone();
    vercel_cfg.cors_origins.push("https://*.vercel.app".to_string());
    let vercel_router = build_router(AppState::from_config(vercel_cfg));
    let vercel_cors = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/v1/check-payment")
        .header("Origin", "https://scamshield-preview.vercel.app")
        .header("Access-Control-Request-Method", "POST")
        .body(Body::empty())
        .unwrap();
    let vercel_resp = vercel_router.oneshot(vercel_cors).await.unwrap();
    assert_eq!(
        vercel_resp.headers().get("access-control-allow-origin").and_then(|v| v.to_str().ok()),
        Some("https://scamshield-preview.vercel.app")
    );

    // Missing static audio returns 404
    let (s, _) = req_json(&env.router, Method::GET, "/static/audio/doesnotexist.mp3", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_scenarios_determinism_in_all_languages() {
    let env = new_test_env("scenarios");
    let (_, sc_list) = req_json(&env.router, Method::GET, "/api/v1/demo/scenarios", None).await;
    let items = sc_list["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);

    for item in items {
        for lang in ["en", "hi", "mr"] {
            let mut payload = item["payload"].clone();
            payload["language"] = json!(lang);
            let mut scores = HashSet::new();
            for _ in 0..3 {
                let (s, res) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(payload.clone())).await;
                assert_eq!(s, StatusCode::OK);
                assert_eq!(res["decision"], item["expected_decision"]);
                scores.insert(res["risk_score"].as_i64().unwrap());
            }
            assert_eq!(scores.len(), 1);
        }
    }
}

#[tokio::test]
async fn test_guardrails_mule_and_privacy() {
    let env = new_test_env("guardrails");
    assert_eq!(guardrails::apply(10.0, true, TxnType::Send, None, None, &[]).0, 75.0);
    assert_eq!(guardrails::apply(90.0, true, TxnType::Send, None, None, &[]).0, 90.0);
    let (score, fired) = guardrails::apply(20.0, false, TxnType::Collect, Some("refund - enter PIN to receive"), None, &[]);
    assert_eq!(score, 80.0);
    assert!(fired.contains(&"COLLECT_PROMISES_MONEY"));
    assert!(guardrails::text_promises_money(&[Some("आपको पैसे मिलेंगे")]));

    // Mule after 3 distinct reporters
    let kirana = serde_json::to_value(&demo_data::scenarios()[3].payload).unwrap();
    let vpa = "brand.new.scammer@ybl";
    for uid in ["u_demo_1", "u_demo_2", "u_demo_3"] {
        let mut req = kirana.clone();
        req["user_id"] = json!(uid);
        req["payee_vpa"] = json!(vpa);
        let (_, chk) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(req)).await;
        let txn = chk["txn_id"].as_str().unwrap();
        req_json(&env.router, Method::POST, "/api/v1/feedback", Some(json!({"txn_id": txn, "outcome": "scam"}))).await;
        req_json(&env.router, Method::POST, "/api/v1/feedback", Some(json!({"txn_id": txn, "outcome": "scam"}))).await;
    }
    assert_eq!(mule::report_count(&env.cfg.db_path, vpa).unwrap(), 3);

    // Privacy: shared_message stored only with consent
    let arrest = serde_json::to_value(&demo_data::scenarios()[2].payload).unwrap();
    let (_, with_c) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(arrest.clone())).await;
    let mut no_c_req = arrest;
    no_c_req["user_id"] = json!("u_unknown");
    let (_, no_c) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(no_c_req)).await;

    let conn = db::connect(&env.cfg.db_path).unwrap();
    let stored: Option<String> = conn
        .query_row("SELECT shared_message FROM checks WHERE txn_id = ?1", rusqlite::params![with_c["txn_id"].as_str().unwrap()], |r| r.get(0))
        .unwrap();
    let unstored: Option<String> = conn
        .query_row("SELECT shared_message FROM checks WHERE txn_id = ?1", rusqlite::params![no_c["txn_id"].as_str().unwrap()], |r| r.get(0))
        .unwrap();
    assert!(stored.is_some());
    assert!(unstored.is_none());

    // Consent withdrawal clears stored shared_message
    let (s, _) = req_json(&env.router, Method::POST, "/api/v1/consent", Some(json!({"user_id": "u_demo_1", "consent": false}))).await;
    assert_eq!(s, StatusCode::OK);
    let after_withdraw: Option<String> = conn
        .query_row("SELECT shared_message FROM checks WHERE txn_id = ?1", rusqlite::params![with_c["txn_id"].as_str().unwrap()], |r| r.get(0))
        .unwrap();
    assert!(after_withdraw.is_none());
}

#[tokio::test]
async fn test_localize_warning_and_recent_checks() {
    let env = new_test_env("localize");
    let arrest = serde_json::to_value(&demo_data::scenarios()[2].payload).unwrap();
    let (_, chk) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(arrest)).await;
    let txn_id = chk["txn_id"].as_str().unwrap();

    let (s, loc) = req_json(&env.router, Method::GET, &format!("/api/v1/checks/{txn_id}/warning?language=hi"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(loc["warning"]["language"], "hi");
    assert!(!loc["warning"]["message"].as_str().unwrap().is_empty());

    let (s, recent) = req_json(&env.router, Method::GET, "/api/v1/checks?limit=5", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(recent["items"].as_array().unwrap().len(), 1);
    assert_eq!(recent["items"][0]["txn_id"], txn_id);
}

#[tokio::test]
async fn test_cache_key_matches_prewarmed_python_cache() {
    let root = backend_root();
    let mut cfg = Config::from_env();
    cfg.cache_dir = root.join("cache");
    cfg.llm_disabled = true;
    let client = LlmClient::from_config(&cfg);

    let sc = &demo_data::scenarios()[0].payload; // collect_kyc
    let verdict = client
        .classify_text(
            sc.note.as_deref(),
            sc.shared_message.as_deref(),
            sc.payee_name.as_deref(),
        )
        .await;
    assert_eq!(verdict.source, "cache");
    assert!(verdict.is_scam_text);
}

#[tokio::test]
async fn test_llm_provider_chain_and_rate_limit_fallback() {
    let calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let calls_ref = Arc::clone(&calls);

    let tmp = std::env::temp_dir().join(format!("scamshield-llm-mock-{}", rand::random::<u64>()));
    let mut cfg = Config::from_env();
    cfg.llm_disabled = false;
    cfg.llm_providers = vec!["groq".to_string(), "openrouter".to_string()];
    cfg.groq_api_key = Some("test-groq".to_string());
    cfg.openrouter_api_key = Some("test-or".to_string());
    cfg.cache_dir = tmp.clone();

    let client = LlmClient::from_config(&cfg).with_mock_transport(Arc::new(move |provider, _url, _body| {
        calls_ref.lock().unwrap().push(provider.to_string());
        if provider == "groq" {
            Ok((429, json!({"error": "rate limited"})))
        } else {
            Ok((
                200,
                json!({
                    "choices": [{
                        "message": {
                            "content": "```json\n{\"title\": \"Stop! Scam\", \"message\": \"Money will LEAVE your account. Cut the call.\"}\n```"
                        },
                        "finish_reason": "stop"
                    }]
                }),
            ))
        }
    }));

    let w = client
        .write_warning(ScamType::KycScam, &[ReasonCode::OnCall], Language::En, 999.0, None, true)
        .await;
    assert_eq!(w.source, "llm");
    assert_eq!(w.title, "Stop! Scam");
    assert_eq!(*calls.lock().unwrap(), vec!["groq", "openrouter"]);

    // Second call skips rate-limited groq and hits openrouter directly
    let _ = client
        .write_warning(ScamType::DigitalArrest, &[ReasonCode::OnCall], Language::En, 999.0, None, true)
        .await;
    assert_eq!(*calls.lock().unwrap(), vec!["groq", "openrouter", "openrouter"]);

    // Third call hits disk cache (no extra HTTP call)
    let cached = client
        .write_warning(ScamType::KycScam, &[ReasonCode::OnCall], Language::En, 999.0, None, true)
        .await;
    assert_eq!(cached.source, "cache");
    assert_eq!(calls.lock().unwrap().len(), 3);

    // Unreachable providers go into offline backoff
    let offline_calls: Arc<Mutex<usize>> = Arc::new(Mutex::new(0));
    let offline_ref = Arc::clone(&offline_calls);
    let offline_client = LlmClient::from_config(&cfg).with_mock_transport(Arc::new(move |_, _, _| {
        *offline_ref.lock().unwrap() += 1;
        Err("no network".to_string())
    }));
    let v1 = offline_client.classify_text(Some("CBI arrest warrant"), None, None).await;
    let _ = offline_client.classify_text(Some("other text"), None, None).await;
    assert_eq!(v1.source, "keyword_fallback");
    assert_eq!(v1.scam_type, ScamType::DigitalArrest);
    assert_eq!(*offline_calls.lock().unwrap(), 2);
    assert!(!offline_client.is_available());

    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn test_latency_p95_without_llm() {
    let env = new_test_env("latency");
    let kirana = serde_json::to_value(&demo_data::scenarios()[3].payload).unwrap();
    let mut times = Vec::with_capacity(40);
    for _ in 0..40 {
        let t = Instant::now();
        let (s, _) = req_json(&env.router, Method::POST, "/api/v1/check-payment", Some(kirana.clone())).await;
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(s, StatusCode::OK);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p95 = times[((times.len() as f64 * 0.95) as usize).saturating_sub(1)];
    assert!(p95 < 50.0, "expected fast Rust p95 < 50ms, got {p95:.2}ms");

    // Ensure unused BTreeMap import check stays clean
    let _ = BTreeMap::<String, Value>::new();
    let _ = llm::keyword_verdict(None, None, None);
}
