import { useState } from 'react';
import { RefreshCw, RotateCcw } from 'lucide-react';
import { EXTENDED_STRINGS } from '../lib/i18nExtended';
import type { DecisionLogItem, MetricsResponse, VoiceLang } from '../types/scamshield';

interface MetricsDashboardProps {
  lang?: VoiceLang;
  metrics: MetricsResponse;
  onRefresh: () => Promise<void>;
  onReset: () => void;
  onReportRow: (row: DecisionLogItem) => void;
  onFeedbackRow: (row: DecisionLogItem, outcome: 'scam' | 'legit') => Promise<void>;
}

export function MetricsDashboard({
  lang = 'en',
  metrics,
  onRefresh,
  onReset,
  onReportRow,
  onFeedbackRow,
}: MetricsDashboardProps) {
  const [loading, setLoading] = useState(false);
  const m = EXTENDED_STRINGS[lang].metrics;

  const handleRefresh = async () => {
    setLoading(true);
    try {
      await onRefresh();
    } finally {
      setLoading(false);
    }
  };

  return (
    <div>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 'var(--space-md)',
          marginBottom: 'var(--space-md)',
          flexWrap: 'wrap',
        }}
      >
        <div>
          <h2 className="section-title" style={{ marginBottom: '2px' }}>
            {m.title}
          </h2>
          <p style={{ fontSize: 'var(--text-sm)', color: 'var(--color-muted)' }}>
            {metrics.dataset_label}
          </p>
        </div>
        <div style={{ display: 'inline-flex', gap: '8px', flexWrap: 'wrap' }}>
          <button type="button" className="btn btn--card" onClick={handleRefresh} disabled={loading}>
            <RefreshCw size={15} />
            {loading ? m.refreshing : m.refresh}
          </button>
          <button type="button" className="btn btn--card" onClick={onReset}>
            <RotateCcw size={15} />
            {m.reset}
          </button>
        </div>
      </div>

      <div className="kpi-grid">
        <div className="kpi-card">
          <div className="kpi-card__label">{m.catchRate}</div>
          <div className="kpi-card__value">{metrics.scam_catch_rate_pct.toFixed(1)}%</div>
        </div>
        <div className="kpi-card">
          <div className="kpi-card__label">{m.falsePositive}</div>
          <div className="kpi-card__value">{metrics.false_positive_rate_pct.toFixed(1)}%</div>
        </div>
        <div className="kpi-card">
          <div className="kpi-card__label">{m.withVsWithout}</div>
          <div className="kpi-card__value" style={{ fontSize: 'var(--text-lg)' }}>
            {metrics.with_shield_per_1k} vs {metrics.without_shield_per_1k} / 1k
          </div>
        </div>
        <div className="kpi-card">
          <div className="kpi-card__label">
            {m.amountProtected} ({metrics.scams_caught} {m.caughtLabel})
          </div>
          <div className="kpi-card__value">
            ₹{metrics.amount_protected_inr.toLocaleString('en-IN')}
          </div>
        </div>
      </div>

      <section className="stock">
        <h3 className="section-title">{m.recentLogTitle}</h3>
        <p className="section-sub">{m.recentLogSub}</p>

        <div className="data-table-wrap">
          <table className="data-table">
            <thead>
              <tr>
                <th>{m.thTxnId}</th>
                <th>{m.thTime}</th>
                <th>{m.thMode}</th>
                <th>{m.thPayee}</th>
                <th>{m.thAmount}</th>
                <th>{m.thScore}</th>
                <th>{m.thDecision}</th>
                <th>{m.thWhy}</th>
                <th>{m.thAction}</th>
              </tr>
            </thead>
            <tbody>
              {metrics.recent_decisions.map((row) => (
                <tr key={row.transaction_id}>
                  <td className="num" style={{ fontFamily: 'var(--font-outlier)' }}>
                    {row.transaction_id}
                  </td>
                  <td style={{ color: 'var(--color-muted)' }}>{row.timestamp}</td>
                  <td>{row.mode}</td>
                  <td style={{ fontFamily: 'var(--font-outlier)', fontSize: 'var(--text-xs)' }}>
                    {row.payee_upi}
                  </td>
                  <td className="num" style={{ fontFamily: 'var(--font-outlier)' }}>
                    ₹{row.amount.toLocaleString('en-IN')}
                  </td>
                  <td className="num" style={{ fontFamily: 'var(--font-outlier)' }}>
                    {row.risk_score}
                  </td>
                  <td>
                    <span className={`score-band score-band--${row.decision}`}>
                      {row.decision.toUpperCase()}
                    </span>
                  </td>
                  <td style={{ fontSize: 'var(--text-xs)', color: 'var(--color-ink-2)', minWidth: '180px' }}>
                    {row.why_flagged}
                  </td>
                  <td>
                    <div style={{ display: 'inline-flex', gap: '4px', flexWrap: 'wrap' }}>
                      {row.decision === 'block' && (
                        <button
                          type="button"
                          className="lang-btn"
                          onClick={() => onReportRow(row)}
                        >
                          {m.reportBtn}
                        </button>
                      )}
                      <button
                        type="button"
                        className="lang-btn"
                        title="Report this payee as scam (updates mule detector)"
                        onClick={() => {
                          void onFeedbackRow(row, 'scam');
                        }}
                      >
                        {m.scamBtn}
                      </button>
                      <button
                        type="button"
                        className="lang-btn"
                        title="Mark this transaction as legitimate"
                        onClick={() => {
                          void onFeedbackRow(row, 'legit');
                        }}
                      >
                        {m.legitBtn}
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
