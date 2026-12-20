import { useEffect, useState } from 'react';
import { AlertTriangle, PhoneCall, RotateCcw, ShieldAlert, Volume2, VolumeX, X } from 'lucide-react';
import { UI_STRINGS } from '../lib/i18n';
import type { PaymentCheckResponse, VoiceLang } from '../types/scamshield';
import { VoiceAssistant } from './VoiceAssistant';

interface ScamShieldModalProps {
  result: PaymentCheckResponse;
  payeeName: string;
  payeeUpi: string;
  amount: number;
  lang: VoiceLang;
  onLangChange: (lang: VoiceLang) => void;
  isMuted: boolean;
  audioStatus: 'idle' | 'playing' | 'blocked';
  onToggleMute: () => void;
  onReplayVoice: (lang: VoiceLang) => void;
  onCancel: () => void;
  onProceedAnyway: () => void;
  onReportFraud: () => void;
  /** Show the live ElevenLabs voice assistant (backend reports it as configured). */
  voiceAgentAvailable?: boolean;
}

export function ScamShieldModal({
  result,
  payeeName,
  payeeUpi,
  amount,
  lang,
  onLangChange,
  isMuted,
  audioStatus,
  onToggleMute,
  onReplayVoice,
  onCancel,
  onProceedAnyway,
  onReportFraud,
  voiceAgentAvailable = false,
}: ScamShieldModalProps) {
  const t = UI_STRINGS[lang];
  const initialCooloff = result.cooloff_seconds ?? 0;
  const [secondsLeft, setSecondsLeft] = useState<number>(initialCooloff);
  const [familyNotified, setFamilyNotified] = useState(false);

  useEffect(() => {
    if (secondsLeft <= 0) return;
    const id = window.setInterval(() => {
      setSecondsLeft((prev) => (prev > 0 ? prev - 1 : 0));
    }, 1000);
    return () => window.clearInterval(id);
  }, [secondsLeft]);

  const handleCallFamily = () => {
    setFamilyNotified(true);
    const link = document.createElement('a');
    link.href = 'tel:';
    link.click();
  };

  const isBlock = result.decision === 'block';
  const warningTitle =
    result.warning_titles?.[lang] ||
    result.warning_title ||
    (isBlock ? t.modalPausedTitle : t.modalWarnTitle);
  const warningText =
    result.warning_text[lang] ||
    result.warning_text.en ||
    result.warning_text.hi ||
    result.warning_text.mr ||
    '';
  const reasonsList = result.localized_reasons?.[lang] || result.top_reasons;

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="scamshield-modal-title">
      <div className="modal-sheet">
        <div className="modal-head">
          <div>
            <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap', marginBottom: '6px' }}>
              {isBlock ? (
                <ShieldAlert size={20} color="var(--color-error)" />
              ) : (
                <AlertTriangle size={20} color="var(--color-warn)" />
              )}
              <span className={`score-band score-band--${result.decision}`}>
                {isBlock ? 'HARD STOP' : result.decision.toUpperCase()} · {result.risk_score}/100
              </span>
              <span style={{ fontSize: 'var(--text-xs)', fontWeight: 600, color: 'var(--color-paytm-navy)' }}>
                {result.scam_type}
              </span>
            </div>
            <h2 id="scamshield-modal-title" style={{ fontSize: 'var(--text-xl)', color: 'var(--color-paytm-navy)' }}>
              {warningTitle}
            </h2>
            <p style={{ fontSize: 'var(--text-sm)', color: 'var(--color-muted)', marginTop: '4px' }}>
              ₹{amount.toLocaleString('en-IN')} → {payeeName || payeeUpi} ({payeeUpi})
            </p>
            <div
              style={{
                marginTop: '6px',
                display: 'inline-flex',
                alignItems: 'center',
                gap: '6px',
                padding: '4px 10px',
                borderRadius: '6px',
                backgroundColor: 'rgba(220, 38, 38, 0.08)',
                color: 'var(--color-error)',
                fontSize: '12px',
                fontWeight: 700,
              }}
            >
              Settlement Held · ₹0.00 moved in account · Flagged to Admin Fraud Ops
            </div>
          </div>
          <button
            type="button"
            className="lang-btn"
            onClick={onCancel}
            aria-label="Close warning modal"
          >
            <X size={16} />
          </button>
        </div>

        <div className="modal-warning-box">
          <div className="lang-row">
            <div className="lang-pills" role="group" aria-label="Warning language">
              <button
                type="button"
                className="lang-btn"
                aria-pressed={lang === 'en'}
                onClick={() => onLangChange('en')}
              >
                English
              </button>
              <button
                type="button"
                className="lang-btn"
                aria-pressed={lang === 'hi'}
                onClick={() => onLangChange('hi')}
              >
                हिंदी
              </button>
              <button
                type="button"
                className="lang-btn"
                aria-pressed={lang === 'mr'}
                onClick={() => onLangChange('mr')}
              >
                मराठी
              </button>
            </div>

            <div style={{ display: 'inline-flex', gap: '6px' }}>
              <button
                type="button"
                className="lang-btn"
                onClick={() => onReplayVoice(lang)}
                style={{ display: 'inline-flex', alignItems: 'center', gap: '5px' }}
              >
                <RotateCcw size={13} />
                {t.modalReplay}
              </button>
              <button
                type="button"
                className="lang-btn"
                onClick={onToggleMute}
                aria-pressed={isMuted}
                style={{ display: 'inline-flex', alignItems: 'center', gap: '5px' }}
              >
                {isMuted ? <VolumeX size={13} /> : <Volume2 size={13} />}
                {isMuted ? t.modalMuted : t.modalMute}
              </button>
            </div>
          </div>

          {!isMuted && audioStatus === 'blocked' && (
            <button
              type="button"
              className="btn btn--ink"
              style={{ width: '100%', minHeight: '38px', marginBottom: '10px', fontSize: 'var(--text-xs)' }}
              onClick={() => onReplayVoice(lang)}
            >
              <Volume2 size={15} />
              {t.modalPlayNow}
            </button>
          )}

          {!isMuted && audioStatus === 'playing' && (
            <div
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: '6px',
                fontSize: 'var(--text-xs)',
                fontWeight: 600,
                color: 'var(--color-paytm-navy)',
                marginBottom: '8px',
              }}
            >
              <Volume2 size={14} />
              <span>{t.modalPlaying}</span>
            </div>
          )}

          <p style={{ fontSize: 'var(--text-md)', lineHeight: 1.5, color: 'var(--color-ink)', marginBottom: '10px' }}>
            {warningText}
          </p>

          <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-muted)' }}>
            <strong style={{ color: 'var(--color-paytm-navy)' }}>{t.topReasons}</strong>{' '}
            {reasonsList.join(' · ')}
          </div>
        </div>

        <div className="cooloff-box">
          <div>
            <div style={{ fontSize: 'var(--text-sm)', fontWeight: 600, color: 'var(--color-paytm-navy)' }}>
              {initialCooloff > 0 ? `${initialCooloff}-${t.modalCooloffTitle}` : t.modalNoCooloffTitle}
            </div>
            <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-muted)' }}>
              {secondsLeft > 0 ? t.modalCooloffWait : t.modalCooloffDone}
            </div>
          </div>
          <div className="cooloff-timer">{secondsLeft}s</div>
        </div>

        {voiceAgentAvailable && result.source === 'rust' && (
          <VoiceAssistant
            txnId={result.transaction_id}
            lang={lang}
            onCallStart={() => {
              // Stop the recorded warning so it does not talk over the live assistant.
              if (!isMuted) onToggleMute();
            }}
          />
        )}

        {familyNotified && (
          <div
            style={{
              marginBottom: 'var(--space-sm)',
              padding: '8px 12px',
              borderRadius: 'var(--radius-input)',
              backgroundColor: 'color-mix(in srgb, var(--color-success) 10%, transparent)',
              color: 'var(--color-success)',
              fontSize: 'var(--text-xs)',
              fontWeight: 600,
            }}
          >
            {t.modalFamilySent}
          </div>
        )}

        <div className="modal-actions">
          <button
            type="button"
            className={isBlock ? 'btn btn--navy' : 'btn btn--card'}
            onClick={onCancel}
          >
            {t.modalCancel}
          </button>
          <button type="button" className="btn btn--card" onClick={handleCallFamily}>
            <PhoneCall size={15} />
            {t.modalCallFamily}
          </button>
          <button
            type="button"
            className="btn btn--card"
            disabled={secondsLeft > 0}
            onClick={onProceedAnyway}
          >
            {secondsLeft > 0 ? `${t.modalProceed} (${secondsLeft}s)` : t.modalProceed}
          </button>
          <button type="button" className="btn btn--danger" onClick={onReportFraud}>
            {t.modalReport}
          </button>
        </div>
      </div>
    </div>
  );
}
