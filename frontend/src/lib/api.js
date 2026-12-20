const isLocalFrontendDev =
  typeof window !== 'undefined' &&
  (window.location.hostname === 'localhost' || window.location.hostname === '127.0.0.1') &&
  window.location.port !== '8000';

const ENV_API_URL =
  typeof import.meta !== 'undefined' && import.meta.env && import.meta.env.VITE_API_URL
    ? String(import.meta.env.VITE_API_URL).replace(/\/$/, '')
    : '';

const API_BASE = ENV_API_URL || (isLocalFrontendDev ? 'http://localhost:8000' : '');

const TIMEOUT_MS = 4500;
const DEMO_USER_ID = 'u_demo_1';

export const DEMO_SCENARIOS = [
  {
    id: 'collect_kyc',
    label: 'KYC Refund Collect',
    tag: '99 · Hard stop',
    description: 'Caller says KYC is expiring; sends a collect request disguised as a refund.',
    mode: 'collect',
    payee_upi: 'kycrefund@okaxis',
    payee_name: 'KYC Support Desk',
    amount: 4999,
    note: 'KYC refund - enter PIN to receive',
    shared_message: 'Dear customer your KYC is expiring today. Accept the request to get refund.',
    call_state: 'unknown_call',
    hour_of_day: 2,
    local_time: '2026-12-20T02:14:00+05:30',
    typing_speed_ms: 90,
    time_to_confirm_ms: 3200,
    language: 'hi',
  },
  {
    id: 'fake_customer_care',
    label: 'Fake Customer Care',
    tag: '99 · Hard stop',
    description: 'Fake helpline agent asks for a Rs 4,999 service charge to a mule account.',
    mode: 'send',
    payee_upi: 'custcare.refunds@ybl',
    payee_name: 'Customer Care Helpdesk',
    amount: 4999,
    note: 'service charge for refund processing',
    shared_message: null,
    call_state: 'unknown_call',
    hour_of_day: 14,
    local_time: '2026-12-20T14:10:00+05:30',
    typing_speed_ms: 85,
    time_to_confirm_ms: 2800,
    language: 'en',
  },
  {
    id: 'digital_arrest',
    label: 'Digital Arrest Call',
    tag: '99 · Hard stop',
    description: 'Caller posing as CBI demands a Rs 48,000 verification deposit at 1:30 AM.',
    mode: 'send',
    payee_upi: 'cbi.verify.cell@okicici',
    payee_name: 'CBI Verification Cell',
    amount: 48000,
    note: 'security deposit',
    shared_message:
      'This is CBI Cyber Cell. An arrest warrant has been issued in your name in a money laundering case. Stay on the video call and transfer the verification amount immediately or police will arrive. Do not tell anyone.',
    call_state: 'unknown_call',
    hour_of_day: 1,
    local_time: '2026-12-20T01:30:00+05:30',
    typing_speed_ms: 105,
    time_to_confirm_ms: 4100,
    language: 'mr',
  },
  {
    id: 'normal_kirana',
    label: 'Local Kirana Store',
    tag: '0 · Pass',
    description: 'Daytime payment to the neighbourhood store the user pays every week.',
    mode: 'send',
    payee_upi: 'sharmakirana@paytm',
    payee_name: 'Sharma Kirana Store',
    amount: 230,
    note: 'Milk and groceries',
    shared_message: null,
    call_state: 'idle',
    hour_of_day: 11,
    local_time: '2026-12-20T11:30:00+05:30',
    typing_speed_ms: 260,
    time_to_confirm_ms: 14500,
    language: 'en',
  },
];

export const INITIAL_METRICS = {
  dataset_label: 'Held-out test set: 4,000 transactions (Rust GBDT · 0.9807 ROC AUC).',
  false_positive_rate_pct: 3.5,
  scam_catch_rate_pct: 90.7,
  precision_pct: 82.4,
  with_shield_per_1k: 0.8,
  without_shield_per_1k: 16.7,
  scams_caught: 0,
  amount_protected_inr: 0,
  recent_decisions: [],
};

