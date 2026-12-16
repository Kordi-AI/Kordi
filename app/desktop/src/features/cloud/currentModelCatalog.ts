import { loadPinnedOmpCatalog, refreshOmpCatalog, type OmpCatalog } from '@/kordi-app/auth/ompCatalog';
import { createCloudProviderAuthApi } from './providerAuthClient';
import { readServedModelCatalog } from './servedModelCatalogCache';

// The newest model catalog this app can read: the served one, else the last
// served copy saved on this device, else the one bundled with the app. It is
// revalidated at launch, when asked (after sign-in), and otherwise at most
// every six hours; a failure keeps the copy already in use.

export const MODEL_CATALOG_REVALIDATE_MS = 6 * 60 * 60 * 1000;

let current: OmpCatalog | null = null;
let checkedAt = 0;
let inflight: Promise<OmpCatalog> | null = null;

export function loadCurrentModelCatalog(force = false): Promise<OmpCatalog> {
  if (inflight) return inflight;
  if (current && !force && Date.now() - checkedAt < MODEL_CATALOG_REVALIDATE_MS) return Promise.resolve(current);
  inflight = (async () => {
    let catalog = current ?? await loadPinnedOmpCatalog();
    const saved = readServedModelCatalog();
    if (saved && saved.version !== catalog.version) catalog = await refreshOmpCatalog(catalog, () => Promise.resolve(saved));
    current = await refreshOmpCatalog(catalog, () => createCloudProviderAuthApi().ompProviderCatalog());
    checkedAt = Date.now();
    return current;
  })().finally(() => { inflight = null; });
  return inflight;
}
