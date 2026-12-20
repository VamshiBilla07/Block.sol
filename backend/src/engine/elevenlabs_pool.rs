//! Several ElevenLabs accounts used as one.
//!
//! The team runs on free ElevenLabs plans, so one account's monthly quota can run out
//! in the middle of a demo. Every account in `backend/.env` is kept in this pool. A
//! request goes to the first account that is ready. When an account answers with a
//! quota or key error, it rests for `ELEVENLABS_QUOTA_COOLDOWN_S` and the request moves
//! straight on to the next account. Each account has its own copy of the voice agent
//! with the same system prompt, so callers get the same assistant whichever account
//! serves them.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::config::{ElevenLabsAccount, ElevenLabsConfig};

/// Rest after a network error or server hiccup: short, it is probably not the account.
const TRANSIENT_REST: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Out of characters/credits, or the plan's limit was hit.
    Quota,
    /// Key invalid, revoked or missing a permission.
    Auth,
    /// Network error, timeout, 5xx or "busy": try another account now, this one again soon.
    Transient,
}

/// Classifies an ElevenLabs error response.
/// Quota errors come back as e.g. 401 `{"detail":{"status":"quota_exceeded",…}}`.
pub fn classify_http(status: u16, body: &str) -> Failure {
    let b = body.to_ascii_lowercase();
    if mentions_quota(&b) || status == 402 {
        return Failure::Quota;
    }
    match status {
        401 | 403 => Failure::Auth,
        429 if b.contains("concurrent") || b.contains("busy") => Failure::Transient,
        429 => Failure::Quota,
        _ => Failure::Transient,
    }
}

/// Classifies an error the browser saw after the session started (the SDK only gives text).
pub fn classify_text(message: &str) -> Failure {
    let m = message.to_ascii_lowercase();
    if mentions_quota(&m) {
        Failure::Quota
    } else if m.contains("unauthorized") || m.contains("invalid api key") || m.contains("permission") {
        Failure::Auth
    } else {
        Failure::Transient
    }
}

fn mentions_quota(lower: &str) -> bool {
    ["quota", "credit", "limit_exceeded", "limit exceeded", "usage limit", "insufficient", "payment_required"]
        .iter()
        .any(|w| lower.contains(w))
}

#[derive(Debug)]
pub struct ElevenLabsPool {
    accounts: Vec<ElevenLabsAccount>,
    resting_until: Mutex<Vec<Option<Instant>>>,
    quota_rest: Duration,
}

impl ElevenLabsPool {
    pub fn new(cfg: &ElevenLabsConfig) -> Self {
        Self {
            resting_until: Mutex::new(vec![None; cfg.accounts.len()]),
            accounts: cfg.accounts.clone(),
            quota_rest: Duration::from_secs(cfg.quota_cooldown_s.max(1)),
        }
    }

    pub fn len(&self) -> usize {
        self.accounts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    pub fn account(&self, idx: usize) -> Option<&ElevenLabsAccount> {
        self.accounts.get(idx)
    }

    pub fn has_agent(&self) -> bool {
        self.accounts.iter().any(|a| a.agent_id.is_some())
    }

    fn rest_left(&self, now: Instant) -> Vec<Option<Duration>> {
        let guard = self.resting_until.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .iter()
            .map(|until| until.and_then(|u| u.checked_duration_since(now)).filter(|d| !d.is_zero()))
            .collect()
    }

    /// Accounts that are not resting.
    pub fn ready_count(&self) -> usize {
        self.rest_left(Instant::now()).iter().filter(|r| r.is_none()).count()
    }

    /// Account indexes to try, best first. Ready accounts come in configured order. With
    /// `include_resting`, resting accounts follow (soonest back first) as a last resort,
    /// because a plan's quota may have renewed. `skip` is left out entirely.
    pub fn order(&self, need_agent: bool, include_resting: bool, skip: &[usize]) -> Vec<usize> {
        let rest = self.rest_left(Instant::now());
        let eligible = |i: &usize| {
            !skip.contains(i) && (!need_agent || self.accounts[*i].agent_id.is_some())
        };
        let mut ready: Vec<usize> = (0..self.accounts.len())
            .filter(eligible)
            .filter(|i| rest[*i].is_none())
            .collect();
        if include_resting {
            let mut resting: Vec<usize> = (0..self.accounts.len())
                .filter(eligible)
                .filter(|i| rest[*i].is_some())
                .collect();
            resting.sort_by_key(|i| rest[*i]);
            ready.extend(resting);
        }
        ready
    }

    pub fn record_failure(&self, idx: usize, failure: Failure) {
        let rest = match failure {
            Failure::Quota | Failure::Auth => self.quota_rest,
            Failure::Transient => TRANSIENT_REST,
        };
        if let Some(acc) = self.accounts.get(idx) {
            tracing::warn!(
                "ElevenLabs {}: {:?}; resting it for {}s and using the next account",
                acc.label,
                failure,
                rest.as_secs()
            );
        }
        let mut guard = self.resting_until.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = guard.get_mut(idx) {
            *slot = Some(Instant::now() + rest);
        }
    }

    pub fn record_success(&self, idx: usize) {
        let mut guard = self.resting_until.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = guard.get_mut(idx) {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(n: usize, agents: &[bool]) -> ElevenLabsPool {
        let mut cfg = ElevenLabsConfig::default();
        for i in 0..n {
            let agent = agents.get(i).copied().unwrap_or(true).then(|| format!("agent_{i}"));
            cfg = cfg.with_account(&format!("key_{i}"), agent.as_deref());
        }
        ElevenLabsPool::new(&cfg)
    }

    #[test]
    fn classifies_elevenlabs_errors() {
        let quota = r#"{"detail":{"status":"quota_exceeded","message":"This request exceeds your quota of 10000."}}"#;
        assert_eq!(classify_http(401, quota), Failure::Quota);
        assert_eq!(classify_http(401, r#"{"detail":{"status":"invalid_api_key"}}"#), Failure::Auth);
        assert_eq!(classify_http(429, r#"{"detail":{"status":"too_many_concurrent_requests"}}"#), Failure::Transient);
        assert_eq!(classify_http(429, "{}"), Failure::Quota);
        assert_eq!(classify_http(503, "upstream"), Failure::Transient);
        assert_eq!(classify_text("Conversation ended: quota exceeded"), Failure::Quota);
        assert_eq!(classify_text("websocket closed"), Failure::Transient);
    }

    #[test]
    fn exhausted_account_moves_to_the_back() {
        let p = pool(3, &[]);
        assert_eq!(p.order(true, false, &[]), vec![0, 1, 2]);
        p.record_failure(0, Failure::Quota);
        assert_eq!(p.ready_count(), 2);
        assert_eq!(p.order(true, false, &[]), vec![1, 2]);
        assert_eq!(p.order(true, true, &[]), vec![1, 2, 0]);
        assert_eq!(p.order(true, true, &[1]), vec![2, 0]);
        p.record_success(0);
        assert_eq!(p.order(true, false, &[]), vec![0, 1, 2]);
    }

    #[test]
    fn accounts_without_an_agent_still_serve_tts() {
        let p = pool(2, &[false, true]);
        assert!(p.has_agent());
        assert_eq!(p.order(true, true, &[]), vec![1]);
        assert_eq!(p.order(false, false, &[]), vec![0, 1]);
    }
}
