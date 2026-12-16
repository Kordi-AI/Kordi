import { isModelUnavailableForSignIn } from '@/features/chat/modelAvailability';
import { withProviderDefaultModels } from '@/features/cloud/providerModels';
import { ACCOUNT_UNAVAILABLE_LABEL, isAccountAuthChoice } from '@/features/cloud/routeAccountChoice';
import { fallbackComposerThinkingValue } from './composerThinking';

export type ComposerProviderOption = {
  value: string;
  providerId: string;
  label: string;
  detail?: string | null;
  selectionLabel?: string;
  active?: boolean;
  /** Saved in the Kordi account rather than on this device. */
  hosted?: boolean;
  /** The route names an account this device no longer has. */
  unavailable?: boolean;
  /** Listed but not selectable, for example a hosted account that needs reconnecting. */
  disabled?: boolean;
  disabledReason?: string;
  /** How much of the account's usage is left, as the provider reported it. */
  usage?: string | null;
  /** Model ids (without provider) the account's own listing no longer offers. */
  unavailableModels?: readonly string[];
  /** This account's rows, kept separate from the union of provider options. */
  listedModels?: readonly string[];
};

export type ComposerModelOption = {
  value: string;
  label: string;
  detail?: string | null;
  provider?: string;
  providerLabel?: string;
  thinkingLevels?: string[];
  /** The model its provider opens on when nothing chose one (see `providerDefaultModel`). */
  providerDefault?: boolean;
  /** Offered although Kordi has not curated it yet. */
  isNew?: boolean;
};

export type ComposerModelSelection = {
  model: string;
  authProvider?: string | null;
  authChoice?: string | null;
};

export function normalizeComposerProviderId(providerId: string) {
  const normalized = providerId.trim().toLowerCase();
  return normalized === 'openai-codex' ? 'openai' : normalized;
}

/**
 * The same model in the account's own namespace when both sit in one provider
 * family: an `openai-codex` account runs `openai-codex/…`, never `openai/…`.
 * Given a catalog, only a model it offers replaces the original.
 */
export function modelInAccountNamespace(
  model: string,
  providerId: string | null | undefined,
  offered?: readonly { value: string }[],
) {
  const account = providerId?.trim() ?? '';
  const separator = model.indexOf('/');
  if (!account || separator <= 0) return model;
  const namespace = model.slice(0, separator);
  if (namespace === account || normalizeComposerProviderId(namespace) !== normalizeComposerProviderId(account)) return model;
  const accountModel = `${account}/${model.slice(separator + 1)}`;
  return !offered || offered.some((option) => option.value === accountModel) ? accountModel : model;
}

export function authChoiceFromProviderOption(option: ComposerProviderOption) {
  return option.value.includes('::') ? option.value.split('::').slice(1).join('::') : null;
}

/** Resolve one saved account across a legacy provider alias without borrowing another choice. */
export function matchingComposerAccountOption(
  providerId: string | null | undefined,
  authChoice: string | null | undefined,
  providerOptions: readonly ComposerProviderOption[],
): ComposerProviderOption | null {
  if (!providerId) return null;
  const accountOptions = providerOptions.filter((option) => authChoiceFromProviderOption(option) === (authChoice ?? null));
  const exact = accountOptions.find((option) => option.providerId === providerId);
  if (exact) return exact;
  if (!isAccountAuthChoice(authChoice)) return null;
  const family = accountOptions.filter((option) => (
    normalizeComposerProviderId(option.providerId) === normalizeComposerProviderId(providerId)
  ));
  return family.length === 1 ? family[0] : null;
}

export function providerDisplayLabel(providerId: string) {
  switch (providerId) {
    case 'anthropic':
      return 'Claude';
    case 'openai':
    case 'openai-codex':
      return 'OpenAI';
    case 'google':
      return 'Google Gemini';
    case 'github-copilot':
      return 'GitHub Copilot';
    case 'groq':
      return 'Groq';
    case 'lm-studio':
      return 'LM Studio';
    case 'ollama':
      return 'Ollama';
    case 'openrouter':
      return 'OpenRouter';
    case 'xai':
      return 'xAI';
    default:
      return providerId;
  }
}

