import { usableProviders } from '@/features/cloud/servedModelCatalogCache';
import { providerLoginInstructions } from '@/features/cloud/providerLogin';
import { canonicalCloudProviderId } from '@/features/cloud/providerAuthSnapshot';
import { setModelCatalogChoices } from '@/features/cloud/modelCatalogChoices';
import { providerDefaultModel } from '@/features/cloud/providerModels';
import { DEVICE_ACTIVE_CHOICES } from '@/features/cloud/routeAccountChoice';
import type { CloudProviderAuthSnapshot } from '@/features/cloud/cloudAgentRuntimeTypes';
import type { OmpLoginKind, OmpLoginSpec } from '@/features/cloud/providerLogin';
import type { DesktopAuthProvider, DesktopAuthState } from '@/kordi-app/types';
import { readableAccountLabel } from './accountLabel';
import { buildAuthDisplayProviders, isLocalProvider, kordiSignInProviderIds } from './model';
import type { AuthDisplayMethod, AuthDisplayProvider, AuthHostedLogin, OmpProviderAuth } from './model';

export type OmpCatalogEntry = {
  id: string;
  name?: string | null;
  models: string[];
  defaultModel?: string | null;
  auth?: OmpProviderAuth;
  login?: OmpLoginSpec | null;
  /** OMP thinking efforts by model id, resolved from the catalog's shared profiles; models without a controllable effort are absent. */
  modelThinking?: Record<string, OmpModelThinking>;
  /** Curated providers only: Kordi's order. A listed model outside it is new. */
  order?: string[] | null;
};

export type OmpModelThinking = { efforts: string[]; defaultLevel?: string };

export type OmpCatalog = {
  version: string | null;
  providers: OmpCatalogEntry[];
};

/** UI-only hint for a login completed during this visit; older snapshots omit it. */
export type DisplayAuthSnapshot = CloudProviderAuthSnapshot & { loginMethod?: 'sign-in' | 'api-key' };

/** Keeps a just-completed login's method when the saved list refreshes. */
export function withKnownLoginMethods(
  snapshots: CloudProviderAuthSnapshot[],
  known: ReadonlyMap<string, 'sign-in' | 'api-key'>,
): DisplayAuthSnapshot[] {
  return snapshots.map((snapshot) => ({ ...snapshot, loginMethod: known.get(snapshot.snapshotId) }));
}

const authKinds = new Set<OmpProviderAuth['kind']>(['api-key', 'oauth-code', 'device-code', 'custom', 'native']);

function ompAuthKind(kind: string): OmpProviderAuth['kind'] {
  return authKinds.has(kind as OmpProviderAuth['kind']) ? kind as OmpProviderAuth['kind'] : 'custom';
}

const loginKinds = new Set<OmpLoginKind>(['api-key', 'oauth-code', 'device-code', 'custom', 'env-only']);
const signInKinds = new Set<OmpLoginKind>(['oauth-code', 'device-code', 'custom']);

function ompLoginKind(kind: string): OmpLoginKind {
  return loginKinds.has(kind as OmpLoginKind) ? kind as OmpLoginKind : 'custom';
}

type PinnedCatalogPayload = typeof import('../../../../../shared/model-catalog/catalog.json');

/** The model catalog schema this app reads; a served copy of another schema is ignored. */
export const MODEL_CATALOG_SCHEMA = 2;

/** OMP's entry with Kordi's sign-in wording. Models, order and defaults come from the catalog as they are. */
function withKordiLoginWording<T extends OmpCatalogEntry>(entry: T): T {
  const login = entry.login && { ...entry.login, instructions: providerLoginInstructions(entry.login.instructions) };
  return { ...entry, login };
}

/** The catalog, after Kordi's curated choices follow it. */
function published(catalog: OmpCatalog): OmpCatalog {
  setModelCatalogChoices(catalog.providers);
  return catalog;
}

/** Resolves a provider's `modelThinking` profile ids against the catalog's shared `thinkingProfiles`. */
function resolvedModelThinking(
  modelThinking: Record<string, string | undefined>,
  profiles: Record<string, OmpModelThinking | undefined>,
): Record<string, OmpModelThinking> {
  const resolved: Record<string, OmpModelThinking> = {};
  for (const [modelId, profileId] of Object.entries(modelThinking)) {
    const profile = profileId ? profiles[profileId] : undefined;
    if (profile) resolved[modelId] = profile;
  }
  return resolved;
}

