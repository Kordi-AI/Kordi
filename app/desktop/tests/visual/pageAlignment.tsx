import { createRoot } from 'react-dom/client';
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { __setSessionBackendForTests } from '../../src/features/cloud/session';
import { setMessageLayout } from '../../src/app/messageLayoutPreference';
import { mockNativeHttpInvoke } from '../helpers/nativeHttp';
import type { CanonicalSessionState, CanonicalSessionMessage } from '../../src/kordi-app/types';
import { AGENT_CANONICAL_AVATAR_STYLE, CANONICAL_AVATAR_RENDERER_VERSION } from '../../src/features/cloud/canonicalAvatar';
import { digestClient } from '../../src/features/digest/client';
import type { CalendarEvent, DigestItem, DigestResponse } from '../../src/features/digest/types';
import '../../src/index.css';
import './compactShell.css';
import { applyChatTheme, KORDI_THEME_MODE_STORAGE_KEY, writeStoredChatTheme } from '../../src/app/themePreference';
import { previewChatTheme } from './previewChatTheme';
import { commonGroundFixtures } from './commonGroundFixtures';

// Every page reached from the navigation rail, in the real app with synthetic people, groups,
// agents, a contact profile, Grounding, Factory builds and skills, and a digest, for checking that
// each page keeps the Chats spacing. ?mode=light|dark picks the theme.
const params = new URLSearchParams(location.search);
const chatTheme = previewChatTheme();
writeStoredChatTheme(chatTheme);
applyChatTheme(chatTheme);

if (!import.meta.env.DEV) throw new Error('Synthetic preview requires development mode.');
const now = Date.now();
const selfId = 'human:synthetic-alex';
const agentId = 'agent:synthetic-assistant';
const minute = 60_000;

const people = [
  ['robin', 'Robin Vale'], ['sam', 'Sam Ortiz'], ['noor', 'Noor Haddad'], ['jun', 'Jun Park'],
  ['lena', 'Lena Brandt'], ['theo', 'Theo Martin'], ['ivy', 'Ivy Moss'], ['omar', 'Omar Reyes'],
] as const;
const personId = (key: string) => `human:synthetic-${key}`;
const accountIdFor = (key: string) => `acct_synthetic_${key}`;

type SessionSpec = {
  id: string;
  kind: string;
  title: string;
  group?: { id: string; name: string };
  members: string[];
  withAgent?: boolean;
  minutesAgo: number;
  lines: Array<[sender: string, text: string]>;
};
const group = (id: string, name: string) => ({ id, name });
const designReview = group('synthetic-design-review', 'Design review');
const specs: SessionSpec[] = [
  { id: 'session:group:synthetic-design-review', kind: 'group', title: 'General', group: designReview, members: ['robin', 'sam', 'noor', 'jun'], withAgent: true, minutesAgo: 6, lines: [['robin', 'Pushed the second navigation draft.'], ['sam', 'Looks cleaner. Can we check the spacing on small windows?']] },
  { id: 'session:group:synthetic-design-review-visuals', kind: 'group', title: 'Visuals', group: designReview, members: ['robin', 'sam', 'noor', 'jun'], minutesAgo: 48, lines: [['noor', 'New icon set is in the shared folder.']] },
  { id: 'session:group:synthetic-field-notes', kind: 'group', title: 'General', group: group('synthetic-field-notes', 'Field notes'), members: ['lena', 'theo', 'ivy'], minutesAgo: 95, lines: [['lena', 'Interview notes from Tuesday are uploaded.']] },
  { id: 'session:direct:synthetic-robin', kind: 'direct-person', title: 'Robin Vale', members: ['robin'], minutesAgo: 130, lines: [['robin', 'Thanks, I will send the file tonight.']] },
  { id: 'session:group:synthetic-reading-circle', kind: 'group', title: 'General', group: group('synthetic-reading-circle', 'Reading circle'), members: ['omar', 'ivy', 'jun'], minutesAgo: 60 * 26, lines: [['omar', 'Next chapter for Friday: chapter four.']] },
  { id: 'session:direct:synthetic-sam', kind: 'direct-person', title: 'Sam Ortiz', members: ['sam'], minutesAgo: 60 * 30, lines: [['self', 'See you at the review.']] },
  { id: 'session:group:synthetic-launch-prep', kind: 'group', title: 'General', group: group('synthetic-launch-prep', 'Launch prep'), members: ['theo', 'lena', 'robin', 'omar', 'noor'], minutesAgo: 60 * 50, lines: [['theo', 'Checklist is ready for a final pass.']] },
  { id: 'session:direct:synthetic-noor', kind: 'direct-person', title: 'Noor Haddad', members: ['noor'], minutesAgo: 60 * 75, lines: [['noor', 'Sounds good.']] },
  { id: 'session:agent:synthetic-trip', kind: 'self-agent', title: 'Trip planning', members: [], withAgent: true, minutesAgo: 20, lines: [['self', 'Find a quiet hotel near the venue.'], ['agent', 'Here are three options within a ten minute walk.']] },
  { id: 'session:agent:synthetic-weekly', kind: 'self-agent', title: 'Weekly summary', members: [], withAgent: true, minutesAgo: 60 * 5, lines: [['agent', 'Your week: two reviews, one deadline on Friday.']] },
  { id: 'session:agent:synthetic-reply', kind: 'self-agent', title: 'Draft a reply', members: [], withAgent: true, minutesAgo: 60 * 29, lines: [['agent', 'Here is a shorter version of the reply.']] },
];
const activeSessionId = params.get('session') ?? specs[0].id;

