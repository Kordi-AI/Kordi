import type { CloudAccount } from '@/features/cloud/authClient';
import { cloudOperationUuid } from '@/features/cloud/chatSyncMapping';
import type { ChatSyncConversation, ChatSyncGroupMemberAdd, ChatSyncGroupMemberAddInput } from '@/features/cloud/chatSyncTypes';
import type { SendCloudGroupControlInput } from '@/features/cloud/cloudGroupControl.types';
import {
  cloudGroupParticipantsForCollaborationSession,
  cloudGroupTargetAccountIds,
  type CloudGroupMemberJoin,
} from '@/features/cloud/cloudGroupMessages';
import {
  GroupMemberAddError,
  groupMemberAddError,
  type GroupMemberAddResult,
} from '@/features/cloud/groupMemberAddFailure';
import {
  buildChatCreateGroupCollaborationInviteTargets,
  contactCanonicalIdentityRequest,
  isApprovedCollaborationContact,
} from '@/features/chat/chatCreateFlows';
import type {
  AddCanonicalGroupMembersRequest,
  CanonicalGroupMembershipDelta,
  CanonicalIdentity,
  CanonicalSessionState,
  Contact,
  UpsertCanonicalIdentityRequest,
} from '@/kordi-app/types';

import {
  canonicalGroupInviteContextForSession,
  canonicalGroupCreatorIdentityId,
  metadataGroupSpaceId,
  metadataStringArray,
  sessionMetadataRecord,
  uniqueStrings,
} from './useKordiAppModelHelpers';
import { mergeCanonicalIdentity } from './canonicalSessionStateMutations';
import { stageCanonicalGroupMembership } from './groupMembershipState';

export type GroupMemberAddDeps = {
  account: CloudAccount | null;
  canonicalState: CanonicalSessionState | null;
  contactById: ReadonlyMap<string, Contact>;
  addCloudGroupMembers: (input: ChatSyncGroupMemberAddInput) => Promise<ChatSyncGroupMemberAdd>;
  sendCloudGroupControl: (input: SendCloudGroupControlInput) => Promise<void>;
  upsertIdentity: (request: UpsertCanonicalIdentityRequest) => Promise<CanonicalIdentity>;
  saveMembership: (request: AddCanonicalGroupMembersRequest) => Promise<CanonicalGroupMembershipDelta>;
  commit: (identities: CanonicalIdentity[], delta: CanonicalGroupMembershipDelta, fallback: CanonicalSessionState) => void;
  showError: (message: string | null) => void;
  reportWarning: (message: string, error: unknown) => void;
};

type InvitedPerson = {
  contact: Contact;
  identityId: string;
  displayName: string;
  /** Set when the person is on Kordi Cloud: the server decides whether they may join. */
  accountId: string | null;
};

/** The join line for `accountId` in `conversation`, the same on every retry and every device. */
function cloudJoinEventId(conversation: ChatSyncConversation, accountId: string): string {
  const member = conversation.members.find((candidate) => candidate.account_id === accountId);
  return cloudOperationUuid(`group-member-join:${conversation.id}:${accountId}:${member?.version ?? 0}`);
}

function contactCloudAccountId(contact: Contact): string | null {
  return cloudGroupTargetAccountIds(buildChatCreateGroupCollaborationInviteTargets([contact]))[0] ?? null;
}

/**
 * Adds contacts to a group. The server decides first who may add whom and who the group
 * already has; the local roster then follows it, and members' devices hear about new
 * people last. A refusal leaves everything as it was. Resolves with who the group already
 * had when nobody new joined.
 */
