import type { CloudAccount } from '@/features/cloud/authClient';
import { groupAdminChangeFailureMessage } from '@/features/cloud/groupMemberAddFailure';
import type { CanonicalSessionState } from '@/kordi-app/types';

import {
  activeGroupAdminIds,
  canonicalGroupCreatorIdentityId,
  metadataGroupSpaceId,
  sessionMetadataRecord,
  uniqueStrings,
} from './useKordiAppModelHelpers';

export type GroupAdminChangeInput = {
  canonicalState: CanonicalSessionState;
  account: CloudAccount | null;
  /** The group's sessions on this device. */
  groupSessionIds: string[];
  identityId: string;
  isAdmin: boolean;
  /** Changes the role on the server; rejects with the server's refusal. */
  setServerAdmin: (input: { groupSpaceId: string; accountId: string; admin: boolean }) => Promise<unknown>;
};

export type PreparedGroupAdminChange = {
  actorIdentityId: string;
  rootSessionId: string;
  fallbackGroupSpaceId: string;
  groupCreatorIdentityId: string;
  nextAdminIds: string[];
  /** The server holds the new role, so devices read it from there. */
  serverChanged: boolean;
};

/**
 * Checks an admin change and makes it on the server, before anything changes on this device.
 * A refusal, or a server without the admin route, rejects with the line to show, so the local
 * member list never shows a role the server does not have.
 */
export async function prepareGroupAdminChange(input: GroupAdminChangeInput): Promise<PreparedGroupAdminChange> {
  const { canonicalState, account, groupSessionIds, identityId, isAdmin } = input;
  const actorIdentityId = canonicalState.profile.humanIdentityId?.trim();
  if (!actorIdentityId) throw new Error('Local profile identity is not ready yet.');
  const firstSessionId = groupSessionIds[0];
  const fallbackGroupSpaceId = metadataGroupSpaceId(sessionMetadataRecord(canonicalState, firstSessionId)) || firstSessionId;
  const rootSessionId = groupSessionIds.includes(fallbackGroupSpaceId) ? fallbackGroupSpaceId : firstSessionId;
  const groupCreatorIdentityId = canonicalGroupCreatorIdentityId(canonicalState, rootSessionId)
    || canonicalState.sessions.find((session) => session.id === rootSessionId)?.createdByIdentityId?.trim()
    || actorIdentityId;
  const currentAdminIds = uniqueStrings(activeGroupAdminIds(canonicalState, rootSessionId));
  if (actorIdentityId !== groupCreatorIdentityId && !currentAdminIds.includes(actorIdentityId)) {
    throw new Error('Only group admins can change admins.');
  }
  if (!isAdmin && identityId === groupCreatorIdentityId) throw new Error('The group creator must remain an admin.');
  const nextAdminIds = isAdmin
    ? uniqueStrings([...currentAdminIds, identityId])
    : currentAdminIds.filter((adminId) => adminId !== identityId);
  if (nextAdminIds.length === 0) throw new Error('A group needs at least one admin. Make someone else an admin first.');
  const targetIdentity = canonicalState.identities.find((identity) => identity.id === identityId);
  const targetAccountId = identityId === actorIdentityId && account
    ? account.accountId
    : targetIdentity?.humanId?.trim() || targetIdentity?.sourceIdentityId?.trim() || '';
  const onServer = Boolean(account) && targetAccountId.startsWith('acct_');
  if (onServer) {
    try {
      await input.setServerAdmin({ groupSpaceId: fallbackGroupSpaceId, accountId: targetAccountId, admin: isAdmin });
    } catch (error) {
      throw new Error(groupAdminChangeFailureMessage(error));
    }
  }
  return { actorIdentityId, rootSessionId, fallbackGroupSpaceId, groupCreatorIdentityId, nextAdminIds, serverChanged: onServer };
}
