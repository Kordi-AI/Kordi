import { expect, test, type Page } from '@playwright/test';

// Every page reached from the navigation rail keeps the Chats spacing: the sidebar list grid, the
// band under the titlebar, the content insets and the Chats Info section labels.
test.use({ viewport: { width: 1480, height: 900 } });

type ListGeometry = Record<string, number>;

declare global {
  interface Window {
    scrollGutterStart(element: Element): number;
  }
}

/**
 * Classic scrollbars reserve a gutter on both edges of the shared scroll area (overlay scrollbars
 * reserve none), so content positions are measured from inside that gutter.
 */
function installScrollGutterStart() {
  window.scrollGutterStart = (element) => {
    for (let node = element.parentElement; node; node = node.parentElement) {
      const style = getComputedStyle(node);
      if (!/auto|scroll/.test(style.overflowY)) continue;
      if (!style.scrollbarGutter.includes('both-edges')) return 0;
      return (node.offsetWidth - node.clientWidth - parseFloat(style.borderLeftWidth) - parseFloat(style.borderRightWidth)) / 2;
    }
    return 0;
  };
}

async function openApp(page: Page) {
  await page.addInitScript(installScrollGutterStart);
  await page.goto('/tests/visual/pageAlignment.html?mode=light');
  await expect(page.locator('[data-chat-channel="contact"] .app-participant-space-row-shell').first()).toBeVisible({ timeout: 15_000 });
}

async function showNav(page: Page, nav: string) {
  await page.locator(`[data-help-target="nav-${nav}"]`).click();
}

/** Positions inside the sidebar list, measured from the list's left edge. */
function listGeometry(page: Page, rowSelector: string) {
  return page.evaluate((selector) => {
    const list = document.querySelector('.app-session-panel .app-sidebar-list-content');
    if (!list) throw new Error('Missing sidebar list');
    const left = list.getBoundingClientRect().left;
    const box = (element: Element | null) => {
      if (!element) throw new Error(`Missing element in ${selector}`);
      return element.getBoundingClientRect();
    };
    const search = box(list.querySelector('.app-workspace-search'));
    const icon = box(list.querySelector('.app-workspace-search svg'));
    const row = list.querySelector(selector);
    const rowBox = box(row);
    const avatar = box(row!.querySelector('.app-sidebar-list-row-avatar, .app-participant-space-row-button > :first-child'));
    const title = box(row!.querySelector('.app-sidebar-list-row-title, .app-participant-space-row-title'));
    const subtitle = box(row!.querySelector('.app-sidebar-list-row-subtitle, .app-participant-space-row-preview'));
    const round = (value: number) => Math.round(value * 10) / 10;
    return {
      titleX: round(box(list.querySelector('h2')).left - left),
      searchX: round(search.left - left),
      searchWidth: round(search.width),
      searchHeight: round(search.height),
      searchIconCenter: round(icon.left + icon.width / 2 - left),
      searchTextX: round(box(list.querySelector('.app-workspace-search input')).left - left),
      rowX: round(rowBox.left - left),
      rowWidth: round(rowBox.width),
      rowHeight: round(rowBox.height),
      avatarX: round(avatar.left - left),
      avatarSize: round(avatar.width),
      avatarTop: round(avatar.top - rowBox.top),
      textX: round(title.left - left),
      titleCenter: round(title.top + title.height / 2 - rowBox.top),
      subtitleX: round(subtitle.left - left),
    } satisfies ListGeometry;
  }, rowSelector);
}

function expectSameGeometry(actual: ListGeometry, reference: ListGeometry) {
  for (const [key, value] of Object.entries(reference)) {
    expect(actual[key], key).toBeCloseTo(value, 0);
  }
}

/** The band under the titlebar and the first content, measured from the main pane's content edge. */
function bandGeometry(page: Page, selectors: { band: string; first: string; action?: string; content: string }) {
  return page.evaluate(({ band, first, action, content }) => {
    const main = document.querySelector('.app-shell-content')!.getBoundingClientRect();
    const left = main.left + 1;
    const box = (selector: string) => {
      const element = document.querySelector(selector);
      if (!element) throw new Error(`Missing ${selector}`);
      return element.getBoundingClientRect();
    };
    const bandElement = document.querySelector(band)!;
    const bandBox = box(band);
    const contentBox = box(content);
    const contentGutter = window.scrollGutterStart(document.querySelector(content)!);
    return {
      height: Math.round(bandBox.height),
      border: getComputedStyle(bandElement).borderBottomColor,
      firstX: Math.round(box(first).left - left),
      // The last action in the band or titlebar ends at the right inset.
      actionInset: action ? Math.round(main.right - [...document.querySelectorAll(action)].at(-1)!.getBoundingClientRect().right) : null,
      contentX: Math.round(contentBox.left - left - contentGutter),
      contentGap: Math.round(contentBox.top - bandBox.bottom),
    };
  }, selectors);
}

