import { expect, test } from '@playwright/test';

// Renders the list with the app's real stylesheet, where theme-palette.css binds the transient surface token to glass.
for (const theme of ['light', 'dark'] as const) {
  test(`pinned message list is opaque and opens without a focus ring in ${theme}`, async ({ page }) => {
    await page.goto(`/tests/visual/pinnedMessageList.html?theme=${theme}`);
    await page.getByRole('button', { name: 'View all 3 pinned messages' }).click();
    const list = page.getByRole('dialog', { name: 'Pinned messages' });
    await expect(list).toBeVisible();
    await expect(list).toBeFocused();
    const alpha = await list.evaluate((element) => {
      const probe = document.createElement('canvas').getContext('2d')!;
      probe.fillStyle = getComputedStyle(element).backgroundColor;
      probe.fillRect(0, 0, 1, 1);
      return probe.getImageData(0, 0, 1, 1).data[3];
    });
    expect(alpha).toBe(255);
    const unpin = list.getByRole('button', { name: /^Unpin / }).first();
    await expect(unpin).toHaveCSS('opacity', '0');
    await list.locator('.app-pin-list-row').first().hover();
    await expect(unpin).toHaveCSS('opacity', '1');
    await expect(list.locator('.app-pin-list-meta').first()).toHaveText(/^Me·?\s*\S/);
    await expect(list).not.toContainText('Everyone');
    await expect(list).toContainText('Only you');
    await page.keyboard.press('Escape');
    await expect(list).not.toBeVisible();
  });

  test(`pinned banner is a neutral two-line row with one quiet list button in ${theme}`, async ({ page }) => {
    await page.goto(`/tests/visual/pinnedMessageList.html?theme=${theme}`);
    const look = await page.locator('[data-pinned-message-bar]').evaluate((bar) => {
      const rect = (selector: string) => bar.querySelector(selector)!.getBoundingClientRect();
      const css = (selector: string) => getComputedStyle(bar.querySelector(selector)!);
      const probe = document.createElement('span');
      probe.style.color = 'var(--utility-muted-text)';
      bar.append(probe);
      const muted = getComputedStyle(probe).color;
      probe.style.color = 'var(--utility-foreground)';
      const text = getComputedStyle(probe).color;
      probe.remove();
      const box = bar.getBoundingClientRect();
      const button = bar.querySelector('.app-pin-stack-list-button')!;
      return {
        height: box.height,
        background: getComputedStyle(bar).backgroundColor,
        markerInset: rect('.app-pin-stack-markers').left - box.left,
        markerSize: [rect('.app-pin-stack-markers').width, rect('.app-pin-stack-markers').height],
        heading: [css('.app-pin-stack-heading').fontSize, css('.app-pin-stack-heading').fontWeight],
        headingIsText: css('.app-pin-stack-heading').color === text,
        markerIsMuted: css('.app-pin-stack-markers > [data-active="true"]').backgroundColor === muted,
        previewSize: css('.app-pin-stack-preview').fontSize,
        previewIsMuted: css('.app-pin-stack-preview').color === muted,
        button: [button.getBoundingClientRect().width, button.getBoundingClientRect().height, button.querySelectorAll('svg').length],
        buttonIsMuted: getComputedStyle(button).color === muted,
        buttonInset: box.right - button.getBoundingClientRect().right,
      };
    });
    expect(look).toEqual({
      height: 53,
      background: 'rgba(0, 0, 0, 0)',
      markerInset: 16,
      markerSize: [2, 32],
      heading: ['12px', '600'],
      headingIsText: true,
      markerIsMuted: true,
      previewSize: '13px',
      previewIsMuted: true,
      button: [28, 28, 1],
      buttonIsMuted: true,
      buttonInset: 12,
    });
    await expect(page.locator('.app-pin-stack-heading')).toHaveText(/^Pinned message/);
  });
}
