const API_BASE =
  (import.meta as unknown as { env?: Record<string, string | undefined> }).env?.VITE_API_BASE_URL ||
  '';

export interface LinkedAccount {
  account_id: string;
  bank_name: string;
  masked_account: string;
  upi_id: string;
  ifsc: string;
  balance: number;
  daily_limit: number;
  daily_used: number;
  is_primary: boolean;
  status: string;
}

export interface AutoPayMandate {
  mandate_id: string;
  merchant_name: string;
  merchant_vpa: string;
  category: string;
  max_amount: number;
  frequency: string;
  next_debit_date: string;
  enabled: boolean;
  last_updated: string;
}

export interface TicketMessage {
  id: number;
  ticket_id: string;
  sender_role: 'CUSTOMER' | 'COMPANY_AGENT' | string;
  sender_name: string;
  body: string;
  created_at: string;
}

export interface SupportTicket {
  ticket_id: string;
  user_id: string;
  txn_id: string | null;
  category: string;
  subject: string;
  message: string;
  status: string;
  channel: string;
  assigned_agent: string | null;
  sla_deadline: string;
  created_at: string;
  messages: TicketMessage[];
}

export interface DashboardTxn {
  txn_id: string;
  user_id: string;
  payee_vpa: string;
  payee_name: string | null;
  amount: number;
  txn_type: string;
  note: string | null;
  shared_message: string | null;
  on_active_call: boolean;
  model_score: number;
  risk_score: number;
  decision: 'PASS' | 'WARN' | 'BLOCK' | string;
  scam_type: string;
  cooloff_seconds: number;
  latency_ms: number;
  reasons: Array<Record<string, unknown>>;
  guardrails: string[];
  features: Record<string, unknown>;
  last_action: string | null;
  created_at: string;
}

export interface SpamMessage {
  msg_id: string;
  sender: string;
  channel: string;
  content: string;
  detected_category: string;
  risk_score: number;
  action_status: string;
  created_at: string;
}

export interface RbiControls {
  dpdp_consent: boolean;
  daily_upi_cap: number;
  per_txn_cap: number;
  block_collect_requests: boolean;
  international_upi_enabled: boolean;
  cooling_off_new_payee_hours: number;
  zero_liability_window_days: number;
  cyber_helpline: string;
  ombudsman_escalation_days: number;
}

export interface CustomerOverview {
  user_id: string;
  accounts: LinkedAccount[];
  total_balance: number;
  total_daily_limit: number;
  total_daily_used: number;
  autopay_mandates: AutoPayMandate[];
  payment_summary: {
    total_count: number;
    genuine_count: number;
    flagged_count: number;
    blocked_count: number;
    total_amount: number;
    genuine_amount: number;
    protected_amount: number;
  };
  transactions: DashboardTxn[];
  spam_messages: SpamMessage[];
  support_tickets: SupportTicket[];
  rbi_controls: RbiControls;
}

export interface MuleWatchItem {
  vpa: string;
  name: string | null;
  mule_flag: boolean;
  mule_reason: string | null;
  flagged_at: string | null;
  report_count: number;
}

export interface AdminPolicy {
  warn_threshold: number;
  block_threshold: number;
  high_value_threshold: number;
  auto_block_active_call_new_payee: boolean;
  updated_by: string;
  updated_at: string;
}

export interface AuditLogItem {
  id: number;
  actor: string;
  action: string;
  target_id: string;
  details: string;
  created_at: string;
}

export interface AdminOverview {
  total_checked: number;
  total_blocked: number;
  total_warned: number;
  total_passed: number;
  total_protected_amount: number;
  avg_latency_ms: number;
  live_transactions: DashboardTxn[];
  mule_watch: MuleWatchItem[];
  algorithm_breakdown: Array<{ signal: string; count: number }>;
  support_queue: SupportTicket[];
  policy: AdminPolicy;
  audit_logs: AuditLogItem[];
  complaint_count: number;
}

function url(path: string) {
  return `${API_BASE}${path}`;
}

async function reqJson<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url(path), init);
  const ct = res.headers.get('content-type') || '';
  if (!res.ok || !ct.includes('application/json')) {
    let msg = `HTTP ${res.status}`;
    if (ct.includes('application/json')) {
      try {
        const body = await res.json();
        if (body?.error?.message) msg = body.error.message;
      } catch {
        // ignore parse errors
      }
    }
    throw new Error(msg);
  }
  return res.json();
}

