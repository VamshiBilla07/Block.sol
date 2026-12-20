# ScamShield — API Contract (v1.2, FROZEN)

This file is the single source of truth between backend and frontend.
Both sides build against it. **Nobody changes it without telling the other person.**
If a change is needed, bump the version at the top and note it in the changelog at the bottom.

- Base URL (dev): `http://localhost:8000`
- Prefix: `/api/v1`
- Content type: `application/json`
- CORS: backend allows `http://localhost:5173` (Vite dev) and any origin set in `CORS_ORIGINS` env.
- Errors (all endpoints): HTTP 4xx/5xx with body
  ```json
  { "error": { "code": "STRING_CODE", "message": "Human readable" } }
  ```

---

## Enums (use these exact strings)

| Name | Values |
|---|---|
| `txn_type` | `send`, `collect` |
| `language` | `en`, `hi`, `mr` |
| `decision` | `pass`, `warn`, `hard_stop` |
| `scam_type` | `collect_request_scam`, `fake_customer_care`, `kyc_scam`, `digital_arrest`, `impersonation`, `none`, `unknown` |
| `user_action` | `cancelled`, `proceeded` |
| `feedback_outcome` | `scam`, `legit` |
| `complaint_status` | `draft`, `submitted_by_user`, `in_review`, `resolved` |

Decision bands (risk_score 0–100):
- `< 40` → `pass` (payment goes straight to PIN screen)
- `40–70` → `warn` (warning modal, user can proceed immediately)
- `> 70` → `hard_stop` (voice warning + forced cool-off, then user may still proceed — we never fully block)

---

## 1. Check a payment (the core call)

`POST /api/v1/check-payment`

Request:
```json
{
  "user_id": "u_demo_1",
  "payee_vpa": "kycrefund@okaxis",
  "payee_name": "KYC Support Desk",
  "amount": 4999.0,
  "txn_type": "collect",
  "note": "KYC refund - enter PIN to receive",
  "shared_message": "Dear customer your KYC is expiring today. Accept the request to get refund.",
  "context": {
    "on_active_call": true,
    "local_time": "2026-12-20T02:14:00+05:30",
    "time_to_confirm_ms": 3200
  },
  "language": "hi"
}
```
- `note`, `shared_message`, `payee_name` may be `null`.
- `context.on_active_call` is simulated in the prototype (set by the demo controller).
- `context.time_to_confirm_ms` = ms from payment screen opening to the user tapping Pay.

