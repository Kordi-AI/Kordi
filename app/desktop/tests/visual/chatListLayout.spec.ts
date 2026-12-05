import { expect, test } from '@playwright/test';

test('expanded Chats align channel labels with the group and use both lines independently', async ({ page }) => {
  await page.goto('/tests/visual/compactShell.html');
  const panel = page.locator('[data-chat-channel="contact"]');
  const channel = panel.getByTestId('participant-space-session-row').first();
  await expect(channel).toBeVisible();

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
