import { createHash } from 'node:crypto';
import path from 'node:path';
import { getSupportedEfforts } from '@oh-my-pi/pi-catalog';
import { curatedModelOrder, loadCuratedOverlay, type CuratedOverlay } from './catalog-overlay';
import { providerModels } from './provider-models';
import { bundledProviderCatalog } from './live-server';
import type { ProviderLoginPolicy } from './login-policy';

/** Limits and inputs of one model on one provider route. */
export type CatalogModelInfo = {
  name: string;
  context: number;
  maxOutput: number;
  input: string[];
};

export type OmpCatalogProvider = {
  id: string;
  name: string;
  defaultModel: string | null;
  /** Base URL a claimed credential for this row is used against, or `null` when OMP has no literal https URL. */
  baseUrl: string | null;
  /** OMP transport `api` kind (such as `openai-completions`), or `null`. */
  api: string | null;
  auth: {
    kind: string;
    name: string;
    acceptsApiKey: boolean;
    instructions: string | null;
    authUrl: string | null;
    placeholder: string | null;
    envVars: string[];
  };
  /** OMP login policy; see login-policy.ts for field meanings. */
  login: ProviderLoginPolicy;
  /** Text-model ids; for a curated provider, only the offered ones in picker order. */
  models: string[];
  /** Thinking profile id (a `thinkingProfiles` key) by model id, for every OMP text model of the provider; models without a controllable effort are absent. */
  modelThinking: Record<string, string>;
  /** Curated providers only: Kordi's order; a listed model outside it is a new model. */
  order?: string[];
  /** Curated providers only: rules that admit a newer model of a known line, with its effort profile. */
  families?: Array<{ match: string; thinking: string }>;
  /** Curated providers only: an account listing hides models it omits, and ids no rule matches are never offered. */
  listing?: { closed: boolean };
  /** Curated providers only: limits and inputs by model id, for this route. */
  modelInfo?: Record<string, CatalogModelInfo>;
};

export type OmpThinkingProfile = {
  /** Supported efforts, least to most intensive. Never empty. */
  efforts: string[];
  defaultLevel?: string;
};

export type OmpCatalogOutput = {
  schema: 2;
  /** Content hash of everything else; the served ETag. */
  version: string;
  generatedBy: 'experiments/omp-provider-routing/export-catalog.ts';
  sources: { '@oh-my-pi/pi-catalog': string; newerDescriptors: string };
  /** Efforts Kordi offers; any other effort a provider lists is not shown. */
  exposeEfforts: string[];
  /** Distinct thinking settings shared by models, ids assigned by first appearance. */
  thinkingProfiles: Record<string, OmpThinkingProfile>;
  providers: OmpCatalogProvider[];
};

const LATIN_SCRIPT_CHAR = /\p{Script=Latin}/u;
const LETTER_CHAR = /\p{L}/u;

/**
 * A "segment" (parenthetical content, or a trailing space-delimited token) counts as
 * non-Latin script when it contains at least one letter and no Latin-script letters —
 * e.g. a segment written only in CJK characters qualifies, with or without a
 * hyphenated ASCII suffix, but "beta" and "Café" do not.
 */
function isNonLatinSegment(text: string): boolean {
  let hasNonLatinLetter = false;
  for (const ch of text) {
    if (LATIN_SCRIPT_CHAR.test(ch)) return false;
    if (LETTER_CHAR.test(ch)) hasNonLatinLetter = true;
  }
  return hasNonLatinLetter;
}

/**
 * Removes parenthetical and trailing segments made of non-Latin script from a display
 * string, e.g. an English name followed by a CJK segment in parentheses keeps
 * only the English name. This keeps the
 * repository's English-only check (scripts/check-english-only-diff.sh) passing on the
 * checked-in catalog snapshot without altering provider ids, models, or auth mechanics.
 */
