import type { PinActivity } from '@/pages/chatsPage.pinActivity';
import { useLayoutEffect, useRef, useState } from 'react';
import { formatDesktopTranscriptTimeLabel, refreshDesktopTimeZone } from '@/lib/time';
import { TranscriptTimeSeparator } from '@/features/chat/TranscriptTimeSeparator';
import type { TimelineEntryTimes } from '@/pages/chatsPage.timelineTimes';
import { revealPinActivity } from '@/pages/pinActivityMotion';
import { ErrorLine } from '@/components/ui/ErrorLine';
import { List, PinOff, X } from 'lucide-react';

import type { Message } from '@/kordi-app/types';
import type { PinnedMessageItem } from '@/pages/chatsPage.pinModel';

function pinnedMessagePreview(message: Message) {
  const text =
    message.turn?.assistantText?.trim()
    || message.text.trim()
    || message.detail?.trim();
  if (text) return text.replace(/\s+/g, ' ');
  const attachments = message.attachments ?? [];
  if (attachments.length === 1) {
    return attachments[0]?.kind === 'image'
      ? 'Photo'
      : attachments[0]?.name || 'Attachment';
  }
  if (attachments.length > 1) return `${attachments.length} attachments`;
  return 'Message';
}

function pinnedMessageSenderLabel(message: Message) {
  const sourceLabel = message.sourceSenderLabel?.trim();
  if (sourceLabel && sourceLabel.toLowerCase() !== 'me') return sourceLabel;
  const sender = message.sender?.trim();
  if (sender && sender.toLowerCase() !== 'me') return sender;
  return sourceLabel || sender || '';
}

function pinnedMessageTimeLabel(message: Message) {
  return message.timestampMs ? formatDesktopTranscriptTimeLabel(message.timestampMs) : message.time?.trim() || '';
}

export function PinnedMessageBar({
  items,
  onOpenMessage,
  onRequestUnpin,
}: {
  items: readonly PinnedMessageItem[];
  onOpenMessage: (message: Message) => void;
  onRequestUnpin: (item: PinnedMessageItem) => void;
}) {
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const listRef = useRef<HTMLDialogElement>(null);
  const itemKey = (item: PinnedMessageItem) => `${item.scope}:${item.message.id}`;
  const selectedIndex = Math.max(0, items.findIndex((item) => itemKey(item) === selectedKey));
  const activeItem = items[selectedIndex];
  if (!activeItem) return null;
  const cycle = () => {
    const next = items[(selectedIndex + 1) % items.length];
    setSelectedKey(itemKey(next));
    onOpenMessage(next.message);
  };
  return (
    <div
      data-pinned-message-bar="true"
      data-pinned-message-count={items.length}
      data-pinned-message-index={selectedIndex}
      className="app-pinned-message-bar app-pin-stack"
    >
      <button type="button" className="app-pin-stack-cycle" onClick={cycle}
        aria-label={items.length > 1 ? `Next pinned message, ${selectedIndex + 1} of ${items.length}` : 'Open pinned message'}>
        <span className="app-pin-stack-markers" aria-hidden="true">
          {items.map((item, index) => <span key={itemKey(item)} data-active={index === selectedIndex} />)}
        </span>
        <span className="app-pin-stack-copy" aria-live="polite" aria-atomic="true">
          <span className="app-pin-stack-heading">Pinned message
            {items.length > 1 ? <span className="app-pin-stack-position">{selectedIndex + 1} / {items.length}</span> : null}
          </span>
          <span className="app-pin-stack-preview" key={itemKey(activeItem)}>{pinnedMessagePreview(activeItem.message)}</span>
        </span>
      </button>
      <button type="button" className="app-pin-stack-list-button" onClick={(event) => {
        // Closing returns focus to whatever had it at showModal, and WebKit
        // does not focus a clicked button, so give this button focus first.
        event.currentTarget.focus({ preventScroll: true });
        // Focus the dialog itself so opening it does not draw a focus ring on the close button.
        listRef.current?.showModal();
        listRef.current?.focus();
      }}
        aria-label={`View all ${items.length} pinned messages`} title="View pinned messages">
        <List size={16} strokeWidth={1.6} aria-hidden="true" />
      </button>
      <dialog ref={listRef} aria-label="Pinned messages" className="app-pin-list-dialog" tabIndex={-1} onClick={(event) => {
        if (event.target !== event.currentTarget) return;
        const bounds = event.currentTarget.getBoundingClientRect();
        if (event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top || event.clientY > bounds.bottom) listRef.current?.close();
      }}>
        <header className="app-pin-list-header">
          <h2>Pinned messages</h2>
          <button type="button" className="app-pin-list-close" onClick={() => listRef.current?.close()} aria-label="Close pinned messages"><X size={16} aria-hidden="true" /></button>
        </header>
        <div className="app-pin-list-items">
          {items.map((item) => <div className="app-pin-list-row" key={itemKey(item)}>
            <button type="button" className="app-pin-list-open" onClick={() => {
              setSelectedKey(itemKey(item));
              listRef.current?.close();
              onOpenMessage(item.message);
            }}>
              <span className="app-pin-list-meta">
                <b>{pinnedMessageSenderLabel(item.message) || 'Message'}</b>
                {pinnedMessageTimeLabel(item.message) ? <span>{pinnedMessageTimeLabel(item.message)}</span> : null}
                {item.scope === 'shared' ? null : <span>Only you</span>}
              </span>
              <span className="app-pin-list-preview">{pinnedMessagePreview(item.message)}</span>
            </button>
            <button type="button" className="app-pin-list-unpin" aria-label={`Unpin ${pinnedMessagePreview(item.message)}`} title="Unpin" onClick={() => {
              listRef.current?.close();
              onRequestUnpin(item);
            }}><PinOff size={15} aria-hidden="true" /></button>
          </div>)}
        </div>
      </dialog>
    </div>
  );
}

