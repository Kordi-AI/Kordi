import assert from 'node:assert/strict';
import { test } from 'node:test';

import { prepareGroupAdminChange } from '../src/app/groupAdminChanges';
import { addPeopleToGroup, type GroupMemberAddDeps } from '../src/app/groupMemberAdds';
import { CloudAuthClient, type CloudAccount } from '../src/features/cloud/authClient';
import type { ChatSyncConversation, ChatSyncGroupMemberAdd } from '../src/features/cloud/chatSyncTypes';
import { buildCloudAuthError } from '../src/features/cloud/cloudAuthError';
import type { SendCloudGroupControlInput } from '../src/features/cloud/cloudGroupControl.types';
import { GroupMemberAddError, groupAdminChangeFailureMessage, groupMemberAddError } from '../src/features/cloud/groupMemberAddFailure';
import { submitGroupAddPeople } from '../src/pages/groupAddPeopleSubmit';
import type { AddCanonicalGroupMembersRequest, CanonicalSessionState, Contact } from '../src/kordi-app/types';
import { cloudAccountAvatarFixture as avatar } from './helpers/cloudAccountAvatarFixture';

// Synthetic accounts: an admin adding one contact to a group.
const SESSION = 'session:group:synthetic-team';
const ME = 'acct_admin';
const NEWCOMER = 'acct_newcomer';
const account = { accountId: ME, displayName: 'Admin', avatar } as unknown as CloudAccount;
const newcomer = {
  id: `cloud:${NEWCOMER}`, name: 'Rowan', initials: 'RO', sourceHostId: 'cloud', sourceParticipantId: NEWCOMER, sourceHumanId: NEWCOMER,
  contactStatus: 'accepted', owner: 'Rowan',
} as unknown as Contact;

function member(accountId: string, role: string, version = 1) {
  return {
    account_id: accountId, role, membership_state: 'active', version,
    last_delivered_sequence: 0, last_read_sequence: 0, joined_at: '2026-12-01T00:00:00Z', left_at: null,
  };
}

function group(members: ReturnType<typeof member>[], version = 4): ChatSyncConversation {
  return {
    id: '019cb111-8ecc-7181-8266-8986d950169c', kind: 'group', shared_title: null, version,
    created_by_account_id: ME, legacy_session_id: SESSION, latest_message_sequence: 1,
    created_at: '2026-12-01T00:00:00Z', updated_at: '2026-12-01T00:00:00Z', members,
    preferences: { conversation_id: '019cb111-8ecc-7181-8266-8986d950169c', account_id: ME, personal_title: null, version: 1 },
  } as ChatSyncConversation;
}

const json = (status: number, body: unknown) => new Response(JSON.stringify(body), {
  status, headers: { 'content-type': 'application/json' },
});
const refusal = (status: number, code: string) => json(status, { error: { code, message: code } });

/** A chat client whose server holds `conversation` and answers member adds with `answers`. */
function chatServer(conversation: ChatSyncConversation, answers: Array<() => Response>) {
  const memberRequests: Array<{ client_operation_id: string; member_account_ids: string[] }> = [];
  const client = new CloudAuthClient({
    baseUrl: 'http://srv',
    fetchImpl: async (input, init) => {
      const url = input.toString();
      if (url.endsWith('/v2/chat/sync/bootstrap')) {
        return json(200, {
          protocol_version: 2, conversations: [conversation], latest_messages: [],
          session_visibility: { hiddenSessionIds: [], deletedSessionIds: [], pinnedSessionIds: [], mutedSessionIds: [], unreadSessionIds: [], pinnedGroupSpaceIds: [] },
          next_cursor: 'cursor', last_stream_seq: 1, server_time: '2026-12-01T00:00:00Z',
        });
      }
      assert.ok(url.endsWith(`/v2/chat/conversations/${conversation.id}/members`), url);
      memberRequests.push(JSON.parse(String(init?.body)));
      const answer = answers.shift();
      assert.ok(answer, 'unexpected member request');
      return answer();
    },
  });
  return { add: (ids: string[]) => client.chat.addGroupMembers('token', { sessionId: SESSION, memberAccountIds: ids, accountId: ME }), memberRequests };
}