const identityFor = (id: string, kind: 'human' | 'agent', displayName: string, key: string) => ({ id, kind, displayName, source: id === selfId || id === agentId ? 'local' : 'imported', humanId: kind === 'human' ? `acct_synthetic_${key}` : undefined, agentId: kind === 'agent' ? key : undefined, ownerIdentityId: kind === 'agent' ? selfId : undefined, avatarKey: `align-${key}`, createdAtMs: now, updatedAtMs: now });
const state: CanonicalSessionState = {
  storagePath: '',
  profile: { id: 'synthetic-profile', displayName: 'Alex Morgan', humanIdentityId: selfId, activeAgentIdentityId: agentId, storageRoot: '', createdAtMs: now, updatedAtMs: now },
  identities: [
    identityFor(selfId, 'human', 'Alex Morgan', 'alex'),
    identityFor(agentId, 'agent', 'Research assistant', 'synthetic-assistant'),
    ...people.map(([key, name]) => identityFor(personId(key), 'human', name, key)),
  ] as CanonicalSessionState['identities'],
  sessions: [], participants: [], messages: [], delegatedExchanges: [], presence: [], contextSnapshots: [],
};
const senderId = (sender: string) => sender === 'self' ? selfId : sender === 'agent' ? agentId : personId(sender);
for (const spec of specs) {
  const at = now - spec.minutesAgo * minute;
  state.sessions.push({
    id: spec.id, kind: spec.kind, title: spec.title, status: 'active', createdByIdentityId: selfId,
    primaryIdentityId: spec.withAgent ? agentId : spec.members[0] ? personId(spec.members[0]) : selfId,
    metadata: spec.group ? { titleSource: 'manual', customName: spec.group.name, groupSpaceId: spec.group.id } : { titleSource: 'manual' },
    createdAtMs: at, updatedAtMs: at, lastMessageAtMs: at,
  });
  state.participants.push({ sessionId: spec.id, identityId: selfId, role: 'self', state: 'active', addedAtMs: at });
  if (spec.withAgent) state.participants.push({ sessionId: spec.id, identityId: agentId, role: 'owned-agent', state: 'active', addedAtMs: at });
  for (const member of spec.members) state.participants.push({ sessionId: spec.id, identityId: personId(member), role: 'person', state: 'active', addedAtMs: at });
  spec.lines.forEach(([sender, text], index) => {
    const id = `${spec.id}:message-${index}`;
    const timestamp = at - (spec.lines.length - 1 - index) * minute;
    const sequenceNum = state.messages.length + 1;
    const senderIdentityId = senderId(sender);
    state.messages.push({ id, sessionId: spec.id, senderIdentityId, senderRole: senderIdentityId === selfId ? 'user' : senderIdentityId === agentId ? 'owned-agent' : 'person', messageKind: 'text', contentText: text, content: { deliveryState: 'sent' }, status: 'sent', sequenceNum, createdAtMs: timestamp, updatedAtMs: timestamp } as CanonicalSessionMessage);
  });
}
const sessionMessages = (sessionId: unknown) => state.messages.filter((message) => message.sessionId === sessionId);

