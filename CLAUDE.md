# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

ScamShield: a hackathon prototype for catching UPI payment fraud in real time (concept only, not affiliated with Paytm). It has three deployables:

- `backend/`: pure Rust (`axum` + `tokio` + `rusqlite` with bundled SQLite). It serves `/api/v1/*` and `/static/audio/*`. If `frontend/dist` is built, it also serves that as an SPA fallback.
- `frontend/`: the customer-facing React 19 + TypeScript PWA (Pay & Protect flow, ScamShield modal, 1930 complaint tracker, metrics, customer dashboard).
- `admin-portal/`: a separate React app for fraud ops and admins (admin login and the admin dashboard).

`docs/API_CONTRACT.md` is the **frozen v1 interface** between the backend and the frontend. Do not change request or response shapes without bumping the version and adding a changelog entry at the bottom of that file. The backend integration tests check responses against this contract.

## Commands

### Backend (run from `backend/`)
```bash
cp .env.example .env                # optional; DEMO_MODE=true works with no API keys
cargo run --bin seed_db             # reset + seed data/scamshield.db (demo users, history, mule accounts)
cargo run --bin scamshield-server   # http://0.0.0.0:8000 (default-run, so `cargo run` also works)
cargo test --offline                # all tests (one integration file: tests/contract_and_engine.rs)
cargo test --offline --test contract_and_engine test_health   # a single test by name filter
```
Other binaries:
- `train_ml` regenerates the synthetic dataset and writes `ml/artifacts/{model.json,thresholds.json,metrics.json}`.
- `warm_demo_cache` runs the 4 demo scenarios in en/hi/mr and fills `cache/llm/` and `static/audio/`.
- `check_llm` checks the LLM provider keys.
- `eval_text_classifier` evaluates the text classifier on a JSONL file.

### Frontend (run from `frontend/`)
```bash
npm install
npm run dev     # http://localhost:5173, proxies /api and /static to VITE_API_URL or http://localhost:8000
npm run build   # tsc -b, then scripts/build.mjs, output in dist/
npm run lint    # oxlint
```
`dev` and `build` do **not** use Vite. They run custom `esbuild-wasm` scripts (`scripts/dev.mjs`, `scripts/build.mjs`) that rewrite the `<script src="/src/main.tsx">` tag in `index.html`. `vite.config.ts` is only used by `npm run preview`. `import.meta.env.VITE_API_URL` is injected through esbuild `define`.

### Admin portal (run from `admin-portal/`)
```bash
npm install
npm run dev     # real Vite on :5174, proxies /api to :8000
npm run build
```
It reads `VITE_API_BASE_URL`, which is **not** the `VITE_API_URL` the frontend reads. `admin-portal/vercel.json` rewrites `/api/*` to a deployed backend host.

### Docker
The root `Dockerfile` builds `frontend/dist` and the release `scamshield-server` + `seed_db` into one container on port 8000. The SQLite DB lives at `/app/backend/data`.

## Backend architecture

`app.rs` wires every route into one `Router` with a shared `AppState` (`Config`, `ModelEngine`, `LlmClient`, `TtsClient`, each in an `Arc`). Most dashboard, auth, support, AutoPay, spam, RBI, and admin handlers are in one large file, `routes/dashboards.rs`. The contract endpoints are split across the other `routes/*.rs` files.

**Scoring pipeline** (`engine/scorer.rs::check_payment`; this is the core of the product):
1. `features::build` reads SQLite (payment history, payees) and builds 8 features (`N_FEATURES`, in a fixed `FEATURE_ORDER`).
2. `model.rs` runs a pure-Rust GBDT loaded from `ml/artifacts/model.json` and computes **exact Shapley values** over all 2^8 = 256 coalitions. `calibration.rs` maps the probability to a 0–100 score using `thresholds.json` (`p_warn` / `p_hard_stop`).
3. The LLM text classifier runs only when there is a note or `shared_message`, or when the model score is in the uncertain 40–70 band. The final score blends model and LLM at 0.6 / 0.4.
4. `guardrails.rs` can only **raise** the score. Examples: a mule-account floor of 75, and a floor of 80 for collect requests that promise money.
5. For warn and hard_stop, the LLM writes the warning text (`templates.rs` is the fallback) and `tts.rs` produces an MP3 under `static/audio/`.
6. The check is logged to SQLite. `shared_message` is stored **only if the user gave DPDP consent**. High scores trigger `mule::recompute` for the payee.

Decision bands: below 40 is `pass`, 40–70 is `warn`, above 70 is `hard_stop` with a cool-off (`COOLOFF_SECONDS`, default 30). A payment is never fully blocked.

**LLM layer** (`engine/llm.rs`): an OpenAI-compatible provider chain tried in `LLM_PROVIDERS` order (groq, openrouter, ai_gateway, anthropic) within one time budget, with per-provider backoff after offline or rate-limit errors. If every provider fails, it falls back to keyword and template output. Responses are cached on disk at `cache/llm/{kind}_{sha256[:32]}.json`. The key comes from a **Python-compatible JSON serialization** of the payload plus `PROMPT_VERSION`. The committed cache files were originally produced by an earlier Python backend, and `test_cache_key_matches_prewarmed_python_cache` checks they still match. If you change the payload fields, `python_compat_json`, or `PROMPT_VERSION`, every committed cache entry is invalidated. Re-run `warm_demo_cache` after such a change.

**Config** (`config.rs`): the backend directory is found from `BACKEND_DIR`, then the cwd (`./` or `./backend`), then `CARGO_MANIFEST_DIR`. `.env` is loaded from that directory. Relative paths in env vars resolve against the backend directory. Port 5173/5174 localhost origins and `https://*.vercel.app` are always allowed for CORS. On Vercel, or when the DB path can't be written, the server falls back to `/tmp/scamshield.db` and seeds it if it is empty (`db::ensure_seeded_if_empty`).

**DB**: `db.rs` holds the full schema as `CREATE TABLE IF NOT EXISTS` statements. There are no migrations. To change the schema, edit those statements and run `seed_db` again.

**Tests** construct `Config` directly with `llm_disabled: true` and a temp DB, and drive the router through `tower::ServiceExt::oneshot`. Adding a field to `Config` means updating the struct literal in `tests/contract_and_engine.rs`.

## Frontend notes

- `frontend/src/lib/api.js` (typed by `api.d.ts`) is the API client. It has a 4.5 s timeout, and `DEMO_SCENARIOS` are mirrored there as a client-side fallback. The source of truth is `backend/src/demo_data.rs`, served via `/api/v1/demo/scenarios`.
- `frontend/src/lib/dashboards.ts` and `admin-portal/src/lib/dashboards.ts` are copies of each other; only the `API_BASE` lines at the top differ. Keep their shared types in sync.
- The UI supports `en`, `hi`, and `mr` (`lib/i18n.ts`, backend `templates.rs`). The customer session is kept in `sessionStorage` (`scamshield_auth_session`); the admin session uses `scamshield_admin_session`.
- Demo admin credentials and customer OTPs are hard-coded in `routes/dashboards.rs` (`admin_login`, `customer_verify_otp`).

## Product rules (from docs/HANDOFF.md)

- AI is the core: the ML model scores and the LLM reads scam text and writes the warning. Rules are only guardrails.
- Never fully block a payment. The strongest action is a hard stop with a cool-off.
- Call state is simulated in the prototype.
- Complaints are drafts the user submits. Nothing is auto-filed with any government system.
- Metrics come from the real held-out test set (`ml/artifacts/metrics.json`) and live SQLite data. Never hard-code them.
