// POST /api/v1/customer/agent-session on Vercel: starts a "Talk to ScamShield" call from
// the customer dashboard. Same request and response as the Rust backend's route.
import {
  dashboardVariables,
  firstMessage,
  loadAccounts,
  mintToken,
  noteFailedAccount,
  parseSessionBody,
  sendError,
  settings,
} from '../../_lib/elevenlabs.mjs';

export default async function handler(req, res) {
  if (req.method !== 'POST') {
    res.setHeader('Allow', 'POST');
    return sendError(res, 405, 'METHOD_NOT_ALLOWED', 'Method Not Allowed');
  }
  const accounts = loadAccounts();
  if (!accounts.some((a) => a.agentId)) {
    return sendError(
      res,
      503,
      'VOICE_AGENT_NOT_CONFIGURED',
      'Set ELEVENLABS_API_KEY and ELEVENLABS_AGENT_ID to enable the voice assistant'
    );
  }
  const body = parseSessionBody(req.body, accounts.length);
  if (body.error) return sendError(res, 422, 'VALIDATION_ERROR', body.error);

  // DPDP: the user's voice goes to ElevenLabs, so the user must have allowed AI processing.
  // There is no database here, so the browser sends the user's choice.
  if (!body.consent) {
    return sendError(
      res,
      403,
      'CONSENT_REQUIRED',
      'The voice assistant sends your voice to ElevenLabs. Allow AI processing in the privacy prompt to use it.'
    );
  }

  const cfg = settings();
  const skip = [];
  if (body.failedAccount !== null) {
    noteFailedAccount(accounts, cfg, body.failedAccount, body.failure);
    skip.push(body.failedAccount);
  }
  const reconnected = body.failedAccount !== null;

  let minted;
  try {
    minted = await mintToken(accounts, cfg, skip);
  } catch (err) {
    console.warn('voice agent token failed on every account:', err?.message || err);
    return sendError(res, 502, 'VOICE_AGENT_UNAVAILABLE', 'Could not reach the voice assistant. Please try again.');
  }
  console.info(`voice assistant session on ElevenLabs ${accounts[minted.account].label}`);

  res.setHeader('Cache-Control', 'no-store');
  return res.status(200).json({
    conversation_token: minted.token,
    server_location: cfg.serverLocation,
    language: body.language,
    first_message: firstMessage(body.language, reconnected),
    override_first_message: cfg.firstMessageOverride,
    dynamic_variables: dashboardVariables({
      customerName: body.customerName,
      history: body.history,
      reconnected,
      language: body.language,
    }),
    account: minted.account,
  });
}