// The transcript passes a time only when this event starts a new period, so a
// run of events in the same period shares one time.
export function PinActivityNotice({ activity, times, timeZone }: {
  activity: PinActivity;
  times?: TimelineEntryTimes;
  timeZone?: string;
}) {
  const noticeRef = useRef<HTMLDivElement | null>(null);
  useLayoutEffect(() => {
    if (!activity.animate || !noticeRef.current) return;
    const animation = revealPinActivity(noticeRef.current, activity.id);
    return () => animation?.cancel();
  }, [activity.animate, activity.id]);
  const separatorTimeZone = timeZone ?? refreshDesktopTimeZone();
  return (
    <div ref={noticeRef} data-pin-activity="true" role="status">
      {times?.dateLabel ? (
        <TranscriptTimeSeparator timestampMs={activity.timestampMs} label={times.dateLabel} timeZone={separatorTimeZone} dateOnly />
      ) : null}
      {times?.timeLabel ? (
        <TranscriptTimeSeparator timestampMs={activity.timestampMs} label={times.timeLabel} timeZone={separatorTimeZone} />
      ) : null}
      <div className="app-system-notice-row flex justify-center px-2 py-0.5">
        <span className="app-system-notice-text max-w-[min(100%,34rem)] truncate px-2.5 py-0.5 text-center text-[11px] leading-5 text-[color:var(--utility-muted-text)]">
          {activity.label}
        </span>
      </div>
    </div>
  );
}

export function PinMessageDialog({
  mode,
  message: _message,
  pinForEveryone,
  error,
  onTogglePinForEveryone,
  onCancel,
  onConfirm,
}: {
  mode: 'pin' | 'unpin';
  message: Message;
  pinForEveryone: boolean;
  error?: string | null;
  onTogglePinForEveryone: (value: boolean) => void;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const isPin = mode === 'pin';
  return (
    <div
      className="app-transient-overlay fixed inset-0 z-[300] grid place-items-center px-4"
      data-pin-message-dialog={mode}
    >
      <div className="app-transient-surface w-full max-w-[28rem] rounded-[18px] border px-6 py-5">
        <div className="text-[15px] font-medium leading-6">
          {isPin ? 'Pin this message?' : 'Unpin this message?'}
        </div>
        {isPin ? (
          <label className="mt-5 flex items-center gap-3 text-[14px] font-medium leading-5">
            <input
              type="checkbox"
              checked={pinForEveryone}
              onChange={(event) =>
                onTogglePinForEveryone(event.currentTarget.checked)
              }
              className="h-5.5 w-5.5 rounded border-2 border-[color:var(--app-transient-border)]"
            />
            <span>Pin for everyone</span>
          </label>
        ) : null}
        {error ? <ErrorLine className="mt-4">{error}</ErrorLine> : null}
        <div className="mt-6 flex justify-end gap-2 text-[14px] font-semibold">
          <button
            type="button"
            onClick={onCancel}
            className="app-button-quiet app-transient-flat-action rounded-[10px] px-3 py-1.5"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={onConfirm}
            className="app-transient-row app-transient-row-selected rounded-[10px] px-3 py-1.5 transition"
          >
            {isPin ? 'Pin' : 'Unpin'}
          </button>
        </div>
      </div>
    </div>
  );
}
