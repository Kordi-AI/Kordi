import { ChatProjectPicker } from '@/features/projects/ChatProjectPicker';
import { useLayoutEffect, useRef, useState } from 'react';
import { Archive, ArchiveRestore, Bell, BellOff, CheckCircle2, CircleOff, Download, LoaderCircle, Mail, Pencil, Pin, PinOff, Trash2 } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { ErrorLine } from '@/components/ui/ErrorLine';
import {
  AppDialog,
  AppDialogActions,
  AppDialogTitle,
  type AppDialogAnchor,
} from '@/components/ui/dialog';

export type SessionContextMenuTarget = {
  sessionId: string;
  sessionName: string;
  x: number;
  y: number;
  canRename?: boolean;
  canChooseProject?: boolean;
  archived?: boolean;
  pinned?: boolean;
  muted?: boolean;
  unread?: boolean;
  /** An agent's personal session: read state and mute only. */ personalAgent?: { agentId: string };
  /** A group channel other than its first, for a group admin: it can be closed. */
  dissolvableChannel?: { groupSpaceId: string };
  /** The chat belongs to a closed group: deleting it leaves the group. */
  closedGroup?: boolean;
};

export type GroupContextMenuTarget = {
  groupSpaceId: string;
  groupName: string;
  exportSessionId?: string;
  sessionIds: string[];
  x: number;
  y: number;
  archived?: boolean;
  pinned?: boolean;
  muted?: boolean;
  /** The group was closed: the menu keeps Pin, Archive and Delete chat. */
  closed?: boolean;
  /** The chat Delete chat removes for a closed group, which leaves it. */
  deleteSessionId?: string;
};

export type SessionActionTarget = {
  sessionId: string;
  sessionName: string;
  anchorRect?: AppDialogAnchor | null;
  /** Deleting leaves a closed group: it does not come back. */
  closedGroup?: boolean;
};

type SessionContextMenuProps = {
  target: SessionContextMenuTarget;
  onClose: () => void;
  onRename: (target: SessionActionTarget) => void;
  onArchive: (sessionId: string) => void;
  onRestore: (sessionId: string) => void;
  onSetPinned: (sessionId: string, pinned: boolean) => void;
  onSetMuted: (sessionId: string, muted: boolean) => void;
  onSetUnread: (sessionId: string, unread: boolean) => void;
  onExport: (target: SessionActionTarget) => void;
  onDelete: (target: SessionActionTarget) => void;
  onDissolveChannel?: (target: SessionActionTarget & { groupSpaceId: string }) => void;
};

