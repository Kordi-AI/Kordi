import { useMemo } from 'react';
import { createTranscriptTimeSeparatorCache, type TranscriptTimeRow } from '@/features/chat/transcriptTimestamps';
import { formatDesktopClockTime } from '@/lib/time';
import type { PinTimelineEntry } from '@/pages/chatsPage.pinActivity';

export type TimelineEntryTimes = { dateLabel: string | null; timeLabel: string | null };

type TimelineTimeOptions = {
  threadLayout: boolean;
  timeZone: string;
  now: Date | number;
  locales?: Intl.LocalesArgument;
};

type SeparatorCache = ReturnType<typeof createTranscriptTimeSeparatorCache>;

const NO_TIMES: TimelineEntryTimes = { dateLabel: null, timeLabel: null };

/** Pin activity and system notices (joins, calls) carry no time of their own. */
export function isTranscriptEventRow(entry: PinTimelineEntry) {
  return 'pinActivity' in entry || entry.message.role === 'system' || Boolean(entry.message.callActivity);
}

function timelineTimeRow(entry: PinTimelineEntry): TranscriptTimeRow {
  return 'pinActivity' in entry ? { role: 'system', timestampMs: entry.pinActivity.timestampMs } : entry.message;
}

/**
 * One time per period across messages and events, with the message rule: a new
 * period starts on a new day or after a 30-minute gap. Chat shows the time above
 * the row that starts a period. Threads shows the date divider above the first
 * row of a day, and a clock time only above an event row that starts a period,
 * because messages there show their own time beside the sender.
 */
export function transcriptTimelineTimes(
  entries: readonly PinTimelineEntry[],
  { threadLayout, ...options }: TimelineTimeOptions,
  periodCache: SeparatorCache = createTranscriptTimeSeparatorCache(),
  dateCache: SeparatorCache = createTranscriptTimeSeparatorCache(),
): TimelineEntryTimes[] {
  const rows = entries.map(timelineTimeRow);
  const periods = periodCache(rows, options);
  if (!threadLayout) return periods.map((timeLabel) => timeLabel ? { dateLabel: null, timeLabel } : NO_TIMES);
  const dates = dateCache(rows, { ...options, dateOnly: true });
  return entries.map((entry, index) => {
    const timeLabel = periods[index] && isTranscriptEventRow(entry)
      ? formatDesktopClockTime(rows[index].timestampMs!, { timeZone: options.timeZone })
      : null;
    return dates[index] || timeLabel ? { dateLabel: dates[index], timeLabel } : NO_TIMES;
  });
}

export function useTranscriptTimelineTimes(entries: readonly PinTimelineEntry[], options: TimelineTimeOptions) {
  const periodCache = useMemo(() => createTranscriptTimeSeparatorCache(), []);
  const dateCache = useMemo(() => createTranscriptTimeSeparatorCache(), []);
  const { threadLayout, timeZone, now } = options;
  return useMemo(() => {
    const times = transcriptTimelineTimes(entries, { threadLayout, timeZone, now }, periodCache, dateCache);
    return new Map(entries.map((entry, index) => [entry, times[index]]));
  }, [entries, threadLayout, timeZone, now, periodCache, dateCache]);
}

/** Notice row, plus the time and date rows it may carry. */
export function pinActivityEstimatedHeight(times: TimelineEntryTimes | undefined) {
  return 28 + (times?.timeLabel ? 32 : 0) + (times?.dateLabel ? 36 : 0);
}
