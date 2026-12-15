import { GROUP_CLOSED_SEND_FAILURE, isGroupClosedError } from '@/features/chat/closedGroup';
import { CloudAuthError } from './cloudAuthError';

export type GroupMemberAddFailureKind =
  | 'not-admin'
  | 'not-contact'
  | 'unavailable'
  | 'group-full'
  | 'group-closed'
  | 'signed-out'
  | 'offline'
  | 'service';

/** Why adding people to a group failed, with the one line the add-people sheet shows. */
export class GroupMemberAddError extends Error {
  constructor(readonly kind: GroupMemberAddFailureKind, people = 1) {
    super(groupMemberAddFailureMessage(kind, people));
    this.name = 'GroupMemberAddError';
  }
}

export function groupMemberAddFailureMessage(kind: GroupMemberAddFailureKind, people = 1): string {
  switch (kind) {
    case 'not-admin': return 'Only group admins can add people. Ask an admin to add them.';
    case 'not-contact': return 'You can add only your contacts. Add them as a contact first.';
    case 'unavailable': return people > 1
      ? "Someone you picked can't be added: their Kordi account isn't available. Remove them and try again."
      : "This person can't be added: their Kordi account isn't available.";
    case 'group-full': return 'This group is full. Remove someone to make room.';
    case 'group-closed': return GROUP_CLOSED_SEND_FAILURE;
    case 'signed-out': return 'Sign in to Kordi to add people.';
    case 'offline': return "Couldn't reach Kordi. Check your connection and try again.";
    case 'service': return "Couldn't add them right now. Nothing changed; try again.";
  }
}

/**
 * The failure an add ended with, from the server's error code. `forbidden` names what a
 * refusal without a reason of its own means: older servers refused a member who is not an
 * admin that way, and a new group refuses people who are not the creator's contacts.
 */
export function groupMemberAddFailureKind(
  error: unknown,
  forbidden: Extract<GroupMemberAddFailureKind, 'not-admin' | 'not-contact'> = 'not-admin',
): GroupMemberAddFailureKind {
  if (error instanceof GroupMemberAddError) return error.kind;
  if (isGroupClosedError(error)) return 'group-closed';
  if (!(error instanceof CloudAuthError)) return 'service';
  switch (error.serverCode) {
    case 'GROUP_ADMIN_REQUIRED': return 'not-admin';
    case 'CONTACT_REQUIRED': return 'not-contact';
    case 'PERSON_UNAVAILABLE':
    case 'CHAT_BLOCKED': return 'unavailable';
    case 'GROUP_FULL': return 'group-full';
    case 'CHAT_FORBIDDEN': return forbidden;
  }
  if (error.code === 'invalid_session' || error.code === 'account_deleted' || error.status === 401) return 'signed-out';
  if (error.status === 0) return 'offline';
  return 'service';
}

export function groupMemberAddError(
  error: unknown,
  people = 1,
  forbidden?: Parameters<typeof groupMemberAddFailureKind>[1],
): GroupMemberAddError {
  return error instanceof GroupMemberAddError
    ? error
    : new GroupMemberAddError(groupMemberAddFailureKind(error, forbidden), people);
}

/** Who the group already had when an add finished: nothing was added for them, and nothing failed. */
export type GroupMemberAddResult = { alreadyInGroupNames: string[] };

/** The status line for people the group already has: nothing to add, and nothing failed. */
export function alreadyInGroupMessage(names: string[]): string {
  return names.length === 1 && names[0]?.trim()
    ? `${names[0].trim()} is already in this group.`
    : 'They are already in this group.';
}

/** The line under "Make group admin" or "Remove admin role" when the server refuses the change. */
export function groupAdminChangeFailureMessage(error: unknown): string {
  if (isGroupClosedError(error)) return GROUP_CLOSED_SEND_FAILURE;
  if (error instanceof CloudAuthError) {
    switch (error.serverCode) {
      case 'GROUP_ADMIN_REQUIRED': return 'Only group admins can change admins.';
      case 'last_group_admin': return 'A group needs at least one admin. Make someone else an admin first.';
      case 'group_owner_stays_admin': return 'The group owner stays an admin.';
    }
    if (error.code === 'invalid_session' || error.status === 401) return groupMemberAddFailureMessage('signed-out');
    if (error.status === 0) return groupMemberAddFailureMessage('offline');
    // A server from before admin changes has no such route.
    if (error.status === 404) return "Kordi's server can't change admins yet. Nothing changed.";
  }
  return "Couldn't change the admin role right now. Nothing changed; try again.";
}

/** The not-an-admin line for adding people, naming the admin when the group has exactly one. */
export function notAdminAddMessage(adminNames: string[]): string {
  const names = adminNames.map((name) => name.trim()).filter(Boolean);
  return names.length === 1
    ? `Only group admins can add people. Ask ${names[0]} to add them.`
    : groupMemberAddFailureMessage('not-admin');
}