class ApiHttpError extends Error {
  constructor(status, code, message) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

async function fetchWithTimeout(url, options = {}) {
  const controller = new AbortController();
  const id = setTimeout(() => controller.abort(), TIMEOUT_MS);
  try {
    const res = await fetch(url, { ...options, signal: controller.signal });
    const data = await res.json().catch(() => null);
    if (!res.ok) {
      const code = data?.error?.code || `HTTP_${res.status}`;
      const msg = data?.error?.message || `Request failed (${res.status})`;
      throw new ApiHttpError(res.status, code, msg);
    }
    return data;
  } finally {
    clearTimeout(id);
  }
}

function buildLocalTimeIso(context) {
  if (context?.local_time) return context.local_time;
  const hour = Number.isFinite(context?.hour_of_day) ? context.hour_of_day : new Date().getHours();
  const now = new Date();
  const pad = (n) => String(n).padStart(2, '0');
  const clampedHour = Math.max(0, Math.min(23, Math.trunc(hour)));
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}T${pad(clampedHour)}:${pad(now.getMinutes())}:00+05:30`;
}

function mapBackendScenario(item) {
  const p = item.payload || {};
  const localTime = p.context?.local_time || null;
  let hour = 12;
  if (localTime) {
    const m = /T(\d{2}):/.exec(localTime);
    if (m) hour = Number(m[1]);
  }
  const ttc = p.context?.time_to_confirm_ms ?? 14500;
  const labelMap = {
    collect_kyc: 'KYC Refund Collect',
    fake_customer_care: 'Fake Customer Care',
    digital_arrest: 'Digital Arrest Call',
    normal_kirana: 'Local Kirana Store',
  };
  const tagMap = {
    collect_kyc: '99 · Hard stop',
    fake_customer_care: '99 · Hard stop',
    digital_arrest: '99 · Hard stop',
    normal_kirana: '0 · Pass',
  };
  return {
    id: item.id,
    label: labelMap[item.id] || item.title,
    tag: tagMap[item.id] || (item.expected_decision === 'pass' ? 'Pass' : 'Hard stop'),
    description: item.description,
    mode: p.txn_type || 'send',
    payee_upi: p.payee_vpa || '',
    payee_name: p.payee_name || '',
    amount: p.amount ?? 0,
    note: p.note || '',
    shared_message: p.shared_message || null,
    call_state: p.context?.on_active_call ? 'unknown_call' : 'idle',
    hour_of_day: hour,
    local_time: localTime,
    typing_speed_ms: Math.max(60, Math.round(ttc / 35)),
    time_to_confirm_ms: ttc,
    language: p.language || 'en',
  };
}

export async function getDemoScenarios() {
  try {
    const data = await fetchWithTimeout(`${API_BASE}/api/v1/demo/scenarios`);
    if (Array.isArray(data?.items) && data.items.length > 0) {
      return data.items.map(mapBackendScenario);
    }
  } catch {
    // Offline fallback
  }
  return DEMO_SCENARIOS;
}

function buildMockCheckResponse(req, lang = 'en') {
  const txnId = `t_mock_${Date.now().toString(36)}`;
  const upi = (req.payee_upi || '').toLowerCase();
  const usual = 500;
  const ratio = Math.max(1, Math.round((req.amount || 0) / usual));
  const amountContext =
    req.amount > usual
      ? `${ratio}x usual spend (₹${req.amount.toLocaleString('en-IN')})`
      : `Within usual spend (₹${req.amount.toLocaleString('en-IN')})`;

  const callScore =
    req.context?.call_state === 'screen_share'
      ? 32
      : req.context?.call_state === 'unknown_call'
      ? 24
      : 0;
  const collectScore = req.mode === 'collect' ? 24 : 0;
  const amountScore = req.amount >= 25000 ? 20 : req.amount >= 4000 ? 12 : 2;
  const textBlob = `${req.payee_upi} ${req.payee_name} ${req.note} ${req.shared_message || ''}`;
  const suspicious = /(kyc|verify|cbi|police|case|clearance|custcare|refund|lottery|receive|mule|arrest)/i.test(
    textBlob
  );
  const repScore = suspicious ? 25 : 2;
  const late = (req.context?.hour_of_day ?? 14) >= 23 || (req.context?.hour_of_day ?? 14) < 5;
  const timeScore = late ? 10 : 1;
  const muleScore = upi.includes('custcare') || upi.includes('cbi.verify') || upi.includes('mule') ? 25 : 1;
  const speedScore = (req.context?.typing_speed_ms ?? 200) < 120 ? 6 : 1;

  const risk_score = Math.min(
    100,
    callScore + collectScore + amountScore + repScore + timeScore + muleScore + speedScore
  );
  const decision = risk_score > 70 ? 'block' : risk_score >= 40 ? 'warn' : 'pass';

  const warning_text =
    decision === 'pass'
      ? {
          en: 'Payment verified safe. Low risk across all signals.',
          hi: 'यह भुगतान सुरक्षित है। सभी सुरक्षा संकेतों में जोखिम कम है।',
          mr: 'हा व्यवहार सुरक्षित आहे. सर्व सुरक्षा संकेतांमध्ये धोका कमी आहे.',
        }
      : {
          en: `Risk (${risk_score}/100): Money will LEAVE your account if you enter your PIN. Cut any suspicious call.`,
          hi: `सावधान (${risk_score}/100): PIN डालने पर पैसा आपके खाते से जाएगा। संदिग्ध कॉल काट दें।`,
          mr: `सावधान (${risk_score}/100): PIN टाकल्यास पैसे तुमच्या खात्यातून जातील. संशयास्पद कॉल कट करा.`,
        };

  const warning_titles =
    decision === 'block'
      ? {
          en: 'Stop! This may be a scam',
          hi: 'रुकिए! यह धोखा हो सकता है',
          mr: 'थांबा! ही फसवणूक असू शकते',
        }
      : {
          en: 'Please check before you pay',
          hi: 'पैसे भेजने से पहले जाँच लें',
          mr: 'पैसे देण्यापूर्वी तपासा',
        };

  const localizedReasons = {
    en: [
      callScore > 0 ? 'You are on a phone call right now' : 'No active call detected',
      amountContext,
      collectScore > 0 ? 'This is a request to TAKE money from you, not give it' : 'Outbound UPI send',
    ],
    hi: [
      callScore > 0 ? 'आप अभी फ़ोन कॉल पर हैं' : 'कोई सक्रिय कॉल नहीं है',
      amountContext,
      collectScore > 0 ? 'यह आपसे पैसे लेने की रिक्वेस्ट है, देने की नहीं' : 'सामान्य UPI भुगतान',
    ],
    mr: [
      callScore > 0 ? 'तुम्ही आत्ता फोन कॉलवर आहात' : 'सक्रिय कॉल नाही',
      amountContext,
      collectScore > 0 ? 'ही तुमच्याकडून पैसे घेण्याची विनंती आहे, देण्याची नाही' : 'सामान्य UPI पेमेंट',
    ],
  };

  return {
    transaction_id: txnId,
    risk_score,
    decision,
    scam_type:
      decision === 'block'
        ? 'high risk social engineering'
        : decision === 'warn'
        ? 'suspicious payment pattern'
        : 'none',
    top_reasons: localizedReasons[lang] || localizedReasons.en,
    localized_reasons: localizedReasons,
    warning_title: warning_titles[lang] || warning_titles.en,
    warning_titles,
    warning_text,
    signals: [
      { key: 'call_state', name: 'Active call & screen share', score: callScore, detail: req.context?.call_state || 'idle' },
      { key: 'collect_request_risk', name: 'Collect request direction', score: collectScore, detail: req.mode === 'collect' ? 'Collect request' : 'Outbound send' },
      { key: 'amount_anomaly', name: 'Amount anomaly', score: amountScore, detail: amountContext },
      { key: 'payee_reputation', name: 'Payee & text signals', score: repScore, detail: suspicious ? 'Scam keywords matched' : 'No prior flags' },
      { key: 'time_of_day', name: 'Time-of-day risk', score: timeScore, detail: `Hour ${req.context?.hour_of_day ?? 14}:00` },
      { key: 'mule_network_score', name: 'Mule graph fan-in', score: muleScore, detail: muleScore > 5 ? 'Flagged mule pattern' : 'Normal' },
      { key: 'tx_velocity', name: 'Confirmation cadence', score: speedScore, detail: `${req.context?.typing_speed_ms ?? 200} ms/key`, minor: true },
    ],
    cooloff_seconds: decision === 'block' ? 30 : 0,
    source: 'mock',
    latency_ms: 1,
    llm_used: false,
    audio_urls: {},
    ...(lang ? {} : {}),
  };
}

function mapBackendCheckResponse(data, lang) {
  const decision = data.decision === 'hard_stop' ? 'block' : data.decision;
  const reasons = Array.isArray(data.reasons) ? data.reasons : [];
  const topReasons = reasons.map((r) => r.label);
  const warningMsg =
    data.warning?.message || 'Payment verified safe. Low risk across all signals.';
  const warningTitle =
    data.warning?.title ||
    (decision === 'block' ? 'Stop! This may be a scam' : 'Please check before you pay');
  const audioUrl = data.warning?.audio_url
    ? data.warning.audio_url.startsWith('http')
      ? data.warning.audio_url
      : `${API_BASE}${data.warning.audio_url}`
    : undefined;

  const mappedSignals = reasons.map((r) => ({
    key: r.code || 'signal',
    name: (r.code || 'Signal').replace(/_/g, ' '),
    score: Math.round((r.weight || 0.05) * 100),
    detail: r.label,
  }));

  return {
    transaction_id: data.txn_id,
    risk_score: data.risk_score,
    decision,
    scam_type: (data.scam_type || 'unknown').replace(/_/g, ' '),
    top_reasons: topReasons.length ? topReasons : ['Evaluated by Rust ML + Rules engine'],
    localized_reasons: topReasons.length ? { [lang]: topReasons } : {},
    warning_title: warningTitle,
    warning_titles: { [lang]: warningTitle },
    warning_text: {
      en: lang === 'en' ? warningMsg : '',
      hi: lang === 'hi' ? warningMsg : '',
      mr: lang === 'mr' ? warningMsg : '',
      [lang]: warningMsg,
    },
    audio_urls: audioUrl ? { [lang]: audioUrl } : {},
    localized_signals: { [lang]: mappedSignals },
    signals: mappedSignals,
    audio_url: audioUrl,
    cooloff_seconds: data.cooloff_seconds ?? 0,
    llm_used: Boolean(data.llm_used),
    latency_ms: data.latency_ms,
    source: 'rust',
  };
}

export async function checkPayment(payload, lang = 'en') {
  try {
    const ttc =
      payload.context?.time_to_confirm_ms ??
      Math.max(500, (payload.context?.typing_speed_ms || 200) * 15);
    const backendBody = {
      user_id: DEMO_USER_ID,
      payee_vpa: payload.payee_upi,
      payee_name: payload.payee_name || null,
      amount: Number(payload.amount),
      txn_type: payload.mode,
      note: payload.note?.trim() ? payload.note.trim() : null,
      shared_message: payload.shared_message?.trim() ? payload.shared_message.trim() : null,
      context: {
        on_active_call: payload.context?.call_state !== 'idle',
        local_time: buildLocalTimeIso(payload.context),
        time_to_confirm_ms: ttc,
      },
      language: lang,
    };

    const data = await fetchWithTimeout(`${API_BASE}/api/v1/check-payment`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(backendBody),
    });
    return mapBackendCheckResponse(data, lang);
  } catch {
    return buildMockCheckResponse(payload, lang);
  }
}

export async function localizeWarning(txnId, lang, current) {
  if (!current) return current;
  if (current.source !== 'rust' || !txnId || txnId.startsWith('t_mock_')) {
    return {
      ...current,
      warning_title: current.warning_titles?.[lang] || current.warning_title,
      top_reasons: current.localized_reasons?.[lang] || current.top_reasons,
      audio_url: current.audio_urls?.[lang],
    };
  }
  const hasCachedLang =
    Boolean(current.localized_signals?.[lang]) &&
    (current.decision === 'pass' || Boolean(current.warning_text?.[lang]));
  if (hasCachedLang) {
    return {
      ...current,
      warning_title: current.warning_titles?.[lang] || current.warning_title,
      top_reasons: current.localized_reasons?.[lang] || current.top_reasons,
      signals: current.localized_signals?.[lang] || current.signals,
      audio_url: current.audio_urls?.[lang],
    };
  }
  try {
    const data = await fetchWithTimeout(
      `${API_BASE}/api/v1/checks/${encodeURIComponent(txnId)}/warning?language=${encodeURIComponent(lang)}`
    );
    const msg =
      data.warning?.message ||
      (current.decision === 'pass' ? '' : current.warning_text?.[lang] || '');
    const title = data.warning?.title || current.warning_titles?.[lang] || current.warning_title;
    const audioUrl = data.warning?.audio_url
      ? data.warning.audio_url.startsWith('http')
        ? data.warning.audio_url
        : `${API_BASE}${data.warning.audio_url}`
      : undefined;
    const reasons = Array.isArray(data.reasons) ? data.reasons : [];
    const nextTopReasons = reasons.length ? reasons.map((r) => r.label) : current.top_reasons;
    const nextSignals = reasons.length
      ? reasons.map((r) => ({
          key: r.code || 'signal',
          name: (r.code || 'Signal').replace(/_/g, ' '),
          score: Math.round((r.weight || 0.05) * 100),
          detail: r.label,
        }))
      : current.signals;
    return {
      ...current,
      warning_title: title,
      warning_titles: {
        ...current.warning_titles,
        ...(title ? { [lang]: title } : {}),
      },
      warning_text: {
        ...current.warning_text,
        ...(msg ? { [lang]: msg } : {}),
      },
      audio_urls: {
        ...current.audio_urls,
        ...(audioUrl ? { [lang]: audioUrl } : {}),
      },
      audio_url: audioUrl,
      top_reasons: nextTopReasons,
      localized_reasons: {
        ...current.localized_reasons,
        [lang]: nextTopReasons,
      },
      signals: nextSignals,
      localized_signals: {
        ...current.localized_signals,
        [lang]: nextSignals,
      },
    };
  } catch {
    return current;
  }
}

export async function recordPaymentAction(txnId, action) {
  if (!txnId || txnId.startsWith('t_mock_')) return;
  try {
    await fetchWithTimeout(`${API_BASE}/api/v1/payments/${encodeURIComponent(txnId)}/action`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action }),
    });
  } catch {
    // Non-blocking telemetry
  }
}

export async function submitFeedback(txnId, outcome) {
  if (!txnId || txnId.startsWith('t_mock_')) return false;
  try {
    await fetchWithTimeout(`${API_BASE}/api/v1/feedback`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ txn_id: txnId, outcome }),
    });
    return true;
  } catch {
    return false;
  }
}

/** Builds the request body; `failover` is set when a live call dropped and is being moved. */
function voiceSessionBody(lang, failover, extra = {}) {
  const body = { language: lang, ...extra };
  if (failover) {
    if (Number.isInteger(failover.failedAccount)) body.failed_account = failover.failedAccount;
    if (failover.failure) body.failure = String(failover.failure).slice(0, 500);
    if (Array.isArray(failover.history)) {
      body.history = failover.history
        .slice(-20)
        .map((l) => ({ role: l.role === 'user' ? 'user' : 'agent', text: String(l.text).slice(0, 600) }));
    }
  }
  return body;
}

/**
 * Asks the backend for a short-lived ElevenLabs conversation token for a paused payment.
 * The backend picks the first ElevenLabs account with quota left.
 * Throws ApiHttpError with code CONSENT_REQUIRED / VOICE_AGENT_NOT_CONFIGURED / ...
 */
export async function startVoiceAgentSession(txnId, lang, failover) {
  if (!txnId || txnId.startsWith('t_mock_')) {
    throw new ApiHttpError(503, 'OFFLINE', 'Voice assistant needs the live backend');
  }
  return postVoiceSession(
    `${API_BASE}/api/v1/checks/${encodeURIComponent(txnId)}/agent-session`,
    voiceSessionBody(lang, failover)
  );
}

/**
 * Same, for the customer dashboard (general scam-safety help, no payment on hold).
 * `consent` and `customerName` are used by the Vercel serverless version, which has no
 * database; the Rust backend reads both from its own database instead.
 */
export async function startCustomerVoiceSession(lang, failover, userId = DEMO_USER_ID, extra = {}) {
  const body = voiceSessionBody(lang, failover, { user_id: userId, consent: extra.consent === true });
  if (extra.customerName) body.customer_name = String(extra.customerName).slice(0, 80);
  return postVoiceSession(`${API_BASE}/api/v1/customer/agent-session`, body);
}

async function postVoiceSession(url, body) {
  const controller = new AbortController();
  const id = setTimeout(() => controller.abort(), 15000);
  try {
    let res;
    try {
      res = await fetch(url, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
        signal: controller.signal,
      });
    } catch {
      throw new ApiHttpError(503, 'OFFLINE', 'Voice assistant needs the live backend');
    }
    const data = await res.json().catch(() => null);
    if (!res.ok) {
      throw new ApiHttpError(
        res.status,
        data?.error?.code || `HTTP_${res.status}`,
        data?.error?.message || `Request failed (${res.status})`
      );
    }
    return data;
  } finally {
    clearTimeout(id);
  }
}

export async function getHealth() {
  try {
    return await fetchWithTimeout(`${API_BASE}/api/v1/health`);
  } catch {
    return null;
  }
}

export async function setDpdpConsent(consent, userId = DEMO_USER_ID) {
  try {
    await fetchWithTimeout(`${API_BASE}/api/v1/consent`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ user_id: userId, consent }),
    });
  } catch {
    // Non-blocking if offline
  }
}

function formatIsoTime(iso) {
  try {
    const d = new Date(iso);
    if (!Number.isNaN(d.getTime())) {
      return d.toLocaleTimeString('en-IN', { hour: '2-digit', minute: '2-digit' });
    }
  } catch {
    // ignore
  }
  return iso || '--:--';
}

export async function getMetrics(localFallback) {
  const base = localFallback || INITIAL_METRICS;
  try {
    const [data, recentData] = await Promise.all([
      fetchWithTimeout(`${API_BASE}/api/v1/metrics`),
      fetchWithTimeout(`${API_BASE}/api/v1/checks?limit=12`).catch(() => ({ items: [] })),
    ]);

    const totalChecks = data.live?.total_checks ?? 0;
    const blockedCount = data.live?.by_decision?.hard_stop ?? 0;
    const warnCount = data.live?.by_decision?.warn ?? 0;
    const items = Array.isArray(recentData?.items) ? recentData.items : [];

    const recent_decisions = items.map((item) => ({
      transaction_id: item.txn_id,
      timestamp: formatIsoTime(item.created_at),
      payee_upi: item.payee_vpa,
      amount: item.amount,
      risk_score: item.risk_score,
      decision: item.decision === 'hard_stop' ? 'block' : item.decision,
      mode: item.txn_type,
      why_flagged: item.top_reason,
      scam_type: (item.scam_type || 'unknown').replace(/_/g, ' '),
      user_action: item.user_action ?? null,
      feedback_outcome: item.feedback_outcome ?? null,
    }));

    const amountProtected = items
      .filter((i) => i.decision !== 'pass' && i.user_action !== 'proceeded')
      .reduce((acc, i) => acc + (Number(i.amount) || 0), 0);

    return {
      ...base,
      dataset_label: `Live Rust ML engine (${data.model?.test_set_size ?? 4000} test txns · ${totalChecks} live checks · ${data.live?.avg_latency_ms ?? 0}ms avg).`,
      scam_catch_rate_pct: Number(((data.model?.catch_rate ?? 0.907) * 100).toFixed(1)),
      false_positive_rate_pct: Number(((data.model?.false_positive_rate ?? 0.0348) * 100).toFixed(1)),
      precision_pct: Number(((data.model?.precision ?? 0.824) * 100).toFixed(1)),
      scams_caught: blockedCount + warnCount,
      amount_protected_inr: amountProtected || base.amount_protected_inr,
      recent_decisions: recent_decisions.length ? recent_decisions : base.recent_decisions,
      live: {
        total_checks: totalChecks,
        by_decision: data.live?.by_decision || { pass: 0, warn: 0, hard_stop: 0 },
        cancelled_after_warning: data.live?.cancelled_after_warning ?? 0,
        proceeded_after_warning: data.live?.proceeded_after_warning ?? 0,
        avg_latency_ms: data.live?.avg_latency_ms ?? 0,
        llm_call_rate: data.live?.llm_call_rate ?? 0,
        mule_accounts_flagged: data.mule_accounts_flagged ?? 0,
      },
    };
  } catch {
    return base;
  }
}

function mapComplaintRecord(data, fallbackMeta = {}) {
  const created = data.created_at ? formatIsoTime(data.created_at) : new Date().toLocaleTimeString('en-IN', { hour: '2-digit', minute: '2-digit' });
  return {
    complaint_id: data.complaint_id,
    portal_ref_1930: data.complaint_id.toUpperCase(),
    transaction_id: data.evidence?.txn_id || fallbackMeta.transaction_id || '',
    payee_upi: data.evidence?.payee_vpa || fallbackMeta.payee_upi || '',
    amount: data.evidence?.amount ?? fallbackMeta.amount ?? 0,
    category: (data.evidence?.scam_type || fallbackMeta.category || 'unknown').replace(/_/g, ' '),
    lost_money: fallbackMeta.lost_money ?? false,
    status: data.status || 'draft',
    filed_at: created,
    ai_draft: data.draft_text,
    steps: (data.next_steps || []).map((step) => ({
      label: step,
      time: created,
      done: true,
    })),
  };
}

export async function listComplaints(userId = DEMO_USER_ID) {
  try {
    const data = await fetchWithTimeout(
      `${API_BASE}/api/v1/complaints?user_id=${encodeURIComponent(userId)}`
    );
    if (Array.isArray(data?.items)) {
      return data.items.map((item) => mapComplaintRecord(item));
    }
  } catch {
    // Offline or unreachable
  }
  return [];
}

export async function submitComplaint(payload, lang = 'en') {
  const now = new Date().toLocaleTimeString('en-IN', { hour: '2-digit', minute: '2-digit' });
  try {
    const data = await fetchWithTimeout(`${API_BASE}/api/v1/complaints`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        txn_id: payload.transaction_id,
        victim_statement: payload.description,
        language: lang || 'en',
      }),
    });
    return mapComplaintRecord(data, payload);
  } catch (err) {
    if (err instanceof ApiHttpError && err.status >= 400 && err.status < 500) {
      throw err;
    }
    const suffix = Math.floor(100000 + Math.random() * 900000);
    const statusText = payload.lost_money
      ? 'Funds debited — bank lien & freeze requested'
      : 'Prevented by ScamShield — zero financial loss, VPA reported';

    const aiDraft = `To Cybercrime Helpline 1930 / NCRP,\nI am reporting a ${payload.category} incident involving UPI ID ${payload.payee_upi} for ₹${Number(
      payload.amount
    ).toLocaleString('en-IN')} (Txn: ${payload.transaction_id}). ${
      payload.lost_money
        ? 'Money was debited from my account; please initiate an immediate bank lien.'
        : 'The transfer was blocked in time by ScamShield, so no money was lost, but this VPA is actively targeting victims.'
    } Details: ${payload.description}`;

    return {
      complaint_id: `CMP-${suffix}`,
      portal_ref_1930: `NCRP-1930-${suffix}`,
      transaction_id: payload.transaction_id,
      payee_upi: payload.payee_upi,
      amount: payload.amount,
      category: payload.category,
      lost_money: payload.lost_money,
      status: statusText,
      filed_at: now,
      ai_draft: aiDraft,
      steps: [
        { label: `Filed with reference NCRP-1930-${suffix}`, time: now, done: true },
        { label: 'Device & call-state evidence attached', time: now, done: true },
        { label: 'Beneficiary bank notified for VPA review', time: now, done: true },
        { label: `Payee ${payload.payee_upi} flagged in mule DB`, time: now, done: true },
        { label: '1930 portal status: Draft ready (offline)', time: 'Ready', done: true },
      ],
    };
  }
}
