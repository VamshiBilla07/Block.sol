// ElevenLabs voice sessions for the Vercel deployment (no Rust backend there).
//
// Mirrors backend/src/engine/{elevenlabs_pool,voice_agent}.rs and
// backend/src/routes/voice_agent.rs so the frontend works the same against either:
// - several ElevenLabs accounts (ELEVENLABS_API_KEY / ELEVENLABS_AGENT_ID, then _2 … _10),
//   each with a copy of the same agent;
// - an account answering with a quota or key error rests for ELEVENLABS_QUOTA_COOLDOWN_S
//   and the next account is used;
// - a live call that dropped comes back with `failed_account` + `history`, and the backup
//   agent receives the conversation so far.
// The API keys stay in Vercel environment variables and never reach the browser.

const MAX_ACCOUNTS = 10;
const TRANSIENT_REST_MS = 30_000;
const HISTORY_LINES = 12;
const HISTORY_MAX_CHARS = 2500;
const LANGS = { en: 'English', hi: 'Hindi', mr: 'Marathi' };

function env(name) {
  const v = process.env[name];
  return v && v.trim() ? v.trim() : null;
}

export function loadAccounts() {
  const accounts = [];
  for (let n = 1; n <= MAX_ACCOUNTS; n += 1) {
    const key = n === 1 ? env('ELEVENLABS_API_KEY') || env('ELEVENLABS_API_KEY_1') : env(`ELEVENLABS_API_KEY_${n}`);
    const agent =
      n === 1 ? env('ELEVENLABS_AGENT_ID') || env('ELEVENLABS_AGENT_ID_1') : env(`ELEVENLABS_AGENT_ID_${n}`);
    if (key) accounts.push({ label: `account ${n}`, apiKey: key, agentId: agent });
  }
  return accounts;
}

export function settings() {
  return {
    baseUrl: (env('ELEVENLABS_BASE_URL') || 'https://api.elevenlabs.io').replace(/\/+$/, ''),
    serverLocation: env('ELEVENLABS_SERVER_LOCATION') || 'us',
    quotaRestMs: Math.max(1, Number(env('ELEVENLABS_QUOTA_COOLDOWN_S') || 3600)) * 1000,
    timeoutMs: Math.max(1, Number(env('ELEVENLABS_TIMEOUT_S') || 8)) * 1000,
    firstMessageOverride: /^(1|true|yes|on)$/i.test(env('ELEVENLABS_FIRST_MESSAGE_OVERRIDE') || ''),
  };
}

// Resting accounts, kept while this function instance stays warm. A cold instance
// starts with none resting; it still falls through to the next account on error.
const restingUntil = new Map();

const QUOTA_RE = /quota|credit|limit_exceeded|limit exceeded|usage limit|insufficient|payment_required/i;

export function classifyHttp(status, body) {
  if (QUOTA_RE.test(body) || status === 402) return 'quota';
  if (status === 401 || status === 403) return 'auth';
  if (status === 429) return /concurrent|busy/i.test(body) ? 'transient' : 'quota';
  return 'transient';
}

export function classifyText(message) {
  if (QUOTA_RE.test(message)) return 'quota';
  if (/unauthorized|invalid api key|permission/i.test(message)) return 'auth';
  return 'transient';
}

function rest(idx, failure, accounts, cfg) {
  const ms = failure === 'transient' ? TRANSIENT_REST_MS : cfg.quotaRestMs;
  restingUntil.set(idx, Date.now() + ms);
  console.warn(`ElevenLabs ${accounts[idx]?.label}: ${failure}; resting it for ${Math.round(ms / 1000)}s`);
}

/** Account indexes to try: ready ones in order, then resting ones (soonest back first). */
export function order(accounts, skip) {
  const now = Date.now();
  const eligible = accounts.map((a, i) => i).filter((i) => !skip.includes(i) && accounts[i].agentId);
  const ready = eligible.filter((i) => !(restingUntil.get(i) > now));
  const resting = eligible
    .filter((i) => restingUntil.get(i) > now)
    .sort((a, b) => restingUntil.get(a) - restingUntil.get(b));
  return [...ready, ...resting];
}

export function readyCount(accounts) {
  const now = Date.now();
  return accounts.filter((_, i) => !(restingUntil.get(i) > now)).length;
}

async function mintOnce(cfg, account) {
  const url = `${cfg.baseUrl}/v1/convai/conversation/token?agent_id=${encodeURIComponent(account.agentId)}`;
  let res;
  try {
    res = await fetch(url, {
      headers: { 'xi-api-key': account.apiKey },
      signal: AbortSignal.timeout(cfg.timeoutMs),
    });
  } catch (err) {
    return { failure: 'transient', message: `unreachable: ${err?.message || err}` };
  }
  if (!res.ok) {
    const detail = (await res.text().catch(() => '')).slice(0, 300);
    return { failure: classifyHttp(res.status, detail), message: `HTTP ${res.status}: ${detail}` };
  }
  const body = await res.json().catch(() => null);
  if (!body?.token) return { failure: 'transient', message: 'response had no token' };
  return { token: body.token };
}

