import assert from 'node:assert/strict';
import { test } from 'node:test';

import { hostedModelOptions, hostedProviderOptions, hostedRouteAccounts, hostedRouteForChoice } from '../src/features/chat/hostedComposerOptions';
import { resolveComposerRoutePick } from '../src/kordi-app/components/composerModelSelection';
import { accountUsageText } from '../src/features/cloud/accountUsageText';
import { parseHostedAccountModels } from '../src/features/cloud/hostedAccountModels';
import { hostedAccountsFromSnapshots } from '../src/features/cloud/hostedAccounts';
import { catalogChoice } from '../src/features/cloud/modelCatalogChoices';
import { readServedModelCatalog, writeServedModelCatalog } from '../src/features/cloud/servedModelCatalogCache';
import { loadPinnedOmpCatalog, refreshOmpCatalog } from '../src/kordi-app/auth/ompCatalog';
import type { CloudProviderAuthSnapshot } from '../src/features/cloud/cloudAgentRuntimeTypes';

// Invariants of the client side of the model catalog: which saved catalog a
// launch may start from, how an account's server rows are read and shown, and
// that the usage line never shows a number the provider did not report.

const { providers: catalog } = await loadPinnedOmpCatalog();
const chatGpt = catalogChoice('openai-codex')!;

function memoryStorage(): Storage {
  const values = new Map<string, string>();
  return {
    get length() { return values.size; },
    clear: () => values.clear(),
    getItem: (key) => values.get(key) ?? null,
    key: (index) => [...values.keys()][index] ?? null,
    removeItem: (key) => { values.delete(key); },
    setItem: (key, value) => { values.set(key, value); },
  };
}

const servedCatalog = (schema: number) => ({ schema, version: `v${schema}`, providers: [{ id: 'openai', models: ['gpt-6.2-sol'] }] });

test('only a readable served catalog is kept and read back', () => {
  const store = memoryStorage();
  writeServedModelCatalog(servedCatalog(3), store);
  assert.equal(readServedModelCatalog(store), null, 'a newer schema is never saved');
  store.setItem('kordi.modelCatalog.served', '{');
  assert.equal(readServedModelCatalog(store), null, 'a corrupt copy falls back to the bundled catalog');
  store.setItem('kordi.modelCatalog.served', JSON.stringify(servedCatalog(3)));
  assert.equal(readServedModelCatalog(store), null, 'a newer schema saved by a later app is ignored');
  writeServedModelCatalog(servedCatalog(2), store);
  assert.equal(readServedModelCatalog(store)?.version, 'v2');
});

const snapshot = (snapshotId: string): CloudProviderAuthSnapshot => ({
  snapshotId, provider: 'openai-codex', authChoice: `cloud-login:${snapshotId}`, label: 'Work', modelHint: null, createdAt: '2026-01-01T00:00:00Z', revokedAt: null,
});

const serverRows = (unlisted: string) => parseHostedAccountModels({
  catalogVersion: 'v', provider: 'openai-codex', defaultModel: chatGpt.defaultModel,
  models: [
    ...chatGpt.order.filter((id) => id !== unlisted).map((id) => ({ id, efforts: ['low', 'max'], new: false })),
    { id: 'gpt-9.9-sol', efforts: ['low', 'medium'], new: true },
  ],
  unavailable: [unlisted],
  listing: { state: 'fresh', fetchedAt: null },
  usage: { state: 'fresh', fetchedAt: null, kind: 'windows', windows: [{ label: 'Weekly', usedPercent: 59, resetsAt: null }] },
});

test('an account with server rows offers them as merged, and one without falls back to the catalog', () => {
  const unlisted = chatGpt.order.at(-1)!;
  const [listedAccount, offlineAccount] = hostedRouteAccounts([
    { ...hostedAccountsFromSnapshots([snapshot('listed')])[0]!, listing: serverRows(unlisted) },
    hostedAccountsFromSnapshots([snapshot('offline')])[0]!,
  ], catalog);
  assert.ok(listedAccount && offlineAccount);
  assert.deepEqual(listedAccount.models, [...chatGpt.order.filter((id) => id !== unlisted), 'gpt-9.9-sol']);
  assert.deepEqual(offlineAccount.models, [...chatGpt.models]);

  const options = hostedModelOptions([listedAccount], catalog);
  const newOption = options.find((option) => option.value === 'openai-codex/gpt-9.9-sol');
  assert.equal(newOption?.isNew, true);
  assert.deepEqual(newOption?.thinkingLevels, ['low', 'medium']);
  assert.equal(options.find((option) => option.providerDefault)?.value, `openai-codex/${chatGpt.defaultModel}`, 'a new model is never the default');

  const [provider] = hostedProviderOptions([listedAccount], null);
  assert.deepEqual(provider?.unavailableModels, [unlisted]);
  assert.equal(provider?.usage, 'Weekly 41% left');
});

