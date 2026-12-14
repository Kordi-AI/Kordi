import { getCodexClientVersion } from '@oh-my-pi/pi-catalog/wire/codex-version';

// ChatGPT serves GPT-6.3 Astra only to Codex 0.177.1 or later. Without a cached
// newer release, as in a fresh container, OMP announces its older pinned version.
const MINIMUM_CODEX_CLIENT_VERSION = '0.177.4';

export function ensureCodexClientVersion() {
  if (getCodexClientVersion().localeCompare(MINIMUM_CODEX_CLIENT_VERSION, 'en', { numeric: true }) < 0) {
    process.env.PI_AI_CODEX_CLIENT_VERSION = MINIMUM_CODEX_CLIENT_VERSION;
  }
}