const avatar = { version: 1, seed: 'align-alex', source: 'generated', imageUrl: null, assetId: null };
const account = { accountId: 'acct_synthetic_alex', kordiId: '704218563', displayName: 'Alex Morgan', primaryEmail: 'alex@example.test', avatarUrl: null, avatar, nodeId: 'synthetic-node', passwordSet: true };
__setSessionBackendForTests({ load: async () => ({ token: 'offline-synthetic-preview', accountId: account.accountId, expiresAt: '2099-01-01T00:00:00Z' }), save: async () => {}, clear: async () => {} });
if (!localStorage.getItem('kordi.syntheticAlignInitialized.v1')) {
  setMessageLayout('chat');
  localStorage.setItem('kordi.themeMode.v1', 'light');
  localStorage.setItem('kordi.syntheticAlignInitialized.v1', '1');
}
const requestedMode = params.get('mode');
if (requestedMode === 'light' || requestedMode === 'dark') localStorage.setItem(KORDI_THEME_MODE_STORAGE_KEY, requestedMode);

const iso = (ms: number) => new Date(ms).toISOString();
const contacts = people.map(([key, name], index) => ({ contactId: `contact-${key}`, accountId: accountIdFor(key), kordiId: `90000000${index}`, displayName: name, avatarUrl: null, nodeId: `node-${key}`, createdAt: iso(now - (index + 1) * 86_400_000) }));
const presence = people.map(([key], index) => ({ accountId: accountIdFor(key), status: index % 3 === 0 ? 'online' : 'offline', updatedAt: iso(now), lastSeenAt: iso(now - (index + 1) * 47 * minute) }));

const cloudAgent = (id: string, name: string, role: string) => ({ agentId: id, ownerAccountId: account.accountId, accessScope: 'participant_conversations', status: 'active', name, role, description: null, avatarUrl: null, avatar: { entityType: 'agent', entityId: id, source: 'generated', style: AGENT_CANONICAL_AVATAR_STYLE, seed: id, rendererVersion: CANONICAL_AVATAR_RENDERER_VERSION, uploadedAsset: null, version: 1, updatedAt: iso(now) }, systemPrompt: `${role}.`, sourceSummary: null, boundaries: [], resources: [], skills: [], modelRouting: {}, createdAt: iso(now - 86_400_000), updatedAt: iso(now) });
const cloudAgents = [cloudAgent('synthetic-editor', 'Copy editor', 'Tightens drafts'), cloudAgent('synthetic-planner', 'Trip planner', 'Plans travel'), cloudAgent('synthetic-notes', 'Meeting notes', 'Summarizes meetings')];

const grounding = commonGroundFixtures(requestedMode === 'dark' ? 'dark' : 'light');
const groundingRoutes: Record<string, () => unknown> = {
  'GET profiles': () => ({ profiles: grounding.profiles }),
  'GET card': () => grounding.owner,
  'GET recent': () => grounding.recent,
  'GET rooms': () => grounding.rooms,
  'GET documents': () => ({ documents: grounding.documents }),
  'GET profiles/cgp_work/memories': () => ({ memories: grounding.memories }),
};