export async function addPeopleToGroup(
  deps: GroupMemberAddDeps,
  sessionIds: string[],
  contactIds: string[],
): Promise<GroupMemberAddResult | void> {
  const { account, canonicalState } = deps;
  const groupSessionIds = uniqueStrings(sessionIds);
  if (groupSessionIds.length === 0) return;
  deps.showError(null);
  const creatorIdentityId = canonicalState?.profile.humanIdentityId?.trim();
  if (!creatorIdentityId || !canonicalState) throw new Error('Local profile identity is not ready yet.');
  const contacts = uniqueStrings(contactIds)
    .map((contactId) => deps.contactById.get(contactId))
    .filter((contact): contact is Contact => Boolean(contact));
  if (contacts.some((contact) => contact.sourceParticipantId && !isApprovedCollaborationContact(contact))) {
    throw new Error('Approve people as contacts before adding them to a group.');
  }
  const cloudAccountIds = uniqueStrings(contacts
    .map(contactCloudAccountId)
    .filter((accountId): accountId is string => Boolean(accountId)));
  if (cloudAccountIds.length > 0 && !account) throw new GroupMemberAddError('signed-out');

  // Each server add is all or nothing, so a group's channels before a failed one keep theirs.
  const serverAdds = new Map<string, ChatSyncGroupMemberAdd>();
  let failure: GroupMemberAddError | null = null;
  if (cloudAccountIds.length > 0) {
    for (const sessionId of groupSessionIds) {
      try {
        serverAdds.set(sessionId, await deps.addCloudGroupMembers({
          sessionId,
          memberAccountIds: cloudAccountIds,
          accountId: account?.accountId,
        }));
      } catch (error) {
        failure = groupMemberAddError(error, cloudAccountIds.length);
        break;
      }
    }
  }
  const settledSessionIds = cloudAccountIds.length > 0
    ? groupSessionIds.filter((sessionId) => serverAdds.has(sessionId))
    : groupSessionIds;
  if (settledSessionIds.length === 0) throw failure ?? new GroupMemberAddError('service');

  const people: InvitedPerson[] = [];
  const upsertedIdentities: CanonicalIdentity[] = [];
  let nextState = canonicalState;
  for (const contact of contacts) {
    const identityRequest = contactCanonicalIdentityRequest(contact);
    const identityId = identityRequest.id?.trim();
    if (!identityId) continue;
    const identity = await deps.upsertIdentity(identityRequest);
    upsertedIdentities.push(identity);
    nextState = mergeCanonicalIdentity(nextState, identity);
    people.push({
      contact,
      identityId,
      displayName: identity.displayName.trim() || contact.name.trim() || 'Someone',
      accountId: contactCloudAccountId(contact),
    });
  }
  const participantIdentityIds = uniqueStrings(people.map((person) => person.identityId));
  if (participantIdentityIds.length === 0) {
    if (failure) throw failure;
    return;
  }

  // A group that started with only its creator has no server conversation yet: its first
  // invite creates it with these people in it, so that invite is the add.
  const existingConversation = (sessionId: string) => serverAdds.get(sessionId)?.conversation ?? null;
  const creatingSessionIds = cloudAccountIds.length > 0
    ? settledSessionIds.filter((sessionId) => !existingConversation(sessionId))
    : [];
  const added = new Set(settledSessionIds.flatMap((sessionId) => serverAdds.get(sessionId)?.added ?? []));
  const firstConversation = settledSessionIds.map(existingConversation).find(Boolean) ?? null;
  const joinedAtMs = Date.now();
  const joinEvents = people
    .filter((person) => !person.accountId || added.has(person.accountId) || creatingSessionIds.length > 0)
    .map((person, index) => ({
      eventId: person.accountId && firstConversation && added.has(person.accountId)
        ? cloudJoinEventId(firstConversation, person.accountId)
        : crypto.randomUUID(),
      person,
      createdAtMs: joinedAtMs + index,
    }));
  const memberJoinsFor = (accountIds: ReadonlySet<string> | null): CloudGroupMemberJoin[] => joinEvents.flatMap((event) => (
    event.person.accountId && (!accountIds || accountIds.has(event.person.accountId))
      ? [{ eventId: event.eventId, accountId: event.person.accountId, displayName: event.person.displayName, createdAtMs: event.createdAtMs }]
      : []
  ));

  const fallbackGroupSpaceId = groupSessionIds[0];
  const addedContactIds = people.map((person) => person.contact.id);
  const addedNames = people.map((person) => person.contact.name);
  const membershipUpdates = settledSessionIds.map((sessionId) => ({
    sessionId,
    groupSpaceId: metadataGroupSpaceId(sessionMetadataRecord(nextState, sessionId)) || fallbackGroupSpaceId,
    addedContactIds,
    addedParticipantNames: addedNames,
  }));
  const stagedState = stageCanonicalGroupMembership(
    nextState,
    membershipUpdates.map((update) => {
      const currentMetadata = sessionMetadataRecord(nextState, update.sessionId);
      return {
        sessionId: update.sessionId,
        metadata: {
          ...currentMetadata,
          groupId: update.groupSpaceId,
          groupSpaceId: update.groupSpaceId,
          initialContactIds: uniqueStrings([
            ...metadataStringArray(currentMetadata, 'initialContactIds'),
            ...update.addedContactIds,
          ]),
          initialParticipantNames: uniqueStrings([
            ...metadataStringArray(currentMetadata, 'initialParticipantNames'),
            ...update.addedParticipantNames,
          ]),
        },
      };
    }),
    participantIdentityIds,
    creatorIdentityId,
  );
  const announce = async (sessionId: string, memberJoins: CloudGroupMemberJoin[]) => {
    const groupCreatorIdentityId = canonicalGroupCreatorIdentityId(stagedState, groupSessionIds[0]) || creatorIdentityId;
    const groupCreatorIdentity = stagedState.identities.find((identity) => identity.id === groupCreatorIdentityId);
    const groupCreatorAccountId = groupCreatorIdentity?.humanId?.trim()
      || groupCreatorIdentity?.sourceIdentityId?.trim()
      || (groupCreatorIdentityId === stagedState.profile.humanIdentityId ? account?.accountId ?? '' : '');
    const inviteContext = canonicalGroupInviteContextForSession(stagedState, sessionId, fallbackGroupSpaceId);
    const conversation = existingConversation(sessionId);
    await deps.sendCloudGroupControl({
      targetAccountIds: cloudAccountIds,
      kind: 'group-invite',
      groupId: sessionId,
      groupSpaceId: inviteContext.parentGroupSpaceId || sessionId,
      groupTitle: inviteContext.parentSessionTitle,
      createdByAccountId: groupCreatorAccountId || null,
      participants: account
        ? cloudGroupParticipantsForCollaborationSession(account, inviteContext.parentSessionParticipants)
        : [],
      memberJoins,
      // One announcement per join: a repeat is the same message, never a second line.
      ...(conversation ? {
        clientMessageId: `group-invite:${conversation.id}:${memberJoins.map((join) => join.eventId).sort().join(':')}`,
      } : {}),
    });
  };

  for (const sessionId of creatingSessionIds) {
    try {
      await announce(sessionId, memberJoinsFor(null));
    } catch (error) {
      throw groupMemberAddError(error, cloudAccountIds.length, 'not-contact');
    }
  }

  let membershipDelta: CanonicalGroupMembershipDelta;
  try {
    membershipDelta = await deps.saveMembership({
      sessions: membershipUpdates,
      identityIds: participantIdentityIds,
      addedByIdentityId: creatorIdentityId,
      joinEvents: joinEvents.map((event) => ({
        eventId: event.eventId,
        memberIdentityId: event.person.identityId,
        createdAtMs: event.createdAtMs,
      })),
    });
  } catch (error) {
    const message = `Kordi could not save the group members locally: ${error instanceof Error ? error.message : String(error)}`;
    deps.showError(message);
    throw new Error(message);
  }
  deps.commit(upsertedIdentities, membershipDelta, nextState);

  // The add is on the server already, so an announcement that fails waits in the delivery
  // outbox instead of failing the add.
  for (const sessionId of settledSessionIds) {
    const sessionAdded = serverAdds.get(sessionId);
    if (!sessionAdded?.conversation || sessionAdded.added.length === 0) continue;
    await announce(sessionId, memberJoinsFor(new Set(sessionAdded.added))).catch((error: unknown) => {
      deps.reportWarning('[group-members] the join announcement is queued for retry', error);
    });
  }

  if (failure) throw failure;
  const alreadyInGroupNames = people
    .filter((person) => person.accountId && !added.has(person.accountId) && creatingSessionIds.length === 0)
    .map((person) => person.displayName);
  return alreadyInGroupNames.length === people.length ? { alreadyInGroupNames } : undefined;
}