function pinnedCatalogFrom(payload: PinnedCatalogPayload): OmpCatalog {
  const profiles: Record<string, OmpModelThinking | undefined> = payload.thinkingProfiles;
  return {
    version: payload.version,
    providers: payload.providers.map((entry) => withKordiLoginWording({
      id: entry.id,
      name: entry.name,
      models: entry.models,
      defaultModel: entry.defaultModel,
      auth: { ...entry.auth, kind: ompAuthKind(entry.auth.kind) },
      login: entry.login ? { ...entry.login, kind: ompLoginKind(entry.login.kind) } : null,
      modelThinking: resolvedModelThinking(entry.modelThinking, profiles),
      order: 'order' in entry ? entry.order : null,
    })),
  };
}

let pinnedCatalog: OmpCatalog | null = null;
let pinnedCatalogPromise: Promise<OmpCatalog> | null = null;

/**
 * The OMP provider catalog bundled with the app, loaded once as its own chunk
 * so it stays out of the startup bundle. The hosted catalog only refreshes it.
 */
export function loadPinnedOmpCatalog(): Promise<OmpCatalog> {
  pinnedCatalogPromise ??= import('../../../../../shared/model-catalog/catalog.json')
    .then((module) => {
      pinnedCatalog = published(pinnedCatalogFrom(module.default));
      return pinnedCatalog;
    })
    .catch((caught: unknown) => {
      pinnedCatalogPromise = null;
      throw caught;
    });
  return pinnedCatalogPromise;
}

/** The pinned catalog when it has already loaded, so later visits render at once. */
export function loadedPinnedOmpCatalog(): OmpCatalog | null {
  return pinnedCatalog;
}

/** A served catalog: schema 2 resolves efforts from its own profiles; an older server sends neither. */
export type ServedOmpCatalog = {
  schema?: number;
  version?: string | null;
  thinkingProfiles?: Record<string, OmpModelThinking>;
  providers: Array<Omit<OmpCatalogEntry, 'modelThinking'> & { modelThinking?: Record<string, string> | Record<string, OmpModelThinking> }>;
};

/**
 * Replaces the catalog with the served one when it loads; any failure, or a
 * schema this app cannot read, keeps the current catalog.
 */
export async function refreshOmpCatalog(
  current: OmpCatalog,
  load: (() => Promise<ServedOmpCatalog>) | null,
): Promise<OmpCatalog> {
  if (!load) return current;
  try {
    const result = await load();
    if (result?.schema !== undefined && result.schema !== MODEL_CATALOG_SCHEMA) return current;
    const providers = Array.isArray(result?.providers) ? result.providers : [];
    if (!usableProviders(providers)) return current;
    if (result.schema !== undefined && !result.version?.trim()) return current;
    // Older servers omit login steps and efforts; keep the pinned ones for those providers. A server
    // from before the model catalog lists OMP's whole set for curated providers; keep the curated one.
    const pinned = new Map(current.providers.map((entry) => [entry.id, entry]));
    const profiles = result.thinkingProfiles;
    const firstSchema = result.schema === undefined;
    return published({
      version: result.version ?? null,
      providers: providers.map(({ modelThinking: servedThinking, ...entry }) => {
        const pinnedEntry = pinned.get(entry.id);
        const served = firstSchema && pinnedEntry?.order
          ? { ...entry, models: pinnedEntry.models, defaultModel: pinnedEntry.defaultModel, order: pinnedEntry.order }
          : entry;
        const login = served.login ? served : { ...served, login: pinnedEntry?.login ?? null };
        const modelThinking = profiles && servedThinking
          ? resolvedModelThinking(servedThinking as Record<string, string>, profiles)
          : pinnedEntry?.modelThinking;
        return withKordiLoginWording(modelThinking ? { ...login, modelThinking } : login);
      }),
    });
  } catch {
    return current;
  }
}

// Kordi aliases for the same OMP provider. The OMP id always stays the display id.
const localProviderAliases: Record<string, string> = {
  codex: 'openai-codex',
  'openai-codex-device': 'openai-codex',
  'google-gemini': 'google',
};