const calls: string[] = [];
Object.assign(window, { syntheticPreviewCalls: calls, syntheticPreviewState: state });
const visibility = { hiddenSessionIds: [], deletedSessionIds: [], unreadSessionIds: [], pinnedSessionIds: [], mutedSessionIds: [], pinnedGroupSpaceIds: [] };
const cloudConversation = { id: 'synthetic-conversation', kind: 'ai', shared_title: 'General', version: 1, created_by_account_id: account.accountId, legacy_session_id: activeSessionId, latest_message_sequence: state.messages.length, created_at: iso(now), updated_at: iso(now), members: [], preferences: { conversation_id: 'synthetic-conversation', account_id: account.accountId, personal_title: 'General', version: 1 } };
const originalFetch = window.fetch.bind(window);
window.fetch = async (input, init) => {
  const url = new URL(typeof input === 'string' ? input : input instanceof URL ? input.href : input.url, location.href);
  if (url.protocol === 'ipc:' || url.hostname === 'ipc.localhost') return originalFetch(input, init);
  if (url.origin === location.origin && !url.pathname.startsWith('/v1/') && !url.pathname.startsWith('/v2/')) return originalFetch(input, init);
  calls.push(`${init?.method ?? 'GET'} ${url.pathname}`);
  const response = (data: unknown, status = 200) => new Response(JSON.stringify(data), { status, headers: { 'content-type': 'application/json' } });
  if (url.pathname.endsWith('/auth/me')) return response(account);
  if (url.pathname.endsWith('/auth/capabilities')) return response({ password: false, oauthProviders: [], memoryVersion: 3, contactProfileVersion: 1, commonGroundVersion: 3 });
  // Grounding (Contacts › Grounding) answers from the synthetic fixtures its own preview uses.
  const groundingPath = url.pathname.split('/v1/cloud/common-ground/')[1];
  if (groundingPath !== undefined) {
    const reply = groundingRoutes[`${init?.method ?? 'GET'} ${groundingPath}`];
    return reply ? response(reply()) : new Response('', { status: 404 });
  }
  const profileMatch = url.pathname.match(/\/contacts\/([^/]+)\/profile$/);
  if (profileMatch) {
    const accountId = decodeURIComponent(profileMatch[1]);
    const index = people.findIndex(([key]) => accountIdFor(key) === accountId);
    const [, name] = people[Math.max(0, index)];
    return response({
      accountId, kordiId: `90000000${index}`, displayName: name, avatarUrl: null, about: 'Designs research tools and runs the weekly review.', kind: 'person', isSelf: false, isContact: true,
      presence: presence[Math.max(0, index)], contactSince: iso(now - 40 * 86_400_000),
      shared: { mediaCount: 12, linkCount: 4, documentCount: 3, groups: [{ groupId: 'synthetic-design-review', title: 'Design review', avatarUrl: null }, { groupId: 'synthetic-launch-prep', title: 'Launch prep', avatarUrl: null }] },
      commonGround: { workingOn: ['Navigation redesign'], interests: ['Typography', 'Field research'], canHelp: ['Usability reviews'], lookingFor: ['Writing partners'], match: null },
      permissions: { agentAccess: true, cardAccess: true },
    });
  }
  if (url.pathname.endsWith('/sessions/visibility')) return response(visibility);
  if (url.pathname.endsWith('/sync/bootstrap')) return response({ protocol_version: 2, conversations: [], latest_messages: [], session_visibility: visibility, next_cursor: 'synthetic-cursor', last_stream_seq: 1, server_time: iso(now) });
  if (url.pathname.endsWith('/chat/sync')) return response({ protocol_version: 2, events: [], next_cursor: 'synthetic-cursor', last_stream_seq: 1, has_more: false, server_time: iso(now) });
  if (url.pathname.endsWith('/chat/conversations')) return response({ conversation: cloudConversation });
  if (url.pathname.endsWith('/preferences')) return response({ preferences: cloudConversation.preferences });
  if (url.pathname.endsWith('/presence/contacts')) return response({ accounts: presence });
  if (url.pathname.includes('/presence')) return response({ accountId: account.accountId, desktopOnline: true, status: 'online', accounts: presence });
  if (url.pathname.endsWith('/messages')) return response({ messages: [], has_more: false, next_before_sequence: null });
  if (url.pathname.endsWith('/threads/read')) return response({ reads: [] });
  if (url.pathname.includes('/contacts/requests')) return response({ requests: [] });
  if (url.pathname.endsWith('/contacts')) return response({ contacts });
  if (url.pathname.endsWith('/cloud/agents')) return response({ agents: cloudAgents });
  if (url.pathname.includes('/agent-subsessions')) return response({ sessions: [], nextCursor: null });
  if (url.pathname.endsWith('/pin')) return response({ pin: { sessionId: activeSessionId, sharedMessageIds: [], privateMessageIds: [], effectiveMessageIds: [], sharedMessageId: null, privateMessageId: null, effectiveMessageId: null } });
  if (url.pathname.endsWith('/pin-history')) return response({ events: [], nextBefore: null });
  return response([], 200);
};
Object.defineProperty(window, 'WebSocket', { value: undefined, configurable: true });

