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
  /** When the runtime last reported its limits, in Unix milliseconds. */
  limitsObservedAtMs?: number | null;
};

/** An agent CLI to suggest when none is ready: its official install command and page. */
export type AgentRuntimeInstallOption = { runtime: string; label: string; command: string; url: string; signIn: string };

/** What `effective` is when no runtime can take the chat's next turn. */
export const NO_AGENT_RUNTIME = 'none';

export type DesktopChatAgentRuntime = {
  chatChoice: string | null;
  chatModel?: string | null;
  /** A runtime id, or {@link NO_AGENT_RUNTIME}. */
  effective: string;
  notice: string | null;
  runtimes: DesktopAgentRuntime[];
  /** False in the Mac app, which has no built-in runtime. */
  builtInAvailable?: boolean;
  installOptions?: AgentRuntimeInstallOption[];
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

const STALE_LIMITS_MS = 60 * 60 * 1000;

function dayTime(ms: number, now: number) {
  const sameDay = new Date(ms).toDateString() === new Date(now).toDateString();
  return new Intl.DateTimeFormat(undefined, sameDay
    ? { hour: 'numeric', minute: '2-digit' }
    : { weekday: 'short', hour: 'numeric', minute: '2-digit' }).format(ms);
}

/**
 * What is left of each reported limit in one line, such as
 * "Weekly 17% left · 5-hour 90% left". A used-up window says when it resets,
 * and a reading older than an hour says when it was taken.
 */
export function agentRuntimeLimitsText(runtime: DesktopAgentRuntime, now = Date.now()): string | null {
  const limits = runtime.limits ?? [];
  if (limits.length === 0) return null;
  const parts = limits.map((limit) => {
    const left = 100 - limit.usedPercent;
    if (left <= 0) {
      return limit.resetsAt
        ? `${limit.label} limit reached · resets ${dayTime(limit.resetsAt * 1000, now)}`
        : `${limit.label} limit reached`;
    }
    return `${limit.label} ${left < 1 ? '<1' : Math.round(left)}% left`;
  });
  const observed = runtime.limitsObservedAtMs;
  if (observed != null && now - observed > STALE_LIMITS_MS) parts.push(`as of ${dayTime(observed, now)}`);
  return parts.join(' · ');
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
