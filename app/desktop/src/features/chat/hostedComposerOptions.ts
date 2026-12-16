import { canonicalCloudProviderId } from '@/features/cloud/providerAuthSnapshot';
import { catalogModelThinkingLevels } from '@/features/cloud/modelThinkingLevels';
import {
  catalogDefaultModel, isOfferedProviderModel, offeredModelOrder, orderOfferedModels, providerDefaultModel, withProviderDefaultModels,
} from '@/features/cloud/providerModels';
import { accountUsageText } from '@/features/cloud/accountUsageText';
import { routeRunsOnKordiCloud } from '@/features/cloud/cloudAgentRuntimeRoute';
import type { HostedAccount } from '@/features/cloud/hostedAccounts';
import { DEVICE_ACTIVE_CHOICES, hasHostedOnlyPrefix } from '@/features/cloud/routeAccountChoice';
import { ompProviderIdFor, ompProviderName, type OmpCatalogEntry } from '@/kordi-app/auth/ompCatalog';
import { providerShortName } from '@/kordi-app/auth/providerCopy';
import type { ComposerAuthOption, ComposerModelOption, ComposerProviderOption } from '@/kordi-app/components';
import { normalizeComposerProviderId } from '@/kordi-app/components/composerModelSelection';
import type { DesktopChatMessageRoute } from '@/lib/desktop';

// The composer lists every saved account the provider page lists, with its
// stored model and, outside Custom API, the models the server read for the
// account, or the model catalog's models until it has. A Custom API endpoint
// serves only the model its account stores.

export const CUSTOM_ROUTE_PROVIDER = 'custom';
export const SAVED_ACCOUNT_METHOD_LABEL = 'Saved account';
export const RECONNECT_ACCOUNT_REASON = 'Account needs reconnecting';
const fallbackThinkingLevels = ['off', 'low', 'medium', 'high'];
/** A model without a controllable effort runs at its own default only. */
const noEffortLevels = ['off'];

export function isCustomRouteModel(model: string) {
  return model.trim().startsWith(`${CUSTOM_ROUTE_PROVIDER}/`);
}

/** A hosted account with the provider id and models its routes use. */
export type HostedRouteAccount = HostedAccount & {
  providerId: string;
  providerLabel: string;
  models: string[];
  /** Offered models Kordi has not curated yet. */
  newModels?: string[];
  /** Efforts by model, as the server merged them for this account. */
  modelEfforts?: Record<string, string[]>;
};

function catalogProviderId(account: HostedAccount, ids: ReadonlySet<string>) {
  if (account.provider === CUSTOM_ROUTE_PROVIDER) return CUSTOM_ROUTE_PROVIDER;
  if (canonicalCloudProviderId(account.provider) === 'openai' && account.authChoice.includes('codex') && ids.has('openai-codex')) {
    return 'openai-codex';
  }
  return ompProviderIdFor(account.provider, ids) ?? account.provider;
}

/**
 * Hosted accounts without a counterpart on this Mac, as the composer offers
 * them. While this Mac's accounts have not loaded (`localChoices` null), only
 * accounts whose choice is hosted-only by prefix are offered. A snapshot an
 * older build published under a device-active alias is never offered.
 */
