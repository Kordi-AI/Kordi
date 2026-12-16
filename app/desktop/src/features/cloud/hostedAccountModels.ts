// One hosted account's models and remaining usage, as the server reads them
// with the account's own credential and merges them with the model catalog
// (`GET /v1/cloud/agent-provider-auth/accounts/{snapshotId}/models`). When the
// server cannot read the provider, it still answers with the catalog's
// curated set, so the reading state only says how current the rows are.

export type ReadingState = 'fresh' | 'stale' | 'failed' | 'none';

export type AccountModelRow = {
  id: string;
  name?: string;
  efforts: string[];
  defaultEffort?: string;
  /** Offered although Kordi has not curated it yet. */
  new: boolean;
};

export type AccountUsageWindow = { label: string; usedPercent: number; resetsAt: number | null };

export type AccountUsage =
  | { kind: 'windows'; windows: AccountUsageWindow[] }
  | { kind: 'usage_based' }
  | { kind: 'none' };

export type HostedAccountModels = {
  catalogVersion: string;
  defaultModel: string | null;
  models: AccountModelRow[];
  /** Curated models the account's listing omitted. */
  unavailable: string[];
  listing: { state: ReadingState; fetchedAt: string | null };
  usage: AccountUsage & { state: ReadingState; fetchedAt: string | null };
};

const readingStates = new Set<ReadingState>(['fresh', 'stale', 'failed', 'none']);

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value);
const stringList = (value: unknown): string[] | null => (
  Array.isArray(value) && value.every((item) => typeof item === 'string') ? value : null
);
const readingState = (value: unknown): ReadingState => (readingStates.has(value as ReadingState) ? (value as ReadingState) : 'none');
const timestamp = (value: unknown) => (typeof value === 'string' ? value : null);

function modelRow(value: unknown): AccountModelRow | null {
  if (!isRecord(value) || typeof value.id !== 'string' || !value.id) return null;
  return {
    id: value.id,
    ...(typeof value.name === 'string' ? { name: value.name } : {}),
    efforts: stringList(value.efforts) ?? [],
    ...(typeof value.defaultEffort === 'string' ? { defaultEffort: value.defaultEffort } : {}),
    new: value.new === true,
  };
}

function usageWindow(value: unknown): AccountUsageWindow | null {
  if (!isRecord(value) || typeof value.label !== 'string' || typeof value.usedPercent !== 'number') return null;
  if (!Number.isFinite(value.usedPercent) || value.usedPercent < 0 || value.usedPercent > 100) return null;
  return { label: value.label, usedPercent: value.usedPercent, resetsAt: typeof value.resetsAt === 'number' ? value.resetsAt : null };
}

function accountUsage(value: unknown): HostedAccountModels['usage'] {
  const record = isRecord(value) ? value : {};
  const reading = { state: readingState(record.state), fetchedAt: timestamp(record.fetchedAt) };
  if (record.kind === 'usage_based') return { kind: 'usage_based', ...reading };
  const windows = Array.isArray(record.windows) ? record.windows.map(usageWindow) : [];
  if (record.kind === 'windows' && windows.length > 0 && windows.every(Boolean)) {
    return { kind: 'windows', windows: windows as AccountUsageWindow[], ...reading };
  }
  return { kind: 'none', ...reading };
}

/** Reads a server response; null when it is not one, so the caller keeps the catalog's rows. */
export function parseHostedAccountModels(value: unknown): HostedAccountModels | null {
  if (!isRecord(value) || typeof value.catalogVersion !== 'string' || !Array.isArray(value.models)) return null;
  const models = value.models.map(modelRow);
  if (!models.every(Boolean)) return null;
  const listing = isRecord(value.listing) ? value.listing : {};
  return {
    catalogVersion: value.catalogVersion,
    defaultModel: typeof value.defaultModel === 'string' ? value.defaultModel : null,
    models: models as AccountModelRow[],
    unavailable: stringList(value.unavailable) ?? [],
    listing: { state: readingState(listing.state), fetchedAt: timestamp(listing.fetchedAt) },
    usage: accountUsage(value.usage),
  };
}
