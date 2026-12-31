// The 18.x worker still serves Gemini CLI and Google Antigravity accounts, so
// its own catalog stays pinned. For the providers whose models Kordi curates
// (OpenAI, ChatGPT and Anthropic), every text model the newer catalog has and
// the pinned one lacks is taken from the newer catalog, including the Codex
// endpoint and API. Bumping the newer catalog alone surfaces a new model.
import { getBundledModels as getCurrentModels } from '@kordi/codex-catalog';
import { buildModel } from '@oh-my-pi/pi-catalog/build';
import { getBundledModel, getBundledModels } from '@oh-my-pi/pi-catalog';

/** Providers whose newer descriptors are merged in; the curated overlay names the same three. */
export const NEWER_DESCRIPTOR_PROVIDERS = ['anthropic', 'openai', 'openai-codex'] as const;

type CurrentModel = ReturnType<typeof getCurrentModels>[number];

// Rebuild the newer descriptors with the installed transport's policy schema.
function rebuilt(source: CurrentModel) {
  const model = buildModel({
    id: source.id, name: source.name, api: source.api, provider: source.provider, baseUrl: source.baseUrl,
    input: source.input, reasoning: source.reasoning,
    contextWindow: source.contextWindow, maxContextWindow: source.maxContextWindow,
    maxTokens: source.maxTokens, cost: source.cost, omitMaxOutputTokens: source.omitMaxOutputTokens,
    preferWebsockets: source.preferWebsockets, useResponsesLite: source.useResponsesLite,
  });
  // The 18.x rules infer optional thinking for newer Claude IDs. Keep the
  // newer catalog's mandatory effort and default on the legacy transport.
  if (source.provider === 'anthropic' && source.thinking?.requiresEffort) {
    return {
      ...model,
      thinking: source.thinking,
      compat: { ...model.compat, supportsBetweenToolsThinking: false },
    };
  }
  return model;
}

const additions = new Map(NEWER_DESCRIPTOR_PROVIDERS.map((provider) => {
  const pinned = new Set(getBundledModels(provider).map((model) => model.id));
  const newer = getCurrentModels(provider)
    .filter((model) => (!model.kind || model.kind === 'text') && !pinned.has(model.id))
    .map(rebuilt);
  return [provider as string, newer];
}));

export function providerModels(provider: string) {
  return [...getBundledModels(provider), ...(additions.get(provider) ?? [])];
}

export function providerModel(provider: string, id: string) {
  return getBundledModel(provider, id) ?? additions.get(provider)?.find((model) => model.id === id);
}
