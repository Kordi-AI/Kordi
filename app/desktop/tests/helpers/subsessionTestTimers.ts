import { SUBSESSION_LEASE_HEARTBEAT_MS } from '../../src/features/cloud/agentSubsessionSync';

type Retry = { callback: () => void; delayMs: number };

export function subsessionTestTimers() {
  let retry = Promise.withResolvers<Retry>();
  let heartbeat: (() => void) | undefined;

  return {
    setTimeout(callback: () => void, delayMs: number) {
      if (delayMs === SUBSESSION_LEASE_HEARTBEAT_MS) heartbeat = callback;
      else retry.resolve({ callback, delayMs });
    },
    async runRetry(beforeRetry?: () => void) {
      // The native calls must finish before the sync loop schedules its retry.
      const { callback, delayMs } = await retry.promise;
      retry = Promise.withResolvers<Retry>();
      beforeRetry?.();
      callback();
      return delayMs;
    },
    runHeartbeat() {
      const callback = heartbeat;
      heartbeat = undefined;
      callback?.();
      return Boolean(callback);
    },
  };
}
