import { useEffect, useState } from 'react';
import { CloudAuthClient, CloudAuthError } from './authClient';
import { cachedSessionSnapshot, CLOUD_SESSION_CHANGED_EVENT, loadSession } from './session';
import type { AgentSubsessionTask, CloudAgentSubsession } from './agentSubsessionTypes';
import { stoppedLabel } from '@/features/chat/backgroundStopReason';

export function agentSubsessionStatusNotice(task: Pick<CloudAgentSubsession, 'status' | 'live' | 'queued' | 'startedAtMs'>) {
  if (task.queued && !(task.status === 'running' && task.startedAtMs != null)) return 'Queued next';
  return task.status === 'running' && task.live === false ? 'Status unavailable' : null;
}

export function agentThreadStatus(task: AgentSubsessionTask) {
  if (task.status === 'running' && task.startedAtMs != null) return task.live ? 'Running' : 'Status unavailable';
  if (task.queued) return 'Queued next';
  if (task.status === 'done') return 'Done';
  if (task.status === 'failed') return 'Failed';
  if (task.status === 'stopped') return stoppedLabel(task.stopReason);
  return 'Status unavailable';
}

export function agentThreadElapsed(task: AgentSubsessionTask, now = Date.now()) {
  const start = task.startedAtMs;
  const end = task.status === 'running' && task.live ? now : task.finishedAtMs;
  if (task.queued && !task.live || start == null || end == null || !Number.isFinite(start) || !Number.isFinite(end) || end < start) return null;
  const seconds = Math.floor((end - start) / 1000);
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  return minutes < 60 ? `${minutes}m ${seconds % 60}s` : `${Math.floor(minutes / 60)}h ${minutes % 60}m ${seconds % 60}s`;
}

type ThreadSnapshot = { key: string; tasks: AgentSubsessionTask[]; error: string | null };
const taskSnapshots = new WeakMap<Window, Map<string, ThreadSnapshot>>();
const TASK_SNAPSHOT_LIMIT = 32;

function windowTaskSnapshots() {
  let snapshots = taskSnapshots.get(window);
  if (!snapshots) {
    const cache = new Map<string, ThreadSnapshot>();
    taskSnapshots.set(window, cache);
    window.addEventListener(CLOUD_SESSION_CHANGED_EVENT, () => cache.clear());
    snapshots = cache;
  }
  return snapshots;
}

function taskSnapshotKey(parentSessionId: string, accountId = cachedSessionSnapshot()?.accountId) {
  return JSON.stringify([accountId, parentSessionId]);
}

export function useAgentSubsessionTasks(parentSessionId: string | null) {
  const [snapshot, setSnapshot] = useState<ThreadSnapshot | null>(null);
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    if (!parentSessionId) return;
    const cache = windowTaskSnapshots();
    let latest = cache.get(taskSnapshotKey(parentSessionId));
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = () => {
      cancelled = true;
      if (timer) clearTimeout(timer);
    };
    const reset = () => {
      stop();
      setSnapshot(null);
      setRevision(value => value + 1);
    };
    const publish = (next: ThreadSnapshot) => {
      latest = next;
      setSnapshot(next);
    };
    const refresh = async () => {
      let key = taskSnapshotKey(parentSessionId);
      try {
        const account = await loadSession();
        if (cancelled) return;
        if (!account) {
          publish({ key: taskSnapshotKey(parentSessionId), tasks: [], error: null });
          return;
        }
        key = taskSnapshotKey(parentSessionId, account.accountId);
        const client = new CloudAuthClient();
        const tasks: AgentSubsessionTask[] = [];
        let after: string | undefined;
        const cursors = new Set<string>();
        do {
          const page = await client.listAgentSubsessionTasks(account.token, parentSessionId, after);
          if (cancelled) return;
          const current = await loadSession();
          if (cancelled || current?.accountId !== account.accountId) return;
          tasks.push(...page.sessions);
          after = page.nextCursor ?? undefined;
          if (after && cursors.has(after)) throw Error('Repeated page cursor');
          if (after) cursors.add(after);
        } while (after);
        const next = { key, tasks, error: null };
        cache.delete(key);
        cache.set(key, next);
        if (cache.size > TASK_SNAPSHOT_LIMIT) cache.delete(cache.keys().next().value!);
        publish(next);
      } catch (error) {
        if (cancelled || key !== taskSnapshotKey(parentSessionId)) return;
        const denied = error instanceof CloudAuthError && [401, 403, 404].includes(error.status ?? 0);
        const next = { key,
          tasks: !denied && latest?.key === key ? latest.tasks.map(task => ({ ...task, live: false })) : [],
          error: 'Could not refresh Agent threads. Check access or try again.',
        };
        if (denied) cache.delete(key);
        else if (cache.has(key)) cache.set(key, next);
        publish(next);
      }
      if (!cancelled) timer = setTimeout(() => { void refresh(); }, 3000);
    };
    window.addEventListener(CLOUD_SESSION_CHANGED_EVENT, reset);
    void refresh();
    return () => {
      stop();
      window.removeEventListener(CLOUD_SESSION_CHANGED_EVENT, reset);
    };
  }, [parentSessionId, revision]);
  const key = parentSessionId ? taskSnapshotKey(parentSessionId) : null;
  const cached = key && typeof window !== 'undefined' ? taskSnapshots.get(window)?.get(key) : undefined;
  const visible = snapshot?.key === key ? snapshot : cached;
  return visible ? { ...visible, loading: false } : { tasks: [], error: null, loading: Boolean(parentSessionId) };
}
