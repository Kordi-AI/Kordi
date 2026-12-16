import path from 'node:path';

// Kordi's curated choices on top of OMP's models, read from
// shared/model-catalog/curated.json: which models a provider offers and in
// what order, its default, and family rules that let a newer model of a
// known line through. The Rust crate `kordi-model-catalog` applies the same
// rules to live account listings; keep the two in step.

export type CuratedFamily = {
  /** Anchored pattern with `line` and `version` named groups. */
  match: string;
  /** Efforts a family model gets when no descriptor or listing names them. */
  efforts: string[];
};

export type CuratedProvider = {
  defaultModel: string;
  order: string[];
  families: CuratedFamily[];
};

export type CuratedOverlay = {
  exposeEfforts: string[];
  providers: Record<string, CuratedProvider>;
};

export const CURATED_OVERLAY_PATH = path.join(import.meta.dir, '../../shared/model-catalog/curated.json');

export async function loadCuratedOverlay(file = CURATED_OVERLAY_PATH): Promise<CuratedOverlay> {
  return await Bun.file(file).json() as CuratedOverlay;
}

type FamilyMatch = { line: string; version: number[] };

/** The family line and numeric version of `id` under `family`, or null when the rule does not match. */
export function familyMatch(family: CuratedFamily, id: string): FamilyMatch | null {
  const groups = new RegExp(family.match).exec(id)?.groups;
  if (!groups?.line || !groups.version) return null;
  return { line: groups.line, version: groups.version.split(/[.-]/).map(Number) };
}

/** Compares numeric versions part by part; a missing part counts as 0, so 6 equals 6.0. */
export function compareVersions(left: number[], right: number[]): number {
  for (let index = 0; index < Math.max(left.length, right.length); index += 1) {
    const difference = (left[index] ?? 0) - (right[index] ?? 0);
    if (difference !== 0) return difference;
  }
  return 0;
}

/**
 * A model outside the curated order is offered only when a family rule
 * matches it and it is newer than every curated model of the same line, so
 * older, dated, preview and variant ids stay hidden. Returns its version for
 * ordering, or null when it is not offered.
 */
export function newFamilyModelVersion(provider: CuratedProvider, id: string): number[] | null {
  for (const family of provider.families) {
    const match = familyMatch(family, id);
    if (!match) continue;
    const curated = provider.order
      .map((curatedId) => familyMatch(family, curatedId))
      .filter((item): item is FamilyMatch => item?.line === match.line);
    if (curated.every((item) => compareVersions(match.version, item.version) > 0)) return match.version;
  }
  return null;
}

/**
 * A curated provider's offered models: the curated order (every id must be
 * listed by OMP), then newer family models, newest first. Throws when the
 * overlay names a model OMP does not list, so a typo or a dropped model
 * stops the build.
 */
export function curatedModelOrder(providerId: string, provider: CuratedProvider, listed: readonly string[]): string[] {
  const available = new Set(listed);
  const missing = provider.order.filter((id) => !available.has(id));
  if (missing.length > 0) {
    throw new Error(`curated.json names ${missing.join(', ')} for ${providerId}, which OMP does not list.`);
  }
  if (!provider.order.includes(provider.defaultModel)) {
    throw new Error(`curated.json default ${provider.defaultModel} for ${providerId} is not in its order.`);
  }
  const curated = new Set(provider.order);
  const newer = [...available]
    .filter((id) => !curated.has(id))
    .map((id) => ({ id, version: newFamilyModelVersion(provider, id) }))
    .filter((item): item is { id: string; version: number[] } => item.version !== null)
    .sort((left, right) => compareVersions(right.version, left.version) || (left.id < right.id ? -1 : left.id > right.id ? 1 : 0));
  return [...provider.order, ...newer.map((item) => item.id)];
}