const MOCK_OVERVIEW: CustomerOverview = {
  user_id: 'u_demo_1',
  accounts: [
    {
      account_id: 'acc_1',
      bank_name: 'HDFC Bank',
      masked_account: 'XXXX-XXXX-4821',
      upi_id: 'arjun.mehta@okhdfcbank',
      ifsc: 'HDFC0001042',
      balance: 148250.5,
      daily_limit: 100000,
      daily_used: 18500,
      is_primary: true,
      status: 'ACTIVE',
    },
    {
      account_id: 'acc_2',
      bank_name: 'Paytm Payments Bank',
      masked_account: 'XXXX-XXXX-9104',
      upi_id: 'arjun98@paytm',
      ifsc: 'PYTM0123456',
      balance: 24600.0,
      daily_limit: 50000,
      daily_used: 185,
      is_primary: false,
      status: 'ACTIVE',
    },
  ],
  total_balance: 172850.5,
  total_daily_limit: 150000,
  total_daily_used: 18685,
  autopay_mandates: [
    {
      mandate_id: 'm_1',
      merchant_name: 'Netflix India',
      merchant_vpa: 'netflix@icici',
      category: 'Entertainment',
      max_amount: 649,
      frequency: 'Monthly',
      next_debit_date: '2026-12-28',
      enabled: true,
      last_updated: '2026-12-01',
    },
  ],
  payment_summary: {
    total_count: 4,
    genuine_count: 1,
    flagged_count: 1,
    blocked_count: 2,
    total_amount: 65684,
    genuine_amount: 185,
    protected_amount: 60500,
  },
  transactions: [
    {
      txn_id: 't_01MA95M3YMYPWZNCBYQJS2YP4Z',
      user_id: 'u_demo_1',
      payee_vpa: 'kycrefund@okaxis',
      payee_name: 'KYC Support Desk',
      amount: 4999,
      txn_type: 'collect',
      note: 'KYC refund - enter PIN',
      shared_message: 'Your KYC is expiring today.',
      on_active_call: true,
      model_score: 0.99,
      risk_score: 99,
      decision: 'BLOCK',
      scam_type: 'kyc_scam',
      cooloff_seconds: 30,
      latency_ms: 4,
      reasons: [{ code: 'COLLECT_REQUEST', label: 'Collect request takes money from you', weight: 0.35 }],
      guardrails: ['COLLECT_TRAP'],
      features: {},
      last_action: 'cancelled',
      created_at: '2026-12-20T10:15:00+05:30',
    },
    {
      txn_id: 't_01MA95K1A2B3C4D5E6F7G8H9J0',
      user_id: 'u_demo_1',
      payee_vpa: 'sharmakirana@paytm',
      payee_name: 'Sharma Kirana Store',
      amount: 185,
      txn_type: 'send',
      note: 'Groceries',
      shared_message: null,
      on_active_call: false,
      model_score: 0.04,
      risk_score: 4,
      decision: 'PASS',
      scam_type: 'none',
      cooloff_seconds: 0,
      latency_ms: 3,
      reasons: [],
      guardrails: [],
      features: {},
      last_action: 'proceeded',
      created_at: '2026-12-20T09:40:00+05:30',
    },
  ],
  spam_messages: [
    {
      msg_id: 'sp_1',
      sender: 'VM-KYCINF',
      channel: 'SMS',
      content: 'Dear user your bank KYC expires tonight. Pay Rs 10 to verify.',
      detected_category: 'kyc_scam',
      risk_score: 92,
      action_status: 'BLOCKED',
      created_at: '2026-12-20T08:30:00+05:30',
    },
  ],
  support_tickets: [],
  rbi_controls: {
    dpdp_consent: true,
    daily_upi_cap: 100000,
    per_txn_cap: 50000,
    block_collect_requests: false,
    international_upi_enabled: false,
    cooling_off_new_payee_hours: 24,
    zero_liability_window_days: 3,
    cyber_helpline: '1930',
    ombudsman_escalation_days: 30,
  },
};

export async function fetchCustomerOverview(userId?: string): Promise<CustomerOverview> {
  const qs = userId ? `?user_id=${encodeURIComponent(userId)}` : '';
  try {
    return await reqJson(`/api/v1/customer/overview${qs}`);
  } catch {
    return MOCK_OVERVIEW;
  }
}

export function linkBankAccount(payload: {
  bank_name: string;
  last4: string;
  upi_id: string;
  ifsc: string;
}): Promise<LinkedAccount> {
  return reqJson('/api/v1/customer/accounts', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function performAccountAction(
  accountId: string,
  action: 'SET_PRIMARY' | 'FREEZE' | 'UNFREEZE' | 'CHECK_BALANCE'
): Promise<LinkedAccount> {
  return reqJson(`/api/v1/customer/accounts/${encodeURIComponent(accountId)}/action`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action }),
  });
}

export function createAutoPayMandate(payload: {
  merchant_name: string;
  merchant_vpa: string;
  category: string;
  max_amount: number;
  frequency: string;
}): Promise<AutoPayMandate> {
  return reqJson('/api/v1/customer/autopay', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function toggleAutoPayMandate(mandateId: string, enabled: boolean): Promise<AutoPayMandate> {
  return reqJson(`/api/v1/customer/autopay/${encodeURIComponent(mandateId)}/toggle`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ enabled }),
  });
}

export function deleteAutoPayMandate(mandateId: string): Promise<{ ok: boolean }> {
  return reqJson(`/api/v1/customer/autopay/${encodeURIComponent(mandateId)}`, {
    method: 'DELETE',
  });
}

