import type { OmpProviderCatalogResponse } from './providerAuthClient';

// The last model catalog the server served, kept on this device so a later
// launch starts from it and revalidates with its version as the ETag. A copy
// of another schema, or one that does not parse, is ignored, so the bundled
// catalog stands in.

const STORAGE_KEY = 'kordi.modelCatalog.served';
const SCHEMA = 2;

function storage(): Storage | null {
  try {
    return typeof window === 'undefined' ? null : window.localStorage;
  } catch {
    return null;
  }
}

function readable(value: unknown): value is OmpProviderCatalogResponse & { version: string } {
  const catalog = value as Partial<OmpProviderCatalogResponse> | null;
  return Boolean(catalog) && catalog?.schema === SCHEMA && typeof catalog.version === 'string'
    && Array.isArray(catalog.providers) && catalog.providers.some((entry) => Array.isArray(entry?.models) && entry.models.length > 0);
}

export function readServedModelCatalog(store: Storage | null = storage()): (OmpProviderCatalogResponse & { version: string }) | null {
  try {
    const raw = store?.getItem(STORAGE_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    return readable(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

export function writeServedModelCatalog(catalog: OmpProviderCatalogResponse, store: Storage | null = storage()) {
  if (!readable(catalog)) return;
  try {
    store?.setItem(STORAGE_KEY, JSON.stringify(catalog));
  } catch {
    // A full or blocked store only costs the next launch a download.
  }
}
