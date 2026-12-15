import { useCallback, useEffect, useId, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { Check } from 'lucide-react';

import { isBrowserAppRuntime } from '@web/auth/browserAppRuntime';
import { cn } from '@/lib/utils';
import { AgentRuntimeInstallSteps } from './AgentRuntimeInstallSteps';
import {
  AGENT_RUNTIMES_WITH_MODELS, LIVE_AGENT_RUNTIME_STATE, NO_AGENT_RUNTIME, agentRuntimeLimitsText, agentRuntimeStatus,
  chooseChatAgentRuntime, fetchAgentRuntimeModels, fetchChatAgentRuntime, fetchLiveAgentRuntime,
  type AgentRuntimeModel, type DesktopChatAgentRuntime, type LiveAgentRuntime,
} from './agentRuntimeStatus';

const LIVE_POLL_MS = 1_000;

/**
 * The runtime that answers this chat, switched for the chat's next message.
 * Kordi's own model controls (`children`) show only while Kordi's built-in
 * runtime answers; an agent CLI that lists its models offers them here.
 */
export function ComposerAgentRuntimePicker({ sessionId, running, children }: {
  sessionId?: string | null;
  running: boolean;
  children?: ReactNode;
}) {
  const id = useId();
  const triggerRef = useRef<HTMLDivElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  // Kept with the chat it belongs to, so another chat never shows it.
  const [loaded, setLoaded] = useState<{ sessionId: string; chat: DesktopChatAgentRuntime } | null>(null);
  const [live, setLive] = useState<LiveAgentRuntime | null>(null);
  const [models, setModels] = useState<{ runtime: string; list: AgentRuntimeModel[] } | null>(null);
  const [open, setOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [position, setPosition] = useState<CSSProperties>({});
  const available = Boolean(sessionId) && !isBrowserAppRuntime();
  const chat = loaded && loaded.sessionId === sessionId ? loaded.chat : null;
  const turnRuntime = running ? live : null;
  const modelRuntime = chat && AGENT_RUNTIMES_WITH_MODELS.has(chat.effective) ? chat.effective : null;

  // Reloaded when the chat changes, a turn ends (it may have fallen back) and
  // the menu opens (an agent may have been installed or signed in).
  useEffect(() => {
    if (!available || !sessionId || running) return;
    let active = true;
    fetchChatAgentRuntime(sessionId, open)
      .then((next) => { if (active) setLoaded({ sessionId, chat: next }); })
      .catch((reason: unknown) => { if (active) setError(reason instanceof Error ? reason.message : String(reason)); });
    return () => { active = false; };
  }, [available, sessionId, running, open]);

  // The runtime's own models, listed when the menu opens.
  useEffect(() => {
    if (!open || !modelRuntime || models?.runtime === modelRuntime) return;
    let active = true;
    fetchAgentRuntimeModels(modelRuntime)
      .then((list) => { if (active) setModels({ runtime: modelRuntime, list }); })
      .catch(() => { if (active) setModels({ runtime: modelRuntime, list: [] }); });
    return () => { active = false; };
  }, [open, modelRuntime, models?.runtime]);

  // The running turn reports which runtime handles it and what it is doing.
  useEffect(() => {
    if (!available || !sessionId || !running) return;
    let active = true;
    const poll = () => {
      fetchLiveAgentRuntime(sessionId)
        .then((next) => { if (active) setLive(next); })
        .catch(() => undefined);
    };
    poll();
    const timer = window.setInterval(poll, LIVE_POLL_MS);
    return () => { active = false; window.clearInterval(timer); };
  }, [available, running, sessionId]);

  const close = useCallback(() => setOpen(false), []);
  const updatePosition = useCallback(() => {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const rect = trigger.getBoundingClientRect();
    const width = Math.min(300, window.innerWidth - 24);
    const above = rect.top > 300;
    const styles = window.getComputedStyle(trigger);
    // Portals must inherit the active conversation palette, not the body's default.
    const tokens: Record<string, string> = {};
    for (const token of ['--app-accent', '--app-transient-surface-bg', '--app-transient-border', '--app-transient-text',
      '--app-transient-muted-text', '--app-transient-hover-bg', '--app-transient-selected-bg',
      '--app-transient-divider', '--app-transient-shadow']) {
      const value = styles.getPropertyValue(token).trim();
      if (value) tokens[token] = value;
    }
    setPosition({ ...tokens, width, left: Math.max(12, Math.min(rect.left, window.innerWidth - width - 12)),
      top: above ? rect.top - 8 : rect.bottom + 8,
      maxHeight: Math.max(120, above ? rect.top - 20 : window.innerHeight - rect.bottom - 20),
      transform: above ? 'translateY(-100%)' : 'none' });
  }, []);

  useEffect(() => {
    if (!open) return;
    updatePosition();
    const pointer = (event: PointerEvent) => {
      if (event.target instanceof Node && !menuRef.current?.contains(event.target)
        && !triggerRef.current?.contains(event.target)) close();
    };
    const key = (event: KeyboardEvent) => {
      if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); }
    };
    window.addEventListener('resize', updatePosition);
    document.addEventListener('pointerdown', pointer, true);
    document.addEventListener('keydown', key, true);
    return () => {
      window.removeEventListener('resize', updatePosition);
      document.removeEventListener('pointerdown', pointer, true);
      document.removeEventListener('keydown', key, true);
    };
  }, [open, close, updatePosition]);

  if (!available) return <>{children}</>;

  const choose = async (runtime: string | null, model: string | null = null) => {
    if (!sessionId) return;
    setSaving(true);
    setError(null);
    try {
      setLoaded({ sessionId, chat: await chooseChatAgentRuntime(sessionId, runtime, model) });
      if (!running) close();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  const runtimes = chat?.runtimes ?? [];
  const effective = runtimes.find((runtime) => runtime.id === chat?.effective);
  const modelList = models && models.runtime === modelRuntime ? models.list : [];
  // A chosen model belongs to the runtime it was chosen with.
  const chatModel = chat?.chatChoice === chat?.effective ? chat?.chatModel ?? null : null;
  const modelLabel = chatModel ? modelList.find((model) => model.id === chatModel)?.label ?? chatModel : null;
  const noAgent = chat?.effective === NO_AGENT_RUNTIME;
  const runtimeLabel = turnRuntime?.label ?? effective?.label ?? (noAgent ? 'No agent' : 'Kordi');
  const label = !turnRuntime && modelLabel ? `${runtimeLabel} · ${modelLabel}` : runtimeLabel;
  const liveState = turnRuntime ? LIVE_AGENT_RUNTIME_STATE[turnRuntime.state] ?? null : null;
  const switching = turnRuntime && chat && turnRuntime.id !== chat.effective
    ? `Switches to ${effective?.label ?? 'Kordi'} for your next message` : null;
  const dot = turnRuntime?.state === 'waiting_for_permission' ? 'bg-amber-500'
    : turnRuntime?.state === 'fell_back' ? 'bg-orange-500'
      : turnRuntime ? 'bg-[color:var(--app-accent)] animate-pulse motion-reduce:animate-none'
        : 'bg-[color:var(--utility-muted-text)] opacity-60';

  const menu = <div ref={menuRef} id={id} role="dialog" aria-label="Agent runtime"
    className="app-transient-surface app-transient-scroll app-compact-model-menu app-composer-model-menu-layer app-dense-menu app-model-picker"
    style={position}>
    <div className="app-model-picker-heading app-dense-menu-header"><strong>Agent runtime</strong></div>
    {noAgent ? <>
      <p role="status" className="app-model-picker-message">
        {chat?.chatChoice ? `${runtimes.find((runtime) => runtime.id === chat.chatChoice)?.label ?? 'The chosen agent'} cannot answer yet. Choose another agent, or install one:` : 'No agent is ready on this Mac. Install one:'}
      </p>
      <AgentRuntimeInstallSteps options={chat?.installOptions ?? []} className="px-2" />
      <div className="app-model-picker-divider" />
    </> : chat?.notice ? <p role="status" className="app-model-picker-message">{chat.notice}</p> : null}
    {switching ? <p role="status" className="app-model-picker-message">{switching}</p> : null}
    {/* Every runtime fits without scrolling; there are only a handful. */}
    <div className="app-model-picker-list" style={{ maxHeight: 420 }}>
      <button type="button" className="app-transient-action-row app-model-picker-row" disabled={saving}
        onClick={() => void choose(null)}>
        <span>Settings default<small className="app-transient-metadata">
          {chat?.chatChoice ? 'Follow the Agent runtime setting' : `Now ${runtimeLabel}`}</small></span>
        {!chat?.chatChoice ? <Check size={14} /> : null}
      </button>
      {runtimes.map((runtime) => {
        const status = agentRuntimeStatus(runtime);
        const limits = agentRuntimeLimitsText(runtime);
        return <button key={runtime.id} type="button" className="app-transient-action-row app-model-picker-row"
          disabled={saving || !status.ready} title={runtime.path ?? undefined} onClick={() => void choose(runtime.id)}>
          <span>{runtime.id === 'kordi' ? 'Kordi' : runtime.label}<small className="app-transient-metadata">
            {limits ? `${status.text} · ${limits}` : status.text}</small></span>
          {chat?.chatChoice === runtime.id ? <Check size={14} /> : null}
        </button>;
      })}
    </div>
    {modelRuntime && effective ? <>
      <div className="app-model-picker-divider" />
      <div className="app-model-picker-heading app-dense-menu-header"><strong>{effective.label} model</strong></div>
      <div className="app-model-picker-list" style={{ maxHeight: 240 }}>
        <button type="button" className="app-transient-action-row app-model-picker-row" disabled={saving}
          onClick={() => void choose(chat?.chatChoice ?? null)}>
          <span>Default<small className="app-transient-metadata">Its own setting</small></span>
          {!chatModel ? <Check size={14} /> : null}
        </button>
        {modelList.map((model) => <button key={model.id} type="button"
          className="app-transient-action-row app-model-picker-row" disabled={saving}
          title={model.description ?? undefined} onClick={() => void choose(modelRuntime, model.id)}>
          <span>{model.label}</span>
          {chatModel === model.id ? <Check size={14} /> : null}
        </button>)}
      </div>
    </> : null}
    {error ? <p role="alert" className="app-model-picker-message">{error}</p> : null}
  </div>;

  return <>
    <div className="app-model-effort-pill" ref={triggerRef} data-composer-agent-runtime="true">
      <button type="button" aria-haspopup="dialog" aria-expanded={open} aria-controls={id}
        aria-label={`Agent runtime, ${label}${liveState ? `, ${liveState}` : ''}`}
        title={turnRuntime?.detail ?? (liveState ? `${label}: ${liveState}` : label)}
        onClick={() => setOpen((value) => !value)}>
        <span className="flex min-w-0 items-center gap-1.5">
          <span aria-hidden="true" className={cn('h-1.5 w-1.5 shrink-0 rounded-full', dot)} />
          <span className="app-model-pill-label truncate">{liveState && turnRuntime?.state !== 'working' ? `${label} · ${liveState}` : label}</span>
        </span>
      </button>
      {open ? typeof document !== 'undefined' ? createPortal(menu, document.body) : menu : null}
    </div>
    {(chat ? chat.effective === 'kordi' : Boolean(error)) ? children : null}
  </>;
}