function stripNonLatinSegments(value: string): string {
  // Drop "(...)" groups (plus any leading whitespace before them) whose content is
  // entirely non-Latin script.
  let result = value.replace(/\s*\(([^()]*)\)/gu, (match, inner: string) =>
    (isNonLatinSegment(inner) ? '' : match));

  // Drop a single trailing non-space run (plus its leading whitespace) that is
  // entirely non-Latin script, e.g. a name ending in a CJK segment with no parentheses.
  result = result.replace(/\s*([^\s()]+)$/u, (match, trailing: string) =>
    (isNonLatinSegment(trailing) ? '' : match));

  return result.trim();
}

/** Sanitizes a required display string, falling back to `fallbackId` if stripping empties it. */
function sanitizeRequiredText(value: string, fallbackId: string): string {
  const stripped = stripNonLatinSegments(value);
  return stripped.length > 0 ? stripped : fallbackId;
}

/** Sanitizes an optional display string; `null` stays `null`, otherwise falls back to `fallbackId`. */
function sanitizeOptionalText(value: string | null, fallbackId: string): string | null {
  if (value === null) return null;
  const stripped = stripNonLatinSegments(value);
  return stripped.length > 0 ? stripped : fallbackId;
}

/**
 * Applies the display-text sanitisation to the login policy. Only `name`, `instructions`,
 * `prompt`, and `placeholder` carry display text; every other field passes through.
 */
function sanitizeLoginPolicy(login: ProviderLoginPolicy, fallbackId: string): ProviderLoginPolicy {
  return {
    kind: login.kind,
    name: sanitizeRequiredText(login.name, fallbackId),
    instructions: sanitizeOptionalText(login.instructions, fallbackId),
    prompt: sanitizeOptionalText(login.prompt, fallbackId),
    placeholder: sanitizeOptionalText(login.placeholder, fallbackId),
    authUrl: login.authUrl,
    validates: login.validates,
    pasteKey: login.pasteKey,
    manualOnly: login.manualOnly,
    callbackPort: login.callbackPort,
    callbackPath: login.callbackPath,
    hook: login.hook,
    apiKeyFormat: login.apiKeyFormat,
    envVars: [...login.envVars],
    storeCredentialsAs: login.storeCredentialsAs,
    acceptsApiKeyMethod: login.acceptsApiKeyMethod,
  };
}

/** Thinking settings for each listed model that has a controllable effort, from the bundled model metadata. */
function modelThinkingFor(providerId: string, models: string[]): Record<string, OmpThinkingProfile> {
  const listed = new Set(models);
  const result: Record<string, OmpThinkingProfile> = {};
  for (const model of providerModels(providerId)) {
    if (!listed.has(model.id)) continue;
    const efforts = getSupportedEfforts(model);
    if (efforts.length === 0) continue;
    const defaultLevel = model.thinking?.defaultLevel;
    result[model.id] = defaultLevel ? { efforts: [...efforts], defaultLevel } : { efforts: [...efforts] };
  }
  return result;
}

/** Limits and inputs of the offered models, from the bundled model metadata. */
function modelInfoFor(providerId: string, models: string[]): Record<string, CatalogModelInfo> {
  const descriptors = new Map(providerModels(providerId).map((model) => [model.id, model]));
  return Object.fromEntries(models.map((id) => {
    const model = descriptors.get(id)!;
    return [id, {
      name: sanitizeRequiredText(model.name, id),
      context: model.contextWindow,
      maxOutput: model.maxTokens,
      input: [...model.input],
    }];
  }));
}

type BuiltRow = Omit<OmpCatalogProvider, 'modelThinking' | 'families'> & {
  thinking: Record<string, OmpThinkingProfile>;
  familyEfforts?: Array<{ match: string; efforts: string[] }>;
};

/**
 * Replaces each provider's per-model and per-family thinking settings with ids
 * into one shared profile table. Ids follow first appearance in provider, then
 * model, then family order, so regeneration is stable.
 */
