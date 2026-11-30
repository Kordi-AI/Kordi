import assert from 'node:assert/strict';
import { test } from 'node:test';

import { act, createElement, useSyncExternalStore } from 'react';

import { BuildScreen } from '../src/features/commonGround/BuildScreen';
import { emptySourcesMessage } from '../src/features/commonGround/buildRequest';
import { noPromptReason, privacySettingsUrl } from '../src/features/commonGround/deviceAccess';
import type { CgDeviceAccess, CgHost } from '../src/features/commonGround/host';
import { CommonGroundStore } from '../src/features/commonGround/store';

import { mockServer, owner, profile, type Reply } from './helpers/commonGroundServer';
import { installDom } from './helpers/transcriptAttachmentDom';

const work = profile('cgp_work', 'work', 'Work', false);
const noSources: Reply = { status: 400, body: { errorCode: 'common_ground_no_sources', message: 'Choose at least one source.' } };
const MEMORY_EMPTY = 'Memory has nothing for this card yet. Add a note or another source.';

function hostWith(patch: Partial<CgHost> = {}): CgHost {
  return {
    self: { accountId: 'acct_you', name: 'Alex Kim', avatarUrl: null },
    profiles: true,
    memoryAvailable: true,
    openChat: () => undefined,
    acceptRequest: async () => undefined,
    contactsChanged: () => undefined,
    openGroup: () => undefined,
    connectors: null,
    agentFiles: null,
    device: null,
    openUrl: () => undefined,
    ...patch,
  };
}

function storeWith(routes: Record<string, Reply | Reply[]>) {
  const server = mockServer(routes);
  const store = new CommonGroundStore(server.client, { profiles: true });
  store.set({ profiles: [work], profileId: work.profileId, owner: owner({ card: null, profile: work }), loaded: true });
  return { ...server, store };
}

function Screen({ store, host }: { store: CommonGroundStore; host: CgHost }) {
  const state = useSyncExternalStore(store.subscribe, store.getSnapshot);
  return createElement(BuildScreen, { state, store, host });
}

const settle = () => act(async () => { for (let index = 0; index < 6; index += 1) await new Promise((resolve) => setTimeout(resolve, 0)); });

async function mount(element: ReturnType<typeof createElement>, run: (root: HTMLElement) => Promise<void>) {
  const installed = installDom();
  const { createRoot } = await import('react-dom/client');
  const node = document.createElement('div');
  document.body.append(node);
  const root = createRoot(node);
  try {
    await act(async () => root.render(element));
    await settle();
    await run(node);
  } finally {
    await act(async () => root.unmount());
    installed.restore();
  }
}

const click = async (element: Element | null | undefined) => {
  assert.ok(element, 'element to click');
  await act(async () => { (element as HTMLElement).click(); });
  await settle();
};
const buttonNamed = (scope: ParentNode, text: string) => [...scope.querySelectorAll('button')].find((button) => button.textContent?.trim() === text);
const alertText = (root: ParentNode) => root.querySelector('[role="alert"]')?.textContent ?? null;

test('build: an empty Memory says Memory had nothing, not that no source is on', () => {
  const base = { memory: true, connectors: false, device: [], links: '', notes: '' };
  assert.equal(emptySourcesMessage(base), MEMORY_EMPTY);
  assert.equal(emptySourcesMessage({ ...base, connectors: true }), 'These sources have nothing for this card yet. Add a note or another source.');
});

test('build: Memory on with nothing to read shows the Memory message', async () => {
  const { store, calls } = storeWith({ 'POST card/build': noSources });
  await store.build({ memory: true, connectors: false, device: [], links: '', notes: '' });
  assert.equal(store.getSnapshot().notice, MEMORY_EMPTY);
  assert.equal((calls.find((call) => call.url.includes('card/build'))?.body as { memory?: boolean }).memory, true);
});

test('build screen: the error shows only after Build and clears when a source changes', async () => {
  const { store } = storeWith({ 'POST card/build': noSources });
  store.set({ notice: 'Could not load rooms.' });
  await mount(createElement(Screen, { store, host: hostWith() }), async (root) => {
    assert.equal(alertText(root), null, 'an earlier notice is not shown before Build');
    const build = buttonNamed(root, 'Build');
    assert.equal(build?.disabled, true, 'Build waits for a source');
    await click(root.querySelector('[role="switch"][aria-label="Memory"]'));
    assert.equal(buttonNamed(root, 'Build')?.disabled, false, 'Memory on counts as a source');
    await click(buttonNamed(root, 'Build'));
    assert.equal(alertText(root), MEMORY_EMPTY);
    assert.ok(alertText(root.querySelector('.cg-actions-center') ?? root), 'the error sits with Build');
    await click(root.querySelector('[role="switch"][aria-label="Memory"]'));
    assert.equal(alertText(root), null, 'a change to the sources clears it');
  });
});