export function ompProviderIdFor(providerId: string, ompIds: ReadonlySet<string>): string | null {
  const id = providerId.trim().toLowerCase();
  if (ompIds.has(id)) return id;
  const alias = localProviderAliases[id];
  if (alias && ompIds.has(alias)) return alias;
  const family = canonicalCloudProviderId(id);
  return family && ompIds.has(family) ? family : null;
}

/** OMP lists some key-capable providers as sign-in only; a *_API_KEY variable still means a key works. */
export function ompAcceptsApiKey(auth?: OmpProviderAuth) {
  if (!auth) return true;
  return auth.acceptsApiKey || auth.envVars.some((name) => name.endsWith('_API_KEY'));
}

export function ompProviderName(id: string, entry?: OmpCatalogEntry) {
  if (id === 'custom') return 'Custom API';
  return entry?.auth?.name?.trim() || id;
}

function preferredCatalogModel(providerId: string, preferredModel: string | null | undefined, entry: OmpCatalogEntry) {
  const [modelProvider, ...modelParts] = preferredModel?.split('/') ?? [];
  const modelId = modelProvider === providerId || (providerId === 'openai-codex' && modelProvider === 'openai')
    ? modelParts.join('/') : '';
  if (modelId && entry.models.includes(modelId)) return `${providerId}/${modelId}`;
  const fallback = providerDefaultModel(providerId, entry.models, entry.defaultModel);
  return fallback ? `${providerId}/${fallback}` : null;
}

function ompProvider(entry: OmpCatalogEntry, locals: DesktopAuthProvider[]): DesktopAuthProvider {
  const label = ompProviderName(entry.id, entry);
  const options = locals.flatMap((local) => local.options);
  const kind = entry.auth?.kind;
  return {
    id: entry.id,
    label,
    statusSummary: options.length > 0
      ? locals.find((local) => local.options.length > 0)?.statusSummary ?? 'Saved accounts'
      : 'No saved accounts',
    loginHint: `Connect ${label} to use its models.`,
    envVar: entry.auth?.envVars[0] ?? '',
    helpUrl: entry.auth?.authUrl ?? '',
    supportsOAuth: kordiSignInProviderIds.has(entry.id) || kind === 'oauth-code' || kind === 'device-code',
    supportsApiKey: ompAcceptsApiKey(entry.auth),
    configured: locals.some((local) => local.configured) || options.length > 0,
    authority: locals.find((local) => local.authority)?.authority ?? null,
    preferredModel: preferredCatalogModel(entry.id, locals.find((local) => local.preferredModel)?.preferredModel, entry),
    options,
  };
}

function snapshotTarget(snapshot: CloudProviderAuthSnapshot, providerIds: ReadonlySet<string>) {
  if (canonicalCloudProviderId(snapshot.provider) === 'openai' && snapshot.authChoice.includes('codex')
    && providerIds.has('openai-codex')) {
    return 'openai-codex';
  }
  return ompProviderIdFor(snapshot.provider, providerIds);
}

function snapshotMethod(snapshot: DisplayAuthSnapshot, providerId: string, entry: OmpCatalogEntry | undefined) {
  if (snapshot.loginMethod === 'sign-in') return 'OAuth';
  if (snapshot.loginMethod === 'api-key') return 'API key';
  if (providerId === 'openai-codex' || providerId === 'github-copilot') return 'OAuth';
  if (snapshot.authChoice.startsWith('cloud-login:') && entry?.login && signInKinds.has(entry.login.kind)) {
    // A mixed provider's old snapshot has no stored method. Show the account
    // with neutral copy until a future login provides a method hint.
    return loginAcceptsApiKey(entry.login) ? 'Account' : 'OAuth';
  }
  return /codex|oauth|device/i.test(snapshot.authChoice) ? 'OAuth' : 'API key';
}

