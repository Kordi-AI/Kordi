import { useEffect, useRef } from 'react';
import { RadioTower } from 'lucide-react';
import { SidebarListRow } from '@/components/SidebarListChrome';
import { cn } from '@/lib/utils';
import { closePersonalAgentPage, openPersonalAgentPage, registerPersonalAgentSessionOpener, usePersonalAgentPageOpen } from './personalAgentPageState';
import { personalAgentStatusLine, useDefaultPersonalAgentStatus } from './personalAgentStatus';

/**
 * The Personal agent entry under New in Agent Chats: a status line, not a
 * chat. It opens the Personal agent page; the agent's chat is an ordinary
 * chat in the list.
 */
export function PersonalAgentStatusEntry({ activeConvId, onSelectChatSession }: {
  activeConvId: string;
  onSelectChatSession: (sessionId: string) => void;
}) {
  const status = useDefaultPersonalAgentStatus();
  const open = usePersonalAgentPageOpen();
  useEffect(() => registerPersonalAgentSessionOpener(onSelectChatSession), [onSelectChatSession]);
  // Choosing a chat anywhere changes the selection and closes the page.
  const selection = useRef(activeConvId);
  useEffect(() => {
    if (selection.current === activeConvId) return;
    selection.current = activeConvId;
    closePersonalAgentPage();
  }, [activeConvId]);
  useEffect(() => closePersonalAgentPage, []);
  const line = personalAgentStatusLine(status);
  const live = status?.connected === true && status.proactive;
  return (
    <div className="app-personal-agent-entry-row">
      <SidebarListRow
        data-testid="personal-agent-entry"
        className={cn('app-personal-agent-entry', open && 'is-active')}
        selected={open}
        aria-current={open ? 'page' : undefined}
        onClick={() => (open ? closePersonalAgentPage() : openPersonalAgentPage())}
        avatar={<span className={cn('app-personal-agent-entry-icon', live && 'is-live')} aria-hidden="true"><RadioTower className="h-[15px] w-[15px]" /></span>}
        title="Personal agent"
        subtitle={line || undefined}
      />
    </div>
  );
}
