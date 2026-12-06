import assert from 'node:assert/strict';
import { test } from 'node:test';

import { createPinActivity, insertPinActivities, type PinActivity } from '../src/pages/chatsPage.pinActivity';
import { isTranscriptEventRow, pinActivityEstimatedHeight, transcriptTimelineTimes } from '../src/pages/chatsPage.timelineTimes';
import type { Message } from '../src/kordi-app/types';

const at = (iso: string) => Date.parse(iso);
const person = (id: string, iso: string, overrides: Partial<Message> = {}): Message => ({
  id, role: 'person', sender: 'Maya', senderType: 'human', text: id, time: '', timestampMs: at(iso), ...overrides,
});
const notice = (id: string, iso: string): Message => person(id, iso, { role: 'system', messageKind: 'system-notice' });
const pin = (id: string, iso: string, sequence: number): PinActivity => ({ ...createPinActivity(id, `${id} activity`, iso)!, sequence });

const messages = [
  person('first', '2026-11-08T18:10:00Z'),
  person('reply', '2026-11-08T18:12:00Z'),
  notice('join', '2026-11-08T18:50:15Z'),
  person('question', '2026-11-08T19:41:00Z'),
  person('answer', '2026-11-08T19:43:00Z'),
  person('thanks', '2026-11-08T19:46:00Z'),
  person('next-day', '2026-11-10T08:32:00Z'),
];
const activities = [
  pin('pin', '2026-11-08T18:50:00Z', 1),
  pin('unpin', '2026-11-08T18:50:00Z', 2),
  pin('repin', '2026-11-08T18:50:30Z', 3),
  pin('few-minutes-later', '2026-11-08T18:53:00Z', 4),
  pin('still-same-period', '2026-11-08T18:57:00Z', 5),
  pin('new-period', '2026-11-08T19:40:00Z', 6),
  pin('between-messages', '2026-11-08T19:44:00Z', 7),
  pin('opens-day', '2026-11-10T08:30:00Z', 8),
];
const timeline = insertPinActivities(messages.map((message, originalIndex) => ({ message, originalIndex })), activities);
const options = { timeZone: 'UTC', now: at('2026-12-05T12:00:00Z'), locales: 'en-US' };
const rowId = (index: number) => {
  const entry = timeline[index];
  return 'pinActivity' in entry ? entry.pinActivity.id : entry.message.id;
};
const labelled = (times: ReturnType<typeof transcriptTimelineTimes>, key: 'dateLabel' | 'timeLabel') =>
  Object.fromEntries(times.flatMap((time, index) => time[key] ? [[rowId(index), time[key]]] : []));

test('chat shows one centered time per period across events and messages', () => {
  const times = transcriptTimelineTimes(timeline, { ...options, threadLayout: false });
  assert.deepEqual(timeline.map((_, index) => rowId(index)), [
    'first', 'reply', 'pin', 'unpin', 'join', 'repin', 'few-minutes-later', 'still-same-period',
    'new-period', 'question', 'answer', 'between-messages', 'thanks', 'opens-day', 'next-day',
  ]);
  // A run in the same minute, events minutes apart, and the messages after an
  // event that opened the period all share its time; only a 30-minute gap or a
  // new day starts another one.
  assert.deepEqual(labelled(times, 'timeLabel'), {
    first: 'Nov 8 18:10',
    pin: 'Nov 8 18:50',
    'new-period': 'Nov 8 19:40',
    'opens-day': 'Nov 10 08:30',
  });
  assert.deepEqual(labelled(times, 'dateLabel'), {});
});

test('threads puts the date divider above the first row of a day and times only events that open a period', () => {
  const times = transcriptTimelineTimes(timeline, { ...options, threadLayout: true });
  assert.deepEqual(labelled(times, 'dateLabel'), { first: 'November 8, 2026', 'opens-day': 'November 10, 2026' });
  // Messages show their own time beside the sender, so only event rows get one.
  assert.deepEqual(labelled(times, 'timeLabel'), { pin: '18:50', 'new-period': '19:40', 'opens-day': '08:30' });
});

test('a join notice that opens a period gets the period time in threads', () => {
  const rows = [person('earlier', '2026-11-08T18:00:00Z'), notice('joined', '2026-11-08T19:00:00Z'), person('hello', '2026-11-08T19:01:00Z')]
    .map((message, originalIndex) => ({ message, originalIndex }));
  const times = transcriptTimelineTimes(rows, { ...options, threadLayout: true });
  assert.deepEqual(times.map(time => time.timeLabel), [null, '19:00', null]);
  assert.deepEqual(times.map(time => time.dateLabel), ['November 8, 2026', null, null]);
});

test('events are rows without their own time and add height only for the labels they show', () => {
  assert.equal(isTranscriptEventRow({ pinActivity: activities[0] }), true);
  assert.equal(isTranscriptEventRow({ message: notice('joined', '2026-11-08T19:00:00Z'), originalIndex: 0 }), true);
  assert.equal(isTranscriptEventRow({ message: person('call', '2026-11-08T19:00:00Z', { callActivity: { event: 'ended', callId: 'call' } as Message['callActivity'] }), originalIndex: 0 }), true);
  assert.equal(isTranscriptEventRow({ message: person('text', '2026-11-08T19:00:00Z'), originalIndex: 0 }), false);
  assert.ok(pinActivityEstimatedHeight(undefined) < pinActivityEstimatedHeight({ dateLabel: null, timeLabel: '18:50' }));
  assert.ok(pinActivityEstimatedHeight({ dateLabel: null, timeLabel: '18:50' }) < pinActivityEstimatedHeight({ dateLabel: 'November 8, 2026', timeLabel: '18:50' }));
});