export function resolveComposerModelSelection({
  selection,
  providerOptions,
  modelOptions,
}: {
  selection: ComposerModelSelection;
  providerOptions: ComposerProviderOption[];
  modelOptions: ComposerModelOption[];
}) {
  const selectedModelOption = modelOptions.find((option) => option.value === selection.model);
  const parsedSelection = selection.model.split('/');
  const fallbackProviderValue = normalizeComposerProviderId(parsedSelection[0] ?? '');
  const fallbackModelLabel = parsedSelection.slice(1).join('/').trim() || selection.model;
  const fallbackProviderKnown = Boolean(fallbackProviderValue) && (
    providerOptions.some(
      (option) => normalizeComposerProviderId(option.providerId) === fallbackProviderValue,
    )
    || modelOptions.some((option) => normalizeComposerProviderId(option.provider ?? '') === fallbackProviderValue)
  );
  // Model options keep their catalog provider id (for example `openai-codex`),
  // so compare them in the same normalized form as the provider options.
  const modelProviderValue = (selectedModelOption?.provider ? normalizeComposerProviderId(selectedModelOption.provider) : '')
    || (fallbackProviderKnown ? fallbackProviderValue : '');
  const selectedProviderValue = modelProviderValue && providerOptions.some(
    (option) => normalizeComposerProviderId(option.providerId) === modelProviderValue,
  )
    ? modelProviderValue
    : '';
  const selectedAuthProviderOption = matchingComposerAccountOption(
    selection.authProvider,
    selection.authChoice,
    providerOptions,
  );
  // A route bound to a removed account stays on it, marked unavailable, until
  // the owner explicitly chooses another account.
  const missingAccountOption: ComposerProviderOption | null = selection.authProvider
    && !selectedAuthProviderOption && isAccountAuthChoice(selection.authChoice)
    ? {
        value: `${selection.authProvider}::${selection.authChoice?.trim()}`,
        providerId: selection.authProvider,
        label: ACCOUNT_UNAVAILABLE_LABEL,
        selectionLabel: ACCOUNT_UNAVAILABLE_LABEL,
        unavailable: true,
      }
    : null;
  const selectedProviderOption = selectedAuthProviderOption
    ?? missingAccountOption
    ?? providerOptions.find(
      (option) => (
        normalizeComposerProviderId(option.providerId) === selectedProviderValue
        && option.active
      ),
    )
    ?? providerOptions.find(
      (option) => normalizeComposerProviderId(option.providerId) === selectedProviderValue,
    )
    ?? null;

  return {
    fallbackModelLabel,
    selectedModelOption,
    selectedProviderOption,
    selectedProviderValue: missingAccountOption ? normalizeComposerProviderId(missingAccountOption.providerId) : selectedProviderValue,
    missingAccount: Boolean(missingAccountOption),
    // A dialog opens on a signed-in account of the same provider in place of a
    // removed one; saving applies it.
    initialProviderValue: (missingAccountOption
      ? sameProviderComposerAccount(missingAccountOption.providerId, providerOptions)?.value
      : null) ?? selectedProviderOption?.value ?? '',
  };
}

/** True when a session route names an account that is not among the provider options. */
export function isRouteAccountUnavailable(
  selection: ComposerModelSelection,
  providerOptions: ComposerProviderOption[],
) {
  return resolveComposerModelSelection({ selection, providerOptions, modelOptions: [] }).missingAccount;
}

/** An account that can run a route now: signed in and not waiting to reconnect. */
export function composerProviderOptionUsable(option: ComposerProviderOption | null | undefined): boolean {
  return Boolean(option && !option.unavailable && !option.disabled);
}

/** The models a provider offers; a model without a provider is offered by every provider. */
export function composerModelsForProvider(providerId: string, modelOptions: readonly ComposerModelOption[]) {
  const normalized = normalizeComposerProviderId(providerId);
  return modelOptions.filter((option) => !option.provider || normalizeComposerProviderId(option.provider) === normalized);
}

/**
 * A provider's default model among `modelOptions`: the marked default in the
 * account's own namespace, else any marked default of the provider's family. A list
 * nobody marked is marked here, without a catalog.
 */
export function defaultComposerModelOption(
  providerId: string,
  modelOptions: readonly ComposerModelOption[],
  accountProviderId = providerId,
): ComposerModelOption | null {
  const offered = composerModelsForProvider(providerId, modelOptions);
  const marked = offered.some((option) => option.providerDefault) ? offered : withProviderDefaultModels(offered);
  const namespace = `${accountProviderId.trim().toLowerCase()}/`;
  return marked.find((option) => option.providerDefault && option.value.toLowerCase().startsWith(namespace))
    ?? marked.find((option) => option.providerDefault)
    ?? marked.find((option) => !option.isNew)
    ?? null;
}

/** A usable account of the same provider, the active one first. */
export function sameProviderComposerAccount(
  providerId: string | null | undefined,
  providerOptions: readonly ComposerProviderOption[],
): ComposerProviderOption | null {
  if (!providerId?.trim()) return null;
  const normalized = normalizeComposerProviderId(providerId);
  const candidates = providerOptions.filter((option) => (
    composerProviderOptionUsable(option) && normalizeComposerProviderId(option.providerId) === normalized
  ));
  return candidates.find((option) => option.active) ?? candidates[0] ?? null;
}

/** True when no account can run a route, so the picker offers sign-in instead. */
export function composerSignInRequired(providerOptions: readonly ComposerProviderOption[]) {
  return !providerOptions.some((option) => composerProviderOptionUsable(option));
}

