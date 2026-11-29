// The 18.x worker still serves Gemini CLI and Google Antigravity accounts.
// Its ChatGPT snapshot predates these IDs. Read their subscription-specific
// descriptors from the newer catalog, including the Codex endpoint and API.
import { getBundledModel as getCurrentModel } from '@kordi/codex-catalog';
import { buildModel } from '@oh-my-pi/pi-catalog/build';
import { getBundledModel, getBundledModels } from '@oh-my-pi/pi-catalog';

// Rebuild the three descriptors with the installed transport's policy schema.
const codexAdditions = ['gpt-6.2-sol', 'gpt-6.2-astra', 'gpt-6.1-terra'].map((id) => {
  const source = getCurrentModel<'openai-codex-responses'>('openai-codex', id);
  return buildModel({
    id, name: source.name, api: source.api, provider: source.provider, baseUrl: source.baseUrl,
    input: source.input, reasoning: source.reasoning,
    contextWindow: source.contextWindow, maxContextWindow: source.maxContextWindow,
    maxTokens: source.maxTokens, cost: source.cost, omitMaxOutputTokens: source.omitMaxOutputTokens,
    preferWebsockets: source.preferWebsockets, useResponsesLite: source.useResponsesLite,
  });
});

export function providerModels(provider: string) {
  const models = getBundledModels(provider);
  if (provider !== 'openai-codex') return models;
  return [...models, ...codexAdditions.filter((extra) => !models.some((model) => model.id === extra.id))];
}

export function providerModel(provider: string, id: string) {
  return getBundledModel(provider, id)
    ?? (provider === 'openai-codex' ? codexAdditions.find((model) => model.id === id) : undefined);
}
