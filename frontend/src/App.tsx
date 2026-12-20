import { useCallback, useEffect, useRef, useState } from 'react';
import {
  Activity,
  AlertTriangle,
  BarChart3,
  CheckCircle2,
  Download,
  FileWarning,
  LogOut,
  PhoneOff,
  QrCode,
  RotateCcw,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Store,
  XCircle,
} from 'lucide-react';
import { ComplaintTracker } from './components/ComplaintTracker';
import { CustomerDashboard } from './components/CustomerDashboard';
import { LoginPortal } from './components/LoginPortal';
import { MetricsDashboard } from './components/MetricsDashboard';
import { ScamShieldModal } from './components/ScamShieldModal';
import { VoiceChatWidget } from './components/VoiceChatWidget';
import './dashboards.css';
import type { AuthSession } from './lib/dashboards';
import {
  checkPayment,
  DEMO_SCENARIOS,
  getDemoScenarios,
  getHealth,
  getMetrics,
  INITIAL_METRICS,
  listComplaints,
  localizeWarning,
  recordPaymentAction,
  setDpdpConsent,
  submitComplaint,
  submitFeedback,
} from './lib/api.js';
import { UI_STRINGS } from './lib/i18n';
import { EXTENDED_STRINGS } from './lib/i18nExtended';
import type {
  CallState,
  ComplaintRecord,
  ComplaintRequest,
  DecisionLogItem,
  DemoScenario,
  MetricsResponse,
  PaymentCheckResponse,
  PaymentMode,
  VoiceLang,
} from './types/scamshield';

type ActiveTab = 'login' | 'pay' | 'customer' | 'complaints' | 'metrics';

const SILENT_WAV_DATA_URI =
  'data:audio/wav;base64,UklGRigAAABXQVZFZm10IBIAAAABAAEARKwAAIhYAQACABAAAABkYXRhAgAAAAEA';

function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/);
  if (parts.length >= 2) return (parts[0][0] + parts[1][0]).toUpperCase();
  return name.slice(0, 2).toUpperCase() || 'UP';
}

function getDemoIcon(id: string) {
  if (id === 'digital_arrest') return <PhoneOff size={18} />;
  if (id === 'collect_kyc') return <QrCode size={18} />;
  if (id === 'fake_customer_care') return <AlertTriangle size={18} />;
  return <Store size={18} />;
}

