import { useEffect, useRef, useState } from 'react';
import { Headphones, Mic, MicOff, PhoneOff } from 'lucide-react';
import type { DisconnectionDetails } from '@elevenlabs/client';
import { startCustomerVoiceSession, startVoiceAgentSession } from '../lib/api.js';
import type { VoiceAgentSession, VoiceFailover } from '../lib/api.js';
import type { VoiceLang } from '../types/scamshield';

/**
 * "Talk to ScamShield": a live ElevenLabs voice agent.
 *
 * - With `txnId` it is about a paused payment (the agent knows why it was flagged).
 * - Without it, it is the customer dashboard's general scam-safety assistant.
 *
 * The team uses several free ElevenLabs accounts, each with a copy of the same agent.
 * If a live call drops (for example the account ran out of quota), this component asks
 * the backend for a session on another account and passes the conversation so far, so
 * the backup agent carries on as the same assistant. The SDK is loaded on demand.
 */

type Phase = 'idle' | 'connecting' | 'live' | 'switching' | 'ended' | 'error';
type Line = { id: number; who: 'agent' | 'user'; text: string };

/** How many times one call may move to another account before giving up. */
const MAX_SWITCHES = 3;

// Minimal shape of the SDK conversation object we use.
interface LiveConversation {
  endSession: () => Promise<void>;
  setMicMuted?: (muted: boolean) => void;
}

/** Thrown when a token was minted but the call itself could not start. */
class CallStartError extends Error {
  account: number;
  constructor(account: number, detail: string) {
    super(detail);
    this.account = account;
  }
}

const LIVEKIT_BY_LOCATION: Record<string, { origin: string; livekitUrl: string }> = {
  'eu-residency': {
    origin: 'wss://api.eu.residency.elevenlabs.io',
    livekitUrl: 'wss://livekit.rtc.eu.residency.elevenlabs.io',
  },
  'in-residency': {
    origin: 'wss://api.in.residency.elevenlabs.io',
    livekitUrl: 'wss://livekit.rtc.in.residency.elevenlabs.io',
  },
};

interface Strings {
  title: string;
  sub: string;
  start: string;
  connecting: string;
  switching: string;
  listening: string;
  speaking: string;
  end: string;
  mute: string;
  unmute: string;
  ended: string;
  privacy: string;
  you: string;
  agent: string;
  errMic: string;
  errConsent: string;
  errConfig: string;
  errGeneric: string;
}

