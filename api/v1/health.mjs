// GET /api/v1/health on Vercel. Only the voice assistant runs here; the rest of the
// ScamShield API needs the Rust backend (set VITE_API_URL to use one).
import { loadAccounts, readyCount } from '../_lib/elevenlabs.mjs';

export default function handler(req, res) {
  const accounts = loadAccounts();
  res.setHeader('Cache-Control', 'no-store');
  res.status(200).json({
    ok: true,
    model_loaded: false,
    llm_available: false,
    demo_mode: true,
    elevenlabs_tts: false,
    voice_agent_available: accounts.some((a) => a.agentId),
    elevenlabs_accounts: accounts.length,
    elevenlabs_accounts_ready: readyCount(accounts),
    serverless: true,
  });
}