test('an unbuilt second profile can build from its focus or be deleted by name', async () => {
  const second = profile('cgp_field', 'custom', 'Field research', false, { focus: 'Field interviews' });
  const { store, calls } = storeWith({
    'DELETE profiles/cgp_field': { status: 204 },
    'GET profiles': { status: 200, body: { profiles: [work] } },
    'GET card?profile=cgp_work': { status: 200, body: owner({ card: null, profile: work }) },
  });
  store.set({ profiles: [work, second], profileId: second.profileId, owner: owner({ card: null, profile: second }) });
  await mount(createElement(Screen, { store, host: hostWith() }), async (root) => {
    assert.equal(buttonNamed(root, 'Build')?.disabled, false);
    await click(buttonNamed(root, 'Delete profile'));
    assert.match(document.querySelector('[role="dialog"]')?.textContent ?? '', /Delete Field research/);
    await click(buttonNamed(document, 'Cancel'));
    assert.equal(calls.some((call) => call.method === 'DELETE'), false);
    await click(buttonNamed(root, 'Delete profile'));
    await click(buttonNamed(document, 'Delete'));
    assert.deepEqual(calls.filter((call) => call.method === 'DELETE').map((call) => new URL(call.url).pathname),
      ['/v1/cloud/common-ground/profiles/cgp_field']);
    assert.equal(store.getSnapshot().profileId, work.profileId);
  });
});

function deviceWith(request: CgDeviceAccess['request']): CgDeviceAccess {
  return {
    status: async () => ({ calendar: 'not_determined', reminders: 'not_determined' }),
    request,
    titles: async () => [{ title: 'Standup', date: '2026-11-01' }],
  };
}

test('mac sources: Allow without a macOS prompt shows why, with System Settings', async () => {
  const opened: string[] = [];
  const { store } = storeWith({ 'POST card/build': noSources });
  const device = deviceWith(async () => ({ calendar: 'not_determined', reminders: 'not_determined' }));
  await mount(createElement(Screen, { store, host: hostWith({ device, openUrl: (url) => { opened.push(url); } }) }), async (root) => {
    await click(root.querySelector('button[aria-label="Allow Calendar"]'));
    assert.match(root.textContent ?? '', new RegExp(noPromptReason(false).replace('.', '\\.') + '|' + noPromptReason(true).replace('.', '\\.')));
    assert.equal(root.querySelector('button[aria-label="Allow Calendar"]'), null, 'no dead Allow button');
    assert.ok(root.querySelector('button[aria-label="Allow Reminders"]'), 'the other source is untouched');
    await click(root.querySelector('button[aria-label="Open System Settings for Calendar"]'));
    assert.deepEqual(opened, [privacySettingsUrl('calendar')]);
    await click(root.querySelector('[role="switch"][aria-label="Memory"]'));
    await click(buttonNamed(root, 'Build'));
    assert.ok(root.querySelector('button[aria-label="Open System Settings for Calendar"]'), 'the reason survives a Build attempt');
    assert.equal(root.querySelector('button[aria-label="Allow Calendar"]'), null);
  });
});

test('mac sources: a failed request shows its reason; a granted one reads titles and turns the source on', async () => {
  const { store } = storeWith({});
  const failing = deviceWith(async () => { throw new Error('Calendar connection requires macOS 14 or later. You can import ICS instead.'); });
  await mount(createElement(Screen, { store, host: hostWith({ device: failing }) }), async (root) => {
    await click(root.querySelector('button[aria-label="Allow Calendar"]'));
    assert.match(root.textContent ?? '', /requires macOS 14 or later/);
    assert.ok(root.querySelector('button[aria-label="Open System Settings for Calendar"]'));
    assert.ok(root.querySelector('button[aria-label="Allow Reminders"]'), 'the other source still reads its status');
  });
  let granted = false;
  const working: CgDeviceAccess = {
    status: async () => ({ calendar: granted ? 'granted' : 'not_determined', reminders: 'not_determined' }),
    request: async () => { granted = true; return { calendar: 'granted', reminders: 'not_determined' }; },
    titles: async () => [{ title: 'Standup', date: '2026-11-01' }],
  };
  await mount(createElement(Screen, { store, host: hostWith({ device: working }) }), async (root) => {
    await click(root.querySelector('button[aria-label="Allow Calendar"]'));
    assert.match(root.textContent ?? '', /1 titles/);
    assert.equal(root.querySelector('[role="switch"][aria-label="Calendar"]')?.getAttribute('aria-checked'), 'true');
    assert.equal(buttonNamed(root, 'Build')?.disabled, false);
  });
});

