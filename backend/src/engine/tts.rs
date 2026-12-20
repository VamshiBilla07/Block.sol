use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::config::ElevenLabsConfig;
use crate::engine::elevenlabs_pool::{classify_http, ElevenLabsPool, Failure};
use crate::schemas::Language;

/// Voice warnings, in order of preference:
/// 1. ElevenLabs (natural, multilingual voice; used when any `ELEVENLABS_API_KEY*` is set;
///    an account out of quota hands over to the next one),
/// 2. Google Translate TTS (gTTS-style endpoint, no key needed),
/// 3. `audio_url = null`, and the PWA falls back to the browser's `speechSynthesis`.
/// Every generated MP3 is cached on disk by a hash of (provider, voice, language, text).
#[derive(Debug)]
pub struct TtsClient {
    audio_dir: PathBuf,
    fallback_dir: PathBuf,
    enabled: bool,
    timeout: Duration,
    http: reqwest::Client,
    offline_until: Mutex<Option<Instant>>,
    elevenlabs: Option<(ElevenLabsConfig, Arc<ElevenLabsPool>)>,
    elevenlabs_offline_until: Mutex<Option<Instant>>,
}

impl TtsClient {
    pub fn new(audio_dir: PathBuf, enabled: bool, timeout_s: f64) -> Self {
        Self {
            audio_dir,
            fallback_dir: std::env::temp_dir().join("scamshield-audio"),
            enabled,
            timeout: Duration::from_secs_f64(timeout_s.max(0.2)),
            http: reqwest::Client::new(),
            offline_until: Mutex::new(None),
            elevenlabs: None,
            elevenlabs_offline_until: Mutex::new(None),
        }
    }

    /// Enables ElevenLabs as the primary voice when an API key is configured.
    pub fn with_elevenlabs(self, cfg: &ElevenLabsConfig) -> Self {
        let pool = Arc::new(ElevenLabsPool::new(cfg));
        self.with_elevenlabs_pool(cfg, pool)
    }

    /// Same, sharing the account pool with the voice assistant so both know which
    /// accounts are out of quota.
    pub fn with_elevenlabs_pool(mut self, cfg: &ElevenLabsConfig, pool: Arc<ElevenLabsPool>) -> Self {
        self.elevenlabs = cfg.tts_enabled().then(|| (cfg.clone(), pool));
        self
    }

    pub fn elevenlabs_enabled(&self) -> bool {
        self.enabled && self.elevenlabs.is_some()
    }

    /// Cache key for an ElevenLabs clip. Includes voice, model and speed so changing
    /// any of them produces a fresh file instead of replaying an old one.
    pub fn elevenlabs_hash(cfg: &ElevenLabsConfig, text: &str, language: Language) -> String {
        let mut hasher = Sha256::new();
        hasher.update(
            format!(
                "elevenlabs|{}|{}|{:.2}|{}|{}",
                cfg.voice_id,
                cfg.tts_model,
                cfg.speed,
                language.as_str(),
                text
            )
            .as_bytes(),
        );
        let hex = format!("{:x}", hasher.finalize());
        format!("el_{}", &hex[..16])
    }

    fn is_offline(flag: &Mutex<Option<Instant>>) -> bool {
        flag.lock()
            .ok()
            .and_then(|g| *g)
            .is_some_and(|until| Instant::now() < until)
    }

    fn set_offline(flag: &Mutex<Option<Instant>>) {
        if let Ok(mut guard) = flag.lock() {
            *guard = Some(Instant::now() + Duration::from_secs(60));
        }
    }

    /// Writes bytes atomically into the first writable audio directory.
    fn store(&self, filename: &str, bytes: &[u8]) -> Option<String> {
        for dir in [&self.audio_dir, &self.fallback_dir] {
            if fs::create_dir_all(dir).is_ok() {
                let target = dir.join(filename);
                let tmp = target.with_extension("part");
                if fs::write(&tmp, bytes).is_ok() && fs::rename(&tmp, &target).is_ok() {
                    return Some(format!("/static/audio/{filename}"));
                }
                let _ = fs::remove_file(&tmp);
            }
        }
        None
    }

    /// Tries each ready account in turn; an account out of quota rests and the next one
    /// speaks instead.
    async fn elevenlabs_audio(
        &self,
        cfg: &ElevenLabsConfig,
        pool: &ElevenLabsPool,
        text: &str,
        language: Language,
    ) -> Option<Vec<u8>> {
        for idx in pool.order(false, false, &[]) {
            let Some(account) = pool.account(idx) else { continue };
            match self.elevenlabs_audio_once(cfg, &account.api_key, text, language).await {
                Ok(bytes) => {
                    pool.record_success(idx);
                    return Some(bytes);
                }
                Err(failure) => pool.record_failure(idx, failure),
            }
        }
        None
    }

