import { invokeDesktop } from '@/lib/desktopInvoke';

/** One usage limit window a runtime reported, such as its weekly limit. */
export type AgentRuntimeLimit = { label: string; usedPercent: number; resetsAt: number | null };

export type DesktopAgentRuntime = {
  id: string;
  label: string;
  installed: boolean;
  path: string | null;
  version: string | null;
  signedIn: boolean | null;
  /** The command comes from the `agent_runtime_commands` setting. */
  customCommand?: boolean;
  limits?: AgentRuntimeLimit[];
};

export type DesktopChatAgentRuntime = {
  chatChoice: string | null;
  chatModel?: string | null;
  effective: string;
  notice: string | null;
  runtimes: DesktopAgentRuntime[];
};

export type AgentRuntimeModel = { id: string; label: string; description: string | null };

/** The runtimes whose models can be listed without starting a session. */
export const AGENT_RUNTIMES_WITH_MODELS = new Set(['claude', 'codex']);

/** The runtime handling a running turn, from its turn snapshot. */
export type LiveAgentRuntime = { id: string; label: string; state: string; detail?: string | null };

/** Whether a runtime can take a turn now, and the short status shown for it. */
export function agentRuntimeStatus(runtime: DesktopAgentRuntime): { ready: boolean; text: string } {
  if (runtime.id === 'kordi') return { ready: true, text: 'Built in' };
  if (!runtime.installed) return { ready: false, text: 'Not installed' };
  if (runtime.signedIn === false) return { ready: false, text: 'Not signed in' };
  return { ready: true, text: runtime.version ? `Ready · ${runtime.version}` : 'Ready' };
}

/** The reported limits in one line, such as "Weekly 83% · 5-hour 10%". */
export function agentRuntimeLimitsText(runtime: DesktopAgentRuntime): string | null {
  const limits = runtime.limits ?? [];
  if (limits.length === 0) return null;
  return limits.map((limit) => `${limit.label} ${Math.round(limit.usedPercent)}%`).join(' · ');
}

export const LIVE_AGENT_RUNTIME_STATE: Record<string, string> = {
  starting: 'Starting',
  working: 'Working',
  waiting_for_permission: 'Waiting for permission',
  fell_back: 'Fell back to Kordi',
};

export function fetchChatAgentRuntime(sessionId: string, refresh = false) {
  return invokeDesktop<DesktopChatAgentRuntime>('desktop_chat_agent_runtime', { sessionId, refresh });
}

/** Switches the chat's runtime, and optionally that runtime's model. */
export function chooseChatAgentRuntime(sessionId: string, runtime: string | null, model: string | null = null) {
  return invokeDesktop<DesktopChatAgentRuntime>('desktop_set_chat_agent_runtime', { sessionId, runtime, model });
}

export function fetchAgentRuntimeModels(runtime: string, refresh = false) {
  return invokeDesktop<AgentRuntimeModel[]>('desktop_agent_runtime_models', { runtime, refresh });
}

export async function fetchLiveAgentRuntime(sessionId: string) {
  const turn = await invokeDesktop<{ runtime?: LiveAgentRuntime | null } | null>(
    'desktop_chat_session_active_turn', { sessionId });
  return turn?.runtime ?? null;
}
