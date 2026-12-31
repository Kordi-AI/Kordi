import assert from 'node:assert/strict';
import { test } from 'node:test';

import { hostedModelOptions, hostedRouteAccounts, hostedRouteForChoice } from '../src/features/chat/hostedComposerOptions';
import { preferredModelValueForProviderFromOptions } from '../src/features/chat/useComposerViewModel';
import { catalogChoice, resetModelCatalogChoicesForTests } from '../src/features/cloud/modelCatalogChoices';
import { hostedAccountsFromSnapshots } from '../src/features/cloud/hostedAccounts';
import { catalogModelThinkingLevels } from '../src/features/cloud/modelThinkingLevels';
import { offeredModelOrder, withOfferedModelOptions } from '../src/features/cloud/providerModels';
import { loadPinnedOmpCatalog, refreshOmpCatalog } from '../src/kordi-app/auth/ompCatalog';
import { modelDisplayName } from '../src/lib/modelDisplayName';
import type { CloudProviderAuthSnapshot } from '../src/features/cloud/cloudAgentRuntimeTypes';

const catalog = (await loadPinnedOmpCatalog()).providers;
const claude = catalogChoice('anthropic')!;
const claudeSet = [...claude.models];

function hostedSnapshot(provider: string, authChoice: string, modelHint: string | null): CloudProviderAuthSnapshot {
  return {
    snapshotId: `snap_${provider}`, provider, authChoice, label: provider,
    modelHint, createdAt: '2026-01-01T00:00:00Z', revokedAt: null,
  };
}

const hostedAccount = (provider: string, authChoice: string, modelHint: string | null) => {
  const [account] = hostedRouteAccounts(hostedAccountsFromSnapshots([hostedSnapshot(provider, authChoice, modelHint)]), catalog);
  assert.ok(account);
  return account;
};
const claudeAccount = (modelHint: string | null) => hostedAccount('anthropic', 'cloud-api-key:claude', modelHint);

/** This Mac's model options as the composer labels them, with display names. */
const localOptions = (modelIds: string[]) => modelIds.map((modelId) => {
  const value = `anthropic/${modelId}`;
  return { value, label: modelDisplayName(value, modelId), provider: 'anthropic' };
});

test('the curated Claude set and default are the model catalog\'s own', () => {
  const anthropic = catalog.find((entry) => entry.id === 'anthropic');
  assert.ok(anthropic?.order);
  assert.deepEqual([...claude.models], anthropic.models);
  assert.equal(claude.defaultModel, anthropic.defaultModel);
  for (const model of claude.models) assert.ok(catalogModelThinkingLevels(catalog, 'anthropic', model)?.length, model);
});

test('Claude 5.6 offers adaptive efforts and keeps saved 5.5 routes selectable', () => {
  assert.deepEqual(claudeSet, [
    'claude-sonnet-5-5', 'claude-sonnet-5-6', 'claude-opus-5-6', 'claude-opus-5-5', 'claude-fable-5-2', 'claude-haiku-5-5',
  ]);
  for (const line of ['sonnet', 'opus']) {
    const id = `claude-${line}-5-6`;
    assert.deepEqual(catalogModelThinkingLevels(catalog, 'anthropic', id), ['low', 'medium', 'high', 'xhigh', 'max']);
    for (const stored of [id, `claude-${line}-5-5`]) {
      assert.equal(hostedRouteForChoice(claudeAccount(stored), { catalog })?.model, `anthropic/${stored}`);
    }
  }
});

test('a served catalog replaces the curated order and default; a newer schema is ignored', async () => {
  try {
    const served = await refreshOmpCatalog({ version: null, providers: catalog }, () => Promise.resolve({
      schema: 2, version: 'served',
      providers: [{ id: 'anthropic', models: ['claude-opus-5-5', 'claude-sonnet-5-5'], order: ['claude-opus-5-5', 'claude-sonnet-5-5'], defaultModel: 'claude-opus-5-5' }],
    }));
    assert.deepEqual(served.providers[0]?.models, ['claude-opus-5-5', 'claude-sonnet-5-5']);
    assert.equal(catalogChoice('anthropic')?.defaultModel, 'claude-opus-5-5');
    const newer = await refreshOmpCatalog(served, () => Promise.resolve({ schema: 3, version: 'next', providers: [{ id: 'anthropic', models: ['claude-next'] }] }));
    assert.equal(newer, served);
  } finally {
    resetModelCatalogChoicesForTests();
  }
});

