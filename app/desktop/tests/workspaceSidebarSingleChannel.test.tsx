import assert from 'node:assert/strict';
import test from 'node:test';
import React, { act } from 'react';
import { chatDisplayTitle, groupChatTitle, soleGroupChannel } from '../src/features/chat/groupChatPresentation';
import { buildParticipantSpaces, filterParticipantSpaces } from '../src/features/chat/participantSpaces';
import { baseSidebarProps, conversation } from './helpers/workspaceSidebarParticipantSpacesFixtures';
import { installDom, flush } from './support/virtualSidebarHarness';
import { renderInfoPanel } from './helpers/chatDetailPanelFixtures';

function channel(name: string) {
  const id = 'session:group:' + name;
  return conversation({
    id, canonicalSessionId: id, name, type: 'group', participantSpaceId: 'group:team',
    metadata: { customName: 'Dev team', groupSpaceId: 'team' }, unread: 2, unreadMentions: 1,
  });
}

test('group titles use the whole space and preserve channel names, closed history and forks', () => {
  const general = channel('General');
  const design = channel('Design');
  const single = buildParticipantSpaces([general]);
  const multiple = buildParticipantSpaces([general, design]);
  const filtered = filterParticipantSpaces(multiple, 'Design', 'contact');
  function title(current: typeof general, spaces: typeof single) {
    return chatDisplayTitle({ ...current, groupChatTitle: groupChatTitle(current, spaces) });
  }
  assert.equal(title(general, single), 'Dev team');
  assert.equal(title(design, filtered), 'Dev team / # Design');
  assert.equal(title(general, multiple), 'Dev team / # General');
  assert.equal(title(general, single), 'Dev team');
  assert.equal(general.name, 'General');
  assert.equal(title({ ...design, name: '# Design' }, multiple), 'Dev team / # Design');
  assert.equal(title(conversation(), single), 'Old Bob thread');
  assert.match(renderInfoPanel({ ...general, groupChatTitle: groupChatTitle(general, single) }), /app-inspector-heading">Dev team</);
  for (const sibling of [
    { ...design, metadata: { ...design.metadata, groupClosedAt: '2026-10-01T00:00:00Z' } },
    { ...design, forkedFromSessionId: general.id },
  ]) {
    const [space] = buildParticipantSpaces([general, sibling]);
    assert.equal(soleGroupChannel(space), null);
    assert.equal(space.sessions.length, 2);
  }
});

test('a single group opens directly, exports and becomes expandable when a channel is created', async () => {
  installDom();
  const { createRoot } = await import('react-dom/client');
  const { WorkspaceSidebar } = await import('../src/pages/WorkspaceSidebar');
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const general = channel('General');
  const selected: string[] = [];
  const exported: string[] = [];
  const created: string[] = [];
  function view(chats: typeof general[], activeConvId: string) {
    const spaces = buildParticipantSpaces(chats);
    return <WorkspaceSidebar {...baseSidebarProps({
      chatConversations: chats, participantSpaces: spaces, contactParticipantSpaces: spaces,
      activeConvId, onSelectChatSession: (id: string) => selected.push(id),
      onExportChatSession: ({ sessionId }: { sessionId: string }) => exported.push(sessionId),
      onCreateChatSessionInParticipantSpace: async (_space: unknown, name: string) => { created.push(name); },
    }) as never} />;
  }
  const button = (selector: string) => document.querySelector<HTMLButtonElement>(selector)!;
  const group = () => button('[data-testid="participant-space-row"]');
  const toggle = () => button('[data-participant-space-toggle-button]');
  try {
    await act(async () => root.render(view([general], '')));
    await flush();
    assert.equal(toggle(), null);
    assert.equal(group().getAttribute('aria-expanded'), null);
    assert.equal(host.querySelectorAll('[data-unread-count]').length, 1);
    await act(async () => group().click());
    assert.deepEqual(selected, [general.id]);
    await act(async () => root.render(view([general], general.id)));
    assert.equal(group().getAttribute('aria-current'), 'true');
    assert.equal(host.querySelector('[data-testid="participant-space-session-row"]'), null);
    await act(async () => group().dispatchEvent(new window.MouseEvent('contextmenu', { bubbles: true })));
    await act(async () => button('[data-group-context-action="export"]').click());
    assert.deepEqual(exported, [general.id]);
    await act(async () => button('[aria-label="Open group management"]').click());
    assert.equal(toggle(), null);
    await act(async () => button('[data-group-profile-action="create-channel"]').click());
    const input = document.querySelector<HTMLInputElement>('[data-channel-name]')!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')!.set!.call(input, 'Design');
      input.dispatchEvent(new window.Event('input', { bubbles: true }));
    });
    await act(async () => input.form!.requestSubmit());
    assert.deepEqual(created, ['Design']);
    const design = channel(created[0]);
    await act(async () => root.render(view([general, design], design.id)));
    await flush();
    assert.equal(toggle().getAttribute('aria-expanded'), 'true');
    assert.equal(host.querySelectorAll('[data-testid="participant-space-session-row"]').length, 2);
    assert.match(host.querySelector('[aria-current="true"]')!.textContent!, /# Design/);
    await act(async () => root.render(view([general], general.id)));
    assert.equal(toggle(), null);
    assert.equal(group().getAttribute('aria-current'), 'true');
    assert.equal(host.querySelector('.app-participant-channel-reveal')?.getAttribute('aria-hidden'), 'true');
  } finally {
    await act(async () => root.unmount());
    host.remove();
  }
});