const STRINGS: Record<VoiceLang, Strings> = {
  en: {
    title: 'Not sure? Talk to ScamShield',
    sub: 'A voice assistant that knows why this payment was paused. Ask it anything.',
    start: 'Talk to ScamShield',
    connecting: 'Connecting…',
    switching: 'The line dropped. Reconnecting you to a backup assistant…',
    listening: 'Listening… speak now',
    speaking: 'ScamShield is speaking',
    end: 'End call',
    mute: 'Mute mic',
    unmute: 'Unmute mic',
    ended: 'Call ended. Your payment is still on hold.',
    privacy: 'Your voice is processed by ElevenLabs. Never say your PIN or OTP.',
    you: 'You',
    agent: 'ScamShield',
    errMic: 'Microphone access is needed to talk. Allow it in your browser and try again.',
    errConsent: 'You chose not to allow AI processing, so the voice assistant is off.',
    errConfig: 'Voice assistant is not set up on this server yet.',
    errGeneric: 'Could not connect the voice assistant. Please try again.',
  },
  hi: {
    title: 'पक्का नहीं? स्कैमशील्ड से बात करें',
    sub: 'एक वॉइस सहायक जो जानता है कि यह भुगतान क्यों रोका गया। कुछ भी पूछें।',
    start: 'स्कैमशील्ड से बात करें',
    connecting: 'जुड़ रहा है…',
    switching: 'लाइन कट गई। आपको बैकअप सहायक से जोड़ रहे हैं…',
    listening: 'सुन रहा है… अब बोलिए',
    speaking: 'स्कैमशील्ड बोल रहा है',
    end: 'कॉल खत्म करें',
    mute: 'माइक बंद',
    unmute: 'माइक चालू',
    ended: 'कॉल खत्म। आपका भुगतान अभी भी रुका हुआ है।',
    privacy: 'आपकी आवाज़ ElevenLabs प्रोसेस करता है। अपना PIN या OTP कभी न बोलें।',
    you: 'आप',
    agent: 'स्कैमशील्ड',
    errMic: 'बात करने के लिए माइक की अनुमति चाहिए। ब्राउज़र में अनुमति दें और फिर कोशिश करें।',
    errConsent: 'आपने AI प्रोसेसिंग की अनुमति नहीं दी, इसलिए वॉइस सहायक बंद है।',
    errConfig: 'इस सर्वर पर वॉइस सहायक अभी सेट नहीं है।',
    errGeneric: 'वॉइस सहायक से नहीं जुड़ पाए। फिर कोशिश करें।',
  },
  mr: {
    title: 'खात्री नाही? स्कॅमशील्डशी बोला',
    sub: 'हे पेमेंट का थांबवले हे माहीत असलेला व्हॉइस सहाय्यक. काहीही विचारा.',
    start: 'स्कॅमशील्डशी बोला',
    connecting: 'जोडत आहे…',
    switching: 'लाइन तुटली. तुम्हाला बॅकअप सहाय्यकाशी जोडत आहोत…',
    listening: 'ऐकत आहे… आता बोला',
    speaking: 'स्कॅमशील्ड बोलत आहे',
    end: 'कॉल संपवा',
    mute: 'माइक बंद',
    unmute: 'माइक सुरू',
    ended: 'कॉल संपला. तुमचे पेमेंट अजूनही थांबवलेले आहे.',
    privacy: 'तुमचा आवाज ElevenLabs प्रोसेस करते. तुमचा PIN किंवा OTP कधीही सांगू नका.',
    you: 'तुम्ही',
    agent: 'स्कॅमशील्ड',
    errMic: 'बोलण्यासाठी माइकची परवानगी हवी. ब्राउझरमध्ये परवानगी द्या आणि पुन्हा प्रयत्न करा.',
    errConsent: 'तुम्ही AI प्रोसेसिंगला परवानगी दिली नाही, म्हणून व्हॉइस सहाय्यक बंद आहे.',
    errConfig: 'या सर्व्हरवर व्हॉइस सहाय्यक अजून सेट केलेला नाही.',
    errGeneric: 'व्हॉइस सहाय्यकाशी जोडता आले नाही. पुन्हा प्रयत्न करा.',
  },
};

/** Wording that differs when the call starts from the customer dashboard. */
const DASHBOARD_STRINGS: Record<VoiceLang, Pick<Strings, 'title' | 'sub' | 'ended'>> = {
  en: {
    title: 'Talk to ScamShield',
    sub: 'Got a suspicious call, SMS or payment request? Talk it through with our voice safety assistant.',
    ended: 'Call ended.',
  },
  hi: {
    title: 'स्कैमशील्ड से बात करें',
    sub: 'कोई संदिग्ध कॉल, SMS या भुगतान अनुरोध मिला? हमारे वॉइस सुरक्षा सहायक से बात करें।',
    ended: 'कॉल खत्म।',
  },
  mr: {
    title: 'स्कॅमशील्डशी बोला',
    sub: 'संशयास्पद कॉल, SMS किंवा पेमेंट विनंती आली? आमच्या व्हॉइस सुरक्षा सहाय्यकाशी बोला.',
    ended: 'कॉल संपला.',
  },
};

const QUOTA_WORDS = /quota|limit|credit|exceed|insufficient/i;

interface VoiceAssistantProps {
  /** A paused payment. Leave out for the customer dashboard. */
  txnId?: string;
  /** Customer dashboard only; defaults to the demo customer on the backend. */
  userId?: string;
  /** Customer dashboard only: the user's AI-processing consent and display name. */
  consent?: boolean;
  customerName?: string;
  lang: VoiceLang;
  /** Called when the live call starts, so the page can stop its own warning audio. */
  onCallStart?: () => void;
  /** Start the call immediately on mount (floating Voice chat button). */
  autoStart?: boolean;
}

