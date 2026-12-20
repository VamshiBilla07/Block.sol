import { useCallback, useEffect, useRef, useState } from 'react';
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Eye,
  FileText,
  Headphones,
  RefreshCw,
  Search,
  Send,
  ShieldAlert,
  ShieldBan,
  Sliders,
  XCircle,
} from 'lucide-react';
import {
  fetchAdminOverview,
  flagPayeeVpa,
  formatInr,
  overrideLiveTransaction,
  postTicketChatMessage,
  updateAdminPolicy,
  updateSupportTicketStatus,
  type AdminOverview,
  type DashboardTxn,
} from '../lib/dashboards';

type AdminSection = 'live' | 'algorithm' | 'watchlist' | 'support';
type DecisionFilter = 'ALL' | 'BLOCK' | 'WARN' | 'PASS';

export function AdminDashboard() {
  const [section, setSection] = useState<AdminSection>('live');
  const [data, setData] = useState<AdminOverview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [autoRefresh, setAutoRefresh] = useState(true);

  const [filter, setFilter] = useState<DecisionFilter>('ALL');
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedTxn, setSelectedTxn] = useState<DashboardTxn | null>(null);
  const [alertTxn, setAlertTxn] = useState<DashboardTxn | null>(null);
  const seenFlaggedRef = useRef<Set<string>>(new Set());
  const [pendingOverride, setPendingOverride] = useState<{
    txnId: string;
    action: 'HOLD_SETTLEMENT' | 'CONFIRM_FRAUD_BLOCK_VPA' | 'APPROVE_GENUINE';
    reason: string;
  } | null>(null);

  // Policy form
  const [warnThresh, setWarnThresh] = useState(40);
  const [blockThresh, setBlockThresh] = useState(75);
  const [highValThresh, setHighValThresh] = useState(25000);
  const [autoBlockCall, setAutoBlockCall] = useState(true);

  // Mule Watchlist form
  const [vpaInput, setVpaInput] = useState('');
  const [vpaName, setVpaName] = useState('');
  const [vpaReason, setVpaReason] = useState('Manual fraud ops escalation — high velocity fan-in');
  const [flagging, setFlagging] = useState(false);

  // Live Support Reply
  const [activeTicketId, setActiveTicketId] = useState<string | null>(null);
  const [agentReply, setAgentReply] = useState('');

  const load = useCallback(async () => {
    setError(null);
    try {
      const overview = await fetchAdminOverview();
      setData(overview);
      setWarnThresh(overview.policy.warn_threshold);
      setBlockThresh(overview.policy.block_threshold);
      setHighValThresh(overview.policy.high_value_threshold);
      setAutoBlockCall(overview.policy.auto_block_active_call_new_payee);
      setSelectedTxn((prev) => {
        if (prev) {
          return overview.live_transactions.find((t) => t.txn_id === prev.txn_id) ?? prev;
        }
        return overview.live_transactions[0] ?? null;
      });
      const newestFlagged = overview.live_transactions.find((t) => {
        const d = (t.decision || '').toUpperCase();
        return d === 'BLOCK' || d === 'HARD_STOP' || d === 'WARN';
      });
      if (newestFlagged && !seenFlaggedRef.current.has(newestFlagged.txn_id)) {
        seenFlaggedRef.current.add(newestFlagged.txn_id);
        setAlertTxn(newestFlagged);
      }
      setActiveTicketId((prev) => prev || overview.support_queue[0]?.ticket_id || null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load admin operations data');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (!autoRefresh) return;
    const id = window.setInterval(() => {
      void load();
    }, 3000);
    return () => window.clearInterval(id);
  }, [autoRefresh, load]);

  function flash(msg: string) {
    setNotice(msg);
    window.setTimeout(() => setNotice(null), 4000);
  }

  async function handleOverride(
    txnId: string,
    action: 'HOLD_SETTLEMENT' | 'CONFIRM_FRAUD_BLOCK_VPA' | 'APPROVE_GENUINE',
    customReason?: string
  ) {
    try {
      await overrideLiveTransaction(
        txnId,
        action,
        customReason?.trim() || 'Agent action via Fraud Ops Console'
      );
      setPendingOverride(null);
      await load();
      flash(`Transaction ${txnId.slice(0, 10)} updated (${action}).`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Override failed');
    }
  }

  async function handleSavePolicy(e: React.FormEvent) {
    e.preventDefault();
    try {
      await updateAdminPolicy({
        warn_threshold: warnThresh,
        block_threshold: blockThresh,
        high_value_threshold: highValThresh,
        auto_block_active_call_new_payee: autoBlockCall,
      });
      await load();
      flash('Risk engine policy thresholds updated & logged to RBI audit trail.');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Policy update failed');
    }
  }

  async function handleFlagPayee(e: React.FormEvent) {
    e.preventDefault();
    if (!vpaInput.trim()) return;
    setFlagging(true);
    try {
      await flagPayeeVpa({
        vpa: vpaInput.trim(),
        name: vpaName.trim() || undefined,
        mule_flag: true,
        mule_reason: vpaReason.trim() || 'Flagged by Fraud Ops Agent',
      });
      setVpaInput('');
      setVpaName('');
      await load();
      flash('Payee VPA added to live Mule Watchlist.');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to flag VPA');
    } finally {
      setFlagging(false);
    }
  }

  async function handleToggleMuleFlag(vpa: string, nextFlag: boolean) {
    try {
      await flagPayeeVpa({
        vpa,
        mule_flag: nextFlag,
        mule_reason: nextFlag ? 'Re-flagged by Fraud Ops Agent' : 'Cleared after manual audit',
      });
      await load();
      flash(`Watchlist status updated for ${vpa}.`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to update watchlist');
    }
  }

  async function handleTicketAction(ticketId: string, status: string) {
    try {
      await updateSupportTicketStatus(ticketId, status, 'Priya Nair (Fraud Ops)');
      await load();
      flash(`Ticket ${ticketId} marked ${status}.`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to update ticket status');
    }
  }

  async function handleSendAgentReply(e: React.FormEvent) {
    e.preventDefault();
    if (!activeTicketId || !agentReply.trim()) return;
    try {
      await postTicketChatMessage(activeTicketId, {
        sender_role: 'COMPANY_AGENT',
        sender_name: 'Priya Nair (Fraud Ops)',
        body: agentReply.trim(),
      });
      setAgentReply('');
      await load();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to send reply');
    }
  }

  const filteredTxns = (data?.live_transactions ?? []).filter((t) => {
    const dec = (t.decision || '').toUpperCase();
    const matchesFilter =
      filter === 'ALL'
        ? true
        : filter === 'BLOCK'
        ? dec === 'BLOCK' || dec === 'HARD_STOP'
        : dec === filter;
    const q = searchQuery.trim().toLowerCase();
    const matchesQuery =
      !q ||
      t.txn_id.toLowerCase().includes(q) ||
      t.user_id.toLowerCase().includes(q) ||
      t.payee_vpa.toLowerCase().includes(q) ||
      t.scam_type.toLowerCase().includes(q);
    return matchesFilter && matchesQuery;
  });

  const maxSignalCount = Math.max(1, ...(data?.algorithm_breakdown.map((b) => b.count) ?? [1]));
  const activeTicket =
    data?.support_queue.find((t) => t.ticket_id === activeTicketId) ??
    data?.support_queue[0] ??
    null;

  return (
    <section className="md-wrap" aria-label="Admin & Company Fraud Operations Dashboard">
      <div className="md-header">
        <div>
          <span className="md-eyebrow">Admin &amp; Company Fraud Operations Console</span>
          <h1 className="md-title">Live Transaction Monitor &amp; Anomaly Detection Engine</h1>
          <p className="md-subtitle">
            Real-time company agent console showing live transactions, how the 4-stage algorithm flags anomalies &amp; stops scams, mule watchlist controls, and live customer support.
          </p>
        </div>
        <div className="md-header__actions">
          <button
            type="button"
            className={`md-toggle ${autoRefresh ? 'md-toggle--on' : ''}`}
            onClick={() => setAutoRefresh((v) => !v)}
          >
            <Activity size={14} />
            Live Stream: {autoRefresh ? 'ON (5s)' : 'Paused'}
          </button>
          <button type="button" className="btn btn--primary" onClick={() => void load()}>
            <RefreshCw size={15} />
            Refresh
          </button>
        </div>
      </div>

      {notice && (
        <div className="cx-toast" role="status">
          <div className="cx-toast__badge">Fraud Ops</div>
          <div className="cx-toast__body">
            <strong>Audit Action Recorded</strong>
            <span>{notice}</span>
          </div>
          <button type="button" className="md-link-btn" onClick={() => setNotice(null)}>
            Dismiss
          </button>
        </div>
      )}

      {/* Real-Time Admin Fraud Alert Pop-up Notification */}
      {alertTxn && (
        <div className="cx-modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="admin-alert-title">
          <div className="cx-modal" style={{ maxWidth: '600px', borderTop: '4px solid #dc2626' }}>
            <div className="md-card__head" style={{ marginBottom: '12px' }}>
              <div className="md-card__title-row">
                <ShieldAlert size={20} color="#dc2626" />
                <h2 id="admin-alert-title" style={{ color: '#b91c1c' }}>
                  Flagged Illegitimate Transfer Detected
                </h2>
              </div>
              <span className="md-status md-status--block">
                <XCircle size={13} />
                {alertTxn.decision} · {alertTxn.risk_score}/100
              </span>
            </div>

            <div
              style={{
                padding: '10px 12px',
                borderRadius: '8px',
                backgroundColor: 'rgba(220, 38, 38, 0.08)',
                border: '1px solid rgba(220, 38, 38, 0.25)',
                color: '#991b1b',
                fontSize: '0.85rem',
                fontWeight: 700,
                marginBottom: '14px',
              }}
            >
              Settlement Held: ₹0.00 moved — money did NOT enter or leave the account.
            </div>

            <div className="md-inspector__grid" style={{ marginBottom: '14px' }}>
              <div>
                <span className="md-row-sub">Customer Account Holder</span>
                <strong>
                  {alertTxn.user_id.startsWith('u_demo_1') ? 'Arjun Mehta' : alertTxn.user_id} ({alertTxn.user_id})
                </strong>
                <div className="md-row-sub">
                  {alertTxn.user_id.startsWith('u_demo_1')
                    ? 'HDFC Bank · XXXX-XXXX-4821 · arjun.mehta@okhdfcbank (IFSC: HDFC0001042)'
                    : 'Linked UPI Account Verified'}
                </div>
              </div>
              <div>
                <span className="md-row-sub">Payee / Counterparty UPI ID</span>
                <strong>{alertTxn.payee_name || 'Unknown Payee'}</strong>
                <div className="md-row-sub"><code>{alertTxn.payee_vpa}</code></div>
              </div>
              <div>
                <span className="md-row-sub">Payment Method &amp; Amount</span>
                <strong>
                  {alertTxn.txn_type === 'collect' ? 'UPI Collect Request' : 'UPI Send'} · {formatInr(alertTxn.amount)}
                </strong>
              </div>
              <div>
                <span className="md-row-sub">Transaction ID &amp; Scam Vector</span>
                <strong><code>{alertTxn.txn_id}</code></strong>
                <div className="md-row-sub">{alertTxn.scam_type} · Score {alertTxn.model_score} → {alertTxn.risk_score}/100</div>
              </div>
              <div>
                <span className="md-row-sub">Device Context &amp; Guardrails</span>
                <strong>
                  {alertTxn.on_active_call ? 'ON ACTIVE CALL' : 'Idle'} · Cool-off {alertTxn.cooloff_seconds}s
                </strong>
                <div className="md-row-sub">
                  {alertTxn.guardrails.length > 0 ? alertTxn.guardrails.join(', ') : 'ML + LLM Scorer'}
                </div>
              </div>
              <div>
                <span className="md-row-sub">Note / Message</span>
                <strong>{alertTxn.note || alertTxn.shared_message || 'None'}</strong>
              </div>
            </div>

            {alertTxn.reasons.length > 0 && (
              <div style={{ marginBottom: '14px', fontSize: '0.82rem' }}>
                <strong>Flagged Reasons:</strong>
                <ul style={{ margin: '6px 0 0 18px', padding: 0 }}>
                  {alertTxn.reasons.slice(0, 4).map((r, idx) => (
                    <li key={idx}>
                      {String(r.label || r.code || 'Risk signal')}
                    </li>
                  ))}
                </ul>
              </div>
            )}

            <div className="md-chip-row">
              <button
                type="button"
                className="btn btn--danger"
                onClick={() => {
                  const id = alertTxn.txn_id;
                  setAlertTxn(null);
                  void handleOverride(id, 'CONFIRM_FRAUD_BLOCK_VPA', 'Blocked from Admin real-time alert popup');
                }}
              >
                Confirm Fraud &amp; Block VPA
              </button>
              <button
                type="button"
                className="btn btn--primary"
                onClick={() => {
                  const id = alertTxn.txn_id;
                  setAlertTxn(null);
                  void handleOverride(id, 'HOLD_SETTLEMENT', 'Settlement held from Admin alert popup');
                }}
              >
                Hold Settlement
              </button>
              <button
                type="button"
                className="btn btn--card"
                onClick={() => {
                  setSelectedTxn(alertTxn);
                  setSection('live');
                  setAlertTxn(null);
                }}
              >
                Inspect Trace
              </button>
              <button
                type="button"
                className="btn btn--card"
                onClick={() => setAlertTxn(null)}
              >
                Dismiss
              </button>
            </div>
          </div>
        </div>
      )}

      {pendingOverride && (
        <div className="cx-modal-backdrop" role="dialog" aria-modal="true">
          <div className="cx-modal">
            <div className="md-card__head">
              <div className="md-card__title-row">
                <ShieldAlert size={18} />
                <h2>Confirm Regulatory Override</h2>
              </div>
              <span className="md-pill md-pill--warn">RBI Audited</span>
            </div>
            <p className="md-row-sub" style={{ marginBottom: 12 }}>
              Action: <strong>{pendingOverride.action.replaceAll('_', ' ')}</strong> on{' '}
              <code>{pendingOverride.txnId}</code>
            </p>
            <label className="md-field" style={{ marginBottom: 14 }}>
              <span>Mandatory Audit Reason</span>
              <input
                type="text"
                value={pendingOverride.reason}
                onChange={(e) =>
                  setPendingOverride({ ...pendingOverride, reason: e.target.value })
                }
              />
            </label>
            <div className="md-chip-row">
              <button
                type="button"
                className="btn btn--primary"
                onClick={() =>
                  void handleOverride(
                    pendingOverride.txnId,
                    pendingOverride.action,
                    pendingOverride.reason
                  )
                }
              >
                Confirm &amp; Log Action
              </button>
              <button
                type="button"
                className="btn btn--card"
                onClick={() => setPendingOverride(null)}
              >
                Cancel
              </button>
            </div>
          </div>
        </div>
      )}

      {error && (
        <div className="md-banner md-banner--error" role="alert">
          <AlertTriangle size={16} />
          <span>{error}</span>
        </div>
      )}

      {loading && !data ? (
        <div className="md-card md-empty">Loading Fraud Operations Center…</div>
      ) : data ? (
        <>
          {/* Ops KPI Strip */}
          <div className="md-kpi-grid">
            <div className="md-card md-kpi">
              <span className="md-kpi__label">Live Transactions Monitored</span>
              <strong className="md-kpi__value">{data.total_checked}</strong>
              <span className="md-kpi__meta">
                Avg pre-auth latency: <strong>{data.avg_latency_ms.toFixed(0)} ms</strong>
              </span>
            </div>
            <div className="md-card md-kpi">
              <span className="md-kpi__label">Anomalies Stopped</span>
              <strong className="md-kpi__value md-kpi__value--danger">
                {data.total_blocked} Blocked
              </strong>
              <span className="md-kpi__meta">
                {data.total_warned} Warned · {data.total_passed} Genuine Passed
              </span>
            </div>
            <div className="md-card md-kpi">
              <span className="md-kpi__label">Exposure Protected</span>
              <strong className="md-kpi__value md-kpi__value--good">
                {formatInr(data.total_protected_amount)}
              </strong>
              <span className="md-kpi__meta">Intercepted before UPI PIN / settlement</span>
            </div>
            <div className="md-card md-kpi">
              <span className="md-kpi__label">Mule Watchlist &amp; Queue</span>
              <strong className="md-kpi__value">
                {data.mule_watch.filter((m) => m.mule_flag).length} VPAs
              </strong>
              <span className="md-kpi__meta">
                {data.support_queue.filter((t) => t.status !== 'RESOLVED').length} open tickets ·{' '}
                {data.complaint_count} complaints
              </span>
            </div>
          </div>

          {/* Admin Sub-Nav */}
          <div className="md-subnav" role="tablist" aria-label="Admin sections">
            <button
              type="button"
              role="tab"
              aria-selected={section === 'live'}
              className={`md-subnav__btn ${section === 'live' ? 'is-active' : ''}`}
              onClick={() => setSection('live')}
            >
              <Activity size={16} />
              Live Monitoring &amp; Trace ({data.live_transactions.length})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={section === 'algorithm'}
              className={`md-subnav__btn ${section === 'algorithm' ? 'is-active' : ''}`}
              onClick={() => setSection('algorithm')}
            >
              <Sliders size={16} />
              How Algorithm Flags &amp; Policy
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={section === 'watchlist'}
              className={`md-subnav__btn ${section === 'watchlist' ? 'is-active' : ''}`}
              onClick={() => setSection('watchlist')}
            >
              <ShieldBan size={16} />
              Mule Watchlist ({data.mule_watch.filter((m) => m.mule_flag).length})
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={section === 'support'}
              className={`md-subnav__btn ${section === 'support' ? 'is-active' : ''}`}
              onClick={() => setSection('support')}
            >
              <Headphones size={16} />
              Live Support &amp; RBI Audit ({data.support_queue.length})
            </button>
          </div>

          {/* SECTION 1: LIVE MONITORING + TRANSACTION TRACE & AGENT OVERRIDES */}
          {section === 'live' && (
            <>
              {/* 4-Stage Pipeline Banner */}
              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <ShieldAlert size={18} />
                    <h2>Pre-Transaction Fraud Interception Pipeline</h2>
                  </div>
                  <span className="md-pill md-pill--info">
                    Thresholds: WARN ≥ {data.policy.warn_threshold} · BLOCK ≥ {data.policy.block_threshold}
                  </span>
                </div>
                <div className="md-pipeline-grid">
                  <div className="md-pipe-step">
                    <span className="md-pipe-num">1</span>
                    <strong>Feature &amp; Call Telemetry</strong>
                    <p>Extracts amount z-score, velocity, night hour, new payee, &amp; active phone call coercion.</p>
                  </div>
                  <div className="md-pipe-step">
                    <span className="md-pipe-num">2</span>
                    <strong>Mule Graph Intelligence</strong>
                    <p>Checks destination VPA fan-in ratio, shared device clusters, &amp; prior community reports.</p>
                  </div>
                  <div className="md-pipe-step">
                    <span className="md-pipe-num">3</span>
                    <strong>Calibrated ML Scorer</strong>
                    <p>Combines tabular &amp; text signals into a calibrated probability score (0–100) in &lt;20ms.</p>
                  </div>
                  <div className="md-pipe-step">
                    <span className="md-pipe-num">4</span>
                    <strong>RBI &amp; Scam Guardrails</strong>
                    <p>Hard overrides for Digital Arrest, KYC Collect traps, &amp; Mule VPAs with mandatory cool-off.</p>
                  </div>
                </div>
              </div>

              <div className="md-two-col-wide">
                <div className="md-card">
                  <div className="md-card__head">
                    <div className="md-card__title-row">
                      <Activity size={18} />
                      <h2>Live Transaction Feed</h2>
                    </div>
                    <div className="md-filter-pills">
                      {(['ALL', 'BLOCK', 'WARN', 'PASS'] as DecisionFilter[]).map((f) => (
                        <button
                          key={f}
                          type="button"
                          className={`md-filter-btn ${filter === f ? 'is-active' : ''}`}
                          onClick={() => setFilter(f)}
                        >
                          {f}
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
                      placeholder="Filter live feed by VPA, User ID, Txn ID, or Scam Vector…"
                    />
                  </div>

                  <div className="md-table-wrap">
                    <table className="md-table">
                      <thead>
                        <tr>
                          <th>Txn ID</th>
                          <th>User</th>
                          <th>Payee UPI ID</th>
                          <th>Method</th>
                          <th>Amount</th>
                          <th>Score</th>
                          <th>Decision</th>
                          <th>Scam Vector</th>
                          <th>Trace</th>
                        </tr>
                      </thead>
                      <tbody>
                        {filteredTxns.map((t) => (
                          <tr
                            key={t.txn_id}
                            className={selectedTxn?.txn_id === t.txn_id ? 'is-selected' : ''}
                          >
                            <td><code>{t.txn_id.slice(0, 11)}</code></td>
                            <td>
                              <strong>{t.user_id}</strong>
                            </td>
                            <td>
                              <strong>{t.payee_name || 'Merchant / P2P'}</strong>
                              <div className="md-row-sub"><code>{t.payee_vpa}</code></div>
                            </td>
                            <td>
                              <span className="md-pill">
                                {t.txn_type === 'collect' ? 'UPI Collect' : 'UPI Send'}
                              </span>
                            </td>
                            <td><strong>{formatInr(t.amount)}</strong></td>
                            <td>{t.model_score} → <strong>{t.risk_score}</strong></td>
                            <td>
                              <span
                                className={`md-status md-status--${
                                  t.decision === 'HARD_STOP' ? 'block' : t.decision.toLowerCase()
                                }`}
                              >
                                {t.decision === 'PASS' && <CheckCircle2 size={13} />}
                                {t.decision === 'WARN' && <AlertTriangle size={13} />}
                                {(t.decision === 'BLOCK' || t.decision === 'HARD_STOP') && <XCircle size={13} />}
                                {t.decision}
                              </span>
                            </td>
                            <td>{t.scam_type}</td>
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
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>

                <div className="md-card">
                  <div className="md-card__head">
                    <div className="md-card__title-row">
                      <Eye size={18} />
                      <h2>Anomaly Trace &amp; Agent Actions</h2>
                    </div>
                    {selectedTxn && (
                      <span className={`md-status md-status--${selectedTxn.decision.toLowerCase()}`}>
                        {selectedTxn.decision}
                      </span>
                    )}
                  </div>
                  {!selectedTxn ? (
                    <p className="md-empty-sm">Select a live transaction to inspect or override.</p>
                  ) : (
                    <div className="md-inspector">
                      <div className="md-inspector__grid">
                        <div>
                          <span className="md-row-sub">Txn ID</span>
                          <strong><code>{selectedTxn.txn_id}</code></strong>
                        </div>
                        <div>
                          <span className="md-row-sub">Payee VPA</span>
                          <strong><code>{selectedTxn.payee_vpa}</code></strong>
                        </div>
                        <div>
                          <span className="md-row-sub">ML Score → Final</span>
                          <strong>{selectedTxn.model_score} → {selectedTxn.risk_score}/100</strong>
                        </div>
                        <div>
                          <span className="md-row-sub">Active Call / Cool-Off</span>
                          <strong>{selectedTxn.on_active_call ? 'ON CALL' : 'Idle'} · {selectedTxn.cooloff_seconds}s</strong>
                        </div>
                      </div>

                      <div className="md-inspector__section">
                        <span className="md-row-sub">Company Agent Manual Overrides (Logged)</span>
                        <div className="md-chip-row">
                          <button
                            type="button"
                            className="md-link-btn"
                            onClick={() =>
                              setPendingOverride({
                                txnId: selectedTxn.txn_id,
                                action: 'HOLD_SETTLEMENT',
                                reason: 'Suspicious anomaly pattern — holding pre-settlement',
                              })
                            }
                          >
                            Hold Settlement
                          </button>
                          <button
                            type="button"
                            className="md-link-btn"
                            onClick={() =>
                              setPendingOverride({
                                txnId: selectedTxn.txn_id,
                                action: 'CONFIRM_FRAUD_BLOCK_VPA',
                                reason: 'Confirmed APP scam — VPA added to Mule Watchlist',
                              })
                            }
                          >
                            Confirm Fraud &amp; Block VPA
                          </button>
                          <button
                            type="button"
                            className="md-link-btn"
                            onClick={() =>
                              setPendingOverride({
                                txnId: selectedTxn.txn_id,
                                action: 'APPROVE_GENUINE',
                                reason: 'Verified genuine customer transfer after review',
                              })
                            }
                          >
                            Approve Genuine
                          </button>
                        </div>
                      </div>

                      <div className="md-inspector__section">
                        <span className="md-row-sub">Guardrails Triggered</span>
                        <div className="md-chip-row">
                          {selectedTxn.guardrails.length === 0 ? (
                            <span className="md-pill">None (Clean)</span>
                          ) : (
                            selectedTxn.guardrails.map((g) => (
                              <span key={g} className="md-pill md-pill--warn">{g}</span>
                            ))
                          )}
                        </div>
                      </div>

                      <div className="md-inspector__section">
                        <span className="md-row-sub">Feature Vector Snapshot</span>
                        <pre className="md-json">{JSON.stringify(selectedTxn.features, null, 2)}</pre>
                      </div>
                    </div>
                  )}
                </div>
              </div>
            </>
          )}

          {/* SECTION 2: ALGORITHM BREAKDOWN & RISK POLICY */}
          {section === 'algorithm' && (
            <div className="md-two-col">
              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <ShieldAlert size={18} />
                    <h2>Anomaly Signals &amp; Scam Vectors Flagged</h2>
                  </div>
                  <span className="md-pill md-pill--info">Live Telemetry</span>
                </div>
                <div className="md-bars">
                  {data.algorithm_breakdown.map((item) => (
                    <div key={item.signal} className="md-bar-row">
                      <div className="md-bar-label">
                        <span>{item.signal.replaceAll('_', ' ')}</span>
                        <strong>{item.count}</strong>
                      </div>
                      <div className="md-progress">
                        <div
                          className="md-progress__bar md-progress__bar--navy"
                          style={{ width: `${Math.round((item.count / maxSignalCount) * 100)}%` }}
                        />
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <Sliders size={18} />
                    <h2>Risk Engine Policy Thresholds</h2>
                  </div>
                  <span className="md-pill md-pill--good">Persisted + Audited</span>
                </div>
                <form onSubmit={handleSavePolicy} className="md-form">
                  <div className="md-form-row">
                    <label className="md-field">
                      <span>WARN Threshold (0–98)</span>
                      <input
                        type="number"
                        min={10}
                        max={98}
                        value={warnThresh}
                        onChange={(e) => setWarnThresh(Number(e.target.value))}
                      />
                    </label>
                    <label className="md-field">
                      <span>BLOCK Threshold (11–99)</span>
                      <input
                        type="number"
                        min={11}
                        max={99}
                        value={blockThresh}
                        onChange={(e) => setBlockThresh(Number(e.target.value))}
                      />
                    </label>
                  </div>
                  <label className="md-field">
                    <span>High-Value New-Payee Cool-Off Threshold (₹)</span>
                    <input
                      type="number"
                      min={1000}
                      max={100000}
                      value={highValThresh}
                      onChange={(e) => setHighValThresh(Number(e.target.value))}
                    />
                  </label>
                  <label className="md-switch-row">
                    <input
                      type="checkbox"
                      checked={autoBlockCall}
                      onChange={(e) => setAutoBlockCall(e.target.checked)}
                    />
                    <span>
                      <strong>Auto-Block Active Call + New Payee</strong> (Stops Digital Arrest coercion)
                    </span>
                  </label>
                  <button type="submit" className="btn btn--primary">Save Risk Engine Policy</button>
                </form>
              </div>
            </div>
          )}

          {/* SECTION 3: MULE WATCHLIST */}
          {section === 'watchlist' && (
            <div className="md-two-col">
              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <ShieldBan size={18} />
                    <h2>Flag Suspect Mule VPA</h2>
                  </div>
                </div>
                <form onSubmit={handleFlagPayee} className="md-form">
                  <div className="md-form-row">
                    <label className="md-field">
                      <span>Payee VPA</span>
                      <input
                        type="text"
                        required
                        value={vpaInput}
                        onChange={(e) => setVpaInput(e.target.value)}
                        placeholder="suspect@ybl"
                      />
                    </label>
                    <label className="md-field">
                      <span>Entity / Holder Name</span>
                      <input
                        type="text"
                        value={vpaName}
                        onChange={(e) => setVpaName(e.target.value)}
                        placeholder="Optional"
                      />
                    </label>
                  </div>
                  <label className="md-field">
                    <span>Audit Reason</span>
                    <input
                      type="text"
                      value={vpaReason}
                      onChange={(e) => setVpaReason(e.target.value)}
                    />
                  </label>
                  <button type="submit" className="btn btn--primary" disabled={flagging}>
                    {flagging ? 'Flagging…' : 'Add to Mule Watchlist'}
                  </button>
                </form>
              </div>

              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <ShieldBan size={18} />
                    <h2>Active Mule VPA Registry ({data.mule_watch.length})</h2>
                  </div>
                </div>
                <div className="md-list">
                  {data.mule_watch.map((m) => (
                    <div key={m.vpa} className="md-list-row">
                      <div>
                        <div className="md-row-title">
                          <code>{m.vpa}</code>
                          {m.mule_flag ? (
                            <span className="md-status md-status--block">MULE</span>
                          ) : (
                            <span className="md-status md-status--pass">CLEAN</span>
                          )}
                        </div>
                        <div className="md-row-sub">
                          {m.mule_reason || m.name || 'No adverse note'} · {m.report_count} reports
                        </div>
                      </div>
                      <button
                        type="button"
                        className="md-link-btn"
                        onClick={() => void handleToggleMuleFlag(m.vpa, !m.mule_flag)}
                      >
                        {m.mule_flag ? 'Clear Flag' : 'Flag Mule'}
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}

          {/* SECTION 4: TWO-WAY LIVE AGENT SUPPORT & RBI AUDIT LOG */}
          {section === 'support' && (
            <div className="md-two-col">
              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <Headphones size={18} />
                    <h2>Customer Live Support Queue (Human-to-Human)</h2>
                  </div>
                  <span className="md-pill md-pill--info">{data.support_queue.length} tickets</span>
                </div>

                {activeTicket && (
                  <div className="md-chat-box" style={{ marginBottom: 14 }}>
                    <div className="md-chat-head">
                      <div>
                        <strong>{activeTicket.ticket_id} · {activeTicket.subject}</strong>
                        <div className="md-row-sub">
                          User: {activeTicket.user_id} · Status: {activeTicket.status}
                        </div>
                      </div>
                      <select
                        value={activeTicket.ticket_id}
                        onChange={(e) => setActiveTicketId(e.target.value)}
                      >
                        {data.support_queue.map((t) => (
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
                    <form onSubmit={handleSendAgentReply} className="md-chat-input">
                      <input
                        type="text"
                        value={agentReply}
                        onChange={(e) => setAgentReply(e.target.value)}
                        placeholder="Reply directly to customer…"
                      />
                      <button type="submit" className="btn btn--primary">
                        <Send size={14} /> Reply
                      </button>
                    </form>
                    <div className="md-chip-row" style={{ marginTop: 10 }}>
                      <button
                        type="button"
                        className="md-link-btn"
                        onClick={() => void handleTicketAction(activeTicket.ticket_id, 'IN_REVIEW')}
                      >
                        Claim / In Review
                      </button>
                      <button
                        type="button"
                        className="md-link-btn"
                        onClick={() => void handleTicketAction(activeTicket.ticket_id, 'ESCALATED_OMBUDSMAN')}
                      >
                        Escalate RBI Ombudsman
                      </button>
                      <button
                        type="button"
                        className="md-link-btn"
                        onClick={() => void handleTicketAction(activeTicket.ticket_id, 'RESOLVED')}
                      >
                        Resolve Ticket
                      </button>
                    </div>
                  </div>
                )}
              </div>

              <div className="md-card">
                <div className="md-card__head">
                  <div className="md-card__title-row">
                    <FileText size={18} />
                    <h2>RBI Regulatory Audit Log</h2>
                  </div>
                  <span className="md-pill md-pill--good">Immutable</span>
                </div>
                <div className="md-list">
                  {data.audit_logs.map((log) => (
                    <div key={log.id} className="md-list-row">
                      <div>
                        <div className="md-row-title">
                          <span className="md-pill md-pill--info">{log.action}</span>
                          <strong>{log.actor}</strong>
                        </div>
                        <div className="md-row-sub">
                          Target: <code>{log.target_id}</code> · {log.details}
                        </div>
                      </div>
                      <span className="md-row-sub">{log.created_at.slice(11, 19)}</span>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}
        </>
      ) : null}
    </section>
  );
}
