import { expect, test, type Page } from '@playwright/test';

const fixture = '/tests/visual/transcriptEventTimes.html';
test.use({ timezoneId: 'UTC', viewport: { width: 1200, height: 1600 } });

// Per rendered row: whether it is an event, then its date dividers and times.
async function timesByRow(page: Page) {
  return page.locator('[data-transcript-window-item]').evaluateAll(rows => rows.map(row => [
    row.querySelector('[data-pin-activity], .app-system-notice-row') ? 'event' : 'message',
    row.querySelectorAll('[data-transcript-date-divider]').length,
    row.querySelectorAll('[data-transcript-time-separator]').length,
  ]));
}

const rows = [
  'first', 'reply', 'pin', 'unpin', 'join', 'repin', 'few-minutes-later', 'same-period',
  'new-period', 'question', 'answer', 'between-messages', 'thanks', 'opens-day', 'next-day',
];
const kind = (id: string) => ['first', 'reply', 'question', 'answer', 'thanks', 'next-day'].includes(id) ? 'message' : 'event';

test('Chat shows one centered time per period across events and messages', async ({ page }) => {
  for (const theme of ['light', 'dark']) {
    await page.goto(`${fixture}?theme=${theme}&layout=chat`);
    await expect(page.locator('[data-transcript-time-separator]')).toHaveText([/18:10$/, /18:50$/, /19:40$/, /08:30$/]);
    await expect(page.locator('[data-transcript-date-divider]')).toHaveCount(0);
    const opening = new Set(['first', 'pin', 'new-period', 'opens-day']);
    expect(await timesByRow(page)).toEqual(rows.map(id => [kind(id), 0, opening.has(id) ? 1 : 0]));
  }
});

test('Threads puts each date divider above the first row of its day and times only events that open a period', async ({ page }) => {
  for (const theme of ['light', 'dark']) {
    await page.goto(`${fixture}?theme=${theme}&layout=threads`);
    await expect(page.locator('[data-transcript-date-divider]')).toHaveText(['November 8, 2026', 'November 10, 2026']);
    await expect(page.locator('[data-transcript-time-separator]')).toHaveText(['18:50', '19:40', '08:30']);
    const days = new Set(['first', 'opens-day']);
    const times = new Set(['pin', 'new-period', 'opens-day']);
    expect(await timesByRow(page)).toEqual(rows.map(id => [kind(id), days.has(id) ? 1 : 0, times.has(id) ? 1 : 0]));
  }
});
