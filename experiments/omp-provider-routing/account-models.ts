import { fetchCodexModels } from '@kordi/codex-catalog/discovery';
import { PROVIDER_DESCRIPTORS } from '@kordi/codex-catalog/provider-models';
import { ensureCodexClientVersion } from './codex-client-version';
import { hostedCredential } from './hosted-credential';
import type { ProviderMaterial } from './worker';

// The models one hosted account can use now, listed with the account's own
// credential through OMP's discovery (the newer catalog keeps the ChatGPT
// endpoint's client-version handshake current). The server merges the
// listing with the model catalog; the credential never leaves the worker.

export type ListedModel = { id: string; efforts?: string[]; defaultEffort?: string };

/** `complete` is false when the provider has no listing endpoint; its curated models then stay as they are. */
export type AccountListing = { complete: boolean; models: ListedModel[] };

// Some discovery adapters normalize malformed success bodies to an empty
// array. An empty reading must not evict a usable account or catalog.
function completeListing(models: readonly DiscoveredModel[]): AccountListing {
  const rows = models.filter((model) => !model.kind || model.kind === 'text');
  if (!rows.length || rows.some((model) => !model.id?.trim())) throw new Error('listing_failed');
  return { complete: true, models: rows.map(listed) };
}

/** Test seam: the fetch discovery uses. Production uses the guarded global fetch. */
export type ListingDependencies = { fetch?: typeof fetch; timeoutMs?: number };

const LISTING_TIMEOUT_MS = 5_000;

/** The OMP provider id for a stored provider id. */
export function ompProviderId({ provider, payload }: ProviderMaterial): string {
  if (provider === 'codex' || provider === 'openai-codex-device'
    || (provider === 'openai' && payload.apiMode === 'openai-codex-oauth')) return 'openai-codex';
  if (provider === 'google-gemini') return 'google';
  return provider;
}

type DiscoveredModel = { id: string; kind?: string; thinking?: { efforts?: readonly string[]; defaultLevel?: string } };

function listed(model: DiscoveredModel): ListedModel {
  const efforts = model.thinking?.efforts?.filter((effort): effort is string => typeof effort === 'string');
  const defaultEffort = model.thinking?.defaultLevel;
  return {
    id: model.id,
    ...(efforts?.length ? { efforts: [...efforts] } : {}),
    ...(typeof defaultEffort === 'string' ? { defaultEffort } : {}),
  };
}

async function withTimeout<T>(work: (signal: AbortSignal) => Promise<T>, timeoutMs: number): Promise<T> {
  const signal = AbortSignal.timeout(timeoutMs);
  const timedOut = new Promise<never>((_, reject) => {
    signal.addEventListener('abort', () => reject(new Error('listing_failed')), { once: true });
  });
  return Promise.race([work(signal), timedOut]);
}

/**
 * Lists the account's models. Rejects with `credential_missing`,
 * `credential_expired`, `provider_rejected` (the provider refused the
 * credential) or `listing_failed` (unreachable, unreadable or too slow).
 */
export async function listAccountModels(material: ProviderMaterial, dependencies: ListingDependencies = {}): Promise<AccountListing> {
  const { accessToken, expiresAtMs } = material.payload;
  if (accessToken && typeof expiresAtMs === 'number' && expiresAtMs <= Date.now()) throw new Error('credential_expired');
  const provider = ompProviderId(material);
  const credential = await hostedCredential(provider, material.payload);
  if (!credential) throw new Error('credential_missing');
  const timeoutMs = dependencies.timeoutMs ?? LISTING_TIMEOUT_MS;
  if (provider === 'openai-codex') {
    ensureCodexClientVersion();
    const result = await withTimeout((signal) => fetchCodexModels({
      accessToken: credential,
      accountId: material.payload.accountId ?? undefined,
      signal,
      fetchFn: dependencies.fetch,
    }), timeoutMs);
    if (!result) throw new Error('listing_failed');
    if (result.rejectedStatus) throw new Error('provider_rejected');
    return completeListing(result.models);
  }
  const descriptor = PROVIDER_DESCRIPTORS.find((item) => item.providerId === provider);
  const fetchDynamicModels = descriptor?.createModelManagerOptions({ apiKey: credential, fetch: dependencies.fetch }).fetchDynamicModels;
  if (!fetchDynamicModels) return { complete: false, models: [] };
  const models = await withTimeout((signal) => fetchDynamicModels(signal), timeoutMs).catch((error: unknown) => {
    throw error instanceof Error && error.message === 'listing_failed' ? error : new Error('listing_failed');
  });
  if (!models) throw new Error('listing_failed');
  return completeListing(models as readonly DiscoveredModel[]);
}

/** `/models` failures and their statuses; any other failure is `502 listing_failed`. */
const LISTING_FAILURES: ReadonlyMap<string, number> = new Map([
  ['credential_missing', 400],
  ['credential_expired', 502],
  ['provider_rejected', 502],
]);

export function listingFailure(error: unknown): { status: number; error: string } {
  const code = error instanceof Error ? error.message : '';
  const status = LISTING_FAILURES.get(code);
  return status === undefined ? { status: 502, error: 'listing_failed' } : { status, error: code };
}
