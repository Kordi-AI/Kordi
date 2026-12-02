import { useCallback, useEffect, useMemo, useState } from 'react';
import { defaultCloudAuthClient } from '@/features/cloud/authClient';
import { cachedSessionSnapshot, loadSession } from '@/features/cloud/session';

import { useCloudAuthCapabilities } from '@/features/cloud/cloudAuthCapabilities';

export interface PrivateRequest {
  id: string;
  sourceIds: string[];
  organizer: boolean;
  ownerName: string;
  recipientName: string;
  groupTitle: string;
  duration: number;
  expiresAt: string;
  stage:
    | 'request'
    | 'review'
    | 'waiting'
    | 'ready'
    | 'sent'
    | 'declined'
    | 'stopped'
    | 'expired';
  candidates: string[];
  chosen: string | null;
  history: { description: string; at: string }[];
}

async function request<T>(
  accountId: string,
  path: string,
  body?: object,
): Promise<T> {
  const session = await loadSession();
  if (!session || session.accountId !== accountId)
    throw new Error('Your account changed.');
  const result = await defaultCloudAuthClient().request<T>(
    path,
    {
      method: body ? 'POST' : 'GET',
      headers: {
        authorization: `Bearer ${session.token}`,
        'content-type': 'application/json',
      },
      ...(body ? { body: JSON.stringify(body) } : {}),
    },
    'Could not load this private request.',
  );
  if (!result || cachedSessionSnapshot()?.accountId !== accountId)
    throw new Error('Request is unavailable.');
  return result;
}
export function changeRequest(accountId: string, id: string, body: object) {
  return request<{ preferences?: string[] }>(
    accountId,
    `/v1/cloud/private-scheduling/${encodeURIComponent(id)}`,
    body,
  );
}
const empty = new Map<string, PrivateRequest>();
export function usePrivateScheduling(sessionId: string, group: boolean) {
  const client = useMemo(() => defaultCloudAuthClient(), []);
  const capabilities = useCloudAuthCapabilities(group ? client : null);
  const accountId =
    group && capabilities?.privateSchedulingVersion
      ? cachedSessionSnapshot()?.accountId
      : undefined;
  const scope = JSON.stringify([accountId, sessionId]);
  const [generation, setGeneration] = useState(0);
  const refresh = useCallback(() => setGeneration((n) => n + 1), []);
  const [data, setData] = useState({ scope: '', items: empty });
  useEffect(() => {
    if (!accountId || !sessionId) return;
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    async function read() {
      try {
        const rows = await request<PrivateRequest[]>(
          accountId!,
          `/v1/cloud/private-scheduling?sessionId=${encodeURIComponent(sessionId)}`,
        );
        if (!active) return;
        const items = new Map<string, PrivateRequest>();
        for (const row of rows)
          for (const id of row.sourceIds) items.set(id, row);
        setData({ scope, items });
      } catch {
        if (active) setData({ scope, items: empty });
      } finally {
        if (active) timer = setTimeout(read, document.hidden ? 30000 : 5000);
      }
    }
    void read();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [accountId, group, sessionId, scope, generation]);
  return {
    accountId,
    requests: data.scope === scope ? data.items : empty,
    refresh,
  };
}
