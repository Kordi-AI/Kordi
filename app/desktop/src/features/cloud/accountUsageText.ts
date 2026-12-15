import type { HostedAccountModels } from './hostedAccountModels';

// How much of an account's usage is left, in one line for its account row:
// "5-hour 72% left · Weekly 41% left", "Weekly limit reached · resets Mon
// 9:00 AM", or "Usage-based" for an API key. Only what the provider reported
// is shown: a window whose reset has passed is dropped, because its number no
// longer holds, and a reading older than an hour says when it was taken.

const HOUR_MS = 60 * 60 * 1000;
const DAY_MS = 24 * HOUR_MS;

function sameDay(left: Date, right: Date) {
  return left.getFullYear() === right.getFullYear() && left.getMonth() === right.getMonth() && left.getDate() === right.getDate();
}

/** "4:20 PM" today, "Mon 9:00 AM" within a week, else "Dec 21". */
export function usageTime(at: number, now: number, locale?: string) {
  const date = new Date(at);
  const time = date.toLocaleTimeString(locale, { hour: 'numeric', minute: '2-digit' });
  if (sameDay(date, new Date(now))) return time;
  if (Math.abs(at - now) < 7 * DAY_MS) return `${date.toLocaleDateString(locale, { weekday: 'short' })} ${time}`;
  return date.toLocaleDateString(locale, { month: 'short', day: 'numeric' });
}

export function accountUsageText(usage: HostedAccountModels['usage'] | null | undefined, now = Date.now(), locale?: string): string | null {
  if (!usage) return null;
  if (usage.kind === 'usage_based') return 'Usage-based';
  if (usage.kind !== 'windows') return null;
  const windows = usage.windows.filter((window) => window.resetsAt === null || window.resetsAt > now);
  if (windows.length === 0) return null;
  const reached = windows.find((window) => window.usedPercent >= 100);
  let text = reached
    ? `${reached.label} limit reached${reached.resetsAt ? ` · resets ${usageTime(reached.resetsAt, now, locale)}` : ''}`
    : windows.map((window) => `${window.label} ${Math.max(0, Math.round(100 - window.usedPercent))}% left`).join(' · ');
  const fetchedAt = usage.fetchedAt ? Date.parse(usage.fetchedAt) : Number.NaN;
  if (Number.isFinite(fetchedAt) && now - fetchedAt > HOUR_MS) text += ` · as of ${usageTime(fetchedAt, now, locale)}`;
  return text;
}