/** Mints a WebRTC conversation token, moving past accounts that fail. */
export async function mintToken(accounts, cfg, skip) {
  const errors = [];
  for (const idx of order(accounts, skip)) {
    const result = await mintOnce(cfg, accounts[idx]);
    if (result.token) {
      restingUntil.delete(idx);
      return { token: result.token, account: idx };
    }
    rest(idx, result.failure, accounts, cfg);
    errors.push(`${accounts[idx].label}: ${result.message}`);
  }
  throw new Error(errors.join('; ') || 'no other ElevenLabs account with an agent is configured');
}

// ---------- the agent's five dynamic variables ----------

function firstName(name) {
  const first = typeof name === 'string' ? name.trim().split(/\s+/)[0] : '';
  return first ? first.slice(0, 40) : 'Customer';
}

/** PINs and OTPs are 4-8 digits; hide them before a transcript goes back out. */
function redactCodes(text) {
  return text.replace(/\b\d{4,8}\b/g, '[number hidden]');
}

function historyText(lines, lang) {
  let out = `Preferred language: ${LANGS[lang]}.`;
  if (!lines.length) return `${out} No earlier conversation in this call.`;
  out += ' Conversation so far, before the line dropped:';
  let body = lines
    .slice(-HISTORY_LINES)
    .map((l) => `\n${l.role === 'user' ? 'Customer' : 'Assistant'}: ${redactCodes(l.text.trim())}`)
    .join('');
  if (body.length > HISTORY_MAX_CHARS) body = body.slice(-HISTORY_MAX_CHARS);
  return out + body;
}

export function dashboardVariables({ customerName, history, reconnected, language }) {
  return {
    name: firstName(customerName),
    history: historyText(history, language),
    issue_type: 'General scam-safety help from the ScamShield customer dashboard',
    transaction_details: 'No payment is on hold. The customer opened the assistant from their dashboard.',
    previous_interaction: reconnected
      ? 'The previous call dropped for a technical reason and has been reconnected. Continue from where it stopped; do not start over or repeat questions already answered.'
      : 'None in this session.',
  };
}

const FIRST_MESSAGES = {
  en: "Hello, I am ScamShield's safety assistant. How can I help you stay safe today?",
  hi: 'नमस्ते, मैं स्कैमशील्ड की सुरक्षा सहायक हूँ। आज मैं आपकी सुरक्षा में कैसे मदद करूँ?',
  mr: 'नमस्कार, मी स्कॅमशील्डची सुरक्षा सहाय्यक आहे. आज मी तुम्हाला सुरक्षित राहण्यासाठी कशी मदत करू?',
};
const RECONNECT_MESSAGES = {
  en: "Sorry, the line dropped. I'm back. Let's continue where we stopped.",
  hi: 'माफ़ कीजिए, लाइन कट गई थी। मैं वापस आ गई हूँ। चलिए वहीं से आगे बढ़ते हैं।',
  mr: 'माफ करा, लाइन तुटली होती. मी परत आले आहे. आपण जिथे थांबलो तिथून पुढे बोलूया.',
};

export function firstMessage(lang, reconnected) {
  return (reconnected ? RECONNECT_MESSAGES : FIRST_MESSAGES)[lang];
}

// ---------- request handling helpers ----------

export function sendError(res, status, code, message) {
  res.status(status).json({ error: { code, message } });
}

/** Validates the session request body; returns { error } or the parsed fields. */
export function parseSessionBody(raw, accountCount) {
  let body = raw;
  if (typeof body === 'string') {
    try {
      body = JSON.parse(body || '{}');
    } catch {
      return { error: 'Body must be JSON' };
    }
  }
  body = body && typeof body === 'object' ? body : {};
  const language = body.language ?? 'en';
  if (!LANGS[language]) return { error: 'language: must be en, hi or mr' };
  const history = Array.isArray(body.history) ? body.history : [];
  if (history.length > 20) return { error: 'history: at most 20 lines' };
  const lines = [];
  for (const l of history) {
    const text = typeof l?.text === 'string' ? l.text : '';
    if (text.length > 600) return { error: 'history: each line at most 600 characters' };
    lines.push({ role: l?.role === 'user' ? 'user' : 'agent', text });
  }
  const failure = typeof body.failure === 'string' ? body.failure.slice(0, 500) : '';
  const failedAccount =
    Number.isInteger(body.failed_account) && body.failed_account >= 0 && body.failed_account < accountCount
      ? body.failed_account
      : null;
  return {
    language,
    history: lines,
    failure,
    failedAccount,
    consent: body.consent === true,
    customerName: typeof body.customer_name === 'string' ? body.customer_name : null,
  };
}

export function noteFailedAccount(accounts, cfg, idx, failure) {
  rest(idx, classifyText(failure), accounts, cfg);
}