/** OMP defines every provider; Kordi contributes saved accounts, local model servers, and sign-in adapters. */
export function mergeOmpAuthState(
  authState: DesktopAuthState | null,
  snapshots: DisplayAuthSnapshot[],
  catalog: OmpCatalogEntry[],
): DesktopAuthState | null {
  if (!authState) return null;
  const entries = [...catalog.filter((entry) => entry.models.length > 0 && entry.id !== 'custom'), { id: 'custom', models: [] }];
  const ompIds = new Set(entries.map((entry) => entry.id));
  const localsByOmpId = new Map<string, DesktopAuthProvider[]>();
  const unmatched: DesktopAuthProvider[] = [];
  for (const local of authState.providers) {
    const target = ompProviderIdFor(local.id, ompIds);
    if (target) localsByOmpId.set(target, [...(localsByOmpId.get(target) ?? []), local]);
    else unmatched.push(local);
  }

  const providers = new Map(entries.map((entry) => [entry.id, ompProvider(entry, localsByOmpId.get(entry.id) ?? [])]));
  for (const local of unmatched) {
    if (local.configured || local.options.length > 0 || isLocalProvider(local.id)) {
      providers.set(local.id, { ...local, options: [...local.options] });
    }
  }
  const savedChoices = new Set([...providers.values()].flatMap((provider) => provider.options.map((option) => option.value)));
  // A device's copy of its own active account is not an account here: chats
  // cannot select it, so listing it disagreed with "No provider connected yet".
  const accounts = snapshots.filter((snapshot) => !DEVICE_ACTIVE_CHOICES.has(snapshot.authChoice.trim()));
  for (const snapshot of accounts) {
    if (savedChoices.has(snapshot.authChoice)) continue;
    const targetId = snapshotTarget(snapshot, new Set(providers.keys())) ?? snapshot.provider;
    const provider = providers.get(targetId) ?? ompProvider({ id: targetId, models: [] }, []);
    providers.set(targetId, provider);
    const hasCloudOption = provider.options.some((option) => option.source === 'Cloud');
    const entry = entries.find((item) => item.id === targetId);
    provider.options.push({
      value: snapshot.authChoice,
      profileId: snapshot.snapshotId,
      method: snapshotMethod(snapshot, targetId, entry),
      source: 'Cloud',
      label: readableAccountLabel(snapshot.label, ompProviderName(targetId, entry), snapshot.createdAt) ?? 'Saved account',
      modelHint: snapshot.modelHint,
      active: false,
    });
    savedChoices.add(snapshot.authChoice);
    provider.configured = true;
    if (snapshot.modelHint && !hasCloudOption && entry?.models.includes(snapshot.modelHint)) {
      provider.preferredModel = `${targetId}/${snapshot.modelHint}`;
    }
  }
  return { ...authState, providers: [...providers.values()], hasAnyAuth: authState.hasAnyAuth || accounts.length > 0 };
}

/** Hooks whose OMP flow shows a one-time device code. */
const deviceHooks = new Set(['openai-codex-device', 'github-copilot']);

/** OMP also takes a key: the catalog flag, or its rule (paste key or a *_API_KEY variable). */
export function loginAcceptsApiKey(login: OmpLoginSpec) {
  return login.kind === 'api-key' || login.kind === 'env-only'
    || (login.acceptsApiKeyMethod ?? (login.pasteKey || login.envVars.some((name) => name.endsWith('_API_KEY'))));
}

/** Add-account methods OMP offers for one provider, in display order. */
export function ompLoginMethods(login: OmpLoginSpec): Array<'sign-in' | 'api-key'> {
  const methods: Array<'sign-in' | 'api-key'> = [];
  if (signInKinds.has(login.kind)) methods.push('sign-in');
  if (loginAcceptsApiKey(login)) methods.push('api-key');
  return methods;
}

function apiKeyLogin(login: OmpLoginSpec | null | undefined, name: string, envVars: string[]): OmpLoginSpec {
  if (login && (login.kind === 'api-key' || login.kind === 'env-only')) return login;
  return {
    kind: 'api-key', name, instructions: null, prompt: null, placeholder: null, authUrl: null,
    validates: false, pasteKey: false, manualOnly: false, callbackPort: null, hook: null,
    apiKeyFormat: login?.apiKeyFormat ?? 'bearer', envVars: login?.envVars ?? envVars, storeCredentialsAs: null,
  };
}

