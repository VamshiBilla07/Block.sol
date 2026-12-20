import type { VoiceLang } from '../types/scamshield';

export interface ExtendedUiStrings {
  nav: {
    customerLogin: string;
    customerDashboard: string;
    customerShort: string;
    signOut: string;
  };
  metrics: {
    title: string;
    refresh: string;
    refreshing: string;
    reset: string;
    catchRate: string;
    falsePositive: string;
    withVsWithout: string;
    amountProtected: string;
    caughtLabel: string;
    recentLogTitle: string;
    recentLogSub: string;
    thTxnId: string;
    thTime: string;
    thMode: string;
    thPayee: string;
    thAmount: string;
    thScore: string;
    thDecision: string;
    thWhy: string;
    thAction: string;
    reportBtn: string;
    scamBtn: string;
    legitBtn: string;
  };
  complaints: {
    title: string;
    sub: string;
    lostMoneyLabel: string;
    lostNo: string;
    lostYes: string;
    txnId: string;
    amount: string;
    suspectUpi: string;
    category: string;
    summary: string;
    submitting: string;
    submitBtn: string;
    trackerTitle: string;
    trackerSub: string;
    sampleHeading: string;
    sampleSteps: string[];
    stepLabel: string;
    doneLabel: string;
    queuedLabel: string;
    lienRequested: string;
    prevented: string;
    aiDraftTitle: string;
    copy: string;
    copied: string;
  };
  customer: {
    heroTitle: string;
    heroSub: string;
    refreshData: string;
    kpiTotalTxns: string;
    kpiBlocked: string;
    kpiWarned: string;
    kpiActiveMandates: string;
    tabPayments: string;
    tabAccounts: string;
    tabSupport: string;
    tabRbi: string;
    loading: string;
    paymentsTitle: string;
    paymentsSub: string;
    searchPlaceholder: string;
    filterAll: string;
    filterPass: string;
    filterWarn: string;
    filterBlock: string;
    thTxn: string;
    thPayee: string;
    thAmount: string;
    thScore: string;
    thDecision: string;
    thAction: string;
    inspectBtn: string;
    accountsTitle: string;
    accountsSub: string;
    checkBalance: string;
    hideBalance: string;
    autopayTitle: string;
    supportTitle: string;
    spamTitle: string;
    rbiTitle: string;
    dpdpToggleLabel: string;
  };
}