    async fn elevenlabs_audio_once(
        &self,
        cfg: &ElevenLabsConfig,
        key: &str,
        text: &str,
        language: Language,
    ) -> Result<Vec<u8>, Failure> {
        let url = format!(
            "{}/v1/text-to-speech/{}?output_format=mp3_44100_128",
            cfg.base_url,
            urlencoding::encode(&cfg.voice_id)
        );
        let mut body = serde_json::json!({
            "text": text,
            "model_id": cfg.tts_model,
            "voice_settings": {
                "stability": 0.6,
                "similarity_boost": 0.75,
                "speed": cfg.speed,
            },
        });
        // multilingual_v2 rejects language_code; newer models use it to pick the accent.
        if cfg.tts_model != "eleven_multilingual_v2" {
            body["language_code"] = serde_json::Value::String(language.as_str().to_string());
        }

        let resp = self
            .http
            .post(&url)
            .header("xi-api-key", key)
            .header("accept", "audio/mpeg")
            .json(&body)
            .timeout(Duration::from_secs_f64(cfg.timeout_s.max(0.5)))
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => match r.bytes().await {
                Ok(bytes) if !bytes.is_empty() => Ok(bytes.to_vec()),
                _ => Err(Failure::Transient),
            },
            Ok(r) => {
                let status = r.status();
                let detail: String = r.text().await.unwrap_or_default().chars().take(300).collect();
                tracing::warn!("ElevenLabs TTS HTTP {status} for lang={}: {detail}", language.as_str());
                Err(classify_http(status.as_u16(), &detail))
            }
            Err(err) => {
                tracing::warn!("ElevenLabs TTS failed ({err})");
                Err(Failure::Transient)
            }
        }
    }

    pub fn audio_hash(text: &str, language: Language) -> String {
        let mut hasher = Sha256::new();
        hasher.update(format!("{}|{}", language.as_str(), text).as_bytes());
        let hex = format!("{:x}", hasher.finalize());
        hex[..16].to_string()
    }

    pub fn find_existing(&self, filename: &str) -> Option<PathBuf> {
        let primary = self.audio_dir.join(filename);
        if fs::metadata(&primary).is_ok_and(|m| m.len() > 0) {
            return Some(primary);
        }
        let secondary = self.fallback_dir.join(filename);
        if fs::metadata(&secondary).is_ok_and(|m| m.len() > 0) {
            return Some(secondary);
        }
        None
    }

    pub async fn audio_url(&self, text: &str, language: Language, generate: bool) -> Option<String> {
        if let Some((cfg, pool)) = self.elevenlabs.as_ref().filter(|_| self.enabled) {
            let filename = format!("{}.mp3", Self::elevenlabs_hash(cfg, text, language));
            if self.find_existing(&filename).is_some() {
                return Some(format!("/static/audio/{filename}"));
            }
            if generate && !Self::is_offline(&self.elevenlabs_offline_until) {
                match self.elevenlabs_audio(cfg, pool, text, language).await {
                    Some(bytes) => {
                        if let Some(url) = self.store(&filename, &bytes) {
                            return Some(url);
                        }
                    }
                    None => Self::set_offline(&self.elevenlabs_offline_until),
                }
            }
        }

        let h = Self::audio_hash(text, language);
        let filename = format!("{h}.mp3");
        if self.find_existing(&filename).is_some() {
            return Some(format!("/static/audio/{filename}"));
        }
        if !(generate && self.enabled) {
            return None;
        }
        if Self::is_offline(&self.offline_until) {
            return None;
        }

        let url = format!(
            "https://translate.google.com/translate_tts?ie=UTF-8&client=tw-ob&tl={}&q={}",
            language.as_str(),
            urlencoding::encode(text)
        );

        let resp = self
            .http
            .get(&url)
            .header(
                "User-Agent",
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36",
            )
            .timeout(self.timeout)
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => match r.bytes().await {
                Ok(bytes) if !bytes.is_empty() => self.store(&filename, &bytes),
                _ => {
                    self.mark_offline();
                    None
                }
            },
            Ok(r) => {
                tracing::warn!("TTS HTTP {} for lang={}", r.status(), language.as_str());
                self.mark_offline();
                None
            }
            Err(err) => {
                tracing::warn!("TTS failed ({}); audio_url=null for 60s", err);
                self.mark_offline();
                None
            }
        }
    }

    fn mark_offline(&self) {
        Self::set_offline(&self.offline_until);
    }
}
