// The 18.x worker still serves Gemini CLI and Google Antigravity accounts.
// Its OpenAI and ChatGPT snapshots predate these IDs. Read their
// account-specific descriptors from the newer catalog, including the Codex endpoint and API.
import { getBundledModel as getCurrentModel } from '@kordi/codex-catalog';
import { buildModel } from '@oh-my-pi/pi-catalog/build';
import { getBundledModel, getBundledModels } from '@oh-my-pi/pi-catalog';

const newerModelIds: Record<string, readonly string[]> = {
  'openai-codex': ['gpt-6.2-sol', 'gpt-6.3-astra', 'gpt-6.2-astra', 'gpt-6.1-terra'],
  openai: ['gpt-6.3-astra'],
};

// Rebuild the newer descriptors with the installed transport's policy schema.
const additions = new Map(Object.entries(newerModelIds).map(([provider, ids]) => [provider, ids.map((id) => {
  const source = getCurrentModel(provider as 'openai-codex', id);
  return buildModel({
    id, name: source.name, api: source.api, provider: source.provider, baseUrl: source.baseUrl,
    input: source.input, reasoning: source.reasoning,
    contextWindow: source.contextWindow, maxContextWindow: source.maxContextWindow,
    maxTokens: source.maxTokens, cost: source.cost, omitMaxOutputTokens: source.omitMaxOutputTokens,
    preferWebsockets: source.preferWebsockets, useResponsesLite: source.useResponsesLite,
  });
})]));

export function providerModels(provider: string) {
  const models = getBundledModels(provider);
  const extras = additions.get(provider) ?? [];
  return [...models, ...extras.filter((extra) => !models.some((model) => model.id === extra.id))];
}

export function providerModel(provider: string, id: string) {
  return getBundledModel(provider, id) ?? additions.get(provider)?.find((model) => model.id === id);
}
