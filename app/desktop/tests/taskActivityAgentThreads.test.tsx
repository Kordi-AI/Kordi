import assert from 'node:assert/strict';
import test, { type TestContext } from 'node:test';
import { JSDOM } from 'jsdom';
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { CloudAuthClient, CloudAuthError } from '../src/features/cloud/authClient';
import type { AgentSubsessionTask } from '../src/features/cloud/agentSubsessionTypes';
import { __setSessionBackendForTests, saveSession, type StoredSession } from '../src/features/cloud/session';
import { TaskActivityDashboardPanel } from '../src/pages/TaskActivityDashboardPanel';

const loading = /Loading Agent threads/;
const refreshError = /Could not refresh Agent threads/;

function account(accountId: string): StoredSession {
  return { accountId, token: `synthetic-${accountId}`, expiresAt: '2099-01-01' };
}

function thread(parentSessionId: string, sessionId: string): AgentSubsessionTask {
  return {
    sessionId, parentSessionId, parentRequestId: 'request', title: 'Review plan',
    agentId: 'agent', agentDisplayName: 'Planner', ownerAccountId: 'viewer', ownerDisplayName: 'Viewer',
    status: 'running', live: true, queued: false, executionBackend: 'cloud',
    startedAtMs: 1, finishedAtMs: null, heartbeatAtMs: 1,
  };
}

function fixture(t: TestContext) {
  const dom = new JSDOM('<div id="root"></div>');
  const globals = { window: dom.window, document: dom.window.document, Event: dom.window.Event, IS_REACT_ACT_ENVIRONMENT: true };
  const previous = Object.fromEntries(Object.keys(globals).map(key => [key, Reflect.get(globalThis, key)]));
  Object.assign(globalThis, globals);
  __setSessionBackendForTests({ load: async () => account('viewer'), save: async () => {}, clear: async () => {} });

  type Page = Awaited<ReturnType<CloudAuthClient['listAgentSubsessionTasks']>>;
  const requests: Array<{ token: string; parent: string; response: PromiseWithResolvers<Page> }> = [];
  t.mock.method(CloudAuthClient.prototype, 'listAgentSubsessionTasks', (token: string, parent: string) => {
    const response = Promise.withResolvers<Page>();
    requests.push({ token, parent, response });
    return response.promise;
  });

  const host = dom.window.document.getElementById('root')!;
  const root = createRoot(host);
  t.after(async () => {
    await act(async () => root.unmount());
    __setSessionBackendForTests(null);
    Object.assign(globalThis, previous);
    dom.window.close();
  });

  return {
    requests,
    render: (parent: string | null) => act(async () => root.render(parent ? createElement(TaskActivityDashboardPanel, {
      messages: [], liveTurn: null, emptyMessage: 'No tasks', agentThreadParentId: parent,
    }) : null)),
    resolve: (index: number, sessions: AgentSubsessionTask[]) =>
      act(async () => requests[index].response.resolve({ sessions, nextCursor: null })),
    reject: (index: number, error: Error) => act(async () => requests[index].response.reject(error)),
    text: () => host.textContent ?? '',
    rows: () => Array.from(host.querySelectorAll('[data-agent-thread-task]'), row => row.getAttribute('data-agent-thread-task')),
  };
}

test('Tasks loads on first visit and shows cached Agent threads during a return refresh', async t => {
  const view = fixture(t);
  await view.render('chat-a');
  assert.match(view.text(), loading);
  assert.deepEqual(view.rows(), []);
  await view.resolve(0, [thread('chat-a', 'original-thread')]);
  assert.deepEqual(view.rows(), ['original-thread']);

  await view.render(null);
  await view.render('chat-a');
  assert.deepEqual(view.rows(), ['original-thread']);
  assert.doesNotMatch(view.text(), loading);
  assert.deepEqual(view.requests.map(request => request.parent), ['chat-a', 'chat-a']);
  await view.resolve(1, [thread('chat-a', 'updated-thread')]);
  assert.deepEqual(view.rows(), ['updated-thread']);

  await view.render('chat-b');
  assert.match(view.text(), loading);
  assert.deepEqual(view.rows(), []);
  assert.equal(view.requests[2].parent, 'chat-b');

  await view.render(null);
  await view.render('chat-a');
  assert.deepEqual(view.rows(), ['updated-thread']);
  assert.doesNotMatch(view.text(), loading);
});

test('Tasks reuses a confirmed empty list only within the signed-in account', async t => {
  const view = fixture(t);
  await view.render('shared-chat');
  await view.resolve(0, []);
  await view.render(null);
  await view.render('shared-chat');
  assert.match(view.text(), /No tasks/);
  assert.doesNotMatch(view.text(), loading);
  await view.resolve(1, [thread('shared-chat', 'viewer-thread')]);
  await view.render(null);

  await act(async () => saveSession(account('another-viewer')));
  await view.render('shared-chat');
  assert.match(view.text(), loading);
  assert.deepEqual(view.rows(), []);
  assert.equal(view.requests[2].token, 'synthetic-another-viewer');

  await act(async () => saveSession(account('viewer')));
  await view.resolve(2, [thread('shared-chat', 'other-account-thread')]);
  assert.match(view.text(), loading);
  assert.deepEqual(view.rows(), []);
  assert.equal(view.requests[3].token, 'synthetic-viewer');
});

test('A failed Agent thread refresh shows an error and denied access clears cached rows', async t => {
  const view = fixture(t);
  await view.render('chat-a');
  await view.resolve(0, [thread('chat-a', 'original-thread')]);
  await view.render(null);
  await view.render('chat-a');
  await view.reject(1, new Error('offline'));
  assert.match(view.text(), refreshError);
  assert.match(view.text(), /Status unavailable/);
  assert.deepEqual(view.rows(), ['original-thread']);

  await view.render(null);
  await view.render('chat-a');
  await view.reject(2, new CloudAuthError('not_a_participant', 'denied', 403));
  assert.match(view.text(), refreshError);
  assert.deepEqual(view.rows(), []);

  await view.render(null);
  await view.render('chat-a');
  assert.deepEqual(view.rows(), []);
});