function hostedLoginsFor(method: AuthDisplayMethod, catalogById: Map<string, OmpCatalogEntry>): AuthHostedLogin[] {
  const entry = catalogById.get(method.providerId);
  if (!entry || method.providerId === 'custom') return [];
  const name = ompProviderName(entry.id, entry);
  if (method.mode === 'api-key') {
    return [{ providerId: entry.id, method: 'api-key', login: apiKeyLogin(entry.login, name, entry.auth?.envVars ?? []), displayName: name }];
  }
  const logins: AuthHostedLogin[] = [];
  if (entry.login && signInKinds.has(entry.login.kind)) logins.push({ providerId: entry.id, login: entry.login, displayName: name });
  // ChatGPT also signs in with a device code through OMP's openai-codex-device hook.
  const device = method.providerId === 'openai-codex' ? catalogById.get('openai-codex-device')?.login : null;
  if (device) logins.push({ providerId: 'openai-codex-device', mode: 'device', login: device, displayName: 'ChatGPT' });
  return logins;
}

// Catalog-only providers get one method per way OMP can add an account:
// its sign-in flow, and an API key when OMP accepts one.
function catalogMethods(item: AuthDisplayProvider, entry: OmpCatalogEntry | undefined): AuthDisplayMethod[] {
  const login = entry?.login;
  if (!entry || !login || item.id === 'custom') return item.methods;
  const options = item.methods.flatMap((method) => method.options);
  const name = ompProviderName(entry.id, entry);
  const base = { providerId: item.id, helpUrl: login.authUrl ?? '', envVar: login.envVars[0] ?? '' };
  const methods: AuthDisplayMethod[] = [];
  if (signInKinds.has(login.kind)) {
    methods.push({
      ...base,
      mode: 'oauth',
      title: login.kind === 'device-code' ? 'Device sign-in' : login.kind === 'custom' && !deviceHooks.has(login.hook ?? '') ? 'Connect account' : 'Sign in',
      detail: login.kind === 'device-code' || deviceHooks.has(login.hook ?? '')
        ? `Sign in on ${name}'s page with a one-time code.`
        : login.kind === 'oauth-code' ? `Sign in with your ${name} account in the browser.` : `Connect ${name} with the details it asks for.`,
      options: options.filter((option) => option.method === 'OAuth' || option.method === 'Account'),
    });
  }
  if (ompLoginMethods(login).includes('api-key')) {
    methods.push({
      ...base,
      mode: 'api-key',
      title: 'API key',
      detail: `Paste a ${name} API key.`,
      options: options.filter((option) => option.method === 'API key'),
    });
  }
  return methods;
}

/** Stands in for this Mac's accounts when they have not loaded, so the catalog still lists every provider. */
const noLocalAccounts: DesktopAuthState = { authPath: '', hasAnyAuth: false, providers: [] };

/**
 * Display providers for the auth page, each carrying its OMP models and
 * sign-in policy. Without this Mac's accounts the list comes from the catalog
 * and hosted accounts alone.
 */
export function buildOmpDisplayProviders(
  authState: DesktopAuthState | null,
  snapshots: DisplayAuthSnapshot[],
  catalog: OmpCatalogEntry[],
): { authState: DesktopAuthState | null; providers: AuthDisplayProvider[] } {
  const merged = mergeOmpAuthState(authState ?? noLocalAccounts, snapshots, catalog);
  const catalogById = new Map(catalog.map((item) => [item.id, item]));
  const providers = buildAuthDisplayProviders(merged).map((item) => {
    const entry = catalogById.get(item.id);
    const methods = item.catalogOnly ? catalogMethods(item, entry) : item.methods;
    return {
      ...item,
      methods: methods.map((method) => {
        const methodEntry = catalogById.get(method.providerId);
        const hostedLogins = hostedLoginsFor(method, catalogById);
        return {
          ...method,
          modelIds: methodEntry?.models ?? [],
          defaultModelId: methodEntry?.defaultModel,
          providerName: methodEntry ? ompProviderName(methodEntry.id, methodEntry) : item.label,
          hostedLogins,
          hostedLogin: hostedLogins[0] ?? null,
        };
      }),
      modelCount: entry?.models.length,
      modelIds: entry?.models ?? [],
      defaultModelId: entry?.defaultModel,
      ompAuth: entry?.auth ? { ...entry.auth, acceptsApiKey: ompAcceptsApiKey(entry.auth) } : undefined,
    };
  });
  return { authState: merged, providers };
}