test('build screen: the card\'s last failed build shows on opening and clears when a source changes', async () => {
  const { store } = storeWith({});
  store.set({ owner: owner({ card: null, profile: work, build: { status: 'failed', errorCode: 'no_topics' } }) });
  await mount(createElement(Screen, { store, host: hostWith() }), async (root) => {
    assert.equal(alertText(root), 'Nothing here fits this profile. Add a note or choose other sources.');
    await click(root.querySelector('[role="switch"][aria-label="Memory"]'));
    assert.equal(alertText(root), null);
  });
});

test('build screen: a failed build shows even when the store also carries its notice', async () => {
  // A first card's profile arrives as the build ends, so Build opens afresh with the failure in the store.
  const { store } = storeWith({});
  store.set({ owner: owner({ card: null, profile: work, build: { status: 'failed', errorCode: 'build_interrupted' } }), notice: 'Could not build your card. Try again.' });
  await mount(createElement(Screen, { store, host: hostWith() }), async (root) => {
    assert.equal(alertText(root), 'Could not build your card. Try again.');
    assert.ok(buttonNamed(root, 'Build'), 'Build is the retry, beside the error');
  });
});

const SCHOLAR = 'https://scholar.google.com/citations?user=abc';
const LINKEDIN = 'https://www.linkedin.com/in/your-name/';
const withLinks = (links: string) => ({ ...work, sources: { memory: false, connectors: [], device: [], agents: false, documents: [], links, notes: '' } });

test('build screen: a link the last build could not read says why, with Notes as the next step', async () => {
  const { store } = storeWith({});
  const unreadLinks = [{ url: SCHOLAR, reason: 'blocked' }];
  store.set({ profiles: [withLinks(SCHOLAR)], owner: owner({ card: null, profile: withLinks(SCHOLAR), build: { status: 'idle', errorCode: null, unreadLinks } }) });
  await mount(createElement(Screen, { store, host: hostWith() }), async (root) => {
    const line = root.querySelector('.cg-unread-links.is-error li.cg-unread-link');
    assert.equal(line?.textContent, 'scholar.google.com blocked Kordi from reading it.');
    assert.equal(line?.getAttribute('title'), SCHOLAR);
    await click(buttonNamed(root, 'Paste the text into Notes'));
    assert.equal(document.activeElement?.getAttribute('aria-label'), 'Notes');
  });
});

test('build screen: a removed link loses its line', async () => {
  const { store } = storeWith({});
  const unreadLinks = [{ url: SCHOLAR, reason: 'blocked' }];
  store.set({ profiles: [withLinks('')], owner: owner({ card: null, profile: withLinks(''), build: { status: 'idle', errorCode: null, unreadLinks } }) });
  await mount(createElement(Screen, { store, host: hostWith() }), async (root) => {
    assert.equal(root.querySelector('.cg-unread-links'), null);
  });
});

test('build screen: a link to a sign-in site is flagged before Build', async () => {
  const { store } = storeWith({});
  store.set({ profiles: [withLinks(LINKEDIN)], owner: owner({ card: null, profile: withLinks(LINKEDIN) }) });
  await mount(createElement(Screen, { store, host: hostWith() }), async (root) => {
    const lines = [...root.querySelectorAll('.cg-unread-links li')].map((item) => item.textContent);
    assert.deepEqual(lines, ["LinkedIn needs sign-in, so Kordi can't read it.", 'Paste the text into Notes']);
    assert.equal(root.querySelector('.cg-unread-link'), null, 'not an error before a build');
  });
});

test('build screen: a build with only unreadable links names the link as the reason', async () => {
  const unreadLinks = [{ url: LINKEDIN, reason: 'sign_in' }];
  const failedView = owner({ card: null, profile: withLinks(LINKEDIN), build: { status: 'failed', errorCode: 'links_unread', unreadLinks } });
  const { store } = storeWith({ 'POST card/build': { status: 200, body: failedView } });
  store.set({ profiles: [withLinks(LINKEDIN)], owner: owner({ card: null, profile: withLinks(LINKEDIN) }) });
  await mount(createElement(Screen, { store, host: hostWith() }), async (root) => {
    await click(buttonNamed(root, 'Build'));
    assert.equal(alertText(root), "Kordi couldn't read your link, so there's nothing to build from.");
    assert.equal(root.querySelector('.cg-unread-link')?.textContent, "LinkedIn needs sign-in, so Kordi can't read it.");
  });
});