export const EXTENDED_STRINGS: Record<VoiceLang, ExtendedUiStrings> = {
  en: {
    nav: {
      customerLogin: 'Customer Login',
      customerDashboard: 'Customer Dashboard',
      customerShort: 'Customer',
      signOut: 'Sign Out',
    },
    metrics: {
      title: 'ScamShield telemetry & metrics',
      refresh: 'Refresh metrics',
      refreshing: 'Refreshing...',
      reset: 'Reset demo',
      catchRate: 'Scam catch rate',
      falsePositive: 'False-positive rate',
      withVsWithout: 'With-shield vs without',
      amountProtected: 'Amount protected',
      caughtLabel: 'caught',
      recentLogTitle: 'Recent decision log',
      recentLogSub: 'Boundary rule: >70 hard stop + cool-off (never a full block) | 40–70 warn | <40 pass. Auto-updates when you run scenarios.',
      thTxnId: 'Txn ID',
      thTime: 'Time',
      thMode: 'Mode',
      thPayee: 'Payee UPI',
      thAmount: 'Amount',
      thScore: 'Score',
      thDecision: 'Decision',
      thWhy: 'Why flagged',
      thAction: 'Action',
      reportBtn: 'Report',
      scamBtn: 'Scam',
      legitBtn: 'Legit',
    },
    complaints: {
      title: 'Draft 1930 cybercrime complaint',
      sub: 'Generates an official evidence draft from the backend for you to submit at 1930 or cybercrime.gov.in.',
      lostMoneyLabel: 'Did you lose money?',
      lostNo: 'No (blocked in time)',
      lostYes: 'Yes (money debited)',
      txnId: 'Transaction ID',
      amount: 'Amount (₹)',
      suspectUpi: 'Suspect UPI ID',
      category: 'Scam category',
      summary: 'Incident summary',
      submitting: 'Generating 1930 evidence draft...',
      submitBtn: 'Generate 1930 evidence draft',
      trackerTitle: '1930 complaint & evidence drafts',
      trackerSub: 'Review your generated draft and follow the 1930 submission checklist.',
      sampleHeading: 'Sample 1930 checklist (submit the form to generate a live draft)',
      sampleSteps: [
        'Call 1930 (National Cybercrime Helpline) immediately',
        'Submit generated draft at cybercrime.gov.in',
        'Inform your bank to raise a UPI dispute & lien',
      ],
      stepLabel: 'Step',
      doneLabel: 'Done',
      queuedLabel: 'Queued',
      lienRequested: 'Lien requested',
      prevented: 'Prevented',
      aiDraftTitle: 'AI-drafted 1930 complaint',
      copy: 'Copy',
      copied: 'Copied',
    },
    customer: {
      heroTitle: 'Accounts, Payments, AutoPay & Human Support',
      heroSub: 'Manage your linked bank accounts, inspect risk-scored UPI payments, control AutoPay mandates, and reach human fraud support.',
      refreshData: 'Refresh',
      kpiTotalTxns: 'Total payments',
      kpiBlocked: 'Blocked scams',
      kpiWarned: 'Warned payments',
      kpiActiveMandates: 'Active AutoPay',
      tabPayments: 'Payments & Balance',
      tabAccounts: 'Accounts, Cards & AutoPay',
      tabSupport: 'Support & Spam',
      tabRbi: 'RBI & DPDP Controls',
      loading: 'Loading customer dashboard...',
      paymentsTitle: 'Total Payments & Transaction Review',
      paymentsSub: 'Inspect any transaction for Shapley risk signals or report a suspicious payee.',
      searchPlaceholder: 'Search payee, UPI ID, or txn ID...',
      filterAll: 'ALL',
      filterPass: 'PASS',
      filterWarn: 'WARN',
      filterBlock: 'BLOCK',
      thTxn: 'Txn ID',
      thPayee: 'Payee',
      thAmount: 'Amount',
      thScore: 'Score',
      thDecision: 'Decision',
      thAction: 'Action',
      inspectBtn: 'Inspect',
      accountsTitle: 'Linked Bank Accounts & Balances',
      accountsSub: 'Verify account balances, freeze/unfreeze UPI, or link a new bank account.',
      checkBalance: 'Check balance',
      hideBalance: 'Hide balance',
      autopayTitle: 'UPI AutoPay Mandates',
      supportTitle: 'Human Fraud Support & Tickets',
      spamTitle: 'SMS / WhatsApp Spam Analyzer',
      rbiTitle: 'RBI & DPDP Privacy Controls',
      dpdpToggleLabel: 'Call-state & device context consent (DPDP Act)',
    },
  },
  hi: {
    nav: {
      customerLogin: 'ग्राहक लॉगिन',
      customerDashboard: 'ग्राहक डैशबोर्ड',
      customerShort: 'ग्राहक',
      signOut: 'लॉग आउट',
    },
    metrics: {
      title: 'ScamShield टेलीमेट्री और मेट्रिक्स',
      refresh: 'मेट्रिक्स रीफ्रेश करें',
      refreshing: 'रीफ्रेश हो रहा है...',
      reset: 'डेमो रीसेट करें',
      catchRate: 'धोखाधड़ी पकड़ दर',
      falsePositive: 'गलत अलर्ट दर',
      withVsWithout: 'शील्ड के साथ बनाम बिना',
      amountProtected: 'सुरक्षित राशि',
      caughtLabel: 'पकड़े गए',
      recentLogTitle: 'हालिया निर्णय लॉग',
      recentLogSub: 'नियम: >70 हार्ड स्टॉप | 40–70 चेतावनी | <40 पास। परिदृश्य चलाने पर अपने आप अपडेट होता है।',
      thTxnId: 'लेनदेन ID',
      thTime: 'समय',
      thMode: 'प्रकार',
      thPayee: 'प्राप्तकर्ता UPI',
      thAmount: 'राशि',
      thScore: 'स्कोर',
      thDecision: 'निर्णय',
      thWhy: 'क्यों फ्लैग हुआ',
      thAction: 'कार्रवाई',
      reportBtn: 'रिपोर्ट',
      scamBtn: 'धोखा',
      legitBtn: 'सही',
    },
    complaints: {
      title: '1930 साइबर क्राइम शिकायत ड्राफ्ट',
      sub: '1930 या cybercrime.gov.in पर जमा करने के लिए बैकएंड से आधिकारिक साक्ष्य ड्राफ्ट तैयार करता है।',
      lostMoneyLabel: 'क्या आपके पैसे कटे?',
      lostNo: 'नहीं (समय पर रोका गया)',
      lostYes: 'हाँ (पैसे कट गए)',
      txnId: 'लेनदेन ID',
      amount: 'राशि (₹)',
      suspectUpi: 'संदिग्ध UPI ID',
      category: 'धोखाधड़ी श्रेणी',
      summary: 'घटना का विवरण',
      submitting: '1930 साक्ष्य ड्राफ्ट बन रहा है...',
      submitBtn: '1930 साक्ष्य ड्राफ्ट बनाएं',
      trackerTitle: '1930 शिकायत और साक्ष्य ड्राफ्ट',
      trackerSub: 'तैयार ड्राफ्ट की समीक्षा करें और 1930 जमा करने के चरणों का पालन करें।',
      sampleHeading: 'नमूना 1930 चेकलिस्ट (लाइव ड्राफ्ट के लिए फॉर्म जमा करें)',
      sampleSteps: [
        'तुरंत 1930 (राष्ट्रीय साइबर क्राइम हेल्पलाइन) पर कॉल करें',
        'तैयार ड्राफ्ट को cybercrime.gov.in पर जमा करें',
        'UPI विवाद और लियन के लिए अपने बैंक को सूचित करें',
      ],
      stepLabel: 'चरण',
      doneLabel: 'पूर्ण',
      queuedLabel: 'कतार में',
      lienRequested: 'लियन अनुरोधित',
      prevented: 'रोका गया',
      aiDraftTitle: 'AI द्वारा तैयार 1930 शिकायत',
      copy: 'कॉपी करें',
      copied: 'कॉपी हो गया',
    },
    customer: {
      heroTitle: 'खाते, भुगतान, AutoPay और मानव सहायता',
      heroSub: 'अपने लिंक किए गए बैंक खाते प्रबंधित करें, UPI भुगतान जोखिम जांचें, AutoPay नियंत्रित करें और सहायता पाएं।',
      refreshData: 'रीफ्रेश',
      kpiTotalTxns: 'कुल भुगतान',
      kpiBlocked: 'रोके गए स्कैम',
      kpiWarned: 'चेतावनी वाले भुगतान',
      kpiActiveMandates: 'सक्रिय AutoPay',
      tabPayments: 'भुगतान और बैलेंस',
      tabAccounts: 'खाते, कार्ड और AutoPay',
      tabSupport: 'सहायता और स्पैम',
      tabRbi: 'RBI और DPDP नियंत्रण',
      loading: 'ग्राहक डैशबोर्ड लोड हो रहा है...',
      paymentsTitle: 'कुल भुगतान और लेनदेन समीक्षा',
      paymentsSub: 'किसी भी लेनदेन के जोखिम संकेत देखें या संदिग्ध प्राप्तकर्ता की रिपोर्ट करें।',
      searchPlaceholder: 'नाम, UPI ID या लेनदेन ID खोजें...',
      filterAll: 'सभी',
      filterPass: 'पास',
      filterWarn: 'चेतावनी',
      filterBlock: 'ब्लॉक',
      thTxn: 'लेनदेन ID',
      thPayee: 'प्राप्तकर्ता',
      thAmount: 'राशि',
      thScore: 'स्कोर',
      thDecision: 'निर्णय',
      thAction: 'कार्रवाई',
      inspectBtn: 'जांचें',
      accountsTitle: 'लिंक किए गए बैंक खाते और बैलेंस',
      accountsSub: 'खाता बैलेंस जांचें, UPI फ्रीज/अनफ्रीज करें या नया बैंक खाता जोड़ें।',
      checkBalance: 'बैलेंस देखें',
      hideBalance: 'बैलेंस छुपाएं',
      autopayTitle: 'UPI AutoPay मैंडेट',
      supportTitle: 'मानव धोखाधड़ी सहायता और टिकट',
      spamTitle: 'SMS / WhatsApp स्पैम विश्लेषक',
      rbiTitle: 'RBI और DPDP गोपनीयता नियंत्रण',
      dpdpToggleLabel: 'कॉल-स्थिति और डिवाइस संदर्भ सहमति (DPDP अधिनियम)',
    },
  },
  mr: {
    nav: {
      customerLogin: 'ग्राहक लॉगिन',
      customerDashboard: 'ग्राहक डॅशबोर्ड',
      customerShort: 'ग्राहक',
      signOut: 'लॉग आउट',
    },
    metrics: {
      title: 'ScamShield टेलीमेट्री आणि मेट्रिक्स',
      refresh: 'मेट्रिक्स रिफ्रेश करा',
      refreshing: 'रिफ्रेश होत आहे...',
      reset: 'डेमो रीसेट करा',
      catchRate: 'फसवणूक पकड दर',
      falsePositive: 'चुकीचा अलर्ट दर',
      withVsWithout: 'शील्डसह विरुद्ध शिवाय',
      amountProtected: 'सुरक्षित रक्कम',
      caughtLabel: 'पकडले',
      recentLogTitle: 'अलीकडील निर्णय लॉग',
      recentLogSub: 'नियम: >70 हार्ड स्टॉप | 40–70 इशारा | <40 पास. परिस्थिती चालवल्यावर आपोआप अपडेट होते.',
      thTxnId: 'व्यवहार ID',
      thTime: 'वेळ',
      thMode: 'प्रकार',
      thPayee: 'प्राप्तकर्ता UPI',
      thAmount: 'रक्कम',
      thScore: 'स्कोर',
      thDecision: 'निर्णय',
      thWhy: 'का फ्लॅग केले',
      thAction: 'कारवाई',
      reportBtn: 'तक्रार',
      scamBtn: 'फसवणूक',
      legitBtn: 'खरे',
    },
    complaints: {
      title: '1930 सायबर क्राइम तक्रार मसुदा',
      sub: '1930 किंवा cybercrime.gov.in वर सबमिट करण्यासाठी बॅकएंडवरून अधिकृत पुरावा मसुदा तयार करते.',
      lostMoneyLabel: 'तुमचे पैसे गेले का?',
      lostNo: 'नाही (वेळेवर थांबवले)',
      lostYes: 'होय (पैसे कापले गेले)',
      txnId: 'व्यवहार ID',
      amount: 'रक्कम (₹)',
      suspectUpi: 'संशयित UPI ID',
      category: 'फसवणूक प्रकार',
      summary: 'घटनेचा सारांश',
      submitting: '1930 पुरावा मसुदा तयार होत आहे...',
      submitBtn: '1930 पुरावा मसुदा तयार करा',
      trackerTitle: '1930 तक्रार आणि पुरावा मसुदे',
      trackerSub: 'तयार मसुद्याचे पुनरावलोकन करा आणि 1930 सबमिशन पायऱ्या पाळा.',
      sampleHeading: 'नमुना 1930 चेकलिस्ट (लाइव्ह मसुद्यासाठी फॉर्म सबमिट करा)',
      sampleSteps: [
        'तात्काळ 1930 (राष्ट्रीय सायबर क्राइम हेल्पलाइन) वर कॉल करा',
        'तयार मसुदा cybercrime.gov.in वर सबमिट करा',
        'UPI विवाद आणि लियनसाठी तुमच्या बँकेला कळवा',
      ],
      stepLabel: 'पायरी',
      doneLabel: 'पूर्ण',
      queuedLabel: 'रांगेत',
      lienRequested: 'लियन विनंती केली',
      prevented: 'थांबवले',
      aiDraftTitle: 'AI ने तयार केलेली 1930 तक्रार',
      copy: 'कॉपी करा',
      copied: 'कॉपी झाले',
    },
    customer: {
      heroTitle: 'खाती, पेमेंट्स, AutoPay आणि मानवी मदत',
      heroSub: 'तुमची जोडलेली बँक खाती व्यवस्थापित करा, UPI जोखीम तपासा, AutoPay नियंत्रित करा आणि मदत मिळवा.',
      refreshData: 'रिफ्रेश',
      kpiTotalTxns: 'एकूण पेमेंट्स',
      kpiBlocked: 'थांबवलेले स्कॅम',
      kpiWarned: 'इशारा दिलेले व्यवहार',
      kpiActiveMandates: 'सक्रिय AutoPay',
      tabPayments: 'पेमेंट्स आणि शिल्लक',
      tabAccounts: 'खाती, कार्ड्स आणि AutoPay',
      tabSupport: 'मदत आणि स्पॅम',
      tabRbi: 'RBI आणि DPDP नियंत्रणे',
      loading: 'ग्राहक डॅशबोर्ड लोड होत आहे...',
      paymentsTitle: 'एकूण पेमेंट्स आणि व्यवहार पुनरावलोकन',
      paymentsSub: 'कोणत्याही व्यवहाराचे जोखीम संकेत पहा किंवा संशयित प्राप्तकर्त्याची तक्रार करा.',
      searchPlaceholder: 'नाव, UPI ID किंवा व्यवहार ID शोधा...',
      filterAll: 'सर्व',
      filterPass: 'पास',
      filterWarn: 'इशारा',
      filterBlock: 'ब्लॉक',
      thTxn: 'व्यवहार ID',
      thPayee: 'प्राप्तकर्ता',
      thAmount: 'रक्कम',
      thScore: 'स्कोर',
      thDecision: 'निर्णय',
      thAction: 'कारवाई',
      inspectBtn: 'तपासा',
      accountsTitle: 'जोडलेली बँक खाती आणि शिल्लक',
      accountsSub: 'खाते शिल्लक तपासा, UPI फ्रीझ/अनफ्रीझ करा किंवा नवीन बँक खाते जोडा.',
      checkBalance: 'शिल्लक पहा',
      hideBalance: 'शिल्लक लपवा',
      autopayTitle: 'UPI AutoPay मँडेट्स',
      supportTitle: 'मानवी फसवणूक मदत आणि तिकीट',
      spamTitle: 'SMS / WhatsApp स्पॅम विश्लेषक',
      rbiTitle: 'RBI आणि DPDP गोपनीयता नियंत्रणे',
      dpdpToggleLabel: 'कॉल-स्थिती आणि डिव्हाइस संदर्भ संमती (DPDP कायदा)',
    },
  },
};
