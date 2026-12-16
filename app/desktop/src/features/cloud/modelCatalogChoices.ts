import curated from '../../../../../shared/model-catalog/curated.json';

// Kordi's curated choice for the providers whose models it curates (OpenAI,
// ChatGPT and Anthropic): the offered models in picker order and the default.
// It starts from the overlay the model catalog is built from, so the first
// render already has it, and then follows whichever catalog copy is current
// (served, cached or bundled), which may add newer models of a known line or
// change the order without an app release. A newer copy arrives with the
// hosted accounts' catalog update, which re-renders the pickers. Every other
// provider offers its whole list.

export type CatalogChoice = {
  /** Offered models in picker order: the curated ones, then newer ones of a known line. */
  models: readonly string[];
  /** Kordi's curated order; an offered model outside it is new. */
  order: readonly string[];
  defaultModel: string;
};

type ChoiceSource = { id: string; models: readonly string[]; order?: readonly string[] | null; defaultModel?: string | null };

function fromOverlay(): Map<string, CatalogChoice> {
  return new Map(Object.entries(curated.providers).map(([id, provider]) => [
    id, { models: [...provider.order], order: [...provider.order], defaultModel: provider.defaultModel },
  ]));
}

let choices = fromOverlay();

// Local aliases for a curated catalog provider.
const providerAliases: Record<string, string> = { codex: 'openai-codex', 'openai-codex-device': 'openai-codex' };

function choiceId(providerId: string) {
  const id = providerId.trim().toLowerCase();
  return providerAliases[id] ?? id;
}

/** Kordi's choice for a provider, or null when every model it lists is offered. */
export function catalogChoice(providerId: string): CatalogChoice | null {
  return choices.get(choiceId(providerId)) ?? null;
}

/** Follows a loaded catalog; entries without a curated order leave the choices as they are. */
export function setModelCatalogChoices(entries: readonly ChoiceSource[]) {
  const next = new Map(choices);
  for (const entry of entries) {
    if (!entry.order?.length || entry.models.length === 0) continue;
    const defaultModel = entry.defaultModel && entry.models.includes(entry.defaultModel) ? entry.defaultModel : entry.models[0];
    next.set(entry.id, { models: [...entry.models], order: [...entry.order], defaultModel });
  }
  choices = next;
}

export function resetModelCatalogChoicesForTests() {
  choices = fromOverlay();
}
