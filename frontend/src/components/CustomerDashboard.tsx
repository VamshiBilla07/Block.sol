import { useCallback, useEffect, useState } from 'react';
import {
  AlertTriangle,
  Banknote,
  Building2,
  CheckCircle2,
  CreditCard,
  Headphones,
  Lock,
  MessageSquareWarning,
  Plus,
  RefreshCw,
  Search,
  Send,
  ShieldCheck,
  Trash2,
  XCircle,
} from 'lucide-react';
import {
  createAutoPayMandate,
  createSupportTicket,
  deleteAutoPayMandate,
  fetchCustomerOverview,
  formatInr,
  linkBankAccount,
  performAccountAction,
  postTicketChatMessage,
  reportSpamMessage,
  toggleAutoPayMandate,
  updateRbiUserSettings,
  updateSpamMessageAction,
  type CustomerOverview,
  type DashboardTxn,
} from '../lib/dashboards';
import { submitFeedback } from '../lib/api.js';
import { VoiceAssistant } from './VoiceAssistant';

import { EXTENDED_STRINGS } from '../lib/i18nExtended';
import type { VoiceLang } from '../types/scamshield';

interface CustomerDashboardProps {
  lang?: VoiceLang;
  dpdpAllowed: boolean;
  onToggleDpdp: (allowed: boolean) => void;
  onOpenComplaintForTxn?: (txnId: string) => void;
  /** Backend reports an ElevenLabs voice agent; shows "Talk to ScamShield" in Support. */
  voiceAgentAvailable?: boolean;
  /** Signed-in customer; the backend falls back to the demo customer. */
  userId?: string;
  customerName?: string;
}

type TxnFilter = 'ALL' | 'PASS' | 'WARN' | 'BLOCK';
type CustomerSection = 'payments' | 'accounts' | 'support' | 'rbi';

