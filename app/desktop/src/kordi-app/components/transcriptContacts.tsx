import { SidebarListRow } from '@/components/SidebarListChrome';
import { cn } from '@/lib/utils';
import { LoaderCircle } from 'lucide-react';
import { contactRequestDisplayName, contactRequestSummary, contactSecondaryLine, isOutgoingContactRequest } from '../contactPresentation';
import type { Contact, ContactRequest } from '../types';
import { contactTypeLabel } from './contactTypeLabel';
import { IdentityAvatar, type IdentityAvatarKind } from './IdentityAvatar';

function contactAvatarKind(contact: Contact): IdentityAvatarKind {
  return contact.classType === 'my-agents' || contact.classType === 'other-users-agents' ? 'agent' : 'human';
}

function requestAvatarKind(request: ContactRequest): IdentityAvatarKind {
  return /agent/i.test(request.title) ? 'agent' : 'human';
}

export function ContactRow({
  contact,
  active,
  onSelect,
  now,
}: {
  contact: Contact;
  active: boolean;
  onSelect: () => void;
  /** Clock for the "last seen" line; the list passes a ticking value. */
  now?: number;
}) {
  const typeLabel = contactTypeLabel(contact);
  const secondaryLine = contactSecondaryLine(contact, now);
  return (
    <SidebarListRow
      onClick={onSelect}
      selected={active}
      className={cn('app-contact-row', active && 'app-contact-row-selected')}
      avatar={(
        <IdentityAvatar
          kind={contactAvatarKind(contact)}
          seed={contact.avatarSeed ?? contact.sourceParticipantId ?? contact.id}
          name={contact.name}
          imageUrl={contact.profileImageUrl}
          className="app-contacts-avatar h-9 w-9"
          presenceStatus={contact.presenceStatus}
          presenceLabel={contact.presenceStatus ? `${contact.name} is ${contact.presenceStatus === 'online' ? 'online' : 'offline'}` : null}
        />
      )}
      title={typeLabel ? <>{contact.name}<span className="app-contact-row-type">{typeLabel}</span></> : contact.name}
      subtitle={secondaryLine.text}
      subtitleClassName={cn('app-contact-row-meta', secondaryLine.online && 'app-contacts-presence-online')}
    />
  );
}

/**
 * One compact two-line row per pending request: avatar, name, handle or state, and a short trailing
 * control. Incoming rows carry an Accept pill; Reject and the full note live in the detail pane.
 */
export function ContactRequestRow({
  request,
  active,
  onSelect,
  onAccept,
  actionState = null,
}: {
  request: ContactRequest;
  active: boolean;
  onSelect?: () => void;
  onAccept?: () => void;
  actionState?: 'accepting' | 'rejecting' | null;
}) {
  const name = contactRequestDisplayName(request);
  const outgoing = isOutgoingContactRequest(request);
  const summary = actionState === 'accepting'
    ? 'Accepting and sending greeting…'
    : actionState === 'rejecting'
      ? 'Rejecting request…'
      : contactRequestSummary(request);

  return (
    <div
      className={cn(
        'app-contact-row app-contact-request-row',
        active && 'app-contact-row-selected',
      )}
    >
      <button
        type="button"
        onClick={onSelect}
        disabled={!onSelect}
        aria-current={active ? 'true' : undefined}
        className="app-contact-request-select"
      >
        <IdentityAvatar
          kind={requestAvatarKind(request)}
          seed={request.avatarSeed ?? request.targetNodeId ?? request.id}
          name={name}
          imageUrl={request.profileImageUrl}
          className="app-contacts-avatar h-9 w-9"
        />
        <span className="app-sidebar-list-row-text">
          <span className="app-sidebar-list-row-title">{name}</span>
          <span className="app-contact-row-meta app-sidebar-list-row-subtitle" aria-live={actionState ? 'polite' : undefined}>
            {summary}
          </span>
        </span>
      </button>
      {outgoing ? (
        <span className="app-contact-row-meta app-sidebar-list-row-meta relative shrink-0">Pending</span>
      ) : (
        <button
          type="button"
          className="app-contacts-accept-pill relative inline-flex h-6 shrink-0 items-center gap-1 self-center rounded-full px-2.5 text-[11.5px] font-semibold disabled:pointer-events-none disabled:opacity-50"
          onClick={onAccept}
          disabled={!onAccept || Boolean(actionState)}
        >
          {actionState === 'accepting' ? (
            <>
              <LoaderCircle className="h-3 w-3 animate-spin" aria-hidden="true" />
              Accepting…
            </>
          ) : 'Accept'}
        </button>
      )}
    </div>
  );
}
