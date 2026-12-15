import './previewChatTheme';
// Login-free synthetic preview of the Agent runtime settings tab and the
// composer's runtime picker. A stand-in for the desktop bridge answers the
// runtime commands with sample installs, so the page makes no network calls
// and needs no session. `?view=composer&live=waiting_for_permission` shows the
// picker during a turn; `&open=1` opens its menu.
import { useState } from 'react';
import { createRoot } from 'react-dom/client';

import type { CloudAccount } from '../../src/features/cloud/authClient';
import { settingsSections, type SettingsSectionId } from '../../src/kordi-app/data/settings';
import type { ThemeMode } from '../../src/kordi-app/types';
import { ComposerAgentRuntimePicker } from '../../src/kordi-app/components/ComposerAgentRuntimePicker';
import { CloudAccountSettingsDialog } from '../../src/pages/CloudAccountSettingsDialog';

const params = new URLSearchParams(window.location.search);
const theme: 'light' | 'dark' = params.get('theme') === 'light' ? 'light' : 'dark';
document.body.classList.toggle('theme-light', theme === 'light');
document.body.classList.toggle('theme-dark', theme === 'dark');
document.documentElement.style.colorScheme = theme;

const runtimes = [
  { id: 'kordi', label: 'Kordi', installed: true, path: null, version: null, signedIn: null },
  { id: 'claude', label: 'Claude Code', installed: true, path: '/opt/homebrew/bin/claude', version: '2.1.332', signedIn: true,
    limits: [{ label: '5-hour', usedPercent: 12, resetsAt: null }, { label: 'Weekly', usedPercent: 41, resetsAt: null }] },
  { id: 'codex', label: 'Codex', installed: true, path: '/usr/local/bin/codex', version: '0.177.4', signedIn: true,
    customCommand: true, limits: [{ label: 'Weekly', usedPercent: 29, resetsAt: null }] },
  { id: 'omp', label: 'OMP', installed: true, path: '/usr/local/bin/omp', version: '19.6.0', signedIn: null },
  { id: 'gemini', label: 'Gemini CLI', installed: true, path: '/opt/homebrew/bin/gemini', version: '0.72.1', signedIn: false },
  { id: 'opencode', label: 'OpenCode', installed: false, path: null, version: null, signedIn: null },
];
const auto = { id: 'auto', label: 'Automatic', installed: true, path: null, version: null, signedIn: null };
let selected = params.get('runtime') ?? 'auto';
let chatChoice: string | null = params.get('chat');
let chatModel: string | null = params.get('model');
const models: Record<string, { id: string; label: string; description: string | null }[]> = {
  claude: [
    { id: 'opus', label: 'Opus', description: 'For complex work' },
    { id: 'sonnet', label: 'Sonnet', description: 'For everyday work' },
    { id: 'haiku', label: 'Haiku', description: 'For quick answers' },
  ],
  codex: [
    { id: 'gpt-6.3-astra', label: 'GPT-6.3 Astra', description: null },
    { id: 'gpt-6.3-mini', label: 'GPT-6.3 mini', description: null },
  ],
};
const live = params.get('live');
const chatRuntime = () => ({
  chatChoice,
  chatModel,
  effective: chatChoice ?? 'claude',
  notice: null,
  runtimes,
});
Object.assign(window, {
  __TAURI_INTERNALS__: {
    invoke: async (command: string, args?: { runtime?: string | null; model?: string | null }) => {
      if (command === 'desktop_set_agent_runtime' && args?.runtime) selected = args.runtime;
      if (command === 'desktop_agent_runtimes' || command === 'desktop_set_agent_runtime') {
        return { selected, defaultRuntime: 'auto', runtimes: [runtimes[0], auto, ...runtimes.slice(1)] };
      }
      if (command === 'desktop_set_chat_agent_runtime') {
        chatChoice = args?.runtime ?? null;
        chatModel = chatChoice ? args?.model ?? null : null;
      }
      if (command === 'desktop_agent_runtime_models') return models[args?.runtime ?? ''] ?? [];
      if (command === 'desktop_chat_agent_runtime' || command === 'desktop_set_chat_agent_runtime') return chatRuntime();
      if (command === 'desktop_chat_session_active_turn') {
        return live ? {
          runtime: {
            id: 'claude',
            label: 'Claude Code',
            state: live,
            detail: live === 'fell_back' ? 'Claude Code could not start (not signed in), so this turn uses Kordi’s built-in runtime.' : null,
          },
        } : null;
      }
      throw new Error(`Not available in this preview: ${command}`);
    },
    transformCallback: () => 0,
  },
});

const account: CloudAccount = {
  accountId: 'acct_runtime_preview',
  kordiId: '517309265',
  displayName: 'Taylor Preview',
  primaryEmail: 'taylor@runtime.example',
  about: null,
  location: null,
  timeZone: 'UTC',
  website: null,
  birthday: null,
  avatarUrl: null,
  avatar: {
    entityType: 'human',
    entityId: 'acct_runtime_preview',
    source: 'generated',
    style: 'lorelei',
    seed: 'runtime_preview_seed',
    rendererVersion: 'dicebear-rust-10.6.0-styles-10.5.0',
    uploadedAsset: null,
    version: 1,
    updatedAt: '2026-12-01T00:00:00Z',
  },
  nodeId: 'node-runtime-preview',
  passwordSet: false,
};
const noop = () => undefined;
const resolved = async () => undefined;

function ComposerPreview() {
  return (
    <div className={`kordi-app theme-${theme} flex min-h-screen items-end justify-center p-10`} style={{ background: 'var(--app-main-bg)', color: 'var(--utility-foreground)' }}>
      <div className="app-input-shell flex w-[680px] flex-col gap-3 rounded-[20px] px-4 py-3">
        <div className="text-[14px] text-[color:var(--utility-muted-text)]">Message your agent…</div>
        <div className="flex items-center gap-2">
          <ComposerAgentRuntimePicker sessionId="session:preview" running={Boolean(live)}>
            <span className="text-[12px] text-[color:var(--utility-muted-text)]">Kordi model controls</span>
          </ComposerAgentRuntimePicker>
        </div>
      </div>
    </div>
  );
}

function Preview() {
  const [activeSettingsSectionId, setActiveSettingsSectionId] = useState<SettingsSectionId>('auth');
  const [themeMode, setThemeMode] = useState<ThemeMode>(theme);
  return (
    <div className={`kordi-app theme-${theme} min-h-screen`} style={{ background: 'var(--utility-background)', color: 'var(--utility-foreground)' }}>
      <CloudAccountSettingsDialog
        isOpen
        initialTab="agentRuntime"
        account={account}
        onClose={noop}
        onUpdateProfile={resolved}
        settingsSections={settingsSections}
        activeSettingsSectionId={activeSettingsSectionId}
        setActiveSettingsSectionId={setActiveSettingsSectionId}
        authSettingsLayoutWidth={620}
        isNativeShell
        desktopAuthState={{ authPath: '', hasAnyAuth: true, providers: [] }}
        isDesktopAuthLoading={false}
        desktopAuthError={null}
        activeLoginProviderId={null}
        selectAuthProvider={noop}
        openLoginFlow={noop}
        refreshDesktopAuth={resolved}
        handleSelectAuthChoice={resolved}
        handleRemoveAuthProfile={resolved}
        handleLogoutProvider={resolved}
        themeMode={themeMode}
        setThemeMode={setThemeMode}
      />
    </div>
  );
}

createRoot(document.getElementById('root')!).render(params.get('view') === 'composer' ? <ComposerPreview /> : <Preview />);