export function reportSpamMessage(payload: {
  sender: string;
  channel: string;
  content: string;
}): Promise<SpamMessage> {
  return reqJson('/api/v1/customer/spam/report', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function updateSpamMessageAction(
  msgId: string,
  action_status: 'BLOCKED_SENDER' | 'CONFIRMED_SPAM' | 'MARKED_SAFE'
): Promise<SpamMessage> {
  return reqJson(`/api/v1/customer/spam/${encodeURIComponent(msgId)}/action`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action_status }),
  });
}

export function updateRbiUserSettings(payload: {
  daily_upi_cap: number;
  per_txn_cap: number;
  block_collect_requests: boolean;
  international_upi_enabled: boolean;
}): Promise<RbiControls> {
  return reqJson('/api/v1/customer/rbi-settings', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function createSupportTicket(payload: {
  txn_id?: string;
  category: string;
  subject: string;
  message: string;
  channel: string;
}): Promise<SupportTicket> {
  return reqJson('/api/v1/customer/support/tickets', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function postTicketChatMessage(
  ticketId: string,
  payload: {
    sender_role: 'CUSTOMER' | 'COMPANY_AGENT';
    sender_name?: string;
    body: string;
  }
): Promise<TicketMessage> {
  return reqJson(`/api/v1/support/tickets/${encodeURIComponent(ticketId)}/messages`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function fetchAdminOverview(): Promise<AdminOverview> {
  return reqJson('/api/v1/admin/overview');
}

export function flagPayeeVpa(payload: {
  vpa: string;
  name?: string;
  mule_flag: boolean;
  mule_reason?: string;
}): Promise<MuleWatchItem> {
  return reqJson('/api/v1/admin/payees/flag', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export function overrideLiveTransaction(
  txnId: string,
  action: 'HOLD_SETTLEMENT' | 'CONFIRM_FRAUD_BLOCK_VPA' | 'APPROVE_GENUINE',
  reason?: string
): Promise<{ ok: boolean }> {
  return reqJson(`/api/v1/admin/transactions/${encodeURIComponent(txnId)}/override`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action, reason, agent_name: 'Fraud Ops Specialist' }),
  });
}

export function updateAdminPolicy(payload: {
  warn_threshold: number;
  block_threshold: number;
  high_value_threshold: number;
  auto_block_active_call_new_payee: boolean;
}): Promise<AdminPolicy> {
  return reqJson('/api/v1/admin/policies', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ ...payload, updated_by: 'Fraud Ops Admin' }),
  });
}

export function updateSupportTicketStatus(
  ticketId: string,
  status: string,
  assignedAgent?: string
): Promise<SupportTicket> {
  return reqJson(`/api/v1/admin/tickets/${encodeURIComponent(ticketId)}/status`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ status, assigned_agent: assignedAgent }),
  });
}

export function formatInr(amount: number): string {
  return new Intl.NumberFormat('en-IN', {
    style: 'currency',
    currency: 'INR',
    maximumFractionDigits: 2,
  }).format(amount);
}

export type AuthSession =
  | {
      role: 'ADMIN';
      agent_id: string;
      agent_name: string;
      department: string;
      session_token: string;
    }
  | {
      role: 'CUSTOMER';
      user_id: string;
      customer_name: string;
      masked_mobile: string;
      masked_account: string;
      session_token: string;
    };

export function adminLogin(payload: {
  agent_id: string;
  password: string;
}): Promise<{
  ok: boolean;
  role: 'ADMIN';
  agent_id: string;
  agent_name: string;
  department: string;
  session_token: string;
}> {
  return reqJson('/api/v1/auth/admin-login', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(payload),
  });
}

export async function sendCustomerOtp(payload: {
  mobile: string;
  account_number: string;
}): Promise<{
  ok: boolean;
  masked_mobile: string;
  masked_account: string;
  demo_otp: string;
  expires_in_seconds: number;
}> {
  try {
    return await reqJson('/api/v1/auth/customer-otp', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
  } catch {
    const m = payload.mobile.trim();
    const a = payload.account_number.trim();
    return {
      ok: true,
      masked_mobile: `XXXXXX${m.slice(-4) || '3210'}`,
      masked_account: `XXXX-XXXX-${a.slice(-4) || '4821'}`,
      demo_otp: '482910',
      expires_in_seconds: 300,
    };
  }
}

export async function verifyCustomerOtp(payload: {
  mobile: string;
  account_number: string;
  otp: string;
}): Promise<{
  ok: boolean;
  role: 'CUSTOMER';
  user_id: string;
  customer_name: string;
  masked_mobile: string;
  masked_account: string;
  session_token: string;
}> {
  try {
    return await reqJson('/api/v1/auth/customer-verify', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
  } catch {
    const m = payload.mobile.trim();
    const a = payload.account_number.trim();
    if (payload.otp.trim().length < 4) {
      throw new Error('Enter the 6-digit demo OTP (482910).');
    }
    return {
      ok: true,
      role: 'CUSTOMER',
      user_id: 'u_demo_1',
      customer_name: 'Arjun Mehta',
      masked_mobile: `XXXXXX${m.slice(-4) || '3210'}`,
      masked_account: `XXXX-XXXX-${a.slice(-4) || '4821'}`,
      session_token: `demo_tok_${Date.now()}`,
    };
  }
}
