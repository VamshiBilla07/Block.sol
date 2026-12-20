//! Sets up an ElevenLabs voice agent for "Talk to ScamShield".
//!
//! The app needs one agent per ElevenLabs account, all with the same system prompt and
//! the same five dynamic variables (name, history, issue_type, transaction_details,
//! previous_interaction). If you already built the agent in the ElevenLabs dashboard,
//! you don't need this tool: copy that agent's prompt into each backup account.
//!
//! Create the ScamShield agent on an account (`--account 2` uses ELEVENLABS_API_KEY_2):
//!   cargo run --bin create_voice_agent -- --account 2
//!
//! Overwrite an existing agent's prompt with the ScamShield one (keeps name, voice, LLM).
//! This REPLACES the prompt you wrote in the dashboard, so it needs --replace-prompt:
//!   cargo run --bin create_voice_agent -- --update <agent_id> --replace-prompt
//!
//! Add `--dry-run` to print the request body without calling ElevenLabs.
//! Reads the keys from backend/.env or the environment.

use std::time::Duration;

use scamshield_backend::config::Config;
use scamshield_backend::engine::voice_agent;

fn arg_value(args: &[String], flag: &str) -> Option<Option<String>> {
    args.iter()
        .position(|a| a == flag)
        .map(|i| args.get(i + 1).filter(|v| !v.starts_with("--")).cloned())
}

#[tokio::main]
async fn main() {
    let cfg = Config::from_env();
    let el = &cfg.elevenlabs;
    let args: Vec<String> = std::env::args().collect();
    let dry_run = args.iter().any(|a| a == "--dry-run");

    let account_no: usize = match arg_value(&args, "--account") {
        None => 1,
        Some(Some(n)) => n.parse().unwrap_or(0),
        Some(None) => 0,
    };
    let account = el.accounts.iter().find(|a| a.label == format!("account {account_no}"));
    let suffix = if account_no == 1 { String::new() } else { format!("_{account_no}") };

    let update_id = arg_value(&args, "--update")
        .map(|id| id.or_else(|| account.and_then(|a| a.agent_id.clone())));

    let (method, url, body) = match update_id {
        Some(Some(id)) => {
            if !args.iter().any(|a| a == "--replace-prompt") && !dry_run {
                eprintln!(
                    "--update replaces agent {id}'s prompt with the ScamShield prompt.\n\
                     Run again with --replace-prompt if that is what you want."
                );
                std::process::exit(2);
            }
            (
                reqwest::Method::PATCH,
                format!("{}/v1/convai/agents/{}", el.base_url, urlencoding::encode(&id)),
                voice_agent::agent_update_body(el),
            )
        }
        Some(None) => {
            eprintln!("--update needs an agent id (or ELEVENLABS_AGENT_ID{suffix} in backend/.env).");
            std::process::exit(2);
        }
        None => (
            reqwest::Method::POST,
            format!("{}/v1/convai/agents/create", el.base_url),
            voice_agent::agent_create_body(el),
        ),
    };

    if dry_run {
        println!("{method} {url}\n{}", serde_json::to_string_pretty(&body).unwrap_or_default());
        return;
    }

    let Some(account) = account else {
        eprintln!("ELEVENLABS_API_KEY{suffix} is not set (backend/.env or environment).");
        std::process::exit(2);
    };

    let resp = reqwest::Client::new()
        .request(method.clone(), &url)
        .header("xi-api-key", &account.api_key)
        .json(&body)
        .timeout(Duration::from_secs(30))
        .send()
        .await;

    let (status, text) = match resp {
        Ok(r) => (r.status(), r.text().await.unwrap_or_default()),
        Err(e) => {
            eprintln!("Could not reach ElevenLabs: {e}");
            std::process::exit(1);
        }
    };
    if !status.is_success() {
        eprintln!("ElevenLabs returned HTTP {status}:\n{text}");
        std::process::exit(1);
    }
    let agent_id = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("agent_id").and_then(|a| a.as_str()).map(str::to_string));

    match (method == reqwest::Method::PATCH, agent_id) {
        (true, id) => {
            let id = id.unwrap_or_else(|| url.rsplit('/').next().unwrap_or_default().to_string());
            println!("Updated agent {id} on {}.", account.label);
            if account.agent_id.as_deref() != Some(id.as_str()) {
                println!("Add this line to backend/.env:\n\nELEVENLABS_AGENT_ID{suffix}={id}");
            }
        }
        (false, Some(id)) => {
            println!("Created \"{}\" on {}.", voice_agent::AGENT_NAME, account.label);
            println!("Add this line to backend/.env:\n\nELEVENLABS_AGENT_ID{suffix}={id}");
        }
        (false, None) => {
            eprintln!("Unexpected response: {text}");
            std::process::exit(1);
        }
    }
}