export function App() {
  const [session, setSession] = useState<AuthSession | null>(() => {
    try {
      const raw = sessionStorage.getItem('scamshield_auth_session');
      if (raw) {
        const parsed = JSON.parse(raw) as AuthSession;
        return parsed.role === 'CUSTOMER' ? parsed : null;
      }
      return null;
    } catch {
      return null;
    }
  });
  const [activeTab, setActiveTab] = useState<ActiveTab>(() => {
    try {
      const raw = sessionStorage.getItem('scamshield_auth_session');
      if (raw) {
        const parsed = JSON.parse(raw) as AuthSession;
        if (parsed.role === 'CUSTOMER') return 'customer';
      }
    } catch {
      // ignore
    }
    return 'login';
  });

  function handleAuthenticated(nextSession: AuthSession) {
    sessionStorage.setItem('scamshield_auth_session', JSON.stringify(nextSession));
    setSession(nextSession);
    setActiveTab('customer');
  }

  function handleSignOut() {
    sessionStorage.removeItem('scamshield_auth_session');
    setSession(null);
    setActiveTab('login');
  }
  const [lang, setLang] = useState<VoiceLang>('en');
  const [isMuted, setIsMuted] = useState(false);
  const [audioStatus, setAudioStatus] = useState<'idle' | 'playing' | 'blocked'>('idle');

  const [scenarios, setScenarios] = useState<DemoScenario[]>(DEMO_SCENARIOS as DemoScenario[]);

  const [consentDecision, setConsentDecision] = useState<'pending' | 'allowed' | 'declined'>(() => {
    const saved = sessionStorage.getItem('scamshield_dpdp_consent');
    if (saved === 'allowed' || saved === 'declined') return saved;
    return 'pending';
  });

  // Payment UI state
  const [mode, setMode] = useState<PaymentMode>('send');
  const [payeeUpi, setPayeeUpi] = useState('sharmakirana@paytm');
  const [payeeName, setPayeeName] = useState('Sharma Kirana Store');
  const [amount, setAmount] = useState('230');
  const [note, setNote] = useState('');
  const [sharedMessage, setSharedMessage] = useState('');
  const [activeDemoId, setActiveDemoId] = useState<string>('normal_kirana');

  // Context collector state
  const [callState, setCallState] = useState<CallState>('idle');
  const [hourOfDay, setHourOfDay] = useState<number>(() => new Date().getHours());
  const [scenarioLocalTime, setScenarioLocalTime] = useState<string | undefined>(undefined);
  const [scenarioTtcMs, setScenarioTtcMs] = useState<number | undefined>(undefined);
  const [typingSpeedMs, setTypingSpeedMs] = useState<number>(260);
  const lastKeyTimeRef = useRef<number | null>(null);
  const activeAudioRef = useRef<HTMLAudioElement | null>(null);

  // Evaluation & modal state
  const [isChecking, setIsChecking] = useState(false);
  const [lastResult, setLastResult] = useState<PaymentCheckResponse | null>(null);
  const [showModal, setShowModal] = useState(false);
  const [endBanner, setEndBanner] = useState<{
    type: 'pass' | 'cancelled';
    text: string;
  } | null>(null);

  // PWA install prompt
  const [installPrompt, setInstallPrompt] = useState<
    (Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: string }> }) | null
  >(null);

  // Complaints & Metrics state
  const [complaints, setComplaints] = useState<ComplaintRecord[]>([]);
  const [complaintPrefill, setComplaintPrefill] = useState<{
    transaction_id: string;
    payee_upi: string;
    amount: number;
    category?: string;
  } | null>(null);
  const [metrics, setMetrics] = useState<MetricsResponse>(INITIAL_METRICS as MetricsResponse);

  const t = UI_STRINGS[lang];
  const tx = EXTENDED_STRINGS[lang];

  const ensureAudioElement = useCallback(() => {
    if (!activeAudioRef.current) {
      activeAudioRef.current = new Audio();
      activeAudioRef.current.preload = 'auto';
    }
    return activeAudioRef.current;
  }, []);

  // Synchronously unlocks audio playback during the user's tap/submit gesture
  // so post-await audio.play() is allowed by Chrome/Safari autoplay policies.
  const primeAudioOnGesture = useCallback(() => {
    if (isMuted) return;
    const audio = ensureAudioElement();
    audio.muted = true;
    audio.src = SILENT_WAV_DATA_URI;
    audio
      .play()
      .then(() => {
        audio.pause();
        audio.muted = false;
      })
      .catch(() => {
        audio.muted = false;
      });
    if ('speechSynthesis' in window) {
      window.speechSynthesis.getVoices();
    }
  }, [ensureAudioElement, isMuted]);

  const stopAllAudio = useCallback(() => {
    if ('speechSynthesis' in window) {
      window.speechSynthesis.cancel();
    }
    if (activeAudioRef.current) {
      activeAudioRef.current.onended = null;
      activeAudioRef.current.onerror = null;
      activeAudioRef.current.pause();
      activeAudioRef.current.currentTime = 0;
    }
    setAudioStatus('idle');
  }, []);

  useEffect(() => {
    return () => {
      stopAllAudio();
    };
  }, [stopAllAudio]);

  useEffect(() => {
    const onBeforeInstall = (e: Event) => {
      e.preventDefault();
      setInstallPrompt(
        e as Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: string }> }
      );
    };
    const onAppInstalled = () => setInstallPrompt(null);
    window.addEventListener('beforeinstallprompt', onBeforeInstall);
    window.addEventListener('appinstalled', onAppInstalled);
    return () => {
      window.removeEventListener('beforeinstallprompt', onBeforeInstall);
      window.removeEventListener('appinstalled', onAppInstalled);
    };
  }, []);

  const [voiceAgentAvailable, setVoiceAgentAvailable] = useState(false);
  useEffect(() => {
    getHealth().then((h) => setVoiceAgentAvailable(Boolean(h?.voice_agent_available)));
  }, []);

  useEffect(() => {
    getDemoScenarios().then((items) => setScenarios(items));
    getMetrics(INITIAL_METRICS as MetricsResponse).then((m) => setMetrics(m));
    listComplaints().then((items) => {
      if (items.length > 0) setComplaints(items);
    });
  }, []);

  const speakWithSpeechSynthesis = useCallback(
    (res: PaymentCheckResponse, targetLang: VoiceLang) => {
      if (!('speechSynthesis' in window)) {
        setAudioStatus('blocked');
        return;
      }
      const text =
        res.warning_text[targetLang] ||
        res.warning_text.en ||
        res.warning_text.hi ||
        res.warning_text.mr ||
        '';
      if (!text) return;

      window.speechSynthesis.cancel();
      const utter = new SpeechSynthesisUtterance(text);
      const bcp47 = targetLang === 'hi' ? 'hi-IN' : targetLang === 'mr' ? 'mr-IN' : 'en-IN';
      utter.lang = bcp47;
      utter.rate = 0.95;

      const voices = window.speechSynthesis.getVoices();
      const matchedVoice =
        voices.find((v) => v.lang.toLowerCase() === bcp47.toLowerCase()) ||
        voices.find((v) => v.lang.toLowerCase().startsWith(targetLang)) ||
        (targetLang === 'mr'
          ? voices.find((v) => v.lang.toLowerCase().startsWith('hi'))
          : undefined);
      if (matchedVoice) {
        utter.voice = matchedVoice;
      }

      utter.onstart = () => setAudioStatus('playing');
      utter.onend = () => setAudioStatus('idle');
      utter.onerror = () => setAudioStatus('blocked');
      setAudioStatus('playing');
      window.speechSynthesis.speak(utter);
    },
    []
  );

  const speakWarning = useCallback(
    (res: PaymentCheckResponse, targetLang: VoiceLang) => {
      stopAllAudio();
      if (isMuted) return;

      const audioUrl = res.audio_urls?.[targetLang] ?? res.audio_url;
      if (audioUrl || res.audio_base64) {
        const src = audioUrl || `data:audio/mp3;base64,${res.audio_base64}`;
        const audio = ensureAudioElement();
        audio.muted = false;
        audio.src = src;
        audio.onended = () => setAudioStatus('idle');
        audio.onerror = () => speakWithSpeechSynthesis(res, targetLang);
        setAudioStatus('playing');
        audio.load();
        const playPromise = audio.play();
        if (playPromise) {
          playPromise.catch(() => {
            speakWithSpeechSynthesis(res, targetLang);
          });
        }
        return;
      }

      speakWithSpeechSynthesis(res, targetLang);
    },
    [ensureAudioElement, isMuted, speakWithSpeechSynthesis, stopAllAudio]
  );

  const handleInstallApp = async () => {
    if (!installPrompt) return;
    await installPrompt.prompt();
    await installPrompt.userChoice;
    setInstallPrompt(null);
  };

  const handleConsent = (choice: 'allowed' | 'declined') => {
    sessionStorage.setItem('scamshield_dpdp_consent', choice);
    setConsentDecision(choice);
    void setDpdpConsent(choice === 'allowed');
    if (choice === 'declined') {
      setCallState('idle');
    }
  };

  const trackKeystroke = useCallback(() => {
    const now = performance.now();
    if (lastKeyTimeRef.current !== null) {
      const delta = Math.round(now - lastKeyTimeRef.current);
      if (delta > 20 && delta < 1500) {
        setTypingSpeedMs((prev) => Math.round(prev * 0.6 + delta * 0.4));
      }
    }
    lastKeyTimeRef.current = now;
  }, []);

  const handleLangChange = useCallback(
    async (nextLang: VoiceLang, playAudioIfModalOpen = false) => {
      if (playAudioIfModalOpen) {
        primeAudioOnGesture();
      }
      setLang(nextLang);
      if (!lastResult) return;

      const localized = await localizeWarning(lastResult.transaction_id, nextLang, lastResult);
      setLastResult(localized);
      if (playAudioIfModalOpen || showModal) {
        speakWarning(localized, nextLang);
      }
    },
    [lastResult, primeAudioOnGesture, showModal, speakWarning]
  );

  const applyDemo = (scenario: DemoScenario) => {
    setActiveDemoId(scenario.id);
    setMode(scenario.mode);
    setPayeeUpi(scenario.payee_upi);
    setPayeeName(scenario.payee_name);
    setAmount(String(scenario.amount));
    setNote(scenario.note || '');
    setSharedMessage(scenario.shared_message || '');
    setCallState(scenario.call_state);
    setHourOfDay(scenario.hour_of_day);
    setScenarioLocalTime(scenario.local_time);
    setScenarioTtcMs(scenario.time_to_confirm_ms);
    setTypingSpeedMs(scenario.typing_speed_ms);
    setEndBanner(null);
    setLastResult(null);
  };

  const handleCheckPayment = async (e: React.FormEvent) => {
    e.preventDefault();
    primeAudioOnGesture();
    setIsChecking(true);
    setEndBanner(null);

    const numericAmount = Number(amount) || 0;
    try {
      const res = (await checkPayment(
        {
          mode,
          payee_upi: payeeUpi,
          payee_name: payeeName,
          amount: numericAmount,
          note,
          shared_message: sharedMessage || null,
          context: {
            call_state: consentDecision === 'declined' ? 'idle' : callState,
            timestamp: new Date().toISOString(),
            local_time: scenarioLocalTime,
            hour_of_day: hourOfDay,
            typing_speed_ms: typingSpeedMs,
            time_to_confirm_ms: scenarioTtcMs,
          },
        },
        lang
      )) as PaymentCheckResponse;

      setLastResult(res);
      setComplaintPrefill({
        transaction_id: res.transaction_id,
        payee_upi: payeeUpi,
        amount: numericAmount,
        category: res.scam_type,
      });

      if (res.decision === 'warn' || res.decision === 'block') {
        setShowModal(true);
        speakWarning(res, lang);
      } else {
        await recordPaymentAction(res.transaction_id, 'proceeded');
        setEndBanner({
          type: 'pass',
          text: `₹${numericAmount.toLocaleString('en-IN')} → ${payeeName || payeeUpi} (${res.risk_score}/100)`,
        });
      }

      const updatedMetrics = await getMetrics(metrics);
      setMetrics(updatedMetrics);
    } finally {
      setIsChecking(false);
    }
  };

  const handleCancelModal = async () => {
    setShowModal(false);
    stopAllAudio();
    if (lastResult) {
      await recordPaymentAction(lastResult.transaction_id, 'cancelled');
      setEndBanner({
        type: 'cancelled',
        text: `${t.modalCancel} (${lastResult.risk_score}/100) · ₹0.00 settled — money did not move, flagged to Admin Fraud Ops.`,
      });
      const updated = await getMetrics(metrics);
      setMetrics(updated);
    }
  };

  const handleProceedAnyway = async () => {
    setShowModal(false);
    stopAllAudio();
    if (lastResult) {
      await recordPaymentAction(lastResult.transaction_id, 'proceeded');
      const updated = await getMetrics(metrics);
      setMetrics(updated);
    }
    setEndBanner({
      type: 'pass',
      text: `₹${(Number(amount) || 0).toLocaleString('en-IN')} → ${payeeName || payeeUpi}`,
    });
  };

  const handleReportFraud = (prefill?: {
    transaction_id: string;
    payee_upi: string;
    amount: number;
    category?: string;
  }) => {
    setShowModal(false);
    stopAllAudio();
    if (prefill) {
      setComplaintPrefill(prefill);
    } else if (lastResult) {
      setComplaintPrefill({
        transaction_id: lastResult.transaction_id,
        payee_upi: payeeUpi,
        amount: Number(amount) || 0,
        category: lastResult.scam_type,
      });
    }
    setActiveTab('complaints');
  };

  const handleSubmitComplaint = async (payload: ComplaintRequest) => {
    const record = (await submitComplaint(payload, lang)) as ComplaintRecord;
    setComplaints((prev) => [record, ...prev.filter((c) => c.complaint_id !== record.complaint_id)]);
  };

  const handleRefreshMetrics = async () => {
    const updated = (await getMetrics(metrics)) as MetricsResponse;
    setMetrics(updated);
  };

  const handleFeedbackRow = async (row: DecisionLogItem, outcome: 'scam' | 'legit') => {
    const ok = await submitFeedback(row.transaction_id, outcome);
    if (ok) {
      const updated = await getMetrics(metrics);
      setMetrics(updated);
    }
  };

  const handleResetAll = () => {
    stopAllAudio();
    sessionStorage.removeItem('scamshield_dpdp_consent');
    setConsentDecision('pending');
    setEndBanner(null);
    setLastResult(null);
    const kirana = scenarios.find((s) => s.id === 'normal_kirana') || scenarios[3] || scenarios[0];
    if (kirana) applyDemo(kirana);
    void getMetrics(INITIAL_METRICS as MetricsResponse).then(setMetrics);
  };

  const activeSignals = lastResult?.localized_signals?.[lang] || lastResult?.signals || [];
  const activeReasons = lastResult?.localized_reasons?.[lang] || lastResult?.top_reasons || [];
  const activeWarningText = lastResult
    ? lastResult.decision === 'pass'
      ? t.safeMessage
      : lastResult.warning_text[lang] ||
        lastResult.warning_text.en ||
        lastResult.warning_text.hi ||
        lastResult.warning_text.mr ||
        t.safeMessage
    : '';

  return (
    <div className="desk-shell">
      {/* DPDP Act First-Launch Consent Modal */}
      {consentDecision === 'pending' && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="dpdp-title">
          <div className="modal-sheet" style={{ maxWidth: '460px' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '10px', marginBottom: '10px' }}>
              <Shield size={22} color="var(--color-paytm-navy)" />
              <h2 id="dpdp-title" style={{ fontSize: 'var(--text-xl)', color: 'var(--color-paytm-navy)' }}>
                {t.dpdpTitle}
              </h2>
            </div>
            <p style={{ fontSize: 'var(--text-sm)', color: 'var(--color-ink-2)', marginBottom: '12px' }}>
              {t.dpdpBody}
            </p>
            <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-muted)', marginBottom: '18px' }}>
              {t.dpdpNote}
            </p>
            <div className="modal-actions">
              <button type="button" className="btn btn--navy" onClick={() => handleConsent('allowed')}>
                {t.dpdpAllow}
              </button>
              <button type="button" className="btn btn--card" onClick={() => handleConsent('declined')}>
                {t.dpdpDecline}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Paytm.com Crisp White Sticky Topbar */}
      <header className="topbar">
        <div className="container topbar__inner">
          <a
            href="#top"
            className="brand"
            onClick={(e) => {
              e.preventDefault();
              setActiveTab('pay');
            }}
            aria-label="Paytm"
          >
            <span className="brand__wordmark">
              <span className="brand__pay">pay</span>
              <span className="brand__tm">tm</span>
            </span>
          </a>

          <nav className="nav-groove" aria-label="Primary workspace">
            {!session && (
              <button
                type="button"
                className="nav-groove__btn"
                aria-selected={activeTab === 'login'}
                onClick={() => setActiveTab('login')}
              >
                {tx.nav.customerLogin}
              </button>
            )}
            {session?.role === 'CUSTOMER' && (
              <button
                type="button"
                className="nav-groove__btn"
                aria-selected={activeTab === 'customer'}
                onClick={() => setActiveTab('customer')}
              >
                {tx.nav.customerDashboard}
              </button>
            )}
            <button
              type="button"
              className="nav-groove__btn"
              aria-selected={activeTab === 'pay'}
              onClick={() => setActiveTab('pay')}
            >
              {t.navPay}
            </button>
            <button
              type="button"
              className="nav-groove__btn"
              aria-selected={activeTab === 'complaints'}
              onClick={() => {
                setActiveTab('complaints');
                void listComplaints().then((items) => {
                  if (items.length > 0) setComplaints(items);
                });
              }}
            >
              {t.navComplaints}
            </button>
            <button
              type="button"
              className="nav-groove__btn"
              aria-selected={activeTab === 'metrics'}
              onClick={() => {
                setActiveTab('metrics');
                void handleRefreshMetrics();
              }}
            >
              {t.navMetrics}
            </button>
          </nav>

          <div className="mode-toggle">
            {session?.role === 'CUSTOMER' && (
              <span className="session-pill">
                {session.customer_name} · {session.masked_account}
              </span>
            )}
            <div className="lang-pills" role="group" aria-label="Warning language">
              {(['en', 'hi', 'mr'] as VoiceLang[]).map((code) => (
                <button
                  key={code}
                  type="button"
                  className="lang-btn"
                  aria-pressed={lang === code}
                  onClick={() => {
                    void handleLangChange(code, showModal);
                  }}
                >
                  {code === 'en' ? 'EN' : code === 'hi' ? 'हिंदी' : 'मराठी'}
                </button>
              ))}
            </div>
            {installPrompt && (
              <button
                type="button"
                className="mode-toggle__btn mode-toggle__btn--primary"
                onClick={handleInstallApp}
              >
                <Download size={14} />
                Install
              </button>
            )}
            {session && (
              <button
                type="button"
                className="mode-toggle__btn"
                onClick={handleSignOut}
                title="Sign out and switch portal"
              >
                <LogOut size={13} />
                {tx.nav.signOut}
              </button>
            )}
            <button
              type="button"
              className="mode-toggle__btn"
              onClick={handleResetAll}
              title="Reset consent and form for a fresh demo"
            >
              <RotateCcw size={13} />
              {t.reset}
            </button>
          </div>
        </div>
      </header>

      {activeTab === 'login' && (
        <LoginPortal
          onAuthenticated={handleAuthenticated}
          onOpenSimulator={() => setActiveTab('pay')}
        />
      )}

      {activeTab === 'pay' && (
        <>
          {/* Paytm-style Hero Banner */}
          <section className="paytm-hero" id="top">
            <div className="container paytm-hero__grid" style={{ gridTemplateColumns: 'minmax(0, 1fr)' }}>
              <div>
                <div className="paytm-hero__tag">
                  <ShieldCheck size={15} color="var(--color-paytm-cyan)" />
                  <span>{t.heroTag}</span>
                </div>
                <h1>{t.heroTitle}</h1>
                <p>{t.heroSub}</p>
                <div className="paytm-hero__actions">
                  <a href="#workbench" className="btn btn--navy" style={{ textDecoration: 'none' }}>
                    <ShieldCheck size={17} />
                    {t.heroCtaTest}
                  </a>
                  <button
                    type="button"
                    className="btn btn--card"
                    onClick={() => setActiveTab('complaints')}
                  >
                    <FileWarning size={17} />
                    {t.heroCtaReport}
                  </button>
                </div>
              </div>
            </div>
          </section>

          {/* Vibrant Paytm Sky Cyan Band: Demo Controller */}
          <section className="cyan-band">
            <div className="container">
              <div className="cyan-band__head">
                <h2 className="cyan-band__title">{t.demoTitle}</h2>
                <span className="cyan-band__sub">{t.demoSub}</span>
              </div>
              <div className="demo-grid">
                {scenarios.map((sc) => (
                  <button
                    key={sc.id}
                    type="button"
                    className="demo-chip"
                    data-active={activeDemoId === sc.id}
                    onClick={() => applyDemo(sc)}
                  >
                    <div className="demo-chip__icon">{getDemoIcon(sc.id)}</div>
                    <span className="demo-chip__title">
                      {t.scenarioLabels[sc.id] || sc.label}
                    </span>
                    <span className="demo-chip__meta">{sc.tag}</span>
                  </button>
                ))}
              </div>
            </div>
          </section>
        </>
      )}

      <main className="main-stage container" id="workbench">
        {activeTab === 'pay' && (
          <div className="workbench-grid">
            {/* Left: Paytm UPI Payment Card */}
            <section className="stock">
              <h2 className="section-title">{t.payCardTitle}</h2>
              <p className="section-sub">{t.payCardSub}</p>

              <div className="groove-tabs" role="group" aria-label="Payment flow">
                <button
                  type="button"
                  className="groove-tabs__btn"
                  aria-pressed={mode === 'send'}
                  onClick={() => setMode('send')}
                >
                  {t.sendMoney}
                </button>
                <button
                  type="button"
                  className="groove-tabs__btn"
                  aria-pressed={mode === 'collect'}
                  onClick={() => setMode('collect')}
                >
                  {t.collectRequest}
                </button>
              </div>

              <div className="payee-banner">
                <div className="payee-avatar">{getInitials(payeeName || payeeUpi)}</div>
                <div style={{ minWidth: 0 }}>
                  <div style={{ fontWeight: 700, color: 'var(--color-paytm-navy)', fontSize: 'var(--text-sm)' }}>
                    {payeeName || 'Unnamed payee'}
                  </div>
                  <div
                    style={{
                      fontFamily: 'var(--font-outlier)',
                      fontSize: 'var(--text-xs)',
                      color: 'var(--color-muted)',
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                    }}
                  >
                    {payeeUpi}
                  </div>
                </div>
              </div>

              <form className="form-grid" onSubmit={handleCheckPayment}>
                <div className="form-row-2">
                  <label className="field">
                    <span className="field__label">{t.amountLabel}</span>
                    <input
                      className="field__input field__input--amount"
                      type="number"
                      min={1}
                      value={amount}
                      onChange={(e) => {
                        trackKeystroke();
                        setAmount(e.target.value);
                      }}
                      required
                    />
                  </label>

                  <label className="field">
                    <span className="field__label">{t.callStateLabel}</span>
                    <select
                      className="field__select"
                      value={callState}
                      onChange={(e) => setCallState(e.target.value as CallState)}
                    >
                      <option value="idle">{t.callIdle}</option>
                      <option value="unknown_call">{t.callUnknown}</option>
                      <option value="screen_share">{t.callScreenShare}</option>
                    </select>
                  </label>
                </div>

                <div className="form-row-2">
                  <label className="field">
                    <span className="field__label">
                      {mode === 'collect' ? t.requesterUpiLabel : t.payeeUpiLabel}
                    </span>
                    <input
                      className="field__input field__input--mono"
                      value={payeeUpi}
                      onChange={(e) => {
                        trackKeystroke();
                        setPayeeUpi(e.target.value);
                      }}
                      required
                    />
                  </label>

                  <label className="field">
                    <span className="field__label">
                      {mode === 'collect' ? t.requesterNameLabel : t.payeeNameLabel}
                    </span>
                    <input
                      className="field__input"
                      value={payeeName}
                      onChange={(e) => {
                        trackKeystroke();
                        setPayeeName(e.target.value);
                      }}
                    />
                  </label>
                </div>

                <label className="field">
                  <span className="field__label">{t.noteLabel}</span>
                  <input
                    className="field__input"
                    placeholder={t.notePlaceholder}
                    value={note}
                    onChange={(e) => {
                      trackKeystroke();
                      setNote(e.target.value);
                    }}
                  />
                </label>

                <label className="field">
                  <span className="field__label">{t.sharedMsgLabel}</span>
                  <textarea
                    className="field__textarea"
                    style={{ minHeight: '64px' }}
                    placeholder={t.sharedMsgPlaceholder}
                    value={sharedMessage}
                    onChange={(e) => {
                      trackKeystroke();
                      setSharedMessage(e.target.value);
                    }}
                  />
                </label>

                <div className="context-bar" aria-label="Live context collector telemetry">
                  <div className="context-stat">
                    <span className="context-stat__label">{t.ctxCallState}</span>
                    <span className="context-stat__val">
                      {consentDecision === 'declined' ? 'disabled (opt-out)' : callState}
                    </span>
                  </div>
                  <div className="context-stat">
                    <span className="context-stat__label">{t.ctxLocalHour}</span>
                    <span className="context-stat__val">{hourOfDay}:00</span>
                  </div>
                  <div className="context-stat">
                    <span className="context-stat__label">{t.ctxCadence}</span>
                    <span className="context-stat__val">{typingSpeedMs} ms/key</span>
                  </div>
                </div>
                <div style={{ fontSize: '12px', color: 'var(--color-muted)' }}>
                  {t.ctxDisclaimer}
                </div>

                <button type="submit" className="btn btn--navy btn--full" disabled={isChecking}>
                  <ShieldCheck size={18} />
                  {isChecking
                    ? t.submitChecking
                    : mode === 'collect'
                    ? t.submitCollect
                    : t.submitSend}
                </button>
              </form>

              {endBanner && (
                <div
                  style={{
                    marginTop: 'var(--space-md)',
                    padding: 'var(--space-sm) var(--space-md)',
                    borderRadius: 'var(--radius-input)',
                    border: `1px solid ${
                      endBanner.type === 'pass' ? 'var(--color-success)' : 'var(--color-error)'
                    }`,
                    backgroundColor:
                      endBanner.type === 'pass'
                        ? 'color-mix(in srgb, var(--color-success) 8%, transparent)'
                        : 'color-mix(in srgb, var(--color-error) 8%, transparent)',
                    color: endBanner.type === 'pass' ? 'var(--color-success)' : 'var(--color-error)',
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: '8px',
                    flexWrap: 'wrap',
                    fontSize: 'var(--text-sm)',
                    fontWeight: 600,
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                    {endBanner.type === 'pass' ? <CheckCircle2 size={16} /> : <XCircle size={16} />}
                    <span>{endBanner.text}</span>
                  </div>
                  {endBanner.type === 'cancelled' && (
                    <button
                      type="button"
                      className="lang-btn"
                      onClick={() => handleReportFraud()}
                    >
                      {t.draftReportBtn}
                    </button>
                  )}
                </div>
              )}
            </section>

            {/* Right: Deep Navy Risk Score + Scam Type + Warning + Shapley Signals */}
            <section className="stock">
              <div className="score-header">
                <div>
                  <div style={{ fontSize: 'var(--text-xs)', opacity: 0.85, marginBottom: '4px' }}>
                    {lastResult
                      ? `${lastResult.scam_type}${lastResult.latency_ms !== undefined ? ` · ${lastResult.latency_ms}ms` : ''}`
                      : t.riskScoreHeading}
                  </div>
                  <div className="score-figure">
                    {lastResult ? lastResult.risk_score : '--'}
                  </div>
                </div>

                <div style={{ textAlign: 'right' }}>
                  {lastResult ? (
                    <span className={`score-band score-band--${lastResult.decision}`}>
                      {lastResult.decision === 'block' ? (
                        <ShieldAlert size={14} />
                      ) : (
                        <Activity size={14} />
                      )}
                      {lastResult.decision.toUpperCase()}
                    </span>
                  ) : (
                    <span className="score-band">READY</span>
                  )}
                  <div style={{ fontSize: 'var(--text-xs)', opacity: 0.82, marginTop: '6px' }}>
                    &gt;70 hard stop · 40–70 warn · &lt;40 pass
                  </div>
                </div>
              </div>

              {lastResult ? (
                <>
                  <div
                    style={{
                      padding: '10px 12px',
                      borderRadius: 'var(--radius-input)',
                      backgroundColor: 'var(--color-paytm-cyan-soft)',
                      color: 'var(--color-paytm-navy)',
                      fontSize: 'var(--text-xs)',
                      fontWeight: 600,
                      marginBottom: 'var(--space-sm)',
                    }}
                  >
                    {activeWarningText}
                  </div>

                  <div
                    style={{
                      fontSize: 'var(--text-xs)',
                      color: 'var(--color-ink-2)',
                      marginBottom: 'var(--space-md)',
                    }}
                  >
                    <strong style={{ color: 'var(--color-paytm-navy)' }}>{t.topReasons}</strong>{' '}
                    {activeReasons.join(' · ')}
                  </div>
                </>
              ) : (
                <div
                  style={{
                    padding: '12px',
                    borderRadius: 'var(--radius-input)',
                    backgroundColor: 'var(--color-paper)',
                    border: 'var(--rule-hair) dashed var(--color-rule-2)',
                    color: 'var(--color-muted)',
                    fontSize: 'var(--text-xs)',
                    marginBottom: 'var(--space-md)',
                  }}
                >
                  {t.promptCheck}
                </div>
              )}

              <div>
                <h3 className="section-title" style={{ fontSize: 'var(--text-md)' }}>
                  {t.signalsTitle}
                </h3>
                <p className="section-sub" style={{ marginBottom: 'var(--space-sm)' }}>
                  {t.signalsSub} ({lastResult?.source === 'mock' ? 'offline fallback' : 'Rust engine'})
                </p>

                {lastResult ? (
                  activeSignals.length > 0 ? (
                    <div className="signal-list">
                      {activeSignals.map((sig) => {
                        const pct = Math.min(100, Math.round((sig.score / 40) * 100));
                        return (
                          <div key={sig.key} className="signal-row">
                            <div style={{ minWidth: 0 }}>
                              <div className="signal-row__name">{sig.name}</div>
                              <div style={{ color: 'var(--color-muted)' }}>{sig.detail}</div>
                              <div className="signal-meter">
                                <div
                                  className={`signal-meter__fill ${
                                    sig.score >= 20 ? 'signal-meter__fill--high' : ''
                                  }`}
                                  style={{ width: `${Math.max(4, pct)}%` }}
                                />
                              </div>
                            </div>
                            <span className="signal-row__val">{sig.score}%</span>
                          </div>
                        );
                      })}
                    </div>
                  ) : (
                    <p style={{ fontSize: 'var(--text-sm)', color: 'var(--color-success)', fontWeight: 600 }}>
                      {t.noSignals}
                    </p>
                  )
                ) : (
                  <p style={{ fontSize: 'var(--text-sm)', color: 'var(--color-muted)' }}>
                    {t.signalsWait}
                  </p>
                )}
              </div>
            </section>
          </div>
        )}

        {activeTab === 'customer' && (
          session?.role === 'CUSTOMER' ? (
            <CustomerDashboard
              lang={lang}
              userId={session.user_id}
              customerName={session.customer_name}
              voiceAgentAvailable={voiceAgentAvailable}
              dpdpAllowed={consentDecision === 'allowed'}
              onToggleDpdp={(allowed) => handleConsent(allowed ? 'allowed' : 'declined')}
              onOpenComplaintForTxn={(txnId) =>
                handleReportFraud({
                  transaction_id: txnId,
                  payee_upi: '',
                  amount: 0,
                  category: 'OTHER',
                })
              }
            />
          ) : (
            <LoginPortal
              onAuthenticated={handleAuthenticated}
              onOpenSimulator={() => setActiveTab('pay')}
            />
          )
        )}

        {activeTab === 'complaints' && (
          <ComplaintTracker
            key={complaintPrefill?.transaction_id || 'default'}
            lang={lang}
            complaints={complaints}
            prefill={complaintPrefill}
            onSubmitComplaint={handleSubmitComplaint}
          />
        )}

        {activeTab === 'metrics' && (
          <MetricsDashboard
            lang={lang}
            metrics={metrics}
            onRefresh={handleRefreshMetrics}
            onReset={handleResetAll}
            onFeedbackRow={handleFeedbackRow}
            onReportRow={(row: DecisionLogItem) =>
              handleReportFraud({
                transaction_id: row.transaction_id,
                payee_upi: row.payee_upi,
                amount: row.amount,
                category: row.scam_type,
              })
            }
          />
        )}
      </main>

      {/* Mobile Bottom App Navigation Bar */}
      <nav className="mobile-bottom-nav" aria-label="Mobile navigation">
        {!session && (
          <button
            type="button"
            className="mobile-bottom-nav__btn"
            aria-selected={activeTab === 'login'}
            onClick={() => setActiveTab('login')}
          >
            <Shield size={20} />
            <span>Login</span>
          </button>
        )}
        {session?.role === 'CUSTOMER' && (
          <button
            type="button"
            className="mobile-bottom-nav__btn"
            aria-selected={activeTab === 'customer'}
            onClick={() => setActiveTab('customer')}
          >
            <Shield size={20} />
            <span>{tx.nav.customerShort}</span>
          </button>
        )}
        <button
          type="button"
          className="mobile-bottom-nav__btn"
          aria-selected={activeTab === 'pay'}
          onClick={() => setActiveTab('pay')}
        >
          <ShieldCheck size={20} />
          <span>{t.navPay}</span>
        </button>
        <button
          type="button"
          className="mobile-bottom-nav__btn"
          aria-selected={activeTab === 'complaints'}
          onClick={() => setActiveTab('complaints')}
        >
          <FileWarning size={20} />
          <span>{t.navComplaints}</span>
        </button>
        <button
          type="button"
          className="mobile-bottom-nav__btn"
          aria-selected={activeTab === 'metrics'}
          onClick={() => {
            setActiveTab('metrics');
            void handleRefreshMetrics();
          }}
        >
          <BarChart3 size={20} />
          <span>{t.navMetrics}</span>
        </button>
      </nav>

      <footer className="footer-mast">
        <div className="container footer-mast__inner">
          <span>Concept prototype, not affiliated with Paytm.</span>
          <span>Rust API: POST /api/v1/check-payment · POST /api/v1/complaints · GET /api/v1/metrics</span>
        </div>
      </footer>

      {voiceAgentAvailable && !showModal && consentDecision !== 'pending' && (
        <VoiceChatWidget
          lang={lang}
          consent={consentDecision === 'allowed'}
          onAllowConsent={() => handleConsent('allowed')}
          userId={session?.role === 'CUSTOMER' ? session.user_id : undefined}
          customerName={session?.role === 'CUSTOMER' ? session.customer_name : undefined}
        />
      )}

      {showModal && lastResult && (
        <ScamShieldModal
          key={lastResult.transaction_id}
          result={lastResult}
          voiceAgentAvailable={voiceAgentAvailable}
          payeeName={payeeName}
          payeeUpi={payeeUpi}
          amount={Number(amount) || 0}
          lang={lang}
          onLangChange={(nextLang) => {
            void handleLangChange(nextLang, true);
          }}
          isMuted={isMuted}
          audioStatus={audioStatus}
          onToggleMute={() => {
            const nextMuted = !isMuted;
            setIsMuted(nextMuted);
            if (nextMuted) stopAllAudio();
          }}
          onReplayVoice={(targetLang) => {
            primeAudioOnGesture();
            speakWarning(lastResult, targetLang);
          }}
          onCancel={handleCancelModal}
          onProceedAnyway={handleProceedAnyway}
          onReportFraud={() => handleReportFraud()}
        />
      )}
    </div>
  );
}

export default App;