/**
 * The route that replaces a stored account this device no longer has: a
 * usable account of the same provider, else the only usable account, with a
 * model and thinking level it offers. Null when the account is not missing or
 * the choice is not clear; then the owner chooses.
 */
export function unavailableAccountReplacement({
  selection,
  providerOptions,
  modelOptions,
}: {
  selection: ComposerModelSelection & { thinking: string };
  providerOptions: ComposerProviderOption[];
  modelOptions: ComposerModelOption[];
}): ComposerRoute | null {
  const resolved = resolveComposerModelSelection({ selection, providerOptions, modelOptions });
  if (!resolved.missingAccount || !resolved.selectedProviderOption) return null;
  const usable = providerOptions.filter((option) => composerProviderOptionUsable(option));
  const option = sameProviderComposerAccount(resolved.selectedProviderOption.providerId, providerOptions)
    ?? (usable.length === 1 ? usable[0] : null);
  return option ? resolveComposerRoutePick({ selection, providerOptions, modelOptions, pick: { type: 'provider', option } }) : null;
}

export type ComposerRoute = {
  providerOption: ComposerProviderOption | null;
  model: string;
  thinking: string;
};

export type ComposerRoutePick =
  | { type: 'provider'; option: ComposerProviderOption }
  | { type: 'model'; value: string }
  | { type: 'thinking'; value: string };

function modelIdOf(value: string) {
  const separator = value.indexOf('/');
  return separator > 0 ? value.slice(separator + 1) : value;
}

/** A sign-in the provider refused the model for opens on its first model it has not refused. */
function availableModelForAccount(account: ComposerProviderOption, model: string,
  offered: readonly ComposerModelOption[], modelOptions: readonly ComposerModelOption[]) {
  const authChoice = authChoiceFromProviderOption(account) ?? '';
  const refused = (value: string) => isModelUnavailableForSignIn({ provider: account.providerId, authChoice, model: value });
  if (!refused(model)) return model;
  return offered.map((option) => modelInAccountNamespace(option.value, account.providerId, modelOptions))
    .find((value) => !refused(value)) ?? model;
}

/**
 * The complete route one pick applies, so no control is left without a valid
 * value. An account that is gone or switched off gives way to a signed-in
 * account of the same provider, a model the account does not offer gives way
 * to its default model (on a new sign-in, also one the provider refused it),
 * and the thinking level follows the model. Null when no
 * account can run the pick.
 */
export function resolveComposerRoutePick({
  selection,
  providerOptions,
  modelOptions,
  pick,
}: {
  selection: ComposerModelSelection & { thinking: string };
  providerOptions: ComposerProviderOption[];
  modelOptions: ComposerModelOption[];
  pick: ComposerRoutePick;
}): ComposerRoute | null {
  const resolved = resolveComposerModelSelection({ selection, providerOptions, modelOptions });
  const current = resolved.selectedProviderOption;
  const currentProviderId = current?.providerId ?? resolved.selectedProviderValue;
  const requestedModel = pick.type === 'model' ? pick.value : selection.model;
  const requestedModelOption = modelOptions.find((option) => option.value === requestedModel);

  let account: ComposerProviderOption | null;
  if (pick.type === 'provider') {
    account = composerProviderOptionUsable(pick.option)
      ? pick.option
      : sameProviderComposerAccount(pick.option.providerId, providerOptions);
  } else if (pick.type === 'model') {
    const modelProviderId = requestedModelOption?.provider ?? (requestedModel.includes('/') ? requestedModel.split('/')[0] : '');
    const sameProvider = !modelProviderId || (Boolean(currentProviderId)
      && normalizeComposerProviderId(modelProviderId) === normalizeComposerProviderId(currentProviderId));
    account = sameProvider && current && composerProviderOptionUsable(current)
      ? current
      : sameProviderComposerAccount(modelProviderId || currentProviderId, providerOptions);
  } else {
    account = current && composerProviderOptionUsable(current) ? current : sameProviderComposerAccount(currentProviderId, providerOptions);
  }
  if (!account) return null;

  const offered = composerModelsForProvider(account.providerId, modelOptions)
    .filter((option) => !account.listedModels || account.listedModels.includes(modelIdOf(option.value)));
  if (account.listedModels && !offered.length) return null;
  const offeredModel = offered.length === 0 || offered.some((option) => option.value === requestedModel)
    ? requestedModel
    : (offered.find((option) => modelIdOf(option.value) === modelIdOf(requestedModel))
      ?? defaultComposerModelOption(account.providerId, offered))?.value;
  if (!offeredModel) return null;
  const model = availableModelForAccount(account, modelInAccountNamespace(offeredModel, account.providerId, modelOptions),
    pick.type === 'provider' ? offered : [], modelOptions);
  const modelOption = modelOptions.find((option) => option.value === model);
  const thinking = pick.type === 'thinking'
    ? pick.value
    : fallbackComposerThinkingValue(modelOption?.thinkingLevels ?? [], selection.thinking);
  return { providerOption: account, model, thinking };
}
