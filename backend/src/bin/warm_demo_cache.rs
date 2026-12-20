use std::fs;

use scamshield_backend::config::Config;
use scamshield_backend::db;
use scamshield_backend::demo_data;
use scamshield_backend::engine::llm::LlmClient;
use scamshield_backend::engine::model::ModelEngine;
use scamshield_backend::engine::scorer;
use scamshield_backend::engine::templates;
use scamshield_backend::engine::tts::TtsClient;
use scamshield_backend::schemas::{Language, ScamType};

#[tokio::main]
async fn main() {
    let mut cfg = Config::from_env();
    let tmp_dir = std::env::temp_dir().join(format!("scamshield-warm-{}", std::process::id()));
    let _ = fs::create_dir_all(&tmp_dir);
    cfg.db_path = tmp_dir.join("warm.db");

    if let Err(err) = db::seed_database(&cfg.db_path, true) {
        eprintln!("Failed to seed throwaway DB: {err}");
        std::process::exit(1);
    }

    let model = ModelEngine::from_artifacts(&cfg.artifacts_dir);
    let llm = LlmClient::from_config(&cfg);
    let tts = TtsClient::new(cfg.audio_dir.clone(), cfg.tts_enabled, cfg.tts_timeout_s)
        .with_elevenlabs(&cfg.elevenlabs);

    let providers: Vec<String> = llm
        .configured_providers()
        .into_iter()
        .map(|p| format!("{p}:{}", llm.model_name(&p)))
        .collect();
    if llm.is_available() {
        println!("LLM: ON {}", providers.join(", "));
    } else {
        println!("LLM: OFF (no API keys or LLM_DISABLED); using cache/fallbacks");
    }

    let mut failures = 0usize;
    let scenarios = demo_data::scenarios();
    for lang in [Language::En, Language::Hi, Language::Mr] {
        for sc in &scenarios {
            let mut req1 = sc.payload.clone();
            req1.language = lang;
            let req2 = req1.clone();

            let r1 = scorer::check_payment(&cfg, &model, &llm, &tts, req1)
                .await
                .expect("check_payment r1");
            let r2 = scorer::check_payment(&cfg, &model, &llm, &tts, req2)
                .await
                .expect("check_payment r2");

            let ok = r1.decision == sc.expected_decision && r2.decision == sc.expected_decision;
            if !ok {
                failures += 1;
            }
            let audio_status = match r2.warning.as_ref().and_then(|w| w.audio_url.as_ref()) {
                Some(_) => "audio ok",
                None if r2.warning.is_some() => "no audio",
                None => "-",
            };
            println!(
                "  [{}] {} {:<20} {:<9?} score={:<3} llm_used={:<5} {}  {}ms",
                if ok { "OK" } else { "FAIL" },
                lang.as_str(),
                sc.id,
                r2.decision,
                r2.risk_score,
                r2.llm_used,
                audio_status,
                r2.latency_ms
            );
        }
    }

    // Also pre-warm audio for every fallback warning template across all scam types x languages x severities
    for scam_type in [
        ScamType::CollectRequestScam,
        ScamType::FakeCustomerCare,
        ScamType::KycScam,
        ScamType::DigitalArrest,
        ScamType::Impersonation,
        ScamType::Unknown,
    ] {
        for lang in [Language::En, Language::Hi, Language::Mr] {
            for hard_stop in [true, false] {
                let (title, message) = templates::fallback_warning(scam_type, lang, hard_stop);
                let spoken = format!("{title}. {message}");
                let _ = tts.audio_url(&spoken, lang, true).await;
            }
        }
    }

    let n_llm = fs::read_dir(cfg.cache_dir.join("llm"))
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
                .count()
        })
        .unwrap_or(0);
    let n_mp3 = fs::read_dir(&cfg.audio_dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("mp3"))
                .count()
        })
        .unwrap_or(0);

    let _ = fs::remove_dir_all(&tmp_dir);
    println!("\ncache: {n_llm} LLM entries, {n_mp3} audio files");
    if failures == 0 {
        println!("ALL SCENARIOS OK");
    } else {
        eprintln!("{failures} SCENARIO(S) FAILED");
        std::process::exit(1);
    }
}