function withThinkingProfiles(rows: BuiltRow[]) {
  const thinkingProfiles: Record<string, OmpThinkingProfile> = {};
  const idsByKey = new Map<string, string>();
  const intern = (profile: OmpThinkingProfile) => {
    const key = JSON.stringify(profile);
    let id = idsByKey.get(key);
    if (!id) {
      id = `p${idsByKey.size + 1}`;
      idsByKey.set(key, id);
      thinkingProfiles[id] = profile;
    }
    return id;
  };
  const providers: OmpCatalogProvider[] = rows.map(({ thinking, familyEfforts, ...row }) => {
    const modelThinking: Record<string, string> = {};
    for (const [modelId, profile] of Object.entries(thinking)) modelThinking[modelId] = intern(profile);
    if (!familyEfforts) return { ...row, modelThinking };
    const families = familyEfforts.map(({ match, efforts }) => ({ match, thinking: intern({ efforts: [...efforts] }) }));
    const { order, listing, modelInfo, ...base } = row;
    return { ...base, modelThinking, order, families, listing, modelInfo };
  });
  return { thinkingProfiles, providers };
}

async function installedVersion(packageName: string): Promise<string> {
  const packageJsonPath = path.join(import.meta.dir, 'node_modules', packageName, 'package.json');
  return (await Bun.file(packageJsonPath).json() as { version: string }).version;
}

/** Reads the pinned `@oh-my-pi/pi-catalog` version from this package's installed node_modules. */
export async function pinnedCatalogVersion(): Promise<string> {
  return installedVersion('@oh-my-pi/pi-catalog');
}

/**
 * Builds the model catalog in memory, in the exact shape and ordering that
 * export-catalog.ts writes to shared/model-catalog/catalog.json: providers
 * sorted by id, models kept in the order bundledProviderCatalog() returns them,
 * except that a provider in the curated overlay lists only its offered models,
 * in Kordi's order, with Kordi's default.
 */
export async function buildCatalogOutput(overlay?: CuratedOverlay): Promise<OmpCatalogOutput> {
  const curated = overlay ?? await loadCuratedOverlay();

  const rows = bundledProviderCatalog()
    .map((provider): BuiltRow => {
      const name = sanitizeRequiredText(provider.auth.name, provider.id);
      const choice = provider.models.length > 0 ? curated.providers[provider.id] : undefined;
      const models = choice ? curatedModelOrder(provider.id, choice, provider.models) : provider.models;
      const row: BuiltRow = {
        id: provider.id,
        name,
        defaultModel: choice?.defaultModel ?? provider.defaultModel,
        baseUrl: provider.baseUrl,
        api: provider.api,
        auth: {
          kind: provider.auth.kind,
          name,
          acceptsApiKey: provider.auth.acceptsApiKey,
          instructions: sanitizeOptionalText(provider.auth.instructions, provider.id),
          authUrl: provider.auth.authUrl,
          placeholder: sanitizeOptionalText(provider.auth.placeholder, provider.id),
          envVars: provider.auth.envVars,
        },
        login: sanitizeLoginPolicy(provider.login, provider.id),
        models,
        // Efforts stay listed for every OMP model, so a chat still on a model Kordi no longer offers keeps its effort steps.
        thinking: modelThinkingFor(provider.id, provider.models),
      };
      if (!choice) return row;
      return {
        ...row,
        order: [...choice.order],
        familyEfforts: choice.families.map(({ match, efforts }) => ({ match, efforts })),
        listing: { closed: true },
        modelInfo: modelInfoFor(provider.id, models),
      };
    })
    .sort((a, b) => a.id.localeCompare(b.id));
  for (const id of Object.keys(curated.providers)) {
    if (!rows.some((row) => row.id === id && row.order)) throw new Error(`Missing curated provider: ${id}`);
  }
  const { thinkingProfiles, providers } = withThinkingProfiles(rows);

  const body = {
    schema: 2 as const,
    generatedBy: 'experiments/omp-provider-routing/export-catalog.ts' as const,
    sources: {
      '@oh-my-pi/pi-catalog': await pinnedCatalogVersion(),
      newerDescriptors: await installedVersion('@kordi/codex-catalog'),
    },
    exposeEfforts: [...curated.exposeEfforts],
    thinkingProfiles,
    providers,
  };
  const version = createHash('sha256').update(JSON.stringify(body)).digest('hex').slice(0, 16);
  return { schema: body.schema, version, ...body };
}
