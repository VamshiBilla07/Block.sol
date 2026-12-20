import { useState } from 'react';
import { X } from 'lucide-react';
import type { VoiceLang } from '../types/scamshield';
import { VoiceAssistant } from './VoiceAssistant';

/**
 * Floating "Voice chat" pill (bottom of the screen, on every page). Tapping it opens a
 * small panel and starts a call with the ScamShield voice agent right away. It reuses
 * VoiceAssistant, so ElevenLabs account failover, consent and server-side keys all
 * still apply. Closing the panel hangs up.
 */

const LABELS: Record<VoiceLang, { pill: string; close: string; consent: string; allow: string }> = {
  en: {
    pill: 'Voice chat',
    close: 'Close voice chat',
    consent: 'Voice chat sends your voice to ElevenLabs, so it needs AI processing consent.',
    allow: 'Allow AI processing',
  },
  hi: {
    pill: 'वॉइस चैट',
    close: 'वॉइस चैट बंद करें',
    consent: 'वॉइस चैट आपकी आवाज़ ElevenLabs को भेजता है, इसलिए AI प्रोसेसिंग की अनुमति चाहिए।',
    allow: 'AI प्रोसेसिंग की अनुमति दें',
  },
  mr: {
    pill: 'व्हॉइस चॅट',
    close: 'व्हॉइस चॅट बंद करा',
    consent: 'व्हॉइस चॅट तुमचा आवाज ElevenLabs ला पाठवते, म्हणून AI प्रोसेसिंगची परवानगी हवी.',
    allow: 'AI प्रोसेसिंगला परवानगी द्या',
  },
};

interface VoiceChatWidgetProps {
  lang: VoiceLang;
  consent: boolean;
  onAllowConsent: () => void;
  userId?: string;
  customerName?: string;
}

export function VoiceChatWidget({ lang, consent, onAllowConsent, userId, customerName }: VoiceChatWidgetProps) {
  const [open, setOpen] = useState(false);
  const l = LABELS[lang];

  return (
    <div className="vchat">
      {open && (
        <div className="vchat__panel" role="dialog" aria-label={l.pill}>
          <button type="button" className="vchat__close" aria-label={l.close} onClick={() => setOpen(false)}>
            <X size={16} />
          </button>
          {consent ? (
            <VoiceAssistant
              lang={lang}
              userId={userId}
              consent={consent}
              customerName={customerName}
              autoStart
            />
          ) : (
            <div className="vchat__consent">
              <p>{l.consent}</p>
              <button type="button" className="btn btn--navy" onClick={onAllowConsent}>
                {l.allow}
              </button>
            </div>
          )}
        </div>
      )}
      <button
        type="button"
        className={`vchat__pill ${open ? 'is-open' : ''}`}
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        <span className="vchat__orb" aria-hidden="true" />
        <span className="vchat__label">{open ? l.close : l.pill}</span>
      </button>
    </div>
  );
}
