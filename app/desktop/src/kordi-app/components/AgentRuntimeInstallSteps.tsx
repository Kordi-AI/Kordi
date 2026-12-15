import { openDesktopExternalUrl } from '@/lib/desktop';
import type { AgentRuntimeInstallOption } from './agentRuntimeStatus';

/**
 * How to get an agent CLI when none is ready: each CLI's official install
 * command, its install page, and the command that signs in afterwards.
 */
export function AgentRuntimeInstallSteps({ options, className }: {
  options: AgentRuntimeInstallOption[];
  className?: string;
}) {
  if (options.length === 0) return null;
  return (
    <div className={className} data-agent-runtime-install="true">
      {options.map((option) => (
        <div key={option.runtime} className="flex flex-col gap-1 py-1">
          <div className="flex items-baseline justify-between gap-2 text-[12px]">
            <strong className="font-medium">{option.label}</strong>
            <a href={option.url} className="text-[11px] underline underline-offset-2"
              onClick={(event) => { event.preventDefault(); void openDesktopExternalUrl(option.url); }}>
              Install page
            </a>
          </div>
          <code className="block select-all overflow-x-auto whitespace-nowrap rounded-md px-2 py-1 text-[11px]"
            style={{ background: 'var(--app-transient-hover-bg, rgba(127,127,127,0.12))' }}>
            {option.command}
          </code>
          <span className="text-[11px] text-[color:var(--app-transient-muted-text,var(--utility-muted-text))]">
            Then run <code>{option.signIn}</code> in a terminal to sign in.
          </span>
        </div>
      ))}
    </div>
  );
}