Response `200`:
```json
{
  "txn_id": "t_01JF8Z...",
  "risk_score": 87,
  "decision": "hard_stop",
  "scam_type": "collect_request_scam",
  "reasons": [
    { "code": "COLLECT_REQUEST", "label": "This is a request to TAKE money from you, not give it", "weight": 0.31 },
    { "code": "NEW_PAYEE", "label": "You have never paid this account before", "weight": 0.18 },
    { "code": "ON_CALL", "label": "You are on a phone call right now", "weight": 0.15 }
  ],
  "warning": {
    "title": "रुकिए! यह धोखा हो सकता है",
    "message": "यह पैसे लेने की रिक्वेस्ट है। PIN डालने पर पैसा आपको मिलेगा नहीं, आपके खाते से जाएगा।",
    "language": "hi",
    "audio_url": "/static/audio/3f9a1c.mp3"
  },
  "cooloff_seconds": 30,
  "llm_used": true,
  "latency_ms": 142
}
```
- `reasons` sorted by `weight` desc, max 4 items. `label` is in the requested `language`.
- `warning` is `null` when `decision` = `pass`.
- `warning.audio_url` may be `null` (frontend then falls back to the browser's speech synthesis or shows text only).
- `cooloff_seconds` is `0` unless `decision` = `hard_stop`.

## 2. Record what the user did

`POST /api/v1/payments/{txn_id}/action`
```json
{ "action": "cancelled" }
```
Response `200`: `{ "ok": true }`

## 3. Feedback (was it really a scam?)

`POST /api/v1/feedback`
```json
{ "txn_id": "t_01JF8Z...", "outcome": "scam" }
```
Response `200`: `{ "ok": true }`
A `scam` outcome increments the payee's report count (feeds the mule detector).

## 4. Fraud complaint (after money is lost)

`POST /api/v1/complaints`
```json
{
  "txn_id": "t_01JF8Z...",
  "victim_statement": "Someone called saying my KYC is expiring and asked me to accept a request.",
  "language": "en"
}
```
Response `201`:
```json
{
  "complaint_id": "c_01JF90...",
  "status": "draft",
  "draft_text": "On 20 Dec 2026 at 02:14 IST I received a UPI collect request ...",
  "evidence": {
    "txn_id": "t_01JF8Z...",
    "payee_vpa": "kycrefund@okaxis",
    "amount": 4999.0,
    "timestamp": "2026-12-20T02:14:00+05:30",
    "risk_score": 87,
    "scam_type": "collect_request_scam",
    "payee_report_count": 14
  },
  "next_steps": [
    "Call 1930 (National Cybercrime Helpline) immediately",
    "Submit this draft at cybercrime.gov.in",
    "Inform your bank to raise a dispute"
  ],
  "created_at": "2026-12-20T02:20:00+05:30"
}
```
`GET /api/v1/complaints/{complaint_id}` → same shape.
`GET /api/v1/complaints?user_id=u_demo_1` → `{ "items": [ ...same shape... ] }`

NOTE: This is a DRAFT the user submits themselves. We never auto-file to any government system.

## 5. Metrics (for the dashboard)

`GET /api/v1/metrics`
```json
{
  "model": {
    "test_set_size": 4000,
    "catch_rate": 0.93,
    "false_positive_rate": 0.018,
    "precision": 0.89,
    "thresholds": { "warn": 40, "hard_stop": 70 }
  },
  "live": {
    "total_checks": 57,
    "by_decision": { "pass": 41, "warn": 9, "hard_stop": 7 },
    "cancelled_after_warning": 12,
    "proceeded_after_warning": 4,
    "avg_latency_ms": 118,
    "llm_call_rate": 0.21
  },
  "mule_accounts_flagged": 3
}
```
- `catch_rate` = recall on scam class; `false_positive_rate` = legit txns that got `warn` or `hard_stop`.

## 6. Demo scenarios

`GET /api/v1/demo/scenarios`
```json
{
  "items": [
    {
      "id": "collect_kyc",
      "title": "KYC refund collect request",
      "description": "Caller says KYC is expiring; sends a collect request disguised as a refund.",
      "expected_decision": "hard_stop",
      "payload": { "...a full check-payment request body..." : "" }
    }
  ]
}
```
Exactly 4 scenarios: `collect_kyc`, `fake_customer_care`, `digital_arrest`, `normal_kirana`.
The frontend's demo controller loads these and fires them through `/check-payment`.

## 7. Health

`GET /api/v1/health` → `{ "ok": true, "model_loaded": true, "llm_available": true, "demo_mode": true, "elevenlabs_tts": false, "voice_agent_available": false, "elevenlabs_accounts": 0, "elevenlabs_accounts_ready": 0 }`

`elevenlabs_tts` is true when warnings are voiced by ElevenLabs; `voice_agent_available` is true when the live voice assistant (section 8) is configured. `elevenlabs_accounts` counts configured ElevenLabs accounts and `elevenlabs_accounts_ready` those not resting after a quota or key error.

## 8. Live voice assistant (ElevenLabs)

Two ways to start a call:
- `POST /api/v1/checks/{txn_id}/agent-session`: about a paused payment.
- `POST /api/v1/customer/agent-session`: from the customer dashboard (no payment on hold). Body may add `"user_id"` (defaults to the demo customer), `"consent"` and `"customer_name"`. On Vercel this route and `GET /api/v1/health` run as serverless functions (`api/`) with no database, so they use `consent` (must be `true`) and `customer_name` from the browser; the Rust backend reads both from its database instead.

Body (all optional): `{ "language": "hi" }`. When a live call dropped, also send `"failed_account"` (the `account` from the earlier response), `"failure"` (the error text, ≤500 chars) and `"history"` (≤20 lines of `{ "role": "agent" | "user", "text": "…" }`, ≤600 chars each). That account is rested and skipped, and the transcript goes to the backup agent so it carries on.

```json
{
  "conversation_token": "<short-lived ElevenLabs WebRTC token>",
  "server_location": "us",
  "language": "hi",
  "first_message": "नमस्ते, मैं स्कैमशील्ड की सुरक्षा सहायक हूँ। ...",
  "override_first_message": false,
  "dynamic_variables": {
    "name": "Sunita",
    "issue_type": "Payment paused by ScamShield: likely digital arrest (hard stop, risk 99/100)",
    "transaction_details": "₹48,000 to \"CBI Verification Cell\" (payee name not verified). Flagged because: … The payment is on hold and has NOT been sent, …",
    "history": "Preferred language: Hindi. No earlier conversation in this call.",
    "previous_interaction": "None in this session."
  },
  "account": 0
}
```

Errors: `404 TXN_NOT_FOUND`, `403 CONSENT_REQUIRED` (user has not allowed AI processing), `503 VOICE_AGENT_NOT_CONFIGURED`, `502 VOICE_AGENT_UNAVAILABLE` (every account failed).
The backend tries the ElevenLabs accounts in order and skips any that are out of quota. The browser passes the token, `dynamic_variables` and `language` to `Conversation.startSession` from `@elevenlabs/client`, plus `first_message` only when `override_first_message` is true. The ElevenLabs API keys never leave the server. No user id, phone number, UPI handle, UPI note or forwarded message is sent to the agent, and 4–8 digit numbers (PINs, OTPs) are hidden from a reconnected call's transcript.

## 9. Data rights (DPDP Act)

`DELETE /api/v1/users/{user_id}/data` → `{ "ok": true, "deleted_rows": 42 }`. Deletes every check, action, feedback, complaint, report and payment-history row for the user, and the user record. Retention runs automatically at server start and every 6 hours (see `backend/PRIVACY.md`).

## Static files

`GET /static/audio/{hash}.mp3` → voice warning audio. ElevenLabs clips are named `el_{hash}.mp3`; gTTS clips `{hash}.mp3`.

---

## Changelog
- v1 (2026-12-17): initial frozen contract.
- v1.1 (2026-12-20): additive only. Health gains `elevenlabs_tts` and `voice_agent_available`; new voice-assistant and data-erasure endpoints; LLM text processing and AI complaint drafting now require DPDP consent.
- v1.2 (2026-12-20): voice assistant. New `POST /api/v1/customer/agent-session`; multiple ElevenLabs accounts with automatic failover (`failed_account` / `failure` / `history` in the request, `account` and `override_first_message` in the response); `dynamic_variables` now match the team's agent prompt (`name`, `history`, `issue_type`, `transaction_details`, `previous_interaction`); health gains `elevenlabs_accounts` and `elevenlabs_accounts_ready`.