export function VoiceAssistant({
  txnId,
  userId,
  consent,
  customerName,
  lang,
  onCallStart,
  autoStart = false,
}: VoiceAssistantProps) {
  const t: Strings = txnId ? STRINGS[lang] : { ...STRINGS[lang], ...DASHBOARD_STRINGS[lang] };
  const [phase, setPhase] = useState<Phase>('idle');
  const [agentSpeaking, setAgentSpeaking] = useState(false);
  const [micMuted, setMicMuted] = useState(false);
  const [error, setError] = useState('');
  const [lines, setLines] = useState<Line[]>([]);

  const convRef = useRef<LiveConversation | null>(null);
  const lineId = useRef(0);
  /** Account the current call runs on (from the backend). */
  const accountRef = useRef<number | null>(null);
  /** Whole conversation so far, handed to a backup agent after a drop. */
  const transcriptRef = useRef<{ role: 'agent' | 'user'; text: string }[]>([]);
  const endedByUserRef = useRef(false);
  const switchesRef = useRef(0);
  const lastErrorRef = useRef('');
  const micMutedRef = useRef(false);
  // Latest strings/lang for callbacks created during an older render.
  const langRef = useRef(lang);
  useEffect(() => {
    langRef.current = lang;
  }, [lang]);

  // Always hang up when the component goes away.
  useEffect(() => {
    return () => {
      endedByUserRef.current = true;
      void convRef.current?.endSession().catch(() => {});
      convRef.current = null;
    };
  }, []);

  const requestSession = (failover?: VoiceFailover): Promise<VoiceAgentSession> =>
    txnId
      ? startVoiceAgentSession(txnId, langRef.current, failover)
      : startCustomerVoiceSession(langRef.current, failover, userId, { consent, customerName });

  const showError = (err: unknown) => {
    const code = (err as { code?: string })?.code;
    const s = STRINGS[langRef.current];
    setPhase('error');
    setError(
      code === 'CONSENT_REQUIRED'
        ? s.errConsent
        : code === 'VOICE_AGENT_NOT_CONFIGURED' || code === 'OFFLINE'
        ? s.errConfig
        : s.errGeneric
    );
  };

  /** Moves the call to another account, carrying the transcript. */
  const failover = async (reason: string): Promise<void> => {
    const failed = accountRef.current;
    if (endedByUserRef.current) return;
    if (failed === null || switchesRef.current >= MAX_SWITCHES) {
      showError(null);
      return;
    }
    switchesRef.current += 1;
    setPhase('switching');
    try {
      await connect({
        failedAccount: failed,
        failure: reason || lastErrorRef.current || 'connection lost',
        history: transcriptRef.current,
      });
    } catch (err) {
      if (err instanceof CallStartError) {
        await failover(err.message);
      } else {
        showError(err);
      }
    }
  };

  const handleDisconnect = (details: DisconnectionDetails) => {
    convRef.current = null;
    setAgentSpeaking(false);
    if (endedByUserRef.current || details.reason === 'user') {
      setPhase('ended');
      return;
    }
    const text =
      details.reason === 'error' ? details.message : details.closeReason || lastErrorRef.current || '';
    // An error, or the agent side closing because the account ran out: switch accounts.
    if (details.reason === 'error' || QUOTA_WORDS.test(text)) {
      void failover(text);
    } else {
      setPhase('ended');
    }
  };

  const connect = async (fo?: VoiceFailover): Promise<void> => {
    const session = await requestSession(fo);
    accountRef.current = session.account;
    lastErrorRef.current = '';
    const { Conversation } = await import('@elevenlabs/client');
    const residency = LIVEKIT_BY_LOCATION[session.server_location] ?? {};
    const agentOverrides: { language: VoiceLang; firstMessage?: string } = { language: session.language };
    if (session.override_first_message) agentOverrides.firstMessage = session.first_message;
    let conv: LiveConversation;
    try {
      conv = (await Conversation.startSession({
        conversationToken: session.conversation_token,
        connectionType: 'webrtc',
        ...residency,
        dynamicVariables: session.dynamic_variables,
        overrides: { agent: agentOverrides },
        onConnect: () => setPhase('live'),
        onDisconnect: handleDisconnect,
        onError: (message: string) => {
          lastErrorRef.current = message;
          console.warn('[ScamShield voice]', message);
        },
        onModeChange: ({ mode }: { mode: 'speaking' | 'listening' }) => setAgentSpeaking(mode === 'speaking'),
        onMessage: (msg: { message: string; role?: 'user' | 'agent'; source?: 'user' | 'ai' }) => {
          const who: Line['who'] = msg.role === 'user' || msg.source === 'user' ? 'user' : 'agent';
          const text = (msg.message || '').trim();
          if (!text) return;
          transcriptRef.current = [...transcriptRef.current, { role: who, text }].slice(-40);
          lineId.current += 1;
          const id = lineId.current;
          setLines((prev) => [...prev, { id, who, text }].slice(-6));
        },
      })) as unknown as LiveConversation;
    } catch (err) {
      throw new CallStartError(session.account, String((err as Error)?.message || err || lastErrorRef.current));
    }
    if (endedByUserRef.current) {
      void conv.endSession().catch(() => {});
      return;
    }
    convRef.current = conv;
    if (micMutedRef.current) conv.setMicMuted?.(true);
    setPhase('live');
  };

  const start = async () => {
    setError('');
    setLines([]);
    transcriptRef.current = [];
    switchesRef.current = 0;
    accountRef.current = null;
    endedByUserRef.current = false;
    setPhase('connecting');
    try {
      // Ask for the mic first so a refusal gives a clear message.
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      stream.getTracks().forEach((track) => track.stop());
    } catch {
      setPhase('error');
      setError(t.errMic);
      return;
    }

    onCallStart?.();
    try {
      await connect();
    } catch (err) {
      if (err instanceof CallStartError) {
        await failover(err.message);
      } else {
        showError(err);
      }
    }
  };

  const end = async () => {
    endedByUserRef.current = true;
    const conv = convRef.current;
    convRef.current = null;
    await conv?.endSession().catch(() => {});
    setAgentSpeaking(false);
    setPhase('ended');
  };

  const toggleMic = () => {
    const next = !micMuted;
    micMutedRef.current = next;
    convRef.current?.setMicMuted?.(next);
    setMicMuted(next);
  };

  // Floating "Voice chat" button: the call starts as soon as the panel opens.
  const autoStarted = useRef(false);
  useEffect(() => {
    if (autoStart && !autoStarted.current) {
      autoStarted.current = true;
      void start();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [autoStart]);

  const live = phase === 'live';

  return (
    <section className="voice-assist" aria-label={t.title}>
      <div className="voice-assist__head">
        <Headphones size={18} aria-hidden="true" />
        <div>
          <div className="voice-assist__title">{t.title}</div>
          <div className="voice-assist__sub">{t.sub}</div>
        </div>
      </div>

      {(phase === 'idle' || phase === 'ended' || phase === 'error') && (
        <button type="button" className="btn btn--navy voice-assist__start" onClick={start}>
          <Mic size={16} />
          {t.start}
        </button>
      )}

      {(phase === 'connecting' || phase === 'switching') && (
        <div className="voice-assist__status" role="status">
          <span className="voice-assist__dot" />
          {phase === 'switching' ? t.switching : t.connecting}
        </div>
      )}

      {live && (
        <>
          <div className="voice-assist__status" role="status" aria-live="polite">
            <span className={`voice-assist__dot ${agentSpeaking ? 'is-speaking' : 'is-listening'}`} />
            {agentSpeaking ? t.speaking : t.listening}
          </div>
          <div className="voice-assist__controls">
            <button type="button" className="btn btn--card" onClick={toggleMic} aria-pressed={micMuted}>
              {micMuted ? <MicOff size={15} /> : <Mic size={15} />}
              {micMuted ? t.unmute : t.mute}
            </button>
            <button type="button" className="btn btn--danger" onClick={end}>
              <PhoneOff size={15} />
              {t.end}
            </button>
          </div>
        </>
      )}

      {lines.length > 0 && (
        <ol className="voice-assist__transcript" aria-live="polite">
          {lines.map((l) => (
            <li key={l.id} className={`voice-assist__line voice-assist__line--${l.who}`}>
              <strong>{l.who === 'agent' ? t.agent : t.you}:</strong> {l.text}
            </li>
          ))}
        </ol>
      )}

      {phase === 'ended' && <p className="voice-assist__note">{t.ended}</p>}
      {phase === 'error' && error && (
        <p className="voice-assist__error" role="alert">
          {error}
        </p>
      )}
      <p className="voice-assist__privacy">{t.privacy}</p>
    </section>
  );
}
