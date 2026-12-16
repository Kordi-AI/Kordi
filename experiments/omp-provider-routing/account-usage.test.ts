import { expect, test } from 'bun:test';
import { readAccountUsage } from './account-usage';

// Usage shown on an account row comes only from what the provider reported.
// Requests land on a stub fetch; nothing reaches the network.

const chatGpt = { provider: 'openai-codex', authChoice: 'profile:work', payload: { apiMode: 'openai-codex-oauth', accessToken: 'synthetic', accountId: 'account-1' } };

function stub(usage: unknown) {
  return (async (input: string | URL | Request) => {
    const url = String(input instanceof Request ? input.url : input);
    return url.endsWith('/wham/usage') ? Response.json(usage) : new Response('', { status: 404 });
  }) as typeof fetch;
}

test('ChatGPT usage keeps the account-wide windows it reported, shortest first', async () => {
  const resetAt = Math.floor(Date.now() / 1000) + 3600;
  const usage = await readAccountUsage(chatGpt, {
    fetch: stub({
      rate_limit: {
        primary_window: { used_percent: 28, limit_window_seconds: 5 * 3600, reset_at: resetAt },
        secondary_window: { used_percent: 59, limit_window_seconds: 7 * 24 * 3600, reset_at: resetAt + 86_400 },
      },
      additional_rate_limits: [{ limit_name: 'GPT-9 Sol', rate_limit: { primary_window: { used_percent: 90, limit_window_seconds: 5 * 3600 } } }],
    }),
  });
  expect(usage).toEqual({
    kind: 'windows',
    windows: [
      { label: '5-hour', usedPercent: 28, resetsAt: resetAt * 1000 },
      { label: 'Weekly', usedPercent: 59, resetsAt: (resetAt + 86_400) * 1000 },
    ],
  });
});

test('an API key has no quota and is never probed', async () => {
  let requests = 0;
  const usage = await readAccountUsage({ provider: 'openai', authChoice: 'cloud-api-key:a', payload: { apiKey: 'synthetic' } }, {
    fetch: (async () => { requests += 1; return new Response('{}'); }) as unknown as typeof fetch,
  });
  expect(usage).toEqual({ kind: 'usage_based' });
  expect(requests).toBe(0);
});

test('an unreadable usage endpoint fails instead of reporting a number', async () => {
  await expect(readAccountUsage(chatGpt, { fetch: (async () => { throw new Error('offline'); }) as unknown as typeof fetch }))
    .rejects.toThrow('usage_failed');
});

test('an expired subscription never reports invented quota, and API keys require no reading', async () => {
  let calls = 0;
  const fetch = (async () => { calls++; return Response.json({}); }) as unknown as typeof globalThis.fetch;
  const expired = { ...chatGpt, payload: { ...chatGpt.payload, expiresAtMs: 1 } };
  await expect(readAccountUsage(expired, { fetch })).rejects.toThrow('usage_failed');
  for (const provider of ['openai', 'anthropic', 'google-gemini']) {
    const account = { provider, authChoice: 'cloud-api-key:a', payload: { apiKey: 'synthetic' } };
    expect(await readAccountUsage(account, { fetch })).toEqual({ kind: 'usage_based' });
  }
  expect(calls).toBe(0);
});