export function SessionContextMenu({
  target,
  onClose,
  onRename,
  onArchive,
  onRestore,
  onSetPinned,
  onSetMuted,
  onSetUnread,
  onExport,
  onDelete,
  onDissolveChannel,
}: SessionContextMenuProps) {
  const run = (action: () => void) => {
    onClose();
    action();
  };
  return (
    <div className="fixed inset-0 z-50" onMouseDown={onClose}>
      <div
        className="app-transient-surface app-dense-menu app-context-menu absolute"
        style={{
          left: Math.max(12, Math.min(target.x, window.innerWidth - 232)),
          top: Math.max(12, Math.min(target.y, window.innerHeight - 300)),
        }}
        onMouseDown={(event) => event.stopPropagation()}
      >
        {target.canRename !== false ? (
          <button
            type="button"
            className="app-dense-menu-row"
            onClick={() => {
              onClose();
              onRename({
                sessionId: target.sessionId,
                sessionName: target.sessionName,
                anchorRect: { left: target.x, top: target.y, width: 1, height: 1 },
              });
            }}
          >
            <Pencil aria-hidden="true" />
            Rename
          </button>
        ) : null}
        {target.canChooseProject ? <ChatProjectPicker key={target.sessionId} sessionId={target.sessionId} menuLabel /> : null}
        {!target.archived ? (
          <button
            type="button"
            data-session-context-action="pin"
            className="app-dense-menu-row"
            onClick={() => run(() => onSetPinned(target.sessionId, !target.pinned))}
          >
            {target.pinned
              ? <PinOff aria-hidden="true" />
              : <Pin aria-hidden="true" />}
            {target.pinned ? 'Unpin' : 'Pin'}
          </button>
        ) : null}
        <button
          type="button"
          data-session-context-action={target.unread ? 'read' : 'unread'}
          className="app-dense-menu-row"
          onClick={() => run(() => onSetUnread(target.sessionId, !target.unread))}
        >
          {target.unread
            ? <CheckCircle2 aria-hidden="true" />
            : <Mail aria-hidden="true" />}
          {target.unread ? 'Mark as read' : 'Mark as unread'}
        </button>
        <button
          type="button"
          data-session-context-action="mute"
          className="app-dense-menu-row"
          onClick={() => run(() => onSetMuted(target.sessionId, !target.muted))}
        >
          {target.muted
            ? <Bell aria-hidden="true" />
            : <BellOff aria-hidden="true" />}
          {target.muted ? 'Unmute' : 'Mute notifications'}
        </button>
        <button
          type="button"
          data-session-context-action={target.archived ? 'restore' : 'archive'}
          className="app-dense-menu-row"
          onClick={() => run(() => (
            target.archived
              ? onRestore(target.sessionId)
              : onArchive(target.sessionId)
          ))}
        >
          {target.archived
            ? <ArchiveRestore aria-hidden="true" />
            : <Archive aria-hidden="true" />}
          {target.archived ? 'Restore' : 'Archive'}
        </button>
        <button
          type="button"
          data-session-context-action="export"
          className="app-dense-menu-row"
          onClick={() => run(() => onExport({ sessionId: target.sessionId, sessionName: target.sessionName }))}
        >
          <Download aria-hidden="true" />
          Export
        </button>
        <div className="app-dense-menu-divider" />
        <button
          type="button"
          className="app-dense-menu-row app-dense-menu-danger"
          onClick={() => {
            onClose();
            onDelete({
              sessionId: target.sessionId,
              sessionName: target.sessionName,
              anchorRect: { left: target.x, top: target.y, width: 1, height: 1 },
              ...(target.closedGroup ? { closedGroup: true } : {}),
            });
          }}
        >
          <Trash2 aria-hidden="true" />
          Delete chat
        </button>
        {target.dissolvableChannel && onDissolveChannel ? (
          <button
            type="button"
            data-session-context-action="close-channel"
            className="app-dense-menu-row app-dense-menu-danger"
            onClick={() => {
              onClose();
              onDissolveChannel({
                sessionId: target.sessionId,
                sessionName: target.sessionName,
                groupSpaceId: target.dissolvableChannel!.groupSpaceId,
                anchorRect: { left: target.x, top: target.y, width: 1, height: 1 },
              });
            }}
          >
            <CircleOff aria-hidden="true" />
            Close channel
          </button>
        ) : null}
      </div>
    </div>
  );
}

export function GroupContextMenu({
  target,
  onClose,
  onSetPinned,
  onSetMuted,
  onMarkRead,
  onExport,
  onArchive,
  onRestore,
  onDelete,
}: {
  target: GroupContextMenuTarget;
  onClose: () => void;
  onSetPinned: (groupSpaceId: string, pinned: boolean) => void;
  onSetMuted: (groupSpaceId: string, sessionIds: string[], muted: boolean) => void;
  onMarkRead: (sessionIds: string[]) => void;
  onExport?: (target: SessionActionTarget) => void;
  onArchive: (groupSpaceId: string, sessionIds: string[]) => void;
  onRestore: (groupSpaceId: string, sessionIds: string[]) => void;
  /** Offered for a closed group only. */
  onDelete?: (target: SessionActionTarget) => void;
}) {
  const menuRef = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const menu = menuRef.current;
    if (!menu) return;
    const place = () => {
      menu.style.left = Math.max(12, Math.min(target.x, window.innerWidth - menu.offsetWidth - 12)) + 'px';
      menu.style.top = Math.max(12, Math.min(target.y, window.innerHeight - menu.offsetHeight - 12)) + 'px';
    };
    place();
    window.addEventListener('resize', place);
    return () => window.removeEventListener('resize', place);
  }, [target]);
  const deleteSessionId = target.closed ? target.deleteSessionId?.trim() : '';
  const { groupSpaceId, sessionIds, archived, pinned, muted, closed, exportSessionId } = target;
  function row(action: string, label: string, Icon: typeof Pin, select: () => void) {
    return (
      <button type="button" data-group-context-action={action}
        className={action === 'delete' ? 'app-dense-menu-row app-dense-menu-danger' : 'app-dense-menu-row'}
        onClick={() => { onClose(); select(); }}>
        <Icon aria-hidden="true" />
        {label}
      </button>
    );
  }
  return (
    <div className="fixed inset-0 z-50" onMouseDown={onClose}>
      <div
        className="app-transient-surface app-dense-menu app-context-menu app-group-context-menu absolute"
        ref={menuRef}
        onMouseDown={(event) => event.stopPropagation()}
        aria-label={`Actions for ${target.groupName}`}
      >
        {!archived && row('pin', pinned ? 'Unpin group' : 'Pin group', pinned ? PinOff : Pin,
          () => onSetPinned(groupSpaceId, !pinned))}
        {!closed && row('read', 'Mark group as read', CheckCircle2, () => onMarkRead(sessionIds))}
        {!closed && row('mute', muted ? 'Unmute group' : 'Mute group', muted ? Bell : BellOff,
          () => onSetMuted(groupSpaceId, sessionIds, !muted))}
        {archived
          ? row('restore', 'Restore group', ArchiveRestore, () => onRestore(groupSpaceId, sessionIds))
          : row('archive', 'Archive group', Archive, () => onArchive(groupSpaceId, sessionIds))}
        {exportSessionId && onExport && row('export', 'Export', Download,
          () => onExport({ sessionId: exportSessionId, sessionName: target.groupName }))}
        {deleteSessionId && onDelete ? (
          <>
            <div className="app-dense-menu-divider" />
            {row('delete', 'Delete chat', Trash2, () => onDelete({
              sessionId: deleteSessionId,
              sessionName: target.groupName,
              anchorRect: { left: target.x, top: target.y, width: 1, height: 1 },
              closedGroup: true,
            }))}
          </>
        ) : null}
      </div>
    </div>
  );
}

