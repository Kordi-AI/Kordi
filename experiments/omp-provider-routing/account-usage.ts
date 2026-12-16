import { resolveUsedFraction, type UsageReport } from '@oh-my-pi/pi-ai';
import { defaultUsageProvider } from '@oh-my-pi/pi-ai/usage/registry';
import { ompProviderId } from './account-models';
import { ensureCodexClientVersion } from './codex-client-version';
import type { ListingDependencies } from './account-models';
import type { ProviderMaterial } from './worker';

// How much of one hosted account's usage is left, read with the account's own
// credential through OMP's usage readers (the ChatGPT Codex usage endpoint,
// Claude's subscription usage endpoint, and others OMP knows). Only
// account-wide windows the provider reported are returned; nothing is derived
// or estimated.

export type UsageWindow = { label: string; usedPercent: number; resetsAt: number | null };

/**
 * `windows`: the provider reported account-wide windows. `usage_based`: an API
 * key, which has no quota. `none`: the provider reports nothing Kordi can show.
 */
export type AccountUsage =
  | { kind: 'windows'; windows: UsageWindow[] }
  | { kind: 'usage_based' }
  | { kind: 'none' };

const USAGE_TIMEOUT_MS = 5_000;
const HOUR_MS = 60 * 60 * 1000;
const DAY_MS = 24 * HOUR_MS;

/** "5-hour", "Daily", "Weekly", "Monthly", or the length in hours or days. */
export function windowLabel(durationMs: number): string {
  if (durationMs === DAY_MS) return 'Daily';
  if (durationMs === 7 * DAY_MS) return 'Weekly';
  if (durationMs >= 28 * DAY_MS && durationMs <= 31 * DAY_MS) return 'Monthly';
  if (durationMs % DAY_MS === 0) return `${durationMs / DAY_MS}-day`;
  return `${Math.round(durationMs / HOUR_MS)}-hour`;
}

/** The account-wide windows of a report, shortest first; model-scoped and credit rows are left out. */
export function accountWindows(report: UsageReport): UsageWindow[] {
  const windows = new Map<string, UsageWindow & { durationMs: number }>();
  for (const limit of report.limits) {
    const durationMs = limit.window?.durationMs;
    if (limit.scope.shared !== true || limit.scope.tier || limit.scope.modelId || !durationMs) continue;
    const used = resolveUsedFraction(limit);
    if (used === undefined || !Number.isFinite(used)) continue;
    const label = windowLabel(durationMs);
    if (windows.has(label)) continue;
    windows.set(label, {
      label,
      usedPercent: Math.min(100, Math.max(0, Math.round(used * 1000) / 10)),
      resetsAt: limit.window?.resetsAt ?? null,
      durationMs,
    });
  }
  return [...windows.values()]
    .sort((left, right) => left.durationMs - right.durationMs)
    .map(({ durationMs: _durationMs, ...window }) => window);
}

/** Rejects with `usage_failed` when the provider has a usage reader but it could not be read. */
export async function readAccountUsage(material: ProviderMaterial, dependencies: ListingDependencies = {}): Promise<AccountUsage> {
  const { apiKey, accessToken, accountId } = material.payload;
  if (!accessToken) return apiKey ? { kind: 'usage_based' } : { kind: 'none' };
  const { expiresAtMs } = material.payload;
  if (typeof expiresAtMs === 'number' && expiresAtMs <= Date.now()) throw new Error('usage_failed');
  const provider = ompProviderId(material);
  const reader = defaultUsageProvider(provider as Parameters<typeof defaultUsageProvider>[0]);
  const params = {
    provider: provider as Parameters<typeof defaultUsageProvider>[0],
    credential: { type: 'oauth' as const, accessToken, ...(accountId ? { accountId } : {}) },
    signal: AbortSignal.timeout(dependencies.timeoutMs ?? USAGE_TIMEOUT_MS),
  };
  if (!reader || (reader.supports && !reader.supports(params))) return { kind: 'none' };
  if (provider === 'openai-codex') ensureCodexClientVersion();
  const report = await reader.fetchUsage(params, { fetch: dependencies.fetch ?? globalThis.fetch })
    .catch(() => null);
  if (!report) throw new Error('usage_failed');
  const windows = accountWindows(report);
  return windows.length > 0 ? { kind: 'windows', windows } : { kind: 'none' };
}