function labelStyle(page: Page, selector: string) {
  return page.locator(selector).first().evaluate((element) => {
    const style = getComputedStyle(element);
    return { size: style.fontSize, weight: style.fontWeight, spacing: style.letterSpacing, color: style.color };
  });
}

test('sidebar lists on every rail page use the Chats grid', async ({ page }) => {
  await openApp(page);
  const chats = await listGeometry(page, '.app-participant-space-row-shell:not(.app-participant-space-row-shell-expanded)');
  expect(chats).toMatchObject({ titleX: 7, searchX: 7, searchIconCenter: 25.5, searchTextX: 53, rowX: 7, avatarX: 7, avatarSize: 36, textX: 53, rowHeight: 50 });

  await showNav(page, 'contacts');
  await expect(page.locator('.app-contacts-list-column .app-sidebar-list-row').first()).toBeVisible();
  expectSameGeometry(await listGeometry(page, '.app-contacts-section:last-of-type .app-sidebar-list-row'), chats);
  const heading = await page.locator('.app-contacts-section .app-sidebar-list-heading').first().boundingBox();
  const list = await page.locator('.app-contacts-list-column').boundingBox();
  expect(heading!.x - list!.x).toBeCloseTo(7, 0);
  expect(heading!.height).toBeCloseTo(28, 0);

  await showNav(page, 'agent-chats');
  await expect(page.locator('[data-testid="personal-agent-entry"]')).toBeVisible();
  expectSameGeometry(await listGeometry(page, '[data-testid="personal-agent-entry"]'), chats);
  const session = page.locator('.chat-project-session-list .app-agent-session-row').first();
  const sessionTitle = await session.locator('.app-session-row-title').boundingBox();
  expect(sessionTitle!.x - list!.x).toBeCloseTo(53, 0);
  expect((await session.boundingBox())!.height).toBeCloseTo(32, 0);

  await showNav(page, 'agents');
  await page.getByRole('tab', { name: /^Agents/ }).click();
  await expect(page.locator('.app-agent-studio-agent-row').first()).toBeVisible();
  expectSameGeometry(await listGeometry(page, '.app-agent-studio-agent-row'), chats);
  await expect(page.locator('.app-agent-studio-agent-row[aria-current="true"]')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
});

test('main panes start with the Chats band and content insets', async ({ page }) => {
  await openApp(page);
  const chats = await bandGeometry(page, {
    band: '.app-shell-content .app-chat-pane-header',
    first: '.app-chat-destination-tab-active svg',
    action: '.app-chat-header-actions button',
    content: '.app-transcript-time-separator',
  });
  expect(chats).toMatchObject({ height: 35, firstX: 16, actionInset: 12, contentGap: 20 });

  await showNav(page, 'contacts');
  await page.locator('.app-contacts-section:last-of-type .app-contact-row').nth(1).click();
  await expect(page.locator('.app-contacts-detail-band')).toBeVisible();
  const contact = await bandGeometry(page, { band: '.app-contacts-detail-band', first: '.app-contacts-detail-band svg', content: '.app-contacts-detail-header' });
  expect(contact).toMatchObject({ height: chats.height, border: chats.border, firstX: chats.firstX, contentGap: chats.contentGap });
  await expect(page.locator('.app-contacts-detail-column')).toHaveCSS('padding-left', '16px');
  await expect(page.locator('.app-contacts-detail-column')).toHaveCSS('padding-right', '12px');

  await page.locator('.app-common-ground-row').click();
  await expect(page.locator('.cg-wallet-head')).toBeVisible();
  const grounding = await bandGeometry(page, { band: '.cg-wallet-head', first: '.cg-wallet-head h1', action: '.cg-wallet-head .cg-share-chips', content: '.cg-wallet-col' });
  expect(grounding).toMatchObject({ height: chats.height, border: chats.border, firstX: chats.firstX, actionInset: chats.actionInset, contentGap: chats.contentGap });

  await showNav(page, 'agents');
  await page.getByRole('tab', { name: /^Agents/ }).click();
  await expect(page.locator('.app-factory-inspect-main > .app-agent-studio-header')).toBeVisible();
  const factory = await bandGeometry(page, {
    band: '.app-factory-inspect-main > .app-agent-studio-header',
    first: '.app-factory-inspect-main > .app-agent-studio-header [data-identity-avatar]',
    action: '.app-factory-inspect-edit',
    content: '.app-factory-inspect-section h3',
  });
  expect(factory).toMatchObject({ height: chats.height, border: chats.border, firstX: chats.firstX, actionInset: chats.actionInset, contentX: chats.contentX, contentGap: chats.contentGap });
  await expect(page.locator('.app-factory-inspect-edit')).toHaveCSS('height', '28px');

  await showNav(page, 'digest');
  await expect(page.locator('.digest-row').first()).toBeVisible();
  const digest = await bandGeometry(page, { band: '.digest-header', first: '.digest-header nav button', action: '.digest-header-actions button', content: '.digest-row h3' });
  expect(digest).toMatchObject({ height: chats.height, border: chats.border, firstX: chats.firstX, actionInset: chats.actionInset, contentX: chats.contentX, contentGap: chats.contentGap });
  await expect(page.getByRole('heading', { name: 'Digest', exact: true })).toHaveCount(0);
});

test('the Settings section list uses the sidebar grid and its content the Chats insets', async ({ page }) => {
  await openApp(page);
  const border = await page.locator('.app-shell-content .app-chat-pane-header').evaluate((element) => getComputedStyle(element).borderBottomColor);
  await page.locator('.app-nav-rail-bottom button').last().click();
  await page.getByText('Settings', { exact: true }).first().click();
  const dialog = page.getByRole('dialog', { name: 'Account settings' });
  await expect(dialog).toBeVisible();
  const geometry = await dialog.evaluate((element) => {
    const rail = element.querySelector('.app-cloud-account-settings-rail')!.getBoundingClientRect();
    const box = (selector: string) => element.querySelector(selector)!.getBoundingClientRect();
    const input = element.querySelector('.app-settings-nav input')!;
    const icon = box('.app-settings-nav > label > svg');
    const item = box('.app-settings-nav-item');
    const itemIcon = box('.app-settings-nav-item svg');
    const page = box('.app-cloud-account-settings-page');
    const header = box('.app-cloud-account-settings-header');
    const close = box('.app-cloud-account-settings-header > button');
    const section = box('.app-cloud-account-settings-page h2');
    return {
      railWidth: Math.round(rail.width),
      searchX: Math.round(input.getBoundingClientRect().left - rail.left),
      searchHeight: Math.round(input.getBoundingClientRect().height * 2) / 2,
      searchIconCenter: icon.left + icon.width / 2 - rail.left,
      searchTextX: Math.round(input.getBoundingClientRect().left + parseFloat(getComputedStyle(input).paddingLeft) - rail.left),
      itemHeight: Math.round(item.height),
      itemIconCenter: itemIcon.left + itemIcon.width / 2 - rail.left,
      labelX: Math.round(box('.app-settings-nav-item span').left - rail.left),
      bandHeight: Math.round(header.height),
      closeInset: Math.round(page.right - close.right),
      contentX: Math.round(section.left - page.left - window.scrollGutterStart(element.querySelector('.app-cloud-account-settings-page h2')!)),
      contentGap: Math.round(section.top - header.bottom),
    };
  });
  expect(geometry).toMatchObject({ railWidth: 248, searchX: 7, searchHeight: 33.5, searchTextX: 53, itemHeight: 32, labelX: 53, bandHeight: 35, closeInset: 12, contentX: 16, contentGap: 20 });
  // Icons are centered on the avatar column, as the Chats search icon is (25.5px).
  expect(Math.abs(geometry.searchIconCenter - 25.5)).toBeLessThanOrEqual(0.5);
  expect(Math.abs(geometry.itemIconCenter - 25.5)).toBeLessThanOrEqual(0.5);
  await expect(dialog.locator('.app-cloud-account-settings-header')).toHaveCSS('border-bottom-color', border);
  await expect(dialog.locator('.app-settings-nav-item-active')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
});

test('main-pane section titles use the Chats Info labels', async ({ page }) => {
  await openApp(page);
  await page.locator('.app-chat-destination-tab', { hasText: 'Info' }).first().click();
  const reference = await labelStyle(page, '.app-right-detail-rail .app-detail-kicker');
  expect(reference).toMatchObject({ size: '11px', weight: '600' });

  await showNav(page, 'contacts');
  await page.locator('.app-contacts-section:last-of-type .app-contact-row').nth(1).click();
  await expect(page.locator('.app-contacts-section-label').first()).toBeVisible();
  expect(await labelStyle(page, '.app-contacts-section-label')).toEqual(reference);
  await page.locator('.app-common-ground-row').click();
  await expect(page.locator('.cg-msec').first()).toBeVisible();
  expect(await labelStyle(page, '.cg-msec')).toEqual(reference);

  await showNav(page, 'agents');
  await page.getByRole('tab', { name: /^Agents/ }).click();
  expect(await labelStyle(page, '.app-factory-inspect-section h3')).toEqual(reference);

  await showNav(page, 'digest');
  await expect(page.locator('.digest-agenda h2').first()).toBeVisible();
  expect(await labelStyle(page, '.digest-agenda h2')).toEqual(reference);

  await page.locator('.app-nav-rail-bottom button').last().click();
  await page.getByText('Settings', { exact: true }).first().click();
  expect(await labelStyle(page, '.app-cloud-account-settings-page h2')).toEqual(reference);
});