type RenameSessionDialogProps = {
  target: SessionActionTarget;
  onCancel: () => void;
  onConfirm: (sessionId: string, title: string) => void;
};

export function RenameSessionDialog({ target, onCancel, onConfirm }: RenameSessionDialogProps) {
  const [draft, setDraft] = useState(target.sessionName);
  const trimmed = draft.trim();
  const canSubmit = trimmed.length > 0 && trimmed !== target.sessionName.trim();
  const submit = () => {
    if (!canSubmit) return;
    onConfirm(target.sessionId, trimmed);
    onCancel();
  };
  return (
    <AppDialog
      titleId="rename-session-dialog-title"
      onDismiss={onCancel}
      presentation="popover"
      anchorRect={target.anchorRect}
    >
      <AppDialogTitle id="rename-session-dialog-title" className="text-[13px] leading-5">Rename session</AppDialogTitle>
      <input
        autoFocus
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter') {
            event.preventDefault();
            submit();
          }
        }}
        placeholder="Session title"
        className="app-input-shell mt-3 h-9 w-full rounded-[12px] px-3 text-[13px] outline-none"
      />
      <AppDialogActions className="mt-3 gap-2">
        <Button variant="quiet" size="sm" className="rounded-[12px] px-3" onClick={onCancel}>Cancel</Button>
        <Button
          size="sm"
          className="rounded-[12px] px-3"
          disabled={!canSubmit}
          onClick={submit}
        >
          Rename
        </Button>
      </AppDialogActions>
    </AppDialog>
  );
}

type DeleteSessionDialogProps = {
  target: SessionActionTarget;
  onCancel: () => void;
  onConfirm: (sessionId: string) => Promise<void> | void;
};

export function DeleteSessionDialog({ target, onCancel, onConfirm }: DeleteSessionDialogProps) {
  const [isDeleting, setIsDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const cancel = () => {
    if (isDeleting) return;
    onCancel();
  };

  const confirm = async () => {
    if (isDeleting) return;
    setIsDeleting(true);
    setError(null);
    try {
      await onConfirm(target.sessionId);
      onCancel();
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : String(caught);
      setError(`Could not remove chat: ${message}`);
      setIsDeleting(false);
    }
  };

  return (
    <AppDialog
      titleId="remove-chat-dialog-title"
      onDismiss={cancel}
      dismissDisabled={isDeleting}
      busy={isDeleting}
      presentation="popover"
      anchorRect={target.anchorRect}
    >
      <AppDialogTitle id="remove-chat-dialog-title" className="text-[13px] leading-5">Delete this chat from your list?</AppDialogTitle>
      <p className="app-transient-muted mt-2 text-[11px] leading-4">
        {target.closedGroup
          ? 'It leaves your chat list. Others keep it.'
          : 'This does not delete it for other participants. It will return only when a new visible message arrives.'}
      </p>
      {error ? (
        <ErrorLine className="mt-2">{error}</ErrorLine>
      ) : null}
      <AppDialogActions className="mt-3 gap-2">
        <Button variant="quiet" size="sm" className="rounded-[12px] px-3" autoFocus disabled={isDeleting} onClick={cancel}>Cancel</Button>
        <Button
          size="sm"
          className="rounded-[12px] px-3"
          disabled={isDeleting}
          aria-busy={isDeleting}
          onClick={() => { void confirm(); }}
        >
          {isDeleting ? <LoaderCircle className="h-4 w-4 animate-spin motion-reduce:animate-none" aria-hidden="true" /> : null}
          <span>{isDeleting ? 'Deleting…' : error ? 'Try again' : 'Delete chat'}</span>
        </Button>
      </AppDialogActions>
    </AppDialog>
  );
}
