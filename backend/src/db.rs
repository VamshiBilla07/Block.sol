use std::fs;
use std::path::Path;
use std::time::Duration;

use chrono::Duration as ChronoDuration;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rusqlite::{Connection, Result as SqlResult};

use crate::demo_data::{
    ARREST_VPA, DEMO_USER, EXTRA_MULE_VPA, FAKE_CARE_MULE_VPA, KIRANA_VPA, KYC_COLLECT_VPA,
};
use crate::engine::mule;
use crate::timeutil::now_ist;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    user_id     TEXT PRIMARY KEY,
    name        TEXT,
    consent     INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS payment_history (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id     TEXT NOT NULL,
    payee_vpa   TEXT NOT NULL,
    amount      REAL NOT NULL,
    ts          TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_hist_user ON payment_history(user_id, payee_vpa);

CREATE TABLE IF NOT EXISTS payees (
    vpa             TEXT PRIMARY KEY,
    name            TEXT,
    mule_flag       INTEGER NOT NULL DEFAULT 0,
    mule_reason     TEXT,
    flagged_at      TEXT
);

CREATE TABLE IF NOT EXISTS reports (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    payee_vpa       TEXT NOT NULL,
    reporter_id     TEXT NOT NULL,
    txn_id          TEXT,
    ts              TEXT NOT NULL,
    UNIQUE (payee_vpa, reporter_id)
);

CREATE TABLE IF NOT EXISTS checks (
    txn_id          TEXT PRIMARY KEY,
    user_id         TEXT NOT NULL,
    payee_vpa       TEXT NOT NULL,
    payee_name      TEXT,
    amount          REAL NOT NULL,
    txn_type        TEXT NOT NULL,
    note            TEXT,
    shared_message  TEXT,
    on_active_call  INTEGER NOT NULL,
    local_time      TEXT NOT NULL,
    time_to_confirm_ms INTEGER,
    language        TEXT NOT NULL,
    features_json   TEXT NOT NULL,
    model_score     INTEGER NOT NULL,
    llm_json        TEXT,
    risk_score      INTEGER NOT NULL,
    decision        TEXT NOT NULL,
    scam_type       TEXT NOT NULL,
    reasons_json    TEXT NOT NULL,
    warning_json    TEXT,
    guardrails_json TEXT NOT NULL,
    cooloff_seconds INTEGER NOT NULL,
    llm_used        INTEGER NOT NULL,
    latency_ms      INTEGER NOT NULL,
    created_at      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_checks_payee ON checks(payee_vpa, created_at);

CREATE TABLE IF NOT EXISTS actions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    txn_id      TEXT NOT NULL,
    action      TEXT NOT NULL,
    ts          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS feedback (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    txn_id      TEXT NOT NULL,
    outcome     TEXT NOT NULL,
    ts          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS complaints (
    complaint_id     TEXT PRIMARY KEY,
    txn_id           TEXT NOT NULL,
    user_id          TEXT NOT NULL,
    victim_statement TEXT NOT NULL,
    language         TEXT NOT NULL,
    status           TEXT NOT NULL,
    draft_text       TEXT NOT NULL,
    evidence_json    TEXT NOT NULL,
    next_steps_json  TEXT NOT NULL,
    created_at       TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS linked_accounts (
    account_id     TEXT PRIMARY KEY,
    user_id        TEXT NOT NULL,
    bank_name      TEXT NOT NULL,
    masked_account TEXT NOT NULL,
    upi_id         TEXT NOT NULL,
    ifsc           TEXT NOT NULL,
    balance        REAL NOT NULL,
    daily_limit    REAL NOT NULL,
    daily_used     REAL NOT NULL,
    is_primary     INTEGER NOT NULL DEFAULT 0,
    status         TEXT NOT NULL DEFAULT 'ACTIVE'
);

CREATE TABLE IF NOT EXISTS autopay_mandates (
    mandate_id       TEXT PRIMARY KEY,
    user_id          TEXT NOT NULL,
    merchant_name    TEXT NOT NULL,
    merchant_vpa     TEXT NOT NULL,
    category         TEXT NOT NULL,
    max_amount       REAL NOT NULL,
    frequency        TEXT NOT NULL,
    next_debit_date  TEXT NOT NULL,
    enabled          INTEGER NOT NULL DEFAULT 1,
    last_updated     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS support_tickets (
    ticket_id      TEXT PRIMARY KEY,
    user_id        TEXT NOT NULL,
    txn_id         TEXT,
    category       TEXT NOT NULL,
    subject        TEXT NOT NULL,
    message        TEXT NOT NULL,
    status         TEXT NOT NULL DEFAULT 'OPEN',
    channel        TEXT NOT NULL DEFAULT 'HUMAN_CHAT',
    assigned_agent TEXT,
    sla_deadline   TEXT NOT NULL,
    created_at     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ticket_messages (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id    TEXT NOT NULL,
    sender_role  TEXT NOT NULL,
    sender_name  TEXT NOT NULL,
    body         TEXT NOT NULL,
    created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS spam_messages (
    msg_id            TEXT PRIMARY KEY,
    user_id           TEXT NOT NULL,
    sender            TEXT NOT NULL,
    channel           TEXT NOT NULL,
    content           TEXT NOT NULL,
    detected_category TEXT NOT NULL,
    risk_score        INTEGER NOT NULL,
    action_status     TEXT NOT NULL DEFAULT 'FLAGGED',
    created_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS rbi_user_settings (
    user_id                   TEXT PRIMARY KEY,
    daily_upi_cap             REAL NOT NULL DEFAULT 100000.0,
    per_txn_cap               REAL NOT NULL DEFAULT 50000.0,
    block_collect_requests    INTEGER NOT NULL DEFAULT 0,
    international_upi_enabled INTEGER NOT NULL DEFAULT 0,
    new_payee_cooloff_hours   INTEGER NOT NULL DEFAULT 24,
    updated_at                TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS admin_policies (
    policy_id                          TEXT PRIMARY KEY,
    warn_threshold                     INTEGER NOT NULL DEFAULT 40,
    block_threshold                    INTEGER NOT NULL DEFAULT 75,
    high_value_threshold               REAL NOT NULL DEFAULT 25000.0,
    auto_block_active_call_new_payee   INTEGER NOT NULL DEFAULT 1,
    updated_by                         TEXT NOT NULL,
    updated_at                         TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_logs (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    actor      TEXT NOT NULL,
    action     TEXT NOT NULL,
    target_id  TEXT NOT NULL,
    details    TEXT NOT NULL,
    created_at TEXT NOT NULL
);
"#;

pub fn connect(db_path: &Path) -> SqlResult<Connection> {
    if let Some(parent) = db_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    conn.busy_timeout(Duration::from_secs(10))?;
    let _ = conn.pragma_update(None, "journal_mode", "WAL");
    Ok(conn)
}

pub fn init_db(db_path: &Path) -> SqlResult<()> {
    let conn = connect(db_path)?;
    conn.execute_batch(SCHEMA)?;
    Ok(())
}

/// DPDP consent flag for a user (false when the user is unknown).
pub fn user_consent(db_path: &Path, user_id: &str) -> bool {
    connect(db_path)
        .and_then(|conn| {
            conn.query_row(
                "SELECT consent FROM users WHERE user_id = ?1",
                rusqlite::params![user_id],
                |r| r.get::<_, i64>(0),
            )
        })
        .map(|v| v != 0)
        .unwrap_or(false)
}

/// Retention, as stated in PRIVACY.md:
/// - checks that passed: free text (note, shared message, LLM verdict) removed after 30 days;
/// - everything else (checks, actions, feedback, complaints) deleted after 180 days.
///
/// Reports against payees are kept for the mule detector's 30-day window, then deleted too.
/// Returns the number of rows changed.
pub const PASS_TEXT_RETENTION_DAYS: i64 = 30;
pub const RECORD_RETENTION_DAYS: i64 = 180;

pub fn apply_retention(db_path: &Path) -> SqlResult<usize> {
    let now = now_ist();
    let fmt = |days: i64| {
        (now - ChronoDuration::days(days)).to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
    };
    let text_cutoff = fmt(PASS_TEXT_RETENTION_DAYS);
    let record_cutoff = fmt(RECORD_RETENTION_DAYS);

    let mut conn = connect(db_path)?;
    let tx = conn.transaction()?;
    let mut changed = tx.execute(
        "UPDATE checks SET note = NULL, shared_message = NULL, llm_json = NULL
         WHERE decision = 'pass' AND created_at < ?1
           AND (note IS NOT NULL OR shared_message IS NOT NULL OR llm_json IS NOT NULL)",
        rusqlite::params![text_cutoff],
    )?;
    for sql in [
        "DELETE FROM actions WHERE txn_id IN (SELECT txn_id FROM checks WHERE created_at < ?1)",
        "DELETE FROM feedback WHERE txn_id IN (SELECT txn_id FROM checks WHERE created_at < ?1)",
        "DELETE FROM complaints WHERE created_at < ?1",
        "DELETE FROM checks WHERE created_at < ?1
           AND txn_id NOT IN (SELECT txn_id FROM complaints)",
        "DELETE FROM reports WHERE ts < ?1",
    ] {
        changed += tx.execute(sql, rusqlite::params![record_cutoff])?;
    }
    tx.commit()?;
    Ok(changed)
}

/// DPDP right to erasure: deletes everything stored about one user.
/// Returns the number of rows deleted.
pub fn erase_user_data(db_path: &Path, user_id: &str) -> SqlResult<usize> {
    let mut conn = connect(db_path)?;
    let tx = conn.transaction()?;
    let mut deleted = 0;
    for sql in [
        "DELETE FROM actions WHERE txn_id IN (SELECT txn_id FROM checks WHERE user_id = ?1)",
        "DELETE FROM feedback WHERE txn_id IN (SELECT txn_id FROM checks WHERE user_id = ?1)",
        "DELETE FROM complaints WHERE user_id = ?1",
        "DELETE FROM reports WHERE reporter_id = ?1",
        "DELETE FROM checks WHERE user_id = ?1",
        "DELETE FROM payment_history WHERE user_id = ?1",
        "DELETE FROM users WHERE user_id = ?1",
    ] {
        deleted += tx.execute(sql, rusqlite::params![user_id])?;
    }
    tx.commit()?;
    Ok(deleted)
}

/// Ensures demo users/history/mules exist when the database is brand new (empty),
/// without wiping existing records on restart.
pub fn ensure_seeded_if_empty(db_path: &Path) -> SqlResult<()> {
    init_db(db_path)?;
    let conn = connect(db_path)?;
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    if count == 0 {
        drop(conn);
        seed_database(db_path, false)?;
    }
    Ok(())
}

fn sample_normal_clamped(rng: &mut StdRng, mean: f64, std: f64) -> f64 {
    // Box-Muller transform for deterministic Gaussian
    let u1: f64 = rng.gen::<f64>().max(1e-12);
    let u2: f64 = rng.gen::<f64>();
    let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
    let val = mean + std * z;
    (val.max(10.0) * 100.0).round() / 100.0
}

pub fn seed_database(db_path: &Path, reset_existing: bool) -> SqlResult<Vec<String>> {
    if reset_existing {
        for suffix in ["", "-wal", "-shm"] {
            let p = Path::new(&format!("{}{}", db_path.display(), suffix)).to_path_buf();
            if p.exists() {
                let _ = fs::remove_file(p);
            }
        }
    }
    init_db(db_path)?;

    let mut rng = StdRng::seed_from_u64(7);
    let now = now_ist();
    let now_s = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);

    let demo_users = [
        (DEMO_USER, "Sunita (demo)"),
        ("u_demo_2", "Ramesh (demo)"),
        ("u_demo_3", "Priya (demo)"),
    ];
    let reporters: Vec<String> = (1..=20).map(|i| format!("u_seed_{:02}", i)).collect();
    let known_payees = [
        (KIRANA_VPA, "Sharma Kirana Store", 350.0, 24usize),
        ("gokuldairy@okhdfc", "Gokul Dairy", 600.0, 12),
        ("adani.electricity@okicici", "Adani Electricity", 1450.0, 3),
        ("jio.recharge@paytm", "Jio Recharge", 299.0, 3),
        ("autostand.raju@ybl", "Raju Auto", 120.0, 10),
    ];
    let reported = [
        (FAKE_CARE_MULE_VPA, "Customer Care Helpdesk", 9usize),
        (ARREST_VPA, "CBI Verification Cell", 6),
        (EXTRA_MULE_VPA, "Lucky Draw Winner", 4),
        ("cheapflights.deals@axl", "Cheap Flight Deals", 1),
    ];

    {
        let mut conn = connect(db_path)?;
        let tx = conn.transaction()?;
        for (uid, name) in demo_users {
            tx.execute(
                "INSERT OR IGNORE INTO users (user_id, name, consent, created_at) VALUES (?1, ?2, 1, ?3)",
                rusqlite::params![uid, name, now_s],
            )?;
        }
        for uid in &reporters {
            tx.execute(
                "INSERT OR IGNORE INTO users (user_id, name, consent, created_at) VALUES (?1, 'seed reporter', 0, ?2)",
                rusqlite::params![uid, now_s],
            )?;
        }

        for (uid, _) in demo_users {
            for (vpa, name, typical, count) in known_payees {
                tx.execute(
                    "INSERT OR IGNORE INTO payees (vpa, name) VALUES (?1, ?2)",
                    rusqlite::params![vpa, name],
                )?;
                for _ in 0..count {
                    let amount = sample_normal_clamped(&mut rng, typical, typical * 0.3);
                    let days = rng.gen_range(1..=90) as i64;
                    let mins = rng.gen_range(0..=1440) as i64;
                    let ts = (now - ChronoDuration::days(days) - ChronoDuration::minutes(mins))
                        .to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                    tx.execute(
                        "INSERT INTO payment_history (user_id, payee_vpa, amount, ts) VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![uid, vpa, amount, ts],
                    )?;
                }
            }
        }

        tx.execute(
            "INSERT OR IGNORE INTO payees (vpa, name) VALUES (?1, 'KYC Support Desk')",
            rusqlite::params![KYC_COLLECT_VPA],
        )?;
        for (vpa, name, n_reports) in reported {
            tx.execute(
                "INSERT OR IGNORE INTO payees (vpa, name) VALUES (?1, ?2)",
                rusqlite::params![vpa, name],
            )?;
            for reporter in reporters.iter().take(n_reports) {
                let days = rng.gen_range(0..=20) as i64;
                let hours = rng.gen_range(0..=23) as i64;
                let ts = (now - ChronoDuration::days(days) - ChronoDuration::hours(hours))
                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                tx.execute(
                    "INSERT OR IGNORE INTO reports (payee_vpa, reporter_id, ts) VALUES (?1, ?2, ?3)",
                    rusqlite::params![vpa, reporter, ts],
                )?;
            }
        }
        tx.commit()?;
    }

    for (vpa, _, _) in reported {
        let _ = mule::recompute(db_path, vpa);
    }

    let conn = connect(db_path)?;
    let mut stmt = conn.prepare("SELECT vpa FROM payees WHERE mule_flag = 1 ORDER BY vpa")?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}
