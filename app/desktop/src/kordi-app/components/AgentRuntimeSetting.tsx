import { useCallback, useEffect, useState } from 'react';

import { invokeDesktop } from '@/lib/desktopInvoke';
import { AgentRuntimeInstallSteps } from './AgentRuntimeInstallSteps';
import {
  agentRuntimeLimitsText, agentRuntimeStatus, type AgentRuntimeInstallOption, type DesktopAgentRuntime,
} from './agentRuntimeStatus';
import { SettingsRow, SettingsSelect } from './settingsLayout';

type DesktopAgentRuntimes = {
  selected: string;
  defaultRuntime: string;
  runtimes: DesktopAgentRuntime[];
  /** False in the Mac app, which has no built-in runtime. */
  builtInAvailable?: boolean;
  installOptions?: AgentRuntimeInstallOption[];
};

function optionLabel(runtime: DesktopAgentRuntime) {
  if (runtime.id === 'kordi') return 'Kordi (built in)';
  if (runtime.id === 'auto') return 'Automatic';
  const status = agentRuntimeStatus(runtime);
  return status.ready ? runtime.label : `${runtime.label} (${status.text.toLowerCase()})`;
}

/**
 * Which runtime runs this Mac's agent turns, and the state of each one: found,
 * where, which version, signed in and its usage limits.
 */
export function AgentRuntimeSetting() {
  const [state, setState] = useState<DesktopAgentRuntimes | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const run = useCallback(async (command: string, args?: Record<string, unknown>) => {
    setBusy(true);
    setError(null);
    try {
      setState(await invokeDesktop<DesktopAgentRuntimes>(command, args));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    invokeDesktop<DesktopAgentRuntimes>('desktop_agent_runtimes')
      .then((next) => { if (active) setState(next); })
      .catch((reason: unknown) => { if (active) setError(reason instanceof Error ? reason.message : String(reason)); });
    return () => { active = false; };
  }, []);

  const runtimes = state?.runtimes ?? [];
  const builtIn = state?.builtInAvailable ?? true;
  const automatic = runtimes.find((runtime) => runtime.id !== 'kordi' && runtime.id !== 'auto'
    && agentRuntimeStatus(runtime).ready);
  const selected = runtimes.find((runtime) => runtime.id === state?.selected);
  const fallback = builtIn ? 'Kordi' : 'no agent';
  const description = error
    ?? (state?.selected === 'auto'
      ? `Uses the first ready agent: Claude Code, then Codex, then the others. Now ${automatic?.label ?? fallback}.`
      : selected && selected.id !== 'kordi'
        ? `Your turns run on ${selected.label} with its own sign-in and model.`
        : 'Your turns run on Kordi’s built-in runtime.');
  const others = builtIn
    ? 'Requests from other people always use Kordi.'
    : 'Requests from other people run only on Claude Code, limited to Kordi’s tools.';
  const installOptions = state && !builtIn && !automatic ? state.installOptions ?? [] : [];

  return (
    <>
      <SettingsRow
        className="app-settings-option-row"
        title="Agent runtime"
        description={`${description} Each chat can switch it from the composer. ${others}`}
        control={(
          <SettingsSelect
            label="Agent runtime"
            value={state?.selected ?? 'auto'}
            disabled={!state || busy}
            options={(state ? runtimes : [{ id: 'auto', label: 'Automatic', installed: true, path: null, version: null, signedIn: null }])
              .map((runtime) => ({ value: runtime.id, label: optionLabel(runtime) }))}
            onChange={(event) => { void run('desktop_set_agent_runtime', { runtime: event.target.value }); }}
          />
        )}
      />
      {installOptions.length > 0 ? (
        <SettingsRow
          className="app-settings-option-row"
          title="Install an agent"
          description="No agent is ready on this Mac. Install one, sign in, then check again."
        >
          <AgentRuntimeInstallSteps options={installOptions} />
        </SettingsRow>
      ) : null}
      {runtimes.filter((runtime) => runtime.id !== 'kordi' && runtime.id !== 'auto').map((runtime) => {
        const status = agentRuntimeStatus(runtime);
        const where = runtime.path
          ? runtime.customCommand ? `Custom command: ${runtime.path}` : runtime.path
          : runtime.customCommand ? 'Custom command not found' : 'Not found on this Mac';
        const limits = agentRuntimeLimitsText(runtime);
        return (
          <SettingsRow
            key={runtime.id}
            className="app-settings-option-row"
            title={runtime.label}
            description={limits ? `${where} · ${limits}` : where}
            control={<span className={status.ready ? 'text-[13px] font-medium' : 'text-[13px] text-[color:var(--utility-muted-text)]'}>{status.text}</span>}
          />
        );
      })}
      {state ? (
        <SettingsRow
          className="app-settings-option-row"
          title="Check again"
          description="After installing an agent or signing in to one."
          control={(
            <button type="button" className="app-button-quiet rounded-lg px-2.5 py-1 text-[13px] font-medium" disabled={busy}
              onClick={() => { void run('desktop_agent_runtimes', { refresh: true }); }}>
              {busy ? 'Checking…' : 'Check'}
            </button>
          )}
        />
      ) : null}
    </>
  );
}