test('a retried add repeats the same server operation and a refusal names its reason', async () => {
  const before = group([member(ME, 'owner')]);
  const after = group([member(ME, 'owner'), member(NEWCOMER, 'member')], 5);
  const server = chatServer(before, [
    () => refusal(503, 'CHAT_BUSY'),
    () => refusal(403, 'GROUP_ADMIN_REQUIRED'),
    () => json(200, { conversation: after }),
  ]);
  const busy = await server.add([NEWCOMER]).catch((error: unknown) => error);
  assert.equal(groupMemberAddError(busy).message, "Couldn't add them right now. Nothing changed; try again.");
  const refused = await server.add([NEWCOMER]).catch((error: unknown) => error);
  assert.equal(groupMemberAddError(refused).message, 'Only group admins can add people. Ask an admin to add them.');
  const added = await server.add([NEWCOMER]);
  assert.deepEqual(added.added, [NEWCOMER]);
  const operations = new Set(server.memberRequests.map((request) => request.client_operation_id));
  assert.equal(operations.size, 1, 'every try of one add is one server operation');
  // Once the server has them, adding them again asks the server nothing.
  assert.deepEqual(await server.add([NEWCOMER]), { conversation: after, added: [], alreadyMembers: [NEWCOMER] });
  assert.equal(server.memberRequests.length, 3);
});

const canonicalState = {
  storagePath: '/tmp/canonical',
  profile: { id: 'profile', humanIdentityId: 'human:acct_admin', storageRoot: '/tmp/canonical', createdAtMs: 1, updatedAtMs: 1 },
  identities: [], sessions: [], participants: [], messages: [],
  delegatedExchanges: [], presence: [], contextSnapshots: [],
} as unknown as CanonicalSessionState;

/** The add flow against a fake server answer, recording what reached the local roster and the group. */
function flow(serverAdd: () => Promise<ChatSyncGroupMemberAdd>, announcement: () => Promise<void> = async () => {}) {
  const roster: AddCanonicalGroupMembersRequest[] = [];
  const announcements: SendCloudGroupControlInput[] = [];
  const warnings: string[] = [];
  const deps: GroupMemberAddDeps = {
    account,
    canonicalState,
    contactById: new Map([[newcomer.id, newcomer]]),
    addCloudGroupMembers: serverAdd,
    sendCloudGroupControl: async (input) => {
      announcements.push(input);
      await announcement();
    },
    upsertIdentity: async (request) => ({
      id: request.id ?? 'human:acct_newcomer', kind: 'human', displayName: request.displayName,
      source: 'cloud', createdAtMs: 1, updatedAtMs: 1,
    }) as never,
    saveMembership: async (request) => {
      roster.push(request);
      return { sessions: [], participants: [], messages: [] } as never;
    },
    commit: () => {},
    showError: () => {},
    reportWarning: (message) => warnings.push(message),
  };
  return { run: () => addPeopleToGroup(deps, [SESSION], [newcomer.id]), roster, announcements, warnings };
}

test('an add the server made is not an error when announcing it fails', async () => {
  const conversation = group([member(ME, 'owner'), member(NEWCOMER, 'member', 2)], 5);
  const attempt = flow(
    async () => ({ conversation, added: [NEWCOMER], alreadyMembers: [] }),
    async () => { throw buildCloudAuthError(500, { error: { code: 'SERVER_ERROR', message: 'The chat operation could not be completed.' } }, 'Could not send message.'); },
  );
  assert.equal(await attempt.run(), undefined);
  assert.deepEqual(attempt.roster.map((request) => request.identityIds), [['human:acct_newcomer']]);
  assert.equal(attempt.roster[0].joinEvents.length, 1);
  assert.equal(attempt.warnings.length, 1, 'the announcement is left to the delivery outbox');

  // The same join announced again is the same message with the same line.
  const again = flow(async () => ({ conversation, added: [NEWCOMER], alreadyMembers: [] }));
  await again.run();
  assert.equal(again.announcements[0].clientMessageId, attempt.announcements[0].clientMessageId);
  assert.deepEqual(again.roster[0].joinEvents.map((event) => event.eventId), attempt.roster[0].joinEvents.map((event) => event.eventId));
});

test('a refused add changes nothing here and says why', async () => {
  const refused = flow(async () => { throw buildCloudAuthError(403, { error: { code: 'GROUP_ADMIN_REQUIRED', message: 'no' } }, 'Could not add people to the group.'); });
  await assert.rejects(refused.run(), (error: unknown) => (
    error instanceof GroupMemberAddError && error.kind === 'not-admin'
  ));
  assert.deepEqual(refused.roster, []);
  assert.deepEqual(refused.announcements, []);
});