export function hostedRouteAccounts(
  accounts: HostedAccount[],
  catalog: OmpCatalogEntry[],
  localChoices: ReadonlySet<string> | null = new Set(),
): HostedRouteAccount[] {
  const ids = new Set(catalog.map((entry) => entry.id));
  const offered = (account: HostedAccount) => !DEVICE_ACTIVE_CHOICES.has(account.authChoice.trim()) && (localChoices === null
    ? hasHostedOnlyPrefix(account.authChoice)
    : !localChoices.has(account.authChoice));
  return accounts.filter(offered).map((account) => {
    const providerId = catalogProviderId(account, ids);
    const entry = catalog.find((item) => item.id === providerId);
    const custom = providerId === CUSTOM_ROUTE_PROVIDER;
    // The server's rows for this account: the models it can use now, in picker order.
    const rows = custom ? null : account.listing?.models ?? null;
    const models = custom ? [] : rows?.map((row) => row.id) ?? entry?.models ?? [];
    // A ChatGPT or Claude account whose stored model Kordi no longer offers opens with the default.
    const limited = Boolean(offeredModelOrder(providerId));
    const stored = account.model?.trim().toLowerCase() ?? null;
    const preferred = limited ? stored : account.model;
    const model = rows ? models.find((id) => id === preferred) ?? null
      : limited && preferred && !isOfferedProviderModel(providerId, preferred) ? null : preferred;
    const offeredModels = rows ? models : [...new Set([model, ...models].filter((item): item is string => Boolean(item)))];
    const order = entry?.order ?? null;
    return {
      ...account,
      model,
      providerId,
      providerLabel: custom ? 'Custom API' : providerShortName(ompProviderName(providerId, entry)),
      models: rows ? offeredModels : orderOfferedModels(providerId, offeredModels),
      newModels: rows ? rows.filter((row) => row.new).map((row) => row.id) : order ? models.filter((id) => !order.includes(id)) : [],
      ...(rows ? { modelEfforts: Object.fromEntries(rows.filter((row) => row.efforts.length > 0).map((row) => [row.id, row.efforts])) } : {}),
    };
  });
}

/** The model a hosted account opens with: its stored model while it still lists it, else its provider's default. */
function accountDefaultModel(account: HostedRouteAccount, catalog?: OmpCatalogEntry[]) {
  const stored = account.model && account.models.includes(account.model) ? account.model : null;
  if (stored) return stored;
  if (account.listing && account.providerId !== CUSTOM_ROUTE_PROVIDER) {
    return account.models.find((id) => id === account.listing?.defaultModel && !account.newModels?.includes(id)) ?? null;
  }
  return providerDefaultModel(account.providerId, account.models, catalogDefaultModel(catalog, account.providerId));
}

/**
 * Custom API takes no effort. Other models use the catalog's efforts; a model
 * the catalog lists without any takes none, and one it does not know gets the
 * generic list.
 */
function hostedThinkingLevels(providerId: string, model: string, catalog?: OmpCatalogEntry[]) {
  if (providerId === CUSTOM_ROUTE_PROVIDER) return [...noEffortLevels];
  const levels = catalogModelThinkingLevels(catalog, providerId, model);
  if (levels) return levels;
  const listed = catalog?.find((entry) => entry.id === providerId)?.models.some((item) => item.toLowerCase() === model.toLowerCase());
  return listed ? [...noEffortLevels] : fallbackThinkingLevels;
}

export function hostedModelOptions(accounts: HostedRouteAccount[], catalog?: OmpCatalogEntry[]): ComposerModelOption[] {
  const options: ComposerModelOption[] = [];
  for (const account of accounts) {
    if (account.needsReconnect) continue;
    for (const model of account.models) {
      const value = `${account.providerId}/${model}`;
      if (options.some((option) => option.value === value)) continue;
      options.push({
        value, label: model, detail: account.providerLabel,
        provider: normalizeComposerProviderId(account.providerId), providerLabel: account.providerLabel,
        thinkingLevels: account.modelEfforts?.[model] ?? hostedThinkingLevels(account.providerId, model, catalog),
        ...(account.newModels?.includes(model) ? { isNew: true } : {}),
      });
    }
  }
  return withProviderDefaultModels(options, catalog);
}

/** One entry per hosted account under its provider; one that needs reconnecting stays listed but off. */
export function hostedProviderOptions(accounts: HostedRouteAccount[], activeChoice: string | null): ComposerProviderOption[] {
  return accounts.map((account) => ({
    value: `${account.providerId}::${account.authChoice}`,
    providerId: account.providerId,
    label: account.label,
    detail: account.needsReconnect ? `${account.providerLabel} · ${RECONNECT_ACCOUNT_REASON}` : account.providerLabel,
    selectionLabel: `${account.providerLabel} • ${account.label}`,
    active: account.authChoice === activeChoice,
    hosted: true,
    usage: account.needsReconnect ? null : accountUsageText(account.listing?.usage),
    ...(account.listing && account.providerId !== CUSTOM_ROUTE_PROVIDER ? { listedModels: account.models } : {}),
    ...(account.listing?.unavailable.length ? { unavailableModels: account.listing.unavailable } : {}),
    ...(account.needsReconnect ? { disabled: true, disabledReason: RECONNECT_ACCOUNT_REASON } : {}),
  }));
}