// Digest content for the Digest page.
const day = new Date(now);
const atHour = (hours: number) => new Date(day.getFullYear(), day.getMonth(), day.getDate(), hours).toISOString();
const digestItem = (id: string, title: string, text: string): DigestItem => ({ id, title, text, kind: 'note', sourceIds: ['source'] });
const digest: DigestResponse = {
  accountId: account.accountId, status: 'ready', revision: 1, partial: false, feedback: [],
  updatedAt: new Date(now - 3 * 3_600_000).toISOString(),
  sources: [{ id: 'source', conversationId: 'conversation', sessionId: specs[0].id, sessionTitle: 'Design review', senderAccountId: accountIdFor('robin'), senderName: 'Robin Vale', text: 'Pushed the second navigation draft.', createdAt: atHour(9), version: 1 }],
  snapshot: {
    claims: [digestItem('brief-1', 'Navigation draft is ready for review', 'Robin shared the second navigation draft and asked for feedback before the design review.'), digestItem('brief-2', 'Launch checklist moved to Thursday', 'The team agreed to finish the checklist after the copy pass.')],
    commitments: [],
    suggestions: [digestItem('next-1', 'Send feedback on the navigation draft', 'Robin is waiting on comments before tomorrow.')],
    calendarCandidates: [],
  },
};
const events: CalendarEvent[] = [{ id: 'review', title: 'Design review', startAt: atHour(10), endAt: atHour(11), allDay: false, sourceIds: [], description: '', revision: 1 }];
Object.assign(digestClient, {
  read: async () => structuredClone(digest),
  calendar: async () => ({ events: structuredClone(events) }),
  refresh: async () => {},
  feedback: async () => {},
});

