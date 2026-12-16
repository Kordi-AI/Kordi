import { expect, test } from 'bun:test';
import { listAccountModels } from './account-models';
import { createWorkerFetch, validateHostedApiKey } from './live-server';
import { ompLoginRegistry } from './login-sessions';
import { manager } from './login-test-fixtures';

// The listing keeps what the account can use now. Discovery requests land on a
// stub fetch; nothing reaches the network.

const chatGpt = { provider: 'openai-codex', authChoice: 'profile:work', payload: { apiMode: 'openai-codex-oauth', accessToken: 'synthetic', accountId: 'account-1' } };

function codexReply(models: unknown[]) {
  return async () => Response.json({ models });
}

const levels = (...efforts: string[]) => efforts.map((effort) => ({ effort }));

test('a ChatGPT listing keeps visible models, including one no catalog names, and drops hidden ones', async () => {
  const listing = await listAccountModels(chatGpt, {
    fetch: codexReply([
      { slug: 'gpt-9.9-sol', display_name: 'GPT-9.9-Sol', visibility: 'list', priority: 1, context_window: 272000, default_reasoning_level: 'medium', supported_reasoning_levels: levels('low', 'medium', 'high', 'ultra') },
      { slug: 'gpt-6.2-sol', display_name: 'GPT-6.2-Sol', visibility: 'list', priority: 2, context_window: 500000, default_reasoning_level: 'low', supported_reasoning_levels: levels('low', 'medium', 'high') },
      { slug: 'gpt-5.6-terra', display_name: 'GPT-5.6-Terra', visibility: 'hide', priority: 3 },
    ]) as typeof fetch,
  });
  expect(listing.complete).toBe(true);
  const ids = listing.models.map((model) => model.id);
  expect(ids).toContain('gpt-9.9-sol');
  expect(ids).toContain('gpt-6.2-sol');
  expect(ids).not.toContain('gpt-5.6-terra');
});

test('a refused ChatGPT credential is a provider rejection, not an empty account', async () => {
  await expect(listAccountModels(chatGpt, { fetch: (async () => new Response('', { status: 401 })) as unknown as typeof fetch }))
    .rejects.toThrow('provider_rejected');
});

test('an unreachable listing fails instead of reporting an empty account', async () => {
  await expect(listAccountModels(chatGpt, { fetch: (async () => { throw new Error('offline'); }) as unknown as typeof fetch }))
    .rejects.toThrow('listing_failed');
});

test('a provider without a listing endpoint reports an incomplete listing', async () => {
  const listing = await listAccountModels({ provider: 'custom', authChoice: 'cloud-api-key:test', payload: { apiKey: 'synthetic' } });
  expect(listing).toEqual({ complete: false, models: [] });
});

test('the models route requires the worker bearer and a material body', async () => {
  const worker = createWorkerFetch('synthetic-token', manager(ompLoginRegistry(validateHostedApiKey)));
  const unauthenticated = await worker(new Request('http://worker/models', { method: 'POST', body: JSON.stringify({ material: chatGpt }) }));
  expect(unauthenticated.status).toBe(401);
  const invalid = await worker(new Request('http://worker/models', {
    method: 'POST', headers: { authorization: 'Bearer synthetic-token' }, body: JSON.stringify({ material: { provider: 'openai-codex' } }),
  }));
  expect([invalid.status, await invalid.json()]).toEqual([400, { error: 'invalid_request' }]);
  expect((await worker(new Request('http://worker/catalog'))).status).toBe(404);
});

const keyAccount = (provider: string) => ({ provider, authChoice: 'cloud-api-key:a', payload: { apiKey: 'synthetic' } });
const stub = (reply: unknown, status = 200) => (async () => Response.json(reply, { status })) as unknown as typeof fetch;

test('discovery preserves new text IDs for OpenAI keys, Claude and Gemini', async () => {
  for (const [provider, id] of [['openai', 'gpt-9.9-sol'], ['anthropic', 'claude-opus-9-9'], ['google-gemini', 'gemini-99-pro']]) {
    const reply = provider === 'google-gemini'
      ? { models: [{ name: 'models/' + id, supportedGenerationMethods: ['generateContent'] }] }
      : { data: [{ id, type: 'model' }] };
    const listing = await listAccountModels(keyAccount(provider), { fetch: stub(reply) });
    expect(listing.complete).toBe(true);
    expect(listing.models.map((model) => model.id)).toEqual([id]);
  }
});

test('empty, malformed, rejected and throttled reads never hide every account model', async () => {
  for (const account of [chatGpt, ...['openai', 'anthropic', 'google-gemini'].map(keyAccount)]) {
    for (const status of [401, 403, 429, 503]) {
      const rejection = account === chatGpt && [401, 403].includes(status);
      await expect(listAccountModels(account, { fetch: stub({}, status) }))
        .rejects.toThrow(rejection ? 'provider_rejected' : 'listing_failed');
    }
    for (const reply of [{}, { models: [], data: [] }]) {
      await expect(listAccountModels(account, { fetch: stub(reply) })).rejects.toThrow('listing_failed');
    }
  }
});

test('an expired account is not probed and a stalled provider cannot block discovery', async () => {
  let calls = 0;
  const stalled = (() => { calls++; return new Promise(() => {}); }) as unknown as typeof fetch;
  const expired = { ...chatGpt, payload: { ...chatGpt.payload, expiresAtMs: 1 } };
  await expect(listAccountModels(expired, { fetch: stalled, timeoutMs: 25 })).rejects.toThrow('credential_expired');
  expect(calls).toBe(0);
  await expect(listAccountModels(chatGpt, { fetch: stalled, timeoutMs: 25 })).rejects.toThrow('listing_failed');
  expect(calls).toBe(1);
});