export function hostedAuthOptions(accounts: HostedRouteAccount[], activeChoice: string | null): ComposerAuthOption[] {
  return accounts.filter((account) => !account.needsReconnect).map((account) => ({
    providerId: account.providerId,
    providerLabel: account.providerLabel,
    methodLabel: SAVED_ACCOUNT_METHOD_LABEL,
    value: account.authChoice,
    label: account.label,
    detail: account.providerLabel,
    active: account.authChoice === activeChoice,
  }));
}

function routeFor(account: HostedRouteAccount, model: string, thinking?: string | null): DesktopChatMessageRoute {
  return { model: `${account.providerId}/${model}`, authProvider: account.providerId, authChoice: account.authChoice, thinking: thinking ?? null };
}

/**
 * The Kordi Cloud route for choosing a hosted account: the requested model
 * when it serves it, else its default. The thinking level passes through as
 * given; no level leaves the model's own default (Medium on Claude Sonnet 5.5).
 */
export function hostedRouteForChoice(
  account: HostedRouteAccount,
  options: { model?: string | null; thinking?: string | null; catalog?: OmpCatalogEntry[] } = {},
): DesktopChatMessageRoute | null {
  if (account.needsReconnect) return null;
  const requested = options.model?.startsWith(`${account.providerId}/`) ? options.model.slice(account.providerId.length + 1) : null;
  const model = requested && account.models.includes(requested) ? requested : accountDefaultModel(account, options.catalog);
  return model ? routeFor(account, model, options.thinking) : null;
}

function sameProvider(left: string, right: string) {
  return left === right || normalizeComposerProviderId(left) === normalizeComposerProviderId(right);
}

/**
 * The hosted route for a model choice: the session's hosted account while it
 * serves the model, the Custom API account serving it, or the provider's
 * hosted account when this Mac has none for it. Null keeps the local runtime.
 */
export function hostedRouteForModel({
  accounts, model, thinking, currentRoute, localProviderIds = new Set(),
}: {
  accounts: HostedRouteAccount[];
  model: string;
  thinking?: string | null;
  currentRoute?: DesktopChatMessageRoute | null;
  localProviderIds?: ReadonlySet<string>;
}): DesktopChatMessageRoute | null {
  const separator = model.indexOf('/');
  if (separator <= 0) return null;
  const provider = model.slice(0, separator);
  const modelId = model.slice(separator + 1);
  const usable = accounts.filter((account) => !account.needsReconnect && account.models.includes(modelId) && sameProvider(account.providerId, provider));
  const current = routeRunsOnKordiCloud(currentRoute)
    ? usable.find((account) => account.authChoice === currentRoute?.authChoice)
    : null;
  if (current) return routeFor(current, modelId, thinking);
  const hostedOnlyProvider = provider === CUSTOM_ROUTE_PROVIDER || ![...localProviderIds].some((id) => sameProvider(id, provider));
  return hostedOnlyProvider && usable[0] ? routeFor(usable[0], modelId, thinking) : null;
}

/**
 * The Kordi Cloud account a route falls back to when it has no usable
 * account: one of the model's provider, else the only usable account. Null
 * when the choice is not clear, so the owner chooses.
 */
export function fallbackHostedRouteAccount(accounts: HostedRouteAccount[], model?: string | null): HostedRouteAccount | null {
  const usable = accounts.filter((account) => !account.needsReconnect && account.models.length > 0);
  const separator = model?.indexOf('/') ?? -1;
  const provider = model && separator > 0 ? model.slice(0, separator) : '';
  return (provider ? usable.find((account) => sameProvider(account.providerId, provider)) : null)
    ?? (usable.length === 1 ? usable[0] : null);
}
