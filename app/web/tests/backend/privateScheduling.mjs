// Invoked by the ignored private_scheduling_browser_approval Rust integration test.
// Each browser owns a separate real cookie session on the disposable server.
import { chromium, expect } from '@playwright/test';
import process from 'node:process';

const origin = new URL(process.env.KORDI_CLOUD_PUBLIC_BASE_URL);
if (origin.hostname !== '127.0.0.1')
  throw new Error('Use a disposable loopback server.');
const group = process.env.SCHEDULING_TEST_GROUP;
const chatUrl = new URL('/app/chats/' + encodeURIComponent(group), origin).href;
const cardsUrl = new URL('/v1/cloud/context-sharing', origin);
cardsUrl.searchParams.set('sessionId', group);
const browser = await chromium.launch();
try {
  const people = [];
  const accounts = new Map();
  for (const email of JSON.parse(process.env.SCHEDULING_TEST_EMAILS)) {
    const context = await browser.newContext();
    await context.route('**/*', (route) =>
      new URL(route.request().url()).origin === origin.origin
        ? route.continue()
        : route.abort(),
    );
    const login = await context.request.post(
      new URL('/v1/cloud/auth/web/login', origin).href,
      {
        headers: { origin: origin.origin },
        data: { email, password: process.env.SCHEDULING_TEST_PASSWORD },
      },
    );
    expect(login.status()).toBe(200);
    const page = await context.newPage();
    accounts.set(page, (await login.json()).account.accountId);
    const loaded = page.waitForResponse(
      (response) => response.url() === cardsUrl.href,
    );
    await page.goto(chatUrl);
    expect((await loaded).status()).toBe(200);
    people.push(page);
  }
  const [owner, peer, observer] = people;
  const personal = process.env.CONTEXT_TEST_CASE === 'health';
  const card = (page) =>
    page.getByRole('region', { name: personal ? 'Personal context request' : 'Private scheduling request' });
  const onlyInGroup = async (page) => {
    const snapshot = await page.evaluate(
      async ({ url, account }) => {
        const response = await fetch(url, {
          headers: { 'X-Kordi-Web-Account': account },
        });
        return response.json();
      },
      { url: cardsUrl.href, account: accounts.get(page) },
    );
    expect(snapshot).toEqual([]);
    await expect(card(page)).toHaveCount(0);
  };
  await onlyInGroup(peer);
  await onlyInGroup(observer);
  if (personal) {
    await card(owner).getByRole('button', { name: 'Allow one private review' }).click();
    await card(owner).getByRole('button', { name: 'I prefer step-free access.' }).click();
    const exact = 'Please choose a step-free venue.';
    await card(owner).getByRole('textbox').fill(exact);
    await onlyInGroup(peer);
    await onlyInGroup(observer);
    await card(owner).getByRole('button', { name: 'Share approved text' }).click();
    await expect(card(peer).getByText(exact)).toBeVisible({ timeout: 15000 });
    await expect(card(peer)).not.toContainText('I prefer step-free access.');
    await onlyInGroup(observer);
    await card(owner).getByRole('button', { name: 'Stop access' }).click();
    await expect(card(peer)).toHaveCount(0, { timeout: 15000 });
    await onlyInGroup(peer);
  } else {
    const disclosure = card(owner)
      .locator('summary')
      .filter({ hasText: 'Private to your Kordi' });
    await disclosure.focus();
    await disclosure.press('Enter');
    await expect(
      card(owner).getByText('I prefer afternoon meetings.'),
    ).toBeVisible();
    await card(owner).getByRole('button', { name: 'Allow once' }).click();
    await expect(card(owner).getByText('Share these two times?')).toBeVisible();
    await onlyInGroup(peer);
    await card(owner)
      .getByRole('button', { name: /^Share with / })
      .click();
    await expect(card(peer).getByRole('radio')).toHaveCount(2, {
      timeout: 15000,
    });
    await expect(card(peer)).not.toContainText('I prefer afternoon meetings.');
    await onlyInGroup(observer);
    await card(peer).getByRole('radio').first().check();
    await card(peer)
      .getByRole('button', { name: /^Approve for / })
      .click();
    await expect(
      card(owner).getByRole('button', { name: /^Send to / }),
    ).toBeVisible({ timeout: 15000 });
    await card(owner)
      .getByRole('button', { name: /^Send to / })
      .click();
    await expect(card(owner).getByText('Agreed time sent')).toBeVisible();
    await observer.reload();
    await expect(
      observer
        .getByRole('region', { name: 'Conversation messages' })
        .getByText(/^Agreed meeting time:/),
    ).toHaveCount(1);
    await onlyInGroup(observer);
  }
} finally {
  await browser.close();
}
