import type { VoiceLang } from '../types/scamshield';

export interface UiStrings {
  navPay: string;
  navComplaints: string;
  navMetrics: string;
  reset: string;
  heroTag: string;
  heroTitle: string;
  heroSub: string;
  heroCtaTest: string;
  heroCtaReport: string;
  stat1Title: string;
  stat1Sub: string;
  stat2Title: string;
  stat2Sub: string;
  stat3Title: string;
  stat3Sub: string;
  stat4Title: string;
  stat4Sub: string;
  demoTitle: string;
  demoSub: string;
  payCardTitle: string;
  payCardSub: string;
  sendMoney: string;
  collectRequest: string;
  amountLabel: string;
  callStateLabel: string;
  callIdle: string;
  callUnknown: string;
  callScreenShare: string;
  payeeUpiLabel: string;
  requesterUpiLabel: string;
  payeeNameLabel: string;
  requesterNameLabel: string;
  noteLabel: string;
  notePlaceholder: string;
  sharedMsgLabel: string;
  sharedMsgPlaceholder: string;
  ctxCallState: string;
  ctxLocalHour: string;
  ctxCadence: string;
  ctxDisclaimer: string;
  submitChecking: string;
  submitCollect: string;
  submitSend: string;
  draftReportBtn: string;
  riskScoreHeading: string;
  safeMessage: string;
  topReasons: string;
  promptCheck: string;
  signalsTitle: string;
  signalsSub: string;
  noSignals: string;
  signalsWait: string;
  modalPausedTitle: string;
  modalWarnTitle: string;
  modalReplay: string;
  modalMute: string;
  modalMuted: string;
  modalPlayNow: string;
  modalPlaying: string;
  modalCooloffTitle: string;
  modalNoCooloffTitle: string;
  modalCooloffWait: string;
  modalCooloffDone: string;
  modalFamilySent: string;
  modalCancel: string;
  modalCallFamily: string;
  modalProceed: string;
  modalReport: string;
  dpdpTitle: string;
  dpdpBody: string;
  dpdpNote: string;
  dpdpAllow: string;
  dpdpDecline: string;
  scenarioLabels: Record<string, string>;
}

