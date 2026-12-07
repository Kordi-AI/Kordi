import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { CloudAuthClient, CloudAuthError } from '../src/features/cloud/authClient';
import { __setSessionBackendForTests } from '../src/features/cloud/session';
import {
  publishModelSubsession,
  SUBSESSION_SYNC_STEP_MS,
  subsessionSyncDelayMs,
} from '../src/features/cloud/agentSubsessionSync';
import type { CloudAgentSubsession, NativeAgentSubsession } from '../src/features/cloud/agentSubsessionTypes';
import { subsessionTestTimers } from './helpers/subsessionTestTimers';

function slowCloudHarness(t: TestContext) {
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, 'window');
  const timers = subsessionTestTimers();
  const completed = Promise.withResolvers<void>();
  const commands: string[] = [];
  let renewal = Promise.withResolvers<void>();
  let finished = false;
  Object.defineProperty(globalThis, 'window', { configurable: true, value: {
    setTimeout: timers.setTimeout,
    dispatchEvent: () => {
      if (finished) completed.resolve();
      return true;
    },
    __TAURI_INTERNALS__: { invoke: async (command: string) => {
      commands.push(command);
      if (command === 'desktop_chat_subsession_snapshot') {
        return { sessionId: 'child', parentSessionId: 'parent', parentRequestId: 'request', turnId: 'turn',
          title: 'Investigate', status: finished ? 'done' : 'running', messages: [] };
      }
      if (command === 'desktop_chat_renew_execution_lease') {
        renewal.resolve();
        return null;
      }
      throw Error('Unexpected command: ' + command);
    } },
  } });
  __setSessionBackendForTests({ load: async () => ({ token: 'synthetic', accountId: 'owner', expiresAt: '2099-01-01' }), save: async () => {}, clear: async () => {} });
  t.after(() => {
    __setSessionBackendForTests(null);
    if (previousWindow) Object.defineProperty(globalThis, 'window', previousWindow);
    else Reflect.deleteProperty(globalThis, 'window');
  });

  return {
    commands,
    timers,
    renewals: () => commands.filter(command => command === 'desktop_chat_renew_execution_lease').length,
    async heartbeat() {
      renewal = Promise.withResolvers<void>();
      if (timers.runHeartbeat()) await renewal.promise;
    },
    async finish() {
      await timers.runRetry(() => { finished = true; });
      await completed.promise;
      // Drain the already scheduled heartbeat while the window is still installed.
      timers.runHeartbeat();
    },
  };
}

// The native deadline still needs renewal while a cloud request is pending.
test('a slow or unreachable cloud does not stop a running background session', async (t) => {
  const h = slowCloudHarness(t);
  const hangStarted = Promise.withResolvers<void>();
  const releaseHang = Promise.withResolvers<void>();
  const publishedStatuses: string[] = [];
  let writes = 0;
  t.mock.method(CloudAuthClient.prototype, 'getAgentSubsession', async () =>
    ({ status: 'running', version: writes }) as CloudAgentSubsession);
  t.mock.method(CloudAuthClient.prototype, 'putAgentSubsession', async (_token: string, value: NativeAgentSubsession) => {
    writes += 1;
    if (writes >= 2 && writes <= 4) {
      throw new CloudAuthError(writes === 3 ? 'server_error' : 'network_error', 'No answer', writes === 3 ? 503 : 0);
    }
    if (writes === 5) {
      hangStarted.resolve();
      await releaseHang.promise;
    }
    publishedStatuses.push(value.status);
    return { status: value.status, version: writes } as CloudAgentSubsession;
  });

  await publishModelSubsession('child');
  for (let attempt = 0; attempt < 4; attempt += 1) await h.timers.runRetry();
  await hangStarted.promise;
  const renewalsBeforeHang = h.renewals();
  for (let heartbeat = 0; heartbeat < 3; heartbeat += 1) await h.heartbeat();
  const renewalsDuringHang = h.renewals() - renewalsBeforeHang;
  const writesDuringHang = writes;
  releaseHang.resolve();
  await h.finish();

  assert(renewalsBeforeHang >= 4, 'unanswered publishes keep renewing the deadline');
  assert.equal(renewalsDuringHang, 3, 'the heartbeat renews while the request hangs');
  assert.equal(writesDuringHang, 5, 'there are no further publishes while the request hangs');
  assert.deepEqual(publishedStatuses, ['running', 'running', 'done']);
  assert.equal(h.timers.runHeartbeat(), false, 'the terminal publish stops the heartbeat');
  assert(!h.commands.includes('desktop_chat_cancel_turn'), 'a slow cloud must not stop the task');
});

test('an answer that refuses each attempt keeps renewing the deadline', async (t) => {
  const h = slowCloudHarness(t);
  const publishedStatuses: string[] = [];
  let writes = 0;
  t.mock.method(CloudAuthClient.prototype, 'getAgentSubsession', async () =>
    ({ status: 'running', version: 1 }) as CloudAgentSubsession);
  t.mock.method(CloudAuthClient.prototype, 'putAgentSubsession', async (_token: string, value: NativeAgentSubsession) => {
    writes += 1;
    if (writes >= 2 && writes < 8) throw new CloudAuthError('unauthorized', 'Sign in again', 401);
    publishedStatuses.push(value.status);
    return { status: value.status, version: writes } as CloudAgentSubsession;
  });

  await publishModelSubsession('child');
  const firstDelay = await h.timers.runRetry();
  const renewalsBeforeRetries = h.renewals();
  const retryDelays: number[] = [];
  for (let refusals = 1; refusals <= 6; refusals += 1) {
    retryDelays.push(await h.timers.runRetry());
  }
  await h.finish();

  assert.equal(firstDelay, SUBSESSION_SYNC_STEP_MS);
  assert.deepEqual(retryDelays, Array.from({ length: 6 }, (_, index) => subsessionSyncDelayMs(index + 1)));
  assert(h.renewals() - renewalsBeforeRetries >= 6, 'refused attempts keep renewing the deadline');
  assert.equal(writes, 9, 'the loop publishes the finished task after the cloud recovers');
  assert.deepEqual(publishedStatuses, ['running', 'running', 'done']);
  assert.equal(h.timers.runHeartbeat(), false, 'the terminal publish stops the heartbeat');
  assert(!h.commands.includes('desktop_chat_cancel_turn'));
});
