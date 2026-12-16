import { expect, test } from '@playwright/test';

test('expanded Chats align channel labels with the group and use both lines independently', async ({ page }) => {
  await page.goto('/tests/visual/compactShell.html?channels=2');
  const panel = page.locator('[data-chat-channel="contact"]');
  const channel = panel.locator('[data-testid="participant-space-session-row"][aria-current="true"]');
  await expect(channel).toBeVisible();
  await expect(panel.getByTestId('participant-space-session-row')).toHaveCount(2);
  await expect(page.locator('.app-chat-header-title')).toHaveText('Synthetic design team / # Channel 1');

  const bounds = async (selector: string) => {
    const rect = await panel.locator(selector).first().boundingBox();
    if (!rect) throw new Error(`Missing visible Chats element: ${selector}`);
    return rect;
  };
  const search = await bounds('.app-workspace-search');
  const avatar = await bounds('.app-participant-space-row-button > :first-child');
  const title = await bounds('.app-participant-space-row-title');
  const input = await bounds('.app-workspace-search input');
  const label = await bounds('.app-participant-space-session-title');
  const preview = await bounds('.app-participant-space-row-preview');
  const time = await bounds('.app-session-meta-time');
  const actions = await bounds('.app-participant-space-row-actions');

  expect(avatar.x).toBeCloseTo(search.x, 0);
  expect(input.x).toBeCloseTo(title.x, 0);
  expect(label.x).toBeCloseTo(title.x, 0);
  expect(preview.x + preview.width).toBeGreaterThan(actions.x);
  expect(preview.x + preview.width).toBeLessThan(time.x);
  expect(Math.abs(preview.y + preview.height / 2 - time.y - time.height / 2)).toBeLessThan(2);
  await expect(channel).toHaveAttribute('aria-current', 'true');
  await expect(channel).toContainText('# ');
  await expect(channel).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await expect(channel.locator('.app-participant-space-session-title')).toHaveCSS('font-weight', '500');
  expect(await channel.evaluate(el => getComputedStyle(el, '::after').content)).toBe('none');

  const group = panel.locator('.app-participant-space-row-shell').first();
  const button = group.getByTestId('participant-space-row');
  await button.hover();
  await expect(button).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await expect(group).not.toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
});

test('a single group row opens directly and still offers channel creation', async ({ page }) => {
  await page.goto('/tests/visual/compactShell.html');
  const row = page.getByTestId('participant-space-row');
  await row.click();
  await expect(row).toHaveAttribute('aria-current', 'true');
  await expect(row).not.toHaveAttribute('aria-expanded');
  await expect(page.getByTestId('participant-space-session-row')).toHaveCount(0);
  await expect(page.locator('[data-participant-space-toggle-button]')).toHaveCount(0);
  await expect(page.locator('.app-chat-header-title')).toHaveText('Synthetic design team');
  await expect(page.locator('[data-chat-session-title-rename]')).toHaveCount(0);
  await page.getByRole('button', { name: 'Open group management' }).click();
  await page.getByRole('button', { name: 'Create channel' }).click();
  await expect(page.getByRole('textbox', { name: 'Channel name' })).toBeVisible();
});
