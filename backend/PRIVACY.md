# ScamShield: what we store and why

Written with India's Digital Personal Data Protection Act, 2023 (DPDP Act) in mind: collect only what
the purpose needs, send text to outside AI services only with consent, and say plainly what happens to it.
This is a hackathon prototype; all data in it is synthetic or demo data.

## Purpose

One purpose: **protect the user from payment scams**, and help them report one if it happens.
None of this data is used for marketing, credit decisions or profiling.

## Consent controls what leaves our server

On first launch the app asks for consent (`POST /api/v1/consent`). The backend enforces it:

| | With consent | Without consent |
|---|---|---|
| UPI note, shared SMS/WhatsApp text, payee name | Read by an LLM provider (see below) | Read **only on our server** by the keyword reader and local cache; never sent out |
| Shared message | Stored as fraud evidence | Used once for scoring, then discarded |
| Complaint drafting | LLM drafts from the victim's statement | Drafted from an on-server template; the statement is not sent out |
| Live voice assistant (ElevenLabs) | Available | Off (`403 CONSENT_REQUIRED`) |
| Call-state signal | Used | Treated as "not on a call" by the app |

The ML risk model runs on our server in both cases, so protection keeps working without consent.

## What is stored (SQLite, `data/scamshield.db`)

| Data | Why it is needed | Notes |
|---|---|---|
| Payment check: user id, payee UPI ID and name, amount, send/collect, UPI note, time, on-call flag, time-to-confirm, language | To score the payment, show the user why, and keep evidence if they are defrauded | The payee UPI ID is also the key for spotting mule accounts |
| Feature vector, model score, LLM verdict, final score, decision, reasons, latency | Audit trail: every decision can be explained and checked later | The LLM verdict holds only the type, confidence and up to 4 short red flags (which may quote a few words of the message) |
| **Shared message** | Better evidence for a complaint | **Stored only with consent** |
| What the user did (cancelled / proceeded) | To measure whether warnings actually stop scams | |
| Feedback (scam / legit) | Reports against a payee feed the mule-account detector | One report per user per payee is counted, so one person cannot flag an account alone |
| Complaint drafts: the victim's statement, the draft, the evidence pack | So the user can come back to the complaint and track it | The draft is never sent anywhere by us. The user submits it themselves |
| Payment history (payee, amount, time) | "Have you paid this account before?" and the user's normal amount | Seeded demo data in the prototype |
| Voice-warning MP3s (`static/audio/`) | Replay without regenerating | Contain only the generic warning text |

## What is NOT stored

- No UPI PIN, ever. ScamShield runs *before* the PIN screen. The voice assistant is told never to ask for a PIN, OTP, card or account number.
- No contacts, call audio, call numbers or SMS inbox. The prototype only sees an on-call yes/no flag,
  set by the demo controller.
- No recordings of voice-assistant calls (the agent is configured with `record_voice: false`).
- No location, device identifiers or bank account numbers.

## Who sees the data (processors)

- **LLM providers**, only with consent, tried in this order: Groq, OpenRouter (which forwards to the
  model's host), Vercel AI Gateway, Anthropic (`LLM_PROVIDERS` in `.env` decides which are used). They
  receive the UPI note, shared message and payee name to classify scam text, and the victim's statement
  plus the transaction facts to draft a complaint. Never the user id. Responses are cached on our side
  so the same text is not sent twice.
- **LLM warning writer**: receives scam type, reason codes, amount and payee display name (no message
  text, no user id) to write the on-screen warning.
- **ElevenLabs text to speech** receives the warning text (which can include the amount and the payee's
  display name) to produce the voice warning. **Google Translate TTS** is the fallback.
- **ElevenLabs live voice agent**, only with consent and only when the user taps "Talk to ScamShield":
  receives the user's voice for that call, plus the decision, risk score, scam type, amount, payee display
  name and reasons. No user id, UPI note or forwarded message. Transcripts are kept 30 days by ElevenLabs
  (`retention_days: 30`); audio is not recorded.
- Free tiers may have weaker data-retention terms than paid plans; check each provider's policy before
  using real user data. Most providers process data outside India. For production, ElevenLabs offers an
  India data-residency endpoint (`ELEVENLABS_BASE_URL` / `ELEVENLABS_SERVER_LOCATION` in `.env`).
- No one else. Nothing is filed with NPCI, banks, the police or cybercrime.gov.in by this service.

## Retention (implemented: `db::apply_retention`, runs at start-up and every 6 hours)

- Checks that passed: note, shared message and LLM verdict removed after 30 days.
- Everything else (checks, actions, feedback, complaints, scam reports): deleted after 180 days.

## The user's rights

- **Withdraw consent**: `POST /api/v1/consent {"consent": false}`. Stored shared messages and the red
  flags that may quote them are deleted at once, and no further text leaves our server.
- **Erase everything**: `DELETE /api/v1/users/{user_id}/data` deletes every check, action, feedback,
  complaint, report and payment-history row for the user.
- **Grievance officer** (production): a named contact must be published in the app, as the DPDP Act requires.

## Mule flags affect other people too

A payee flagged as a mule account is also a data principal. In the prototype a flag only *raises the risk
score* (a warning, never a block). In production, flags need human review before they are shared with a
bank, and an appeal route for the account holder.

## Known prototype gaps

- No login: any client can send any `user_id`. Production would take the user id from the Paytm session
  and scope `/checks`, `/complaints`, `/consent` and the erase endpoint to that user.
