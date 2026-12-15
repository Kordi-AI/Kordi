import { expect, test } from 'bun:test';
import { buildCatalogOutput } from './catalog-builder';
import { curatedModelOrder, loadCuratedOverlay, type CuratedOverlay } from './catalog-overlay';

// Invariants of Kordi's overlay on OMP's models: a model OMP adds appears
// without an overlay change, after the curated ones and never as the default;
// older, dated and variant ids stay hidden; a curated id OMP lacks stops the build.

test('a model OMP lists but the overlay does not name is offered after the curated ones with OMP limits', async () => {
  const overlay = await loadCuratedOverlay();
  const withoutAstra: CuratedOverlay = {
    ...overlay,
    providers: {
      ...overlay.providers,
      'openai-codex': {
        ...overlay.providers['openai-codex']!,
        order: overlay.providers['openai-codex']!.order.filter((id) => id !== 'gpt-6.3-astra'),
      },
    },
  };
  const { providers, thinkingProfiles } = await buildCatalogOutput(withoutAstra);
  const codex = providers.find((provider) => provider.id === 'openai-codex')!;
  expect(codex.models.at(-1)).toBe('gpt-6.3-astra');
  expect(codex.order).not.toContain('gpt-6.3-astra');
  expect(codex.defaultModel).toBe('gpt-6.2-sol');
  expect(codex.modelInfo?.['gpt-6.3-astra']).toMatchObject({ name: 'GPT-6.3 Astra', context: 272_000, maxOutput: 128_000 });
  expect(thinkingProfiles[codex.modelThinking['gpt-6.3-astra']!]?.efforts).toEqual(['low', 'medium', 'high', 'xhigh', 'max']);
});

test('family rules admit only a newer model of a curated line', () => {
  const claude = { defaultModel: 'claude-sonnet-5-5', order: ['claude-sonnet-5-5', 'claude-opus-5-5', 'claude-fable-5-2'], families: [
    { match: '^claude-(?<line>opus|sonnet|haiku|fable)-(?<version>\\d+(?:-\\d+)?)$', efforts: ['low', 'high'] },
  ] };
  const listed = ['claude-opus-5', 'claude-fable-5-1', 'claude-haiku-4-5-20251001', 'claude-mythos-5-2', 'claude-opus-5-6',
    'claude-sonnet-6', 'claude-sonnet-5-5', 'claude-opus-5-5', 'claude-fable-5-2'];
  expect(curatedModelOrder('anthropic', claude, listed))
    .toEqual(['claude-sonnet-5-5', 'claude-opus-5-5', 'claude-fable-5-2', 'claude-sonnet-6', 'claude-opus-5-6']);
});

test('an overlay that names a model OMP does not list stops the build', () => {
  const provider = { defaultModel: 'gpt-6.2-sol', order: ['gpt-6.2-sol', 'gpt-6.9-typo'], families: [] };
  expect(() => curatedModelOrder('openai', provider, ['gpt-6.2-sol'])).toThrow('gpt-6.9-typo');
});