const model = 'openai/gpt-5.4';
const provider = { id: 'openai', label: 'OpenAI', statusSummary: 'Sample provider', loginHint: '', envVar: '', helpUrl: '', supportsOAuth: false, supportsApiKey: true, configured: true, preferredModel: model, options: [{ value: 'api-key', method: 'api-key', source: 'synthetic', label: 'Sample account', active: true }] };
const detail = (id = activeSessionId) => ({ id, cwd: '', title: specs.find((spec) => spec.id === id)?.title ?? 'General', subtitle: 'Synthetic conversation', provider: 'openai', providerLabel: 'OpenAI', model, modelLabel: 'GPT-5.4', thinking: 'medium', thinkingLabel: 'Medium', thinkingLevels: ['medium'], updatedAtLabel: 'Now', updatedAtMs: now, messageCount: sessionMessages(id).length, draft: false, contextWindowText: '', contextWindowStatus: { contextWindow: 128000, usedTokens: 0, usedPercent: 0, autoCompaction: false, compactionThresholdPercent: 90 }, messages: [] });
const localAgent = { label: 'Research assistant', systemPrompt: 'Helps with research notes and drafts.', loadedSkills: ['Summaries', 'Citations'], loadedTools: ['Search'], loadedPlugins: [], identityFiles: [], defaultProvider: 'openai', defaultModel: model, workspaceRoot: '', lastActivities: [] };
const chatState = () => ({ cwd: '', activeSessionId, sessions: [{ ...detail(), mode: 'chat' }], projects: [], activeSession: detail(), localAgent, modelOptions: [{ value: model, label: 'GPT-5.4', provider: 'openai', thinkingLevels: ['medium'] }], slashCommands: [] });
const agentEntry = (id: string, label: string, isDefault: boolean) => ({ id, label, nodeId: `node-${id}`, runtime: 'kordi', isDefault, isActive: isDefault, registered: true, defaultModel: model });
const collaboration = {
  hosts: [{ id: 'synthetic-host', registered: true, connected: true, serverUrl: 'https://example.test', nodeId: 'synthetic-node', displayName: 'Alex Morgan', ownerName: 'Alex Morgan', endpoint: '', tokenPresent: true, humanId: account.accountId, discoveryMode: 'contacts', activeAgentId: 'synthetic-assistant', agents: [agentEntry('synthetic-assistant', 'Research assistant', true), agentEntry('synthetic-editor', 'Copy editor', false), agentEntry('synthetic-planner', 'Trip planner', false)], visiblePeers: [], visiblePeerCount: 0, projects: [] }],
  contacts: [], conversations: [], messages: [], requests: [], agents: [],
};
const native = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
if (!native) document.documentElement.dataset.syntheticBrowserBackdrop = 'true';
// A darker wallpaper stand-in for dark mode, the same for current and proposed captures.
if (requestedMode === 'dark') document.documentElement.style.setProperty('--synthetic-preview-backdrop', '#3b3d42');
const skills = ['Summaries', 'Citations', 'Meeting notes', 'Travel plans', 'Copy edits', 'Reading lists'].map((name, index) => ({ id: `skill-${index}`, name, description: `${name} for synthetic previews.`, sourceLabel: 'Global', sourcePath: '', scope: 'global', origin: 'built', enabled: index !== 4, editable: true, removable: true, fileCount: 1 }));
async function previewInvoke(command: string, args: Record<string, unknown> = {}): Promise<unknown> {
  calls.push(command);
  if (command === 'desktop_canonical_session_catalog') {
    const { messages, contextSnapshots: _snapshots, ...catalog } = state;
    return { ...catalog, summaries: state.sessions.map((session) => { const own = messages.filter((message) => message.sessionId === session.id); return { sessionId: session.id, messageCount: own.length, latestMessage: own.at(-1) ?? null, contextSnapshotCount: 0 }; }) };
  }
  if (command === 'desktop_canonical_session_messages') { const own = sessionMessages(args.sessionId); return { sessionId: args.sessionId, messages: own, oldestSequenceNum: own[0]?.sequenceNum ?? 1, newestSequenceNum: own.at(-1)?.sequenceNum ?? 1, hasOlder: false }; }
  if (command === 'desktop_canonical_session_state') return state;
  if (command === 'cloud_account_storage_activate') return { storageRoot: '', requiresReload: false };
  if (command === 'desktop_auth_state') return { providers: [provider], authPath: '', hasAnyAuth: true };
  if (command === 'desktop_chat_state') return chatState();
  if (command === 'desktop_chat_session_detail') return detail(typeof args.sessionId === 'string' ? args.sessionId : undefined);
  if (command === 'desktop_chat_session_active_turn') return null;
  if (command === 'desktop_chat_sync_load') return { accountId: account.accountId, cursor: 'synthetic-cursor', lastStreamSeq: 1, conversations: [], messages: [], visibility, pinCacheReady: true };
  if (command === 'desktop_chat_sync_apply') return { accountId: account.accountId, cursor: 'synthetic-cursor', lastStreamSeq: 1, changedConversationHeads: [] };
  if (command === 'desktop_collaboration_state') return collaboration;
  if (command === 'desktop_notification_permission_state') return 'denied';
  if (command === 'desktop_canonical_adopt_cloud_profile_identity') return { profile: state.profile, identity: state.identities[0], previousIdentityId: null, groupSelfSessionIds: [] };
  if (command === 'desktop_canonical_mark_session_read') return null;
  if (command === 'desktop_canonical_update_session_metadata') return state;
  if (command === 'desktop_canonical_upsert_identity_fast') return state.identities.find((identity) => identity.id === (args.request as { id?: string })?.id) ?? state.identities[0];
  if (command === 'desktop_canonical_update_message_delivery') return null;
  if (command === 'desktop_agent_builder_list') return [
    { draftId: 'draft-1', targetKey: 'agent:new-1', sessionId: 'build-1', artifactKind: 'agent', name: 'Meeting notes agent', lifecycle: 'draft', updatedAtMs: now - 30 * minute, available: true },
    { draftId: 'draft-2', targetKey: 'skill:new-2', sessionId: 'build-2', artifactKind: 'skill', name: 'Citation checker', lifecycle: 'draft', updatedAtMs: now - 90 * minute, available: true },
  ];
  if (command === 'desktop_skill_library_list') return skills;
  if (command === 'desktop_skill_library_detail') {
    const skill = skills.find((entry) => entry.id === args.skillId) ?? skills[0];
    return { skill, files: [{ path: 'SKILL.md', size: 120, text: true }], skillMd: `# ${skill.name}\n\n${skill.description}\n` };
  }
  if (command === 'plugin:event|listen') return 1;
  if (command === 'plugin:window|theme') return 'light';
  if (command === 'plugin:window|inner_size') return { width: innerWidth, height: innerHeight };
  if (command === 'plugin:window|scale_factor') return 1;
  if (command.startsWith('plugin:')) return null;
  return [];
}
const invoke = mockNativeHttpInvoke(window.fetch, previewInvoke);
Object.assign(window, { syntheticPreviewInvoke: invoke });
mockIPC(invoke);
mockWindows('main');

const { default: App } = await import('../../src/App.jsx');
createRoot(document.getElementById('root')!).render(<App />);