export function CustomerDashboard({
  lang = 'en',
  dpdpAllowed,
  onToggleDpdp,
  onOpenComplaintForTxn,
  voiceAgentAvailable = false,
  userId,
  customerName,
}: CustomerDashboardProps) {
  const cd = EXTENDED_STRINGS[lang].customer;
  const [section, setSection] = useState<CustomerSection>('payments');
  const [data, setData] = useState<CustomerOverview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  // Payments & Balance Check
  const [filter, setFilter] = useState<TxnFilter>('ALL');
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedTxn, setSelectedTxn] = useState<DashboardTxn | null>(null);
  const [revealedAccounts, setRevealedAccounts] = useState<Record<string, string>>({});
  const [balancePopupAccId, setBalancePopupAccId] = useState<string | null>(null);

  // Link Account Form
  const [showLinkForm, setShowLinkForm] = useState(false);
  const [newBank, setNewBank] = useState('Axis Bank');
  const [newLast4, setNewLast4] = useState('6190');
  const [newUpi, setNewUpi] = useState('');
  const [newIfsc, setNewIfsc] = useState('UTIB0000102');

  // AutoPay Form
  const [togglingId, setTogglingId] = useState<string | null>(null);
  const [showAutoPayForm, setShowAutoPayForm] = useState(false);
  const [apMerchant, setApMerchant] = useState('');
  const [apVpa, setApVpa] = useState('');
  const [apCat, setApCat] = useState('Utility Bill');
  const [apMax, setApMax] = useState('2500');
  const [apFreq, setApFreq] = useState('MONTHLY');

  // Spam Reporter
  const [spamSender, setSpamSender] = useState('');
  const [spamChannel, setSpamChannel] = useState('SMS');
  const [spamContent, setSpamContent] = useState('');

  // Human Live Support (NO AI Agents)
  const [ticketCategory, setTicketCategory] = useState('SUSPICIOUS_SMS');
  const [ticketChannel, setTicketChannel] = useState('HUMAN_CHAT');
  const [ticketTxnId, setTicketTxnId] = useState('');
  const [ticketSubject, setTicketSubject] = useState('');
  const [ticketMessage, setTicketMessage] = useState('');
  const [activeTicketId, setActiveTicketId] = useState<string | null>(null);
  const [chatReply, setChatReply] = useState('');

  // RBI Settings
  const [dailyCap, setDailyCap] = useState(100000);
  const [perTxnCap, setPerTxnCap] = useState(50000);
  const [blockCollect, setBlockCollect] = useState(false);
  const [intlUpi, setIntlUpi] = useState(false);

  const load = useCallback(async () => {
    setError(null);
    try {
      const overview = await fetchCustomerOverview();
      setData(overview);
      setDailyCap(overview.rbi_controls.daily_upi_cap);
      setPerTxnCap(overview.rbi_controls.per_txn_cap);
      setBlockCollect(overview.rbi_controls.block_collect_requests);
      setIntlUpi(overview.rbi_controls.international_upi_enabled);
      setActiveTicketId((prev) => prev || overview.support_tickets[0]?.ticket_id || null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load dashboard');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  function flash(msg: string) {
    setNotice(msg);
    window.setTimeout(() => setNotice(null), 4000);
  }

  async function handleAccountAction(
    accountId: string,
    action: 'CHECK_BALANCE' | 'SET_PRIMARY' | 'FREEZE' | 'UNFREEZE'
  ) {
    try {
      if (action === 'CHECK_BALANCE') {
        setRevealedAccounts((prev) => ({
          ...prev,
          [accountId]: new Date().toLocaleTimeString(),
        }));
        setBalancePopupAccId(accountId);
        flash('NPCI Balance Inquiry verified (MPIN session).');
        return;
      }
      await performAccountAction(accountId, action);
      await load();
      flash(`Account updated (${action.replace('_', ' ').toLowerCase()}).`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Account action failed');
    }
  }

  async function handleLinkAccount(e: React.FormEvent) {
    e.preventDefault();
    try {
      await linkBankAccount({
        bank_name: newBank,
        last4: newLast4,
        upi_id: newUpi,
        ifsc: newIfsc,
      });
      setShowLinkForm(false);
      setNewUpi('');
      await load();
      flash('New bank account verified & connected via NPCI.');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to link bank account');
    }
  }

  async function handleToggleAutoPay(mandateId: string, nextEnabled: boolean) {
    setTogglingId(mandateId);
    try {
      await toggleAutoPayMandate(mandateId, nextEnabled);
      await load();
      flash(`AutoPay mandate ${nextEnabled ? 'enabled' : 'paused'}.`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to update AutoPay mandate');
    } finally {
      setTogglingId(null);
    }
  }

  async function handleCreateAutoPay(e: React.FormEvent) {
    e.preventDefault();
    try {
      await createAutoPayMandate({
        merchant_name: apMerchant,
        merchant_vpa: apVpa,
        category: apCat,
        max_amount: Number(apMax) || 1000,
        frequency: apFreq,
      });
      setShowAutoPayForm(false);
      setApMerchant('');
      setApVpa('');
      await load();
      flash('New UPI AutoPay mandate authorized.');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to create mandate');
    }
  }

  async function handleRevokeAutoPay(mandateId: string) {
    try {
      await deleteAutoPayMandate(mandateId);
      await load();
      flash('UPI AutoPay mandate permanently revoked.');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to revoke mandate');
    }
  }

  async function handleReportSpam(e: React.FormEvent) {
    e.preventDefault();
    try {
      const item = await reportSpamMessage({
        sender: spamSender,
        channel: spamChannel,
        content: spamContent,
      });
      setSpamSender('');
      setSpamContent('');
      await load();
      flash(`Flagged as ${item.detected_category} (Risk ${item.risk_score}/100).`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to classify message');
    }
  }

  async function handleSpamAction(
    msgId: string,
    status: 'BLOCKED_SENDER' | 'CONFIRMED_SPAM' | 'MARKED_SAFE'
  ) {
    try {
      await updateSpamMessageAction(msgId, status);
      await load();
      flash(`Message status updated to ${status.replace('_', ' ')}.`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to update spam status');
    }
  }

  async function handleSubmitTicket(e: React.FormEvent) {
    e.preventDefault();
    try {
      const created = await createSupportTicket({
        txn_id: ticketTxnId.trim() || undefined,
        category: ticketCategory,
        subject: ticketSubject.trim(),
        message: ticketMessage.trim(),
        channel: ticketChannel,
      });
      setTicketSubject('');
      setTicketMessage('');
      setTicketTxnId('');
      setActiveTicketId(created.ticket_id);
      await load();
      flash(`Ticket ${created.ticket_id} opened in Human Support queue.`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to create ticket');
    }
  }

  async function handleSendChat(e: React.FormEvent) {
    e.preventDefault();
    if (!activeTicketId || !chatReply.trim()) return;
    try {
      await postTicketChatMessage(activeTicketId, {
        sender_role: 'CUSTOMER',
        sender_name: 'Arjun Mehta',
        body: chatReply.trim(),
      });
      setChatReply('');
      await load();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to send message');
    }
  }

  async function handleSaveRbiSettings(e: React.FormEvent) {
    e.preventDefault();
    try {
      await updateRbiUserSettings({
        daily_upi_cap: dailyCap,
        per_txn_cap: perTxnCap,
        block_collect_requests: blockCollect,
        international_upi_enabled: intlUpi,
      });
      await load();
      flash('RBI & NPCI security limits saved.');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to save RBI limits');
    }
  }

  const filteredTxns = (data?.transactions ?? []).filter((t) => {
    const matchesFilter = filter === 'ALL' ? true : t.decision === filter;
    const q = searchQuery.trim().toLowerCase();
    const matchesQuery =
      !q ||
      t.txn_id.toLowerCase().includes(q) ||
      t.payee_vpa.toLowerCase().includes(q) ||
      (t.payee_name || '').toLowerCase().includes(q) ||
      t.scam_type.toLowerCase().includes(q);
    return matchesFilter && matchesQuery;
  });

  const activeTicket =
    data?.support_tickets.find((t) => t.ticket_id === activeTicketId) ??
    data?.support_tickets[0] ??
    null;

  const dailyPct =
    data && data.rbi_controls.daily_upi_cap > 0
      ? Math.min(100, Math.round((data.total_daily_used / data.rbi_controls.daily_upi_cap) * 100))
      : 0;

  return (
    <section className="md-wrap" aria-label="Customer Master Dashboard">
      <div className="md-header">
        <div>
          <span className="md-eyebrow">Customer Master Dashboard · RBI &amp; NPCI Compliant</span>
          <h1 className="md-title">{cd.heroTitle}</h1>
          <p className="md-subtitle">{cd.heroSub}</p>
        </div>
        <div className="md-header__actions">
          <button type="button" className="btn btn--primary" onClick={() => void load()}>
            <RefreshCw size={15} />
            {cd.refreshData}
          </button>
        </div>
      </div>

      {notice && (
        <div className="cx-toast" role="status">
          <div className="cx-toast__badge">Verified</div>
          <div className="cx-toast__body">
            <strong>Action Confirmed</strong>
            <span>{notice}</span>
          </div>
          <button type="button" className="md-link-btn" onClick={() => setNotice(null)}>
            Dismiss
          </button>
        </div>
      )}

      {/* Cinematic NPCI Balance Inquiry Modal Pop-up */}
      {balancePopupAccId && data && (() => {
        const acc = data.accounts.find((a) => a.account_id === balancePopupAccId);
        if (!acc) return null;
        return (
          <div className="cx-modal-backdrop" role="dialog" aria-modal="true">
            <div className="cx-modal">
              <div className="md-card__head">
                <div className="md-card__title-row">
                  <Banknote size={18} />
                  <h2>NPCI Verified Balance Inquiry</h2>
                </div>
                <span className="md-pill md-pill--good">MPIN Authenticated</span>
              </div>
              <div className="md-inspector__grid" style={{ marginBottom: 14 }}>
                <div>
                  <span className="md-row-sub">Bank &amp; Account</span>
                  <strong>{acc.bank_name} ({acc.masked_account})</strong>
                </div>
                <div>
                  <span className="md-row-sub">Available Balance</span>
                  <strong style={{ fontSize: '1.15rem', color: '#15803d' }}>
                    {formatInr(acc.balance)}
                  </strong>
                </div>
                <div>
                  <span className="md-row-sub">UPI Handle &amp; IFSC</span>
                  <strong><code>{acc.upi_id}</code> · {acc.ifsc}</strong>
                </div>
                <div>
                  <span className="md-row-sub">Daily Remaining Limit</span>
                  <strong>{formatInr(Math.max(0, acc.daily_limit - acc.daily_used))}</strong>
                </div>
              </div>
              <button
                type="button"
                className="btn btn--primary"
                style={{ width: '100%', justifyContent: 'center' }}
                onClick={() => setBalancePopupAccId(null)}
              >
                Done
              </button>
            </div>
          </div>
        );
      })()}

      {error && (
        <div className="md-banner md-banner--error" role="alert">
          <AlertTriangle size={16} />
          <span>{error}</span>
        </div>
      )}

      {loading && !data ? (
        <div className="md-card md-empty">{cd.loading}</div>
      ) : data ? (
        <>
          {/* KPI Strip */}
          <div className="md-kpi-grid">
            <div className="md-card md-kpi">
              <span className="md-kpi__label">{cd.accountsTitle}</span>
              <strong className="md-kpi__value">
                {Object.keys(revealedAccounts).length > 0
                  ? formatInr(data.total_balance)
                  : `${data.accounts.length}`}
              </strong>
              <span className="md-kpi__meta">{cd.checkBalance}</span>
            </div>
            <div className="md-card md-kpi">
              <span className="md-kpi__label">{cd.kpiTotalTxns}</span>
              <strong className="md-kpi__value">{data.payment_summary.total_count}</strong>
              <span className="md-kpi__meta">
                <strong style={{ color: '#15803d' }}>{data.payment_summary.genuine_count} {cd.filterPass}</strong> ·{' '}
                <strong style={{ color: '#b45309' }}>{data.payment_summary.flagged_count} {cd.filterWarn}</strong> ·{' '}
                <strong style={{ color: '#dc2626' }}>{data.payment_summary.blocked_count} {cd.filterBlock}</strong>
              </span>
            </div>
            <div className="md-card md-kpi">
              <span className="md-kpi__label">{cd.kpiBlocked}</span>
              <strong className="md-kpi__value md-kpi__value--good">
                {formatInr(data.payment_summary.protected_amount)}
              </strong>
              <span className="md-kpi__meta">
                {formatInr(data.payment_summary.genuine_amount)}
              </span>
            </div>
            <div className="md-card md-kpi">
              <span className="md-kpi__label">{cd.kpiActiveMandates}</span>
              <strong className="md-kpi__value">{formatInr(data.total_daily_used)}</strong>
              <div className="md-progress">
                <div className="md-progress__bar" style={{ width: `${dailyPct}%` }} />
              </div>
              <span className="md-kpi__meta">
                {dailyPct}% / {formatInr(data.rbi_controls.daily_upi_cap)}
              </span>
            </div>
          </div>

          {/* Sub-navigation */}
          <div className="md-subnav" role="tablist" aria-label="Customer dashboard sections">
            <button
              type="button"
              role="tab"
              aria-selected={section === 'payments'}
              className={`md-subnav__btn ${section === 'payments' ? 'is-active' : ''}`}
              onClick={() => setSection('payments')}
            >
              <ShieldCheck size={16} />
              {cd.tabPayments} ({data.payment_summary.total_count})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={section === 'accounts'}
              className={`md-subnav__btn ${section === 'accounts' ? 'is-active' : ''}`}
              onClick={() => setSection('accounts')}
            >
              <Building2 size={16} />
              {cd.tabAccounts} ({data.accounts.length})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={section === 'support'}
              className={`md-subnav__btn ${section === 'support' ? 'is-active' : ''}`}
              onClick={() => setSection('support')}
            >
              <Headphones size={16} />
              {cd.tabSupport} ({data.spam_messages.length})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={section === 'rbi'}
              className={`md-subnav__btn ${section === 'rbi' ? 'is-active' : ''}`}
              onClick={() => setSection('rbi')}
            >
              <Lock size={16} />
              {cd.tabRbi}
            </button>
          </div>

          {/* SECTION 1: TOTAL PAYMENTS & TRANSACTION REVIEW */}
          {section === 'payments' && (
            <div className="md-two-col-wide">
              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <ShieldCheck size={18} />
                    <h2>{cd.paymentsTitle}</h2>
                  </div>
                  <div className="md-filter-pills">
                    {(['ALL', 'PASS', 'WARN', 'BLOCK'] as TxnFilter[]).map((f) => (
                      <button
                        key={f}
                        type="button"
                        className={`md-filter-btn ${filter === f ? 'is-active' : ''}`}
                        onClick={() => setFilter(f)}
                      >
                        {f === 'ALL'
                          ? `${cd.filterAll} (${data.payment_summary.total_count})`
                          : f === 'PASS'
                            ? `${cd.filterPass} (${data.payment_summary.genuine_count})`
                            : f === 'WARN'
                              ? `${cd.filterWarn} (${data.payment_summary.flagged_count})`
                              : `${cd.filterBlock} (${data.payment_summary.blocked_count})`}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="md-search-bar">
                  <Search size={15} />
                  <input
                    type="text"
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    placeholder={cd.searchPlaceholder}
                  />
                </div>

                <div className="md-table-wrap">
                  <table className="md-table">
                    <thead>
                      <tr>
                        <th>{cd.thTxn}</th>
                        <th>{cd.thPayee}</th>
                        <th>{cd.thAmount}</th>
                        <th>{cd.thDecision}</th>
                        <th>{cd.thScore}</th>
                        <th>{cd.thAction}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {filteredTxns.length === 0 ? (
                        <tr>
                          <td colSpan={6} className="md-table-empty">
                            No transactions match this filter.
                          </td>
                        </tr>
                      ) : (
                        filteredTxns.slice(0, 30).map((t) => (
                          <tr
                            key={t.txn_id}
                            className={selectedTxn?.txn_id === t.txn_id ? 'is-selected' : ''}
                          >
                            <td><code>{t.txn_id.slice(0, 12)}</code></td>
                            <td>
                              <strong>{t.payee_name || t.payee_vpa}</strong>
                              <div className="md-row-sub"><code>{t.payee_vpa}</code></div>
                            </td>
                            <td><strong>{formatInr(t.amount)}</strong></td>
                            <td>
                              <span className={`md-status md-status--${t.decision.toLowerCase()}`}>
                                {t.decision === 'PASS' && <CheckCircle2 size={13} />}
                                {t.decision === 'WARN' && <AlertTriangle size={13} />}
                                {t.decision === 'BLOCK' && <XCircle size={13} />}
                                {t.decision === 'PASS' ? 'GENUINE' : t.decision === 'WARN' ? 'FLAGGED' : 'BLOCKED'}
                              </span>
                            </td>
                            <td>{t.risk_score}/100</td>
                            <td>
                              <button
                                type="button"
                                className="md-link-btn"
                                onClick={() => setSelectedTxn(t)}
                              >
                                Inspect
                              </button>
                            </td>
                          </tr>
                        ))
                      )}
                    </tbody>
                  </table>
                </div>
              </div>

              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <Banknote size={18} />
                    <h2>Transaction Audit Drawer</h2>
                  </div>
                  {selectedTxn && (
                    <span className={`md-status md-status--${selectedTxn.decision.toLowerCase()}`}>
                      {selectedTxn.decision === 'PASS' ? 'GENUINE' : selectedTxn.decision}
                    </span>
                  )}
                </div>
                {!selectedTxn ? (
                  <p className="md-empty-sm">
                    Select any transaction row to verify its settlement status, anomaly signals, or file a zero-liability dispute.
                  </p>
                ) : (
                  <div className="md-inspector">
                    <div className="md-inspector__grid">
                      <div>
                        <span className="md-row-sub">Transaction ID</span>
                        <strong><code>{selectedTxn.txn_id}</code></strong>
                      </div>
                      <div>
                        <span className="md-row-sub">Amount &amp; Rail</span>
                        <strong>{formatInr(selectedTxn.amount)} ({selectedTxn.txn_type.toUpperCase()})</strong>
                      </div>
                      <div>
                        <span className="md-row-sub">Payee VPA</span>
                        <strong><code>{selectedTxn.payee_vpa}</code></strong>
                      </div>
                      <div>
                        <span className="md-row-sub">Risk Score</span>
                        <strong>{selectedTxn.risk_score}/100 · {selectedTxn.scam_type}</strong>
                      </div>
                    </div>

                    <div className="md-inspector__section">
                      <span className="md-row-sub">Why Flagged / Approved</span>
                      <ul className="md-reason-list">
                        {selectedTxn.reasons.length === 0 ? (
                          <li>Verified payee history &amp; normal velocity pattern.</li>
                        ) : (
                          selectedTxn.reasons.map((r, idx) => (
                            <li key={idx}>
                              {String((r as { title?: string; detail?: string }).title || (r as { detail?: string }).detail || JSON.stringify(r))}
                            </li>
                          ))
                        )}
                      </ul>
                    </div>

                    <div className="md-chip-row">
                      <button
                        type="button"
                        className="btn btn--card"
                        onClick={async () => {
                          await submitFeedback(selectedTxn.txn_id, 'legit');
                          flash('Marked genuine in your trusted payee history.');
                        }}
                      >
                        Mark as Legit
                      </button>
                      <button
                        type="button"
                        className="btn btn--primary"
                        onClick={() => onOpenComplaintForTxn?.(selectedTxn.txn_id)}
                      >
                        Report Unauthorized / Scam
                      </button>
                    </div>
                  </div>
                )}
              </div>
            </div>
          )}

          {/* SECTION 2: CONNECTED ACCOUNTS, BALANCE CHECKING & AUTOPAY */}
          {section === 'accounts' && (
            <div className="md-two-col">
              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <Building2 size={18} />
                    <h2>Connected Accounts &amp; Balance Check ({data.accounts.length})</h2>
                  </div>
                  <button
                    type="button"
                    className="md-link-btn"
                    onClick={() => setShowLinkForm((v) => !v)}
                  >
                    <Plus size={14} /> Link Account
                  </button>
                </div>

                {showLinkForm && (
                  <form onSubmit={handleLinkAccount} className="md-form md-subbox">
                    <div className="md-form-row">
                      <label className="md-field">
                        <span>Bank Name</span>
                        <input value={newBank} onChange={(e) => setNewBank(e.target.value)} required />
                      </label>
                      <label className="md-field">
                        <span>Account Last 4</span>
                        <input value={newLast4} onChange={(e) => setNewLast4(e.target.value)} maxLength={4} required />
                      </label>
                    </div>
                    <div className="md-form-row">
                      <label className="md-field">
                        <span>UPI ID</span>
                        <input value={newUpi} onChange={(e) => setNewUpi(e.target.value)} placeholder="name@okaxis" required />
                      </label>
                      <label className="md-field">
                        <span>IFSC</span>
                        <input value={newIfsc} onChange={(e) => setNewIfsc(e.target.value)} required />
                      </label>
                    </div>
                    <button type="submit" className="btn btn--primary">Verify &amp; Link Bank</button>
                  </form>
                )}

                <div className="md-list">
                  {data.accounts.map((acc) => {
                    const checkedAt = revealedAccounts[acc.account_id];
                    return (
                      <div key={acc.account_id} className="md-spam-item">
                        <div className="md-row-title" style={{ justifyContent: 'space-between' }}>
                          <div className="md-row-title">
                            <strong>{acc.bank_name}</strong>
                            {acc.is_primary && <span className="md-pill md-pill--good">Primary</span>}
                            <span className={`md-pill ${acc.status === 'FROZEN' ? 'md-pill--warn' : 'md-pill--info'}`}>
                              {acc.status}
                            </span>
                          </div>
                          <strong>{checkedAt ? formatInr(acc.balance) : '₹ •••,•••'}</strong>
                        </div>
                        <div className="md-row-sub" style={{ margin: '4px 0 8px' }}>
                          {acc.masked_account} · IFSC {acc.ifsc} · <code>{acc.upi_id}</code>
                          {checkedAt ? ` · Checked ${checkedAt}` : ''}
                        </div>
                        <div className="md-chip-row">
                          <button
                            type="button"
                            className="md-link-btn"
                            onClick={() => void handleAccountAction(acc.account_id, 'CHECK_BALANCE')}
                          >
                            Check Balance
                          </button>
                          {!acc.is_primary && (
                            <button
                              type="button"
                              className="md-link-btn"
                              onClick={() => void handleAccountAction(acc.account_id, 'SET_PRIMARY')}
                            >
                              Set Primary
                            </button>
                          )}
                          <button
                            type="button"
                            className="md-link-btn"
                            onClick={() =>
                              void handleAccountAction(
                                acc.account_id,
                                acc.status === 'FROZEN' ? 'UNFREEZE' : 'FREEZE'
                              )
                            }
                          >
                            {acc.status === 'FROZEN' ? 'Unfreeze UPI' : 'Freeze UPI'}
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>

              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <CreditCard size={18} />
                    <h2>UPI AutoPay Mandates ({data.autopay_mandates.length})</h2>
                  </div>
                  <button
                    type="button"
                    className="md-link-btn"
                    onClick={() => setShowAutoPayForm((v) => !v)}
                  >
                    <Plus size={14} /> New Mandate
                  </button>
                </div>

                {showAutoPayForm && (
                  <form onSubmit={handleCreateAutoPay} className="md-form md-subbox">
                    <div className="md-form-row">
                      <label className="md-field">
                        <span>Merchant Name</span>
                        <input value={apMerchant} onChange={(e) => setApMerchant(e.target.value)} placeholder="JioFiber Postpaid" required />
                      </label>
                      <label className="md-field">
                        <span>Merchant VPA</span>
                        <input value={apVpa} onChange={(e) => setApVpa(e.target.value)} placeholder="jio.autopay@paytm" required />
                      </label>
                    </div>
                    <div className="md-form-row">
                      <label className="md-field">
                        <span>Max Amount (₹)</span>
                        <input type="number" min={1} max={100000} value={apMax} onChange={(e) => setApMax(e.target.value)} required />
                      </label>
                      <label className="md-field">
                        <span>Category</span>
                        <select value={apCat} onChange={(e) => setApCat(e.target.value)}>
                          <option value="Utility Bill">Utility Bill</option>
                          <option value="Mutual Fund SIP">Mutual Fund SIP</option>
                          <option value="Insurance">Insurance</option>
                          <option value="Subscription">Subscription</option>
                        </select>
                      </label>
                    </div>
                    <label className="md-field">
                      <span>Frequency</span>
                      <select value={apFreq} onChange={(e) => setApFreq(e.target.value)}>
                        <option value="MONTHLY">Monthly</option>
                        <option value="WEEKLY">Weekly</option>
                        <option value="AS_PRESENTED">As Presented</option>
                      </select>
                    </label>
                    <button type="submit" className="btn btn--primary">Authorize AutoPay Mandate</button>
                  </form>
                )}

                <div className="md-list">
                  {data.autopay_mandates.map((m) => (
                    <div key={m.mandate_id} className="md-list-row">
                      <div>
                        <div className="md-row-title">
                          <strong>{m.merchant_name}</strong>
                          <span className="md-pill">{m.category}</span>
                          {m.max_amount > 15000 && (
                            <span className="md-pill md-pill--warn">RBI AFA Required &gt;₹15k</span>
                          )}
                        </div>
                        <div className="md-row-sub">
                          <code>{m.merchant_vpa}</code> · Max {formatInr(m.max_amount)} / {m.frequency.toLowerCase()} · Next: {m.next_debit_date}
                        </div>
                      </div>
                      <div className="md-chip-row">
                        <button
                          type="button"
                          className={`md-toggle ${m.enabled ? 'md-toggle--on' : ''}`}
                          disabled={togglingId === m.mandate_id}
                          onClick={() => void handleToggleAutoPay(m.mandate_id, !m.enabled)}
                        >
                          {m.enabled ? 'Enabled' : 'Disabled'}
                        </button>
                        <button
                          type="button"
                          className="md-link-btn"
                          title="Revoke Mandate Permanently"
                          onClick={() => void handleRevokeAutoPay(m.mandate_id)}
                        >
                          <Trash2 size={13} />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}

          {/* SECTION 3: CUSTOMER SUPPORT -> FLAGGED MSGS & SPAMS + HUMAN LIVE SUPPORT */}
          {section === 'support' && (
            <>
            {voiceAgentAvailable && (
              <div className="md-card md-voice-card">
                {!dpdpAllowed && (
                  <p className="md-voice-card__consent">
                    The voice assistant sends your voice to ElevenLabs, so it needs AI processing consent.{' '}
                    <button type="button" className="md-link-btn" onClick={() => onToggleDpdp(true)}>
                      Allow AI processing
                    </button>
                  </p>
                )}
                <VoiceAssistant
                  lang={lang}
                  userId={userId}
                  consent={dpdpAllowed}
                  customerName={customerName}
                />
              </div>
            )}
            <div className="md-two-col">
              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <MessageSquareWarning size={18} />
                    <h2>Flagged Messages &amp; Spam Analyzer</h2>
                  </div>
                  <span className="md-pill md-pill--warn">{data.spam_messages.length} items</span>
                </div>

                <form onSubmit={handleReportSpam} className="md-form md-subbox">
                  <div className="md-form-row">
                    <label className="md-field">
                      <span>Sender Number / Handle</span>
                      <input
                        value={spamSender}
                        onChange={(e) => setSpamSender(e.target.value)}
                        placeholder="+91-98XXX-12345 or VM-BANK"
                        required
                      />
                    </label>
                    <label className="md-field">
                      <span>Channel</span>
                      <select value={spamChannel} onChange={(e) => setSpamChannel(e.target.value)}>
                        <option value="SMS">SMS</option>
                        <option value="WHATSAPP">WhatsApp</option>
                        <option value="CALL_ALERT">Voice Call Claim</option>
                      </select>
                    </label>
                  </div>
                  <label className="md-field">
                    <span>Paste Suspicious Message / Link</span>
                    <textarea
                      rows={2}
                      value={spamContent}
                      onChange={(e) => setSpamContent(e.target.value)}
                      placeholder="Paste SMS or WhatsApp text to check against phishing/digital-arrest signatures…"
                      required
                    />
                  </label>
                  <button type="submit" className="btn btn--primary">Scan &amp; Flag Spam</button>
                </form>

                <div className="md-list">
                  {data.spam_messages.map((msg) => (
                    <div key={msg.msg_id} className="md-spam-item">
                      <div className="md-row-title" style={{ justifyContent: 'space-between' }}>
                        <strong>{msg.sender} ({msg.channel})</strong>
                        <span className={`md-status ${msg.risk_score >= 85 ? 'md-status--block' : 'md-status--warn'}`}>
                          {msg.detected_category} · {msg.risk_score}/100
                        </span>
                      </div>
                      <p className="md-spam-snippet">{msg.content}</p>
                      <div className="md-chip-row">
                        <span className="md-pill md-pill--info">{msg.action_status}</span>
                        <button
                          type="button"
                          className="md-link-btn"
                          onClick={() => void handleSpamAction(msg.msg_id, 'BLOCKED_SENDER')}
                        >
                          Block Sender
                        </button>
                        <button
                          type="button"
                          className="md-link-btn"
                          onClick={() => void handleSpamAction(msg.msg_id, 'MARKED_SAFE')}
                        >
                          Mark Safe
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <Headphones size={18} />
                    <h2>Human Live Support Desk (No AI Agents)</h2>
                  </div>
                  <span className="md-pill md-pill--good">Verified Specialists</span>
                </div>

                {/* Live Chat Thread with Company Human Specialist */}
                {activeTicket && (
                  <div className="md-chat-box">
                    <div className="md-chat-head">
                      <div>
                        <strong>{activeTicket.ticket_id} · {activeTicket.subject}</strong>
                        <div className="md-row-sub">
                          {activeTicket.assigned_agent || 'Queued for Fraud Specialist'} · Status: {activeTicket.status}
                        </div>
                      </div>
                      <select
                        value={activeTicket.ticket_id}
                        onChange={(e) => setActiveTicketId(e.target.value)}
                      >
                        {data.support_tickets.map((t) => (
                          <option key={t.ticket_id} value={t.ticket_id}>
                            {t.ticket_id} ({t.status})
                          </option>
                        ))}
                      </select>
                    </div>
                    <div className="md-chat-thread">
                      {activeTicket.messages.map((m) => (
                        <div
                          key={m.id}
                          className={`md-chat-msg ${m.sender_role === 'CUSTOMER' ? 'is-customer' : 'is-agent'}`}
                        >
                          <div className="md-chat-meta">{m.sender_name}</div>
                          <div>{m.body}</div>
                        </div>
                      ))}
                    </div>
                    <form onSubmit={handleSendChat} className="md-chat-input">
                      <input
                        type="text"
                        value={chatReply}
                        onChange={(e) => setChatReply(e.target.value)}
                        placeholder="Message our human support specialist…"
                      />
                      <button type="submit" className="btn btn--primary">
                        <Send size={14} /> Send
                      </button>
                    </form>
                  </div>
                )}

                <form onSubmit={handleSubmitTicket} className="md-form" style={{ marginTop: 14 }}>
                  <h3 style={{ margin: 0, fontSize: '0.92rem', color: 'var(--color-paytm-navy)' }}>
                    Open New Support Ticket
                  </h3>
                  <div className="md-form-row">
                    <label className="md-field">
                      <span>Category</span>
                      <select value={ticketCategory} onChange={(e) => setTicketCategory(e.target.value)}>
                        <option value="SUSPICIOUS_SMS">Flagged Message / Spam</option>
                        <option value="UNAUTHORIZED_FRAUD">Unauthorized Debit (4h SLA)</option>
                        <option value="AUTOPAY_ISSUE">UPI AutoPay Issue</option>
                        <option value="KYC_GRIEVANCE">RBI Grievance</option>
                      </select>
                    </label>
                    <label className="md-field">
                      <span>Channel</span>
                      <select value={ticketChannel} onChange={(e) => setTicketChannel(e.target.value)}>
                        <option value="HUMAN_CHAT">Human Live Chat</option>
                        <option value="PHONE_CALLBACK">Priority Phone Callback</option>
                        <option value="NODAL_OFFICER">Nodal Officer</option>
                      </select>
                    </label>
                  </div>
                  <div className="md-form-row">
                    <label className="md-field">
                      <span>Subject</span>
                      <input value={ticketSubject} onChange={(e) => setTicketSubject(e.target.value)} required />
                    </label>
                    <label className="md-field">
                      <span>Txn ID (Optional)</span>
                      <input value={ticketTxnId} onChange={(e) => setTicketTxnId(e.target.value)} placeholder="txn_..." />
                    </label>
                  </div>
                  <label className="md-field">
                    <span>Details</span>
                    <textarea rows={2} value={ticketMessage} onChange={(e) => setTicketMessage(e.target.value)} required />
                  </label>
                  <button type="submit" className="btn btn--card">Create Support Ticket</button>
                </form>
              </div>
            </div>
            </>
          )}

          {/* SECTION 4: RBI, NPCI & DPDP REGULATORY CONTROLS */}
          {section === 'rbi' && (
            <div className="md-two-col">
              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <Lock size={18} />
                    <h2>RBI &amp; NPCI Transaction Limits</h2>
                  </div>
                  <span className="md-pill md-pill--good">Persisted</span>
                </div>
                <form onSubmit={handleSaveRbiSettings} className="md-form">
                  <div className="md-form-row">
                    <label className="md-field">
                      <span>Daily UPI Cap (NPCI Max ₹1,00,000)</span>
                      <input
                        type="number"
                        min={1000}
                        max={100000}
                        value={dailyCap}
                        onChange={(e) => setDailyCap(Number(e.target.value))}
                      />
                    </label>
                    <label className="md-field">
                      <span>Per-Transaction Cap (₹)</span>
                      <input
                        type="number"
                        min={500}
                        max={dailyCap}
                        value={perTxnCap}
                        onChange={(e) => setPerTxnCap(Number(e.target.value))}
                      />
                    </label>
                  </div>
                  <label className="md-switch-row">
                    <input
                      type="checkbox"
                      checked={blockCollect}
                      onChange={(e) => setBlockCollect(e.target.checked)}
                    />
                    <span>
                      <strong>Block Incoming UPI Collect Requests</strong> (Prevents QR/Collect pull scams)
                    </span>
                  </label>
                  <label className="md-switch-row">
                    <input
                      type="checkbox"
                      checked={intlUpi}
                      onChange={(e) => setIntlUpi(e.target.checked)}
                    />
                    <span>
                      <strong>Enable UPI International Roaming</strong> (RBI requires explicit opt-in)
                    </span>
                  </label>
                  <button type="submit" className="btn btn--primary">Save RBI Security Controls</button>
                </form>
              </div>

              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <ShieldCheck size={18} />
                    <h2>Statutory Rights &amp; DPDP Act 2023</h2>
                  </div>
                  <button
                    type="button"
                    className={`md-toggle ${dpdpAllowed ? 'md-toggle--on' : ''}`}
                    onClick={() => onToggleDpdp(!dpdpAllowed)}
                  >
                    DPDP Consent: {dpdpAllowed ? 'Granted' : 'Withdrawn'}
                  </button>
                </div>
                <div className="md-list">
                  <div className="md-spam-item">
                    <strong>RBI Zero-Liability Circular (DBR.No.Leg.BC.78)</strong>
                    <p className="md-row-sub">
                      Zero customer liability if unauthorized electronic banking fraud is reported within {data.rbi_controls.zero_liability_window_days} working days.
                    </p>
                  </div>
                  <div className="md-spam-item">
                    <strong>24-Hour New Beneficiary Cooling-Off</strong>
                    <p className="md-row-sub">
                      Transfers to first-time VPAs above risk threshold undergo {data.rbi_controls.cooling_off_new_payee_hours}-hour cooling-off / ₹5,000 cap.
                    </p>
                  </div>
                  <div className="md-spam-item">
                    <strong>1930 Cyber Crime &amp; RBI Integrated Ombudsman</strong>
                    <p className="md-row-sub">
                      Dial <code>1930</code> immediately for financial fraud. Unresolved grievances over {data.rbi_controls.ombudsman_escalation_days} days escalate directly to RBI CMS.
                    </p>
                  </div>
                </div>
              </div>
            </div>
          )}
        </>
      ) : null}
    </section>
  );
}