test('a server from before the model catalog keeps the bundled curated set and default', async () => {
  const legacy = await refreshOmpCatalog({ version: null, providers: catalog }, () => Promise.resolve({
    providers: [{ id: 'anthropic', models: ['claude-opus-4-8', 'claude-mythos-5', ...claudeSet], defaultModel: 'claude-opus-4-8' }],
  }));
  assert.deepEqual(legacy.providers[0]?.models, claudeSet);
  assert.equal(legacy.providers[0]?.defaultModel, claude.defaultModel);
});

test('Claude through other providers keeps those providers\' lists and defaults', () => {
  for (const id of ['amazon-bedrock', 'google-vertex', 'openrouter', 'github-copilot']) {
    assert.ok(catalog.find((item) => item.id === id), id);
    assert.equal(offeredModelOrder(id), null, id);
  }
});

test('a hosted Claude account whose stored model Kordi no longer offers opens on the default and lists only the curated set', () => {
  for (const stored of ['claude-opus-4-8', 'claude-sonnet-5', 'claude-mythos-5-2']) {
    const account = claudeAccount(stored);
    assert.equal(account.model, null, stored);
    assert.deepEqual(account.models, claudeSet, stored);
    assert.equal(hostedRouteForChoice(account, { catalog })?.model, `anthropic/${claude.defaultModel}`, stored);
  }
  const kept = claudeAccount('claude-opus-5-5');
  assert.equal(hostedRouteForChoice(kept, { catalog })?.model, 'anthropic/claude-opus-5-5', 'a stored model in the set keeps priority');
  assert.equal(hostedRouteForChoice(kept, { model: 'anthropic/claude-opus-4-8', catalog })?.model, 'anthropic/claude-opus-5-5', 'an older model is not served');
});

test('a fresh hosted Claude account opens on the curated default and leaves its effort to the runtime', () => {
  const fresh = claudeAccount(null);
  const options = hostedModelOptions([fresh], catalog);
  assert.deepEqual(options.map((option) => option.value), claudeSet.map((model) => `anthropic/${model}`));
  assert.deepEqual(options.filter((option) => option.providerDefault).map((option) => option.value), [`anthropic/${claude.defaultModel}`]);
  assert.deepEqual(hostedRouteForChoice(fresh, { catalog }), {
    model: `anthropic/${claude.defaultModel}`, authProvider: 'anthropic', authChoice: 'cloud-api-key:claude', thinking: null,
  });
  for (const thinking of ['off', 'default', 'minimal', 'medium', 'xhigh']) {
    assert.equal(hostedRouteForChoice(fresh, { thinking, catalog })?.thinking, thinking, `${thinking} passes through`);
  }
});

test('choosing a hosted account never rewrites the effort, for any provider', () => {
  const cases = [
    { account: hostedAccount('openai-codex', 'cloud-login:chatgpt', 'gpt-6.1-sol'), model: 'openai-codex/gpt-6.1-sol' },
    { account: claudeAccount('claude-opus-5-5'), model: 'anthropic/claude-opus-5-5' },
    { account: hostedAccount('google', 'cloud-api-key:gemini', 'gemini-3.1-pro-preview'), model: 'google/gemini-3.1-pro-preview' },
  ];
  for (const { account, model } of cases) {
    for (const thinking of ['default', 'off', 'minimal', null]) {
      const route = hostedRouteForChoice(account, { thinking, catalog });
      assert.equal(route?.model, model, model);
      assert.equal(route?.thinking, thinking, `${model} keeps ${String(thinking)}`);
      assert.equal(hostedRouteForChoice(account, { model, thinking, catalog })?.thinking, thinking, `${model} chosen by model keeps ${String(thinking)}`);
    }
  }
});

test("this Mac's Claude models are limited to the curated set, and a model Kordi no longer offers is never preferred", () => {
  const local = ['claude-fable-5-1', 'claude-opus-4-8', ...claudeSet.slice(1), 'claude-sonnet-5', claude.defaultModel];
  const listed = withOfferedModelOptions(localOptions(local));
  assert.deepEqual(listed.map((option) => option.value), claudeSet.map((model) => `anthropic/${model}`));
  assert.equal(preferredModelValueForProviderFromOptions('anthropic', listed, []), `anthropic/${claude.defaultModel}`);
  assert.equal(
    preferredModelValueForProviderFromOptions('anthropic', listed, [], { provider: 'anthropic', model: 'claude-opus-4-8' }),
    `anthropic/${claude.defaultModel}`,
    'a saved default Kordi no longer offers gives way to the curated default',
  );
  const other = claudeSet.find((model) => model !== claude.defaultModel)!;
  assert.equal(
    preferredModelValueForProviderFromOptions('anthropic', listed, [], { provider: 'anthropic', model: other }),
    `anthropic/${other}`,
    "this Mac's saved default model in the set wins",
  );
});