test('someone the group already has joins the local roster without a new joined line', async () => {
  const conversation = group([member(ME, 'owner'), member(NEWCOMER, 'member')]);
  const attempt = flow(async () => ({ conversation, added: [], alreadyMembers: [NEWCOMER] }));
  assert.deepEqual(await attempt.run(), { alreadyInGroupNames: ['Rowan'] });
  assert.deepEqual(attempt.roster.map((request) => [request.identityIds, request.joinEvents]), [[['human:acct_newcomer'], []]]);
  assert.deepEqual(attempt.announcements, []);
});

test('admin changes go to the server, and refusals name their reason', async () => {
  const requests: Array<{ url: string; body: { admin: boolean } }> = [];
  const answers = [
    () => refusal(403, 'GROUP_ADMIN_REQUIRED'),
    () => refusal(409, 'last_group_admin'),
    () => json(200, { conversation: group([member(ME, 'owner'), member(NEWCOMER, 'admin')]) }),
  ];
  const client = new CloudAuthClient({
    baseUrl: 'http://srv',
    fetchImpl: async (input, init) => {
      requests.push({ url: input.toString().replace('http://srv', ''), body: JSON.parse(String(init?.body)) });
      return answers.shift()!();
    },
  });
  const change = (admin: boolean) => client.chat.setGroupAdmin('token', { groupSpaceId: `group:${SESSION}`, accountId: NEWCOMER, admin })
    .then(() => 'changed', groupAdminChangeFailureMessage);
  assert.equal(await change(true), 'Only group admins can change admins.');
  assert.equal(await change(false), 'A group needs at least one admin. Make someone else an admin first.');
  assert.equal(await change(true), 'changed');
  assert.deepEqual(requests.map((request) => [request.url, request.body.admin]), [
    [`/v2/chat/group-spaces/${encodeURIComponent(SESSION)}/members/${NEWCOMER}/admin`, true],
    [`/v2/chat/group-spaces/${encodeURIComponent(SESSION)}/members/${NEWCOMER}/admin`, false],
    [`/v2/chat/group-spaces/${encodeURIComponent(SESSION)}/members/${NEWCOMER}/admin`, true],
  ]);
});

test('a member who cannot add people is told which admin to ask', async () => {
  const refuse = async () => { throw new GroupMemberAddError('not-admin'); };
  const submit = (adminNames: string[]) => submitGroupAddPeople({
    sessionIds: [SESSION], contactIds: [newcomer.id], groupSpaceId: SESSION, groundingAccountIds: [],
    onAddMembers: refuse, adminNames,
  }).catch((error: Error) => error.message);
  assert.equal(await submit(['Avery']), 'Only group admins can add people. Ask Avery to add them.');
  assert.equal(await submit(['Avery', 'Rowan']), 'Only group admins can add people. Ask an admin to add them.');
});

test('an admin change the server does not make leaves this device unchanged', async () => {
  const state = {
    ...canonicalState,
    sessions: [{ id: SESSION, kind: 'group', createdByIdentityId: 'human:acct_admin', metadata: {} }],
    identities: [{ id: 'human:acct_newcomer', kind: 'human', displayName: 'Rowan', humanId: NEWCOMER }],
  } as unknown as CanonicalSessionState;
  const change = (server: () => Promise<unknown>) => prepareGroupAdminChange({
    canonicalState: state, account, groupSessionIds: [SESSION], identityId: 'human:acct_newcomer', isAdmin: true,
    setServerAdmin: server,
  });
  // A server from before admin changes answers 404 with no body: nothing may change here.
  await assert.rejects(change(async () => { throw buildCloudAuthError(404, null, 'Not found'); }),
    { message: "Kordi's server can't change admins yet. Nothing changed." });
  await assert.rejects(change(async () => { throw buildCloudAuthError(403, { error: { code: 'GROUP_ADMIN_REQUIRED', message: 'no' } }, 'no'); }),
    { message: 'Only group admins can change admins.' });
  const accepted = await change(async () => ({}));
  assert.equal(accepted.serverChanged, true);
  assert.deepEqual(accepted.nextAdminIds, ['human:acct_admin', 'human:acct_newcomer']);
});