test('a reply that is not an account listing is not read', () => {
  assert.equal(parseHostedAccountModels({ models: [] }), null);
  assert.equal(parseHostedAccountModels({ catalogVersion: 'v', models: [{ efforts: [] }] }), null);
  const implausible = parseHostedAccountModels({ catalogVersion: 'v', models: [], usage: { kind: 'windows', windows: [{ label: 'Weekly', usedPercent: 140 }] } });
  assert.equal(implausible?.usage.kind, 'none');
});

test('the usage line shows only what the provider reported', () => {
  const now = Date.UTC(2026, 11, 14, 18, 0);
  const reading = { state: 'fresh' as const, fetchedAt: new Date(now).toISOString() };
  assert.equal(accountUsageText({ kind: 'usage_based', ...reading }, now), 'Usage-based');
  assert.equal(accountUsageText({ kind: 'none', ...reading }, now), null);
  assert.equal(accountUsageText({ kind: 'windows', windows: [
    { label: '5-hour', usedPercent: 28, resetsAt: now + 3_600_000 },
    { label: 'Weekly', usedPercent: 59.4, resetsAt: null },
  ], ...reading }, now, 'en-US'), '5-hour 72% left · Weekly 41% left');
  const reached = accountUsageText({ kind: 'windows', windows: [{ label: 'Weekly', usedPercent: 100, resetsAt: now + 3_600_000 }], ...reading }, now, 'en-US');
  assert.match(reached ?? '', /^Weekly limit reached · resets /);
  assert.equal(accountUsageText({ kind: 'windows', windows: [{ label: '5-hour', usedPercent: 90, resetsAt: now - 1 }], ...reading }, now), null,
    'a window whose reset has passed shows nothing');
  const stale = accountUsageText({ kind: 'windows', windows: [{ label: 'Weekly', usedPercent: 10, resetsAt: null }],
    state: 'stale', fetchedAt: new Date(now - 2 * 3_600_000).toISOString() }, now, 'en-US');
  assert.match(stale ?? '', /^Weekly 90% left · as of /);
});

test('an offline or malformed refresh never replaces the current catalog or its valid cache', async () => {
  const store = memoryStorage();
  const current = await loadPinnedOmpCatalog();
  writeServedModelCatalog(servedCatalog(2), store);
  for (const providers of [[], [{ id: 'google', models: [' '] }], [...servedCatalog(2).providers, { id: '', models: [] }]]) {
    const bad = { schema: 2, version: 'broken', providers };
    writeServedModelCatalog(bad, store);
    assert.deepEqual(readServedModelCatalog(store), servedCatalog(2));
    assert.equal(await refreshOmpCatalog(current, async () => bad), current);
  }
  assert.equal(await refreshOmpCatalog(current, async () => { throw new Error('offline'); }), current);
});

test('a Google model hint cannot restore a model omitted by this account or override its default', () => {
  const [account] = hostedAccountsFromSnapshots([{ ...snapshot('google'), provider: 'google', modelHint: 'gemini-old' }]);
  const listing = parseHostedAccountModels({ catalogVersion: 'v', defaultModel: 'gemini-b',
    models: [{ id: 'gemini-a' }, { id: 'gemini-b' }], unavailable: ['gemini-old'] });
  const [route] = hostedRouteAccounts([{ ...account, listing }], catalog);
  assert.deepEqual(route.models, ['gemini-a', 'gemini-b']);
  assert.equal(hostedRouteForChoice(route, { model: 'google/gemini-old' })?.model, 'google/gemini-b');
});

test('an account offering only a new model requires explicit selection', () => {
  const [account] = hostedAccountsFromSnapshots([snapshot('only-new')]);
  const listing = parseHostedAccountModels({ catalogVersion: 'v', defaultModel: null, models: [{ id: 'gpt-9.9-sol', new: true }] });
  const [route] = hostedRouteAccounts([{ ...account, listing }], catalog);
  assert.equal(hostedRouteForChoice(route), null);
  assert.ok(!hostedModelOptions([route], catalog)[0]?.providerDefault);
  const model = 'openai-codex/gpt-9.9-sol';
  assert.equal(hostedRouteForChoice(route, { model })?.model, model);
});

test('switching between two accounts of one provider cannot carry a model only the first account lists', () => {
  const snapshots = hostedAccountsFromSnapshots([snapshot('a'), snapshot('b')]);
  const accounts = hostedRouteAccounts(snapshots.map((account, index) => ({
    ...account, listing: serverRows(chatGpt.order[index]!),
  })), catalog);
  const providerOptions = hostedProviderOptions(accounts, snapshots[0].authChoice);
  const modelOptions = hostedModelOptions(accounts, catalog);
  const selection = { model: `openai-codex/${chatGpt.order[1]}`, thinking: 'default',
    authProvider: 'openai-codex', authChoice: snapshots[0].authChoice };
  const route = resolveComposerRoutePick({ selection, providerOptions, modelOptions,
    pick: { type: 'provider', option: providerOptions[1] } });
  assert.equal(route?.providerOption?.value, providerOptions[1].value);
  assert.equal(route?.model, `openai-codex/${chatGpt.order[0]}`);
});
