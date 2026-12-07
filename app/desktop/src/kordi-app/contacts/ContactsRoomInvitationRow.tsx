import { Check, LoaderCircle, X } from 'lucide-react';
import { cn } from '@/lib/utils';
import type { RoomGroupInvitation } from '@/features/commonGround/roomInvitations';
import { IdentityAvatar } from '../components/IdentityAvatar';

/** A group invitation in Contacts › Requests: inviter over "Invited you to <group>", with small Decline and Join buttons. */
export function ContactsRoomInvitationRow({
  invitation,
  active,
  busy,
  onOpen,
  onJoin,
  onDecline,
}: {
  invitation: RoomGroupInvitation;
  active: boolean;
  busy: boolean;
  /** Opens the invitation in the Contacts detail pane. */
  onOpen: () => void;
  onJoin: () => void;
  onDecline: () => void;
}) {
  return (
    <div
      className={cn(
        'app-contact-row app-contact-request-row app-contact-room-invitation-row',
        active && 'app-contact-row-selected',
      )}
    >
      <button
        type="button"
        onClick={onOpen}
        aria-current={active ? 'true' : undefined}
        className="app-contact-request-select"
      >
        <IdentityAvatar
          kind="human"
          seed={invitation.from.accountId}
          name={invitation.from.name}
          imageUrl={invitation.from.avatarUrl}
          className="app-contacts-avatar h-9 w-9"
        />
        <span className="app-sidebar-list-row-text">
          <span className="app-sidebar-list-row-title">{invitation.from.name}</span>
          <span className="app-contact-row-meta app-sidebar-list-row-subtitle">Invited you to {invitation.name}</span>
        </span>
      </button>
      <button
        type="button"
        className="app-contacts-invite-icon relative inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full disabled:pointer-events-none disabled:opacity-50"
        onClick={onDecline}
        disabled={busy}
        aria-label="Decline"
        title="Decline"
      >
        <X className="h-3.5 w-3.5" aria-hidden="true" />
      </button>
      <button
        type="button"
        className="app-contacts-invite-icon is-join relative inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full disabled:pointer-events-none disabled:opacity-50"
        onClick={onJoin}
        disabled={busy}
        aria-label="Join"
        title="Join"
      >
        {busy ? <LoaderCircle className="h-3.5 w-3.5 animate-spin" aria-hidden="true" /> : <Check className="h-3.5 w-3.5" aria-hidden="true" />}
      </button>
    </div>
  );
}