export const UI_STRINGS: Record<VoiceLang, UiStrings> = {
  en: {
    navPay: 'Pay & Protect',
    navComplaints: '1930 Tracker',
    navMetrics: 'Live Metrics',
    reset: 'Reset',
    heroTag: 'Real-time UPI Fraud Shield · Rust ML + LLM Engine',
    heroTitle: 'Stop UPI scams before money leaves your account.',
    heroSub:
      'Detects active scam calls, collect traps, and mule VPAs in milliseconds—then pauses risky transfers with a 30s cool-off timer and Hindi or Marathi voice warnings.',
    heroCtaTest: 'Test a payment',
    heroCtaReport: 'Draft 1930 report',
    stat1Title: 'Rust ML',
    stat1Sub: 'GBDT + exact Shapley attribution',
    stat2Title: '>70 Hard stop',
    stat2Sub: '40–70 Warn · <40 Pass',
    stat3Title: 'HI / MR',
    stat3Sub: 'Local-language voice alerts',
    stat4Title: '1930',
    stat4Sub: 'Cybercrime evidence draft',
    demoTitle: 'Try Live Scam Scenarios',
    demoSub: 'Select a scenario below, then tap Check & Pay',
    payCardTitle: 'UPI Payment Check',
    payCardSub: 'Send or approve a collect request with live device context.',
    sendMoney: 'Send money',
    collectRequest: 'Collect request',
    amountLabel: 'Amount (₹)',
    callStateLabel: 'Call state (Context collector)',
    callIdle: 'Idle (no active call)',
    callUnknown: 'On unknown voice call',
    callScreenShare: 'Screen share active',
    payeeUpiLabel: 'Payee UPI ID',
    requesterUpiLabel: 'Requester UPI ID',
    payeeNameLabel: 'Payee name',
    requesterNameLabel: 'Requester name',
    noteLabel: 'Payment note',
    notePlaceholder: 'Optional UPI note',
    sharedMsgLabel: 'Shared SMS / WhatsApp message (optional)',
    sharedMsgPlaceholder: 'Paste any suspicious message the caller sent you...',
    ctxCallState: 'Call state',
    ctxLocalHour: 'Local hour',
    ctxCadence: 'Keystroke cadence',
    ctxDisclaimer: 'Simulated signal. Production uses opt-in OS signals.',
    submitChecking: 'Scoring ML + LLM...',
    submitCollect: 'Check & approve collect',
    submitSend: 'Check & pay securely',
    draftReportBtn: 'Draft 1930 report',
    riskScoreHeading: 'Risk score (0–100)',
    safeMessage: 'Payment verified safe. Low risk across all signals.',
    topReasons: 'Top reasons:',
    promptCheck: 'Tap Check & pay securely to run the Rust GBDT + Shapley + LLM risk check.',
    signalsTitle: 'Risk attribution signals',
    signalsSub: 'Exact Shapley & guardrail weights',
    noSignals: 'No suspicious risk signals triggered.',
    signalsWait: 'Signals will appear after running a payment check.',
    modalPausedTitle: 'Payment paused by ScamShield',
    modalWarnTitle: 'Verify before you pay',
    modalReplay: 'Replay',
    modalMute: 'Mute',
    modalMuted: 'Muted',
    modalPlayNow: 'Tap to hear voice alert',
    modalPlaying: 'Playing voice alert...',
    modalCooloffTitle: 'second cool-off timer',
    modalNoCooloffTitle: 'Caution check (no forced wait)',
    modalCooloffWait: 'Take a breath. Hang up any unknown call before continuing.',
    modalCooloffDone: 'Verify independently before deciding.',
    modalFamilySent: 'Message sent to family (simulated) — emergency contact notified.',
    modalCancel: 'Cancel & stay safe',
    modalCallFamily: 'Call family',
    modalProceed: 'Proceed anyway',
    modalReport: 'Report this fraud',
    dpdpTitle: "Allow ScamShield's AI safety checks?",
    dpdpBody:
      'To stop scams, ScamShield checks your call state, time of day, confirmation speed and any SMS/WhatsApp message you share before you pay.',
    dpdpNote:
      "DPDP Act notice: If you allow, message text is checked by AI providers (LLM and ElevenLabs voice) that may process it outside India, and kept up to 180 days as fraud evidence. It is never sold. If you don't, checks run only on our server and the voice assistant is off. You can withdraw consent any time.",
    dpdpAllow: 'Allow',
    dpdpDecline: 'Not now',
    scenarioLabels: {
      collect_kyc: 'KYC Refund Collect',
      fake_customer_care: 'Fake Customer Care',
      digital_arrest: 'Digital Arrest Call',
      normal_kirana: 'Local Kirana Store',
    },
  },
  hi: {
    navPay: 'भुगतान और सुरक्षा',
    navComplaints: '1930 शिकायत',
    navMetrics: 'लाइव मेट्रिक्स',
    reset: 'रीसेट',
    heroTag: 'रियल-टाइम UPI फ्रॉड शील्ड · Rust ML + LLM इंजन',
    heroTitle: 'खाते से पैसे निकलने से पहले UPI ठगी रोकें।',
    heroSub:
      'संदिग्ध फ़ोन कॉल, कलेक्ट रिक्वेस्ट जाल और म्यूल UPI ID को तुरंत पहचानता है—फिर 30 सेकंड का कूल-ऑफ़ टाइमर और हिंदी या मराठी आवाज़ में चेतावनी देता है।',
    heroCtaTest: 'भुगतान जाँचें',
    heroCtaReport: '1930 रिपोर्ट ड्राफ़्ट करें',
    stat1Title: 'Rust ML',
    stat1Sub: 'GBDT + सटीक Shapley संकेत',
    stat2Title: '>70 हार्ड स्टॉप',
    stat2Sub: '40–70 चेतावनी · <40 सुरक्षित',
    stat3Title: 'हिंदी / मराठी',
    stat3Sub: 'स्थानीय भाषा में वॉइस अलर्ट',
    stat4Title: '1930',
    stat4Sub: 'साइबर अपराध शिकायत ड्राफ़्ट',
    demoTitle: 'लाइव ठगी परिदृश्य आज़माएँ',
    demoSub: 'नीचे कोई परिदृश्य चुनें, फिर भुगतान जाँचें दबाएँ',
    payCardTitle: 'UPI भुगतान जाँच',
    payCardSub: 'लाइव कॉल और संदर्भ के साथ पैसा भेजें या कलेक्ट रिक्वेस्ट जाँचें।',
    sendMoney: 'पैसे भेजें',
    collectRequest: 'कलेक्ट रिक्वेस्ट',
    amountLabel: 'राशि (₹)',
    callStateLabel: 'कॉल स्थिति (कॉन्टेक्स्ट कलेक्टर)',
    callIdle: 'सामान्य (कोई कॉल नहीं)',
    callUnknown: 'अनजान वॉइस कॉल पर',
    callScreenShare: 'स्क्रीन शेयर चालू है',
    payeeUpiLabel: 'पाने वाले की UPI ID',
    requesterUpiLabel: 'रिक्वेस्ट करने वाले की UPI ID',
    payeeNameLabel: 'पाने वाले का नाम',
    requesterNameLabel: 'रिक्वेस्ट करने वाले का नाम',
    noteLabel: 'भुगतान नोट',
    notePlaceholder: 'वैकल्पिक UPI नोट',
    sharedMsgLabel: 'साझा किया गया SMS / WhatsApp संदेश (वैकल्पिक)',
    sharedMsgPlaceholder: 'कॉलर द्वारा भेजा गया कोई संदिग्ध संदेश यहाँ पेस्ट करें...',
    ctxCallState: 'कॉल स्थिति',
    ctxLocalHour: 'स्थानीय समय',
    ctxCadence: 'टाइपिंग गति',
    ctxDisclaimer: 'सिम्युलेटेड संकेत। प्रोडक्शन में सहमति से OS संकेत उपयोग होते हैं।',
    submitChecking: 'ML + LLM से जाँच हो रही है...',
    submitCollect: 'कलेक्ट जाँचें और आगे बढ़ें',
    submitSend: 'सुरक्षित रूप से जाँचें और भेजें',
    draftReportBtn: '1930 रिपोर्ट ड्राफ़्ट करें',
    riskScoreHeading: 'जोखिम स्कोर (0–100)',
    safeMessage: 'यह भुगतान सुरक्षित है। सभी सुरक्षा संकेतों में जोखिम कम है।',
    topReasons: 'मुख्य कारण:',
    promptCheck: 'Rust GBDT + Shapley + LLM जाँच चलाने के लिए "सुरक्षित रूप से जाँचें और भेजें" दबाएँ।',
    signalsTitle: 'जोखिम के मुख्य संकेत',
    signalsSub: 'सटीक Shapley और नियम भार',
    noSignals: 'कोई संदिग्ध जोखिम संकेत नहीं मिला।',
    signalsWait: 'भुगतान जाँचने के बाद संकेत यहाँ दिखेंगे।',
    modalPausedTitle: 'ScamShield ने भुगतान रोका',
    modalWarnTitle: 'पैसे भेजने से पहले जाँच लें',
    modalReplay: 'फिर सुनें',
    modalMute: 'म्यूट करें',
    modalMuted: 'म्यूट है',
    modalPlayNow: 'वॉइस चेतावनी सुनने के लिए टैप करें',
    modalPlaying: 'वॉइस चेतावनी चल रही है...',
    modalCooloffTitle: 'सेकंड का कूल-ऑफ़ टाइमर',
    modalNoCooloffTitle: 'सावधानी जाँच (बिना अनिवार्य प्रतीक्षा)',
    modalCooloffWait: 'थोड़ा रुकें। आगे बढ़ने से पहले कोई भी अनजान कॉल काट दें।',
    modalCooloffDone: 'निर्णय लेने से पहले स्वतंत्र रूप से जाँच कर लें।',
    modalFamilySent: 'परिवार को संदेश भेजा गया (सिम्युलेटेड) — आपातकालीन संपर्क सूचित।',
    modalCancel: 'रद्द करें और सुरक्षित रहें',
    modalCallFamily: 'परिवार को कॉल करें',
    modalProceed: 'फिर भी आगे बढ़ें',
    modalReport: 'इस ठगी की रिपोर्ट करें',
    dpdpTitle: 'ScamShield की AI सुरक्षा जाँच की अनुमति दें?',
    dpdpBody:
      'ठगी रोकने के लिए, भुगतान से पहले ScamShield आपकी कॉल स्थिति, समय, पुष्टि की गति और आपके द्वारा साझा किया गया SMS/WhatsApp संदेश जाँचता है।',
    dpdpNote:
      'DPDP अधिनियम सूचना: अनुमति देने पर संदेश का टेक्स्ट AI प्रदाता (LLM और ElevenLabs आवाज़) जाँचते हैं, जो भारत के बाहर हो सकते हैं, और ठगी के सबूत के लिए अधिकतम 180 दिन रखा जाता है। इसे कभी बेचा नहीं जाता। अनुमति न देने पर जाँच केवल हमारे सर्वर पर होती है और वॉइस सहायक बंद रहता है। आप कभी भी अनुमति वापस ले सकते हैं।',
    dpdpAllow: 'अनुमति दें',
    dpdpDecline: 'अभी नहीं',
    scenarioLabels: {
      collect_kyc: 'KYC रिफंड कलेक्ट जाल',
      fake_customer_care: 'नकली कस्टमर केयर',
      digital_arrest: 'डिजिटल अरेस्ट कॉल',
      normal_kirana: 'स्थानीय किराना स्टोर',
    },
  },
  mr: {
    navPay: 'पेमेंट आणि संरक्षण',
    navComplaints: '1930 तक्रार',
    navMetrics: 'लाइव्ह मेट्रिक्स',
    reset: 'रीसेट',
    heroTag: 'रिअल-टाइम UPI फसवणूक कवच · Rust ML + LLM इंजिन',
    heroTitle: 'खात्यातून पैसे जाण्यापूर्वी UPI फसवणूक थांबवा.',
    heroSub:
      'सक्रिय फसवणूक कॉल, कलेक्ट विनंती सापळे आणि म्युल UPI ID क्षणात ओळखतो—आणि 30 सेकंदांचा कूल-ऑफ टाइमर व मराठी किंवा हिंदी आवाजात इशारा देतो.',
    heroCtaTest: 'पेमेंट तपासा',
    heroCtaReport: '1930 तक्रार मसुदा',
    stat1Title: 'Rust ML',
    stat1Sub: 'GBDT + अचूक Shapley संकेत',
    stat2Title: '>70 हार्ड स्टॉप',
    stat2Sub: '40–70 इशारा · <40 सुरक्षित',
    stat3Title: 'मराठी / हिंदी',
    stat3Sub: 'स्थानिक भाषेत व्हॉइस अलर्ट',
    stat4Title: '1930',
    stat4Sub: 'सायबर गुन्हे तक्रार मसुदा',
    demoTitle: 'लाइव्ह फसवणूक उदाहरणे वापरून पहा',
    demoSub: 'खालीलपैकी एक उदाहरण निवडा आणि पेमेंट तपासा दाबा',
    payCardTitle: 'UPI पेमेंट तपासणी',
    payCardSub: 'कॉल स्थिती आणि संदर्भासह पैसे पाठवा किंवा कलेक्ट विनंती तपासा.',
    sendMoney: 'पैसे पाठवा',
    collectRequest: 'कलेक्ट विनंती',
    amountLabel: 'रक्कम (₹)',
    callStateLabel: 'कॉल स्थिती (कॉन्टेक्स्ट कलेक्टर)',
    callIdle: 'सामान्य (सक्रिय कॉल नाही)',
    callUnknown: 'अनोळखी व्हॉइस कॉलवर',
    callScreenShare: 'स्क्रीन शेअर सुरू आहे',
    payeeUpiLabel: 'प्राप्तकर्त्याचा UPI ID',
    requesterUpiLabel: 'विनंती करणाऱ्याचा UPI ID',
    payeeNameLabel: 'प्राप्तकर्त्याचे नाव',
    requesterNameLabel: 'विनंती करणाऱ्याचे नाव',
    noteLabel: 'पेमेंट टीप',
    notePlaceholder: 'ऐच्छिक UPI टीप',
    sharedMsgLabel: 'शेअर केलेला SMS / WhatsApp मेसेज (ऐच्छिक)',
    sharedMsgPlaceholder: 'कॉल करणाऱ्याने पाठवलेला संशयास्पद मेसेज येथे पेस्ट करा...',
    ctxCallState: 'कॉल स्थिती',
    ctxLocalHour: 'स्थानिक वेळ',
    ctxCadence: 'टायपिंग वेग',
    ctxDisclaimer: 'सिम्युलेटेड संकेत. प्रत्यक्ष वापरात संमतीने OS संकेत वापरले जातात.',
    submitChecking: 'ML + LLM तपासणी सुरू आहे...',
    submitCollect: 'कलेक्ट तपासा आणि पुढे जा',
    submitSend: 'सुरक्षित तपासा आणि पैसे पाठवा',
    draftReportBtn: '1930 तक्रार मसुदा तयार करा',
    riskScoreHeading: 'धोका गुण (0–100)',
    safeMessage: 'हा व्यवहार सुरक्षित आहे. सर्व सुरक्षा संकेतांमध्ये धोका कमी आहे.',
    topReasons: 'मुख्य कारणे:',
    promptCheck: 'Rust GBDT + Shapley + LLM तपासणीसाठी "सुरक्षित तपासा आणि पैसे पाठवा" दाबा.',
    signalsTitle: 'धोक्याचे विश्लेषण संकेत',
    signalsSub: 'अचूक Shapley आणि नियम भार',
    noSignals: 'कोणताही संशयास्पद धोका संकेत आढळला नाही.',
    signalsWait: 'पेमेंट तपासल्यानंतर संकेत येथे दिसतील.',
    modalPausedTitle: 'ScamShield ने पेमेंट थांबवले',
    modalWarnTitle: 'पैसे देण्यापूर्वी तपासा',
    modalReplay: 'पुन्हा ऐका',
    modalMute: 'म्यूट करा',
    modalMuted: 'म्यूट आहे',
    modalPlayNow: 'व्हॉइस इशारा ऐकण्यासाठी टॅप करा',
    modalPlaying: 'व्हॉइस इशारा सुरू आहे...',
    modalCooloffTitle: 'सेकंदांचा कूल-ऑफ टाइमर',
    modalNoCooloffTitle: 'सावधगिरी तपासणी (अतिरिक्त प्रतीक्षा नाही)',
    modalCooloffWait: 'थोडा श्वास घ्या. पुढे जाण्यापूर्वी कोणताही अनोळखी कॉल कट करा.',
    modalCooloffDone: 'निर्णय घेण्यापूर्वी स्वतंत्रपणे खात्री करा.',
    modalFamilySent: 'कुटुंबाला संदेश पाठवला (सिम्युलेटेड) — आपत्कालीन संपर्क कळवला.',
    modalCancel: 'रद्द करा आणि सुरक्षित राहा',
    modalCallFamily: 'कुटुंबाला कॉल करा',
    modalProceed: 'तरीही पुढे जा',
    modalReport: 'या फसवणुकीची तक्रार करा',
    dpdpTitle: 'ScamShield च्या AI सुरक्षा तपासणीला परवानगी द्यायची का?',
    dpdpBody:
      'फसवणूक टाळण्यासाठी, पेमेंटपूर्वी ScamShield तुमची कॉल स्थिती, वेळ, पुष्टीचा वेग आणि तुम्ही शेअर केलेला SMS/WhatsApp मेसेज तपासते.',
    dpdpNote:
      'DPDP कायदा सूचना: परवानगी दिल्यास मेसेजचा मजकूर AI सेवा पुरवठादार (LLM आणि ElevenLabs आवाज) तपासतात, जे भारताबाहेर असू शकतात, आणि फसवणुकीच्या पुराव्यासाठी जास्तीत जास्त 180 दिवस ठेवला जातो. तो कधीही विकला जात नाही. परवानगी न दिल्यास तपासणी फक्त आमच्या सर्व्हरवर होते आणि व्हॉइस सहाय्यक बंद राहतो. तुम्ही कधीही परवानगी मागे घेऊ शकता.',
    dpdpAllow: 'परवानगी द्या',
    dpdpDecline: 'आत्ता नको',
    scenarioLabels: {
      collect_kyc: 'KYC परतावा कलेक्ट सापळा',
      fake_customer_care: 'बनावट कस्टमर केअर',
      digital_arrest: 'डिजिटल अरेस्ट कॉल',
      normal_kirana: 'स्थानिक किराणा दुकान',
    },
  },
};
