import type { ReactNode } from 'react';
import { navigateGroupMenu } from './groupMenuTransition';
import {
  ChevronRight,
  Plus,
  Settings2,
  UserPlus,
  Video,
  X,
} from 'lucide-react';

import { useCloudCallContext } from '@/features/cloud/useCloudCallContext';
import { GroupAvatar } from '@/kordi-app/components/GroupAvatar';
import type { ParticipantSpaceViewModel } from '@/kordi-app/types';
import { formatDesktopDate } from '@/lib/time';

function groupCreatedLabel(space: ParticipantSpaceViewModel) {
  return typeof space.createdAtMs === 'number'
    && Number.isFinite(space.createdAtMs)
    && space.createdAtMs > 0
    ? `Created ${formatDesktopDate(space.createdAtMs)}`
    : 'Created locally';
}

function GroupProfileAvatar({ space }: { space: ParticipantSpaceViewModel }) {
  return <GroupAvatar avatars={space.avatarStack} imageUrl={space.groupAvatar?.imageUrl} name={space.title} className="h-8 w-8" />;
}

function GroupProfileAction({
  icon,
  label,
  onClick,
  disabled = false,
  title,
  actionKey,
}: {
  icon: ReactNode;
  label: string;
  onClick: () => void;
  disabled?: boolean;
  title?: string;
  actionKey?: string;
}) {
  return (
    <button
      type="button"
      className="app-transient-flat-action app-group-profile-action grid min-w-0 grid-cols-[16px_minmax(0,1fr)_12px] items-center gap-[9px] rounded-md px-[7px] text-left"
      onClick={actionKey ? (event) => navigateGroupMenu(event, onClick) : onClick}
      disabled={disabled}
      title={title ?? label}
      data-group-profile-action={actionKey}
    >
      {icon}
      <span className="truncate text-xs font-[450]">{label}</span>
      {actionKey ? <ChevronRight className="h-3 w-3 text-[color:var(--app-transient-subtle-text)]" aria-hidden="true" /> : null}
    </button>
  );
}

export function GroupProfileHeader({
  space,
  memberCount,
  adminCount,
  canInvitePeople,
  avatarEditor,
  titleSlot,
  onClose,
  onCreateChannel,
  onAddPeople,
  onManage,
}: {
  space: ParticipantSpaceViewModel;
  memberCount: number;
  adminCount: number;
  canInvitePeople: boolean;
  avatarEditor?: ReactNode;
  /** Replaces the plain title, for example with the admin's inline rename. */
  titleSlot?: ReactNode;
  onClose: () => void;
  onCreateChannel?: () => void;
  onAddPeople: () => void;
  /** Opens the admin-only Manage level; without it the action is hidden. */
  onManage?: () => void;
}) {
  const calls = useCloudCallContext();
  const callConversation = space.sessions.find((session) => (
    Boolean(calls?.callForConversation(session.conversation))
  ))?.conversation ?? space.sessions[0]?.conversation ?? null;
  const callTarget = callConversation
    ? calls?.targetForConversation(callConversation) ?? null
    : null;
  const activeCall = callConversation
    ? calls?.callForConversation(callConversation) ?? null
    : null;
  const callIsCurrent = Boolean(activeCall && calls?.currentCall?.call.id === activeCall.id);
  const callBusyElsewhere = Boolean(calls?.currentCall && !callIsCurrent);
  const openVideoChat = () => {
    if (!calls || !callConversation || callTarget?.kind !== 'group' || callBusyElsewhere) return;
    onClose();
    if (!activeCall) {
      void calls.start(callConversation, 'video');
      return;
    }
    if (callIsCurrent) calls.show();
    else void calls.join(activeCall, callTarget.sessionId);
  };

  return (
    <header className="app-group-management-header relative grid shrink-0 grid-cols-[34px_minmax(0,1fr)_18px] items-center gap-x-[9px] px-3 pt-[13px] text-left">
      <h2 className="sr-only">Group management</h2>
      <button
        type="button"
        onClick={onClose}
        className="app-button-quiet app-group-management-close absolute right-2 top-2.5 grid h-6 w-6 place-items-center rounded-[10px] p-0"
        aria-label="Close group management"
      >
        <X className="h-4 w-4" />
      </button>
      <div className="flex items-center justify-center">
        {avatarEditor ?? <GroupProfileAvatar space={space} />}
      </div>
      <div className="min-w-0">
        {titleSlot ?? (
          <div className="text-[13px] font-semibold leading-[17px] wrap-anywhere" title={space.title}>
            {space.title}
          </div>
        )}
        <p className="mt-[3px] text-[9px] leading-[13px] text-[color:var(--utility-muted-text)]">
          {memberCount} member{memberCount === 1 ? '' : 's'} · {groupCreatedLabel(space)}
          <span className="sr-only">
            {' · '}{memberCount} people · {adminCount} admin{adminCount === 1 ? '' : 's'}
          </span>
        </p>
      </div>
      <div className="app-group-profile-actions col-span-full mt-3 grid border-y py-1">
        {canInvitePeople ? (
          <GroupProfileAction
            icon={<UserPlus className="h-4 w-4" aria-hidden="true" />}
            label="Add people"
            actionKey="add-people"
            onClick={onAddPeople}
          />
        ) : null}
        {onCreateChannel ? (
          <GroupProfileAction
            icon={<Plus className="h-4 w-4" aria-hidden="true" />}
            label="Create channel"
            onClick={onCreateChannel}
            actionKey="create-channel"
          />
        ) : null}
        {calls && callTarget?.kind === 'group' ? (
          <GroupProfileAction
            icon={<Video className="h-4 w-4" aria-hidden="true" />}
            label={activeCall ? callIsCurrent ? 'Return' : 'Join' : 'Video chat'}
            onClick={openVideoChat}
            disabled={callBusyElsewhere}
            title={callBusyElsewhere ? 'Finish your current call first' : undefined}
          />
        ) : null}
        {onManage ? (
          <GroupProfileAction
            icon={<Settings2 className="h-4 w-4" aria-hidden="true" />}
            label="Manage"
            onClick={onManage}
            actionKey="manage"
          />
        ) : null}
      </div>
    </header>
  );
}
