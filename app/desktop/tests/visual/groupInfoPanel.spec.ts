import { expect, test, type Page } from '@playwright/test';

// Group Info (GroupDetailsDialog): the admin's inline rename, the Manage level
// with Close group, and the member view without Manage. Synthetic data only.

async function settle(page: Page) {
  await page.waitForFunction(() => document.getAnimations().every((animation) => animation.playState !== 'running'));
}

function panel(page: Page) {
  return page.locator('[data-group-management-surface="popover"]');
}

for (const theme of ['light', 'dark'] as const) {
  test(`group Info for an admin: rename in place, Manage, Close (${theme})`, async ({ page }, testInfo) => {
    await page.goto(`/tests/visual/groupInvitationGallery.html?theme=${theme}&mode=admin`);
    await expect(page.locator('body[data-visual-ready="true"]')).toBeVisible();
    const info = panel(page);
    await expect(info.getByText('Group name', { exact: true })).toHaveCount(0);
    await expect(info.getByRole('button', { name: 'Close group', exact: true })).toHaveCount(0);
    await expect(info.getByRole('button', { name: 'Leave group' })).toHaveCount(0);
    await expect(info.getByRole('button', { name: 'Video chat', exact: true })).toBeVisible();

    // Presence: an online person's name takes the accent, described for assistive tech; others stay plain.
    const maya = info.getByRole('button', { name: /^Maya Chen, / });
    await expect(maya).toHaveAttribute('aria-description', 'online');
    await expect(maya.locator('[title="Maya Chen"]')).toHaveClass(/app-contacts-presence-online/);
    await expect(info.getByRole('button', { name: /^Ethan Park, / })).not.toHaveAttribute('aria-description', 'online');
    await expect(info.getByRole('button', { name: /^Me, / })).not.toHaveAttribute('aria-description', 'online');

    await info.locator('.app-group-profile-actions').getByRole('button', { name: 'Add people' }).click();
    // Add people rows carry the Contacts presence line in place of the handle.
    const addRows = info.getByLabel('Contacts available to add');
    await expect(addRows.getByRole('button', { name: /Hana Mori/ }).getByText('online', { exact: true })).toBeVisible();
    await expect(addRows.getByRole('button', { name: /Jonah Weiss/ }).getByText('last seen 25 minutes ago')).toBeVisible();
    await info.getByRole('button', { name: 'Back' }).click();
    await settle(page);
    await info.screenshot({ path: testInfo.outputPath(`group-info-main-admin-${theme}.png`) });

    // Rename: the input takes the title's place without moving anything.
    const title = info.getByRole('button', { name: 'Rename Product Team' });
    const metaLine = info.getByText(/members · /);
    const metaTop = (await metaLine.boundingBox())!.y;
    await title.click();
    const input = info.getByRole('textbox', { name: 'Group name' });
    await expect(input).toBeFocused();
    await expect(input).toHaveValue('Product Team');
    const save = info.getByRole('button', { name: 'Save name' });
    await expect(save).toBeDisabled();
    // The input and title can use different subpixel font metrics in WebKit.
    expect(Math.abs((await metaLine.boundingBox())!.y - metaTop)).toBeLessThan(0.5);
    await input.fill('');
    await expect(save).toBeDisabled();
    await input.fill('Launch crew');
    await expect(save).toBeEnabled();
    await settle(page);
    await info.screenshot({ path: testInfo.outputPath(`group-info-rename-${theme}.png`) });
    await page.keyboard.press('Escape');
    await expect(input).toHaveCount(0);
    await expect(info).toBeVisible();

    // Manage: a second level with Back, a title, a divider and Close group.
    await info.locator('.app-group-profile-actions').getByRole('button', { name: 'Manage' }).click();
    await expect(info.getByRole('button', { name: 'Back' })).toBeFocused();
    const dissolve = info.getByRole('button', { name: 'Close group', exact: true });
    await expect(dissolve).toBeVisible();
    await settle(page);
    await info.screenshot({ path: testInfo.outputPath(`group-info-manage-${theme}.png`) });
    await page.keyboard.press('Escape');
    await expect(dissolve).toHaveCount(0);
    await expect(info.locator('.app-group-profile-actions').getByRole('button', { name: 'Manage' })).toBeFocused();

    await info.locator('.app-group-profile-actions').getByRole('button', { name: 'Manage' }).click();
    await info.getByRole('button', { name: 'Close group', exact: true }).click();
    const confirm = page.getByRole('dialog', { name: 'Close Product Team?' });
    await expect(confirm).toBeVisible();
    await expect(confirm.getByText('Everyone keeps the history. No one can send messages.')).toBeVisible();
    await expect(confirm.getByRole('button', { name: 'Cancel' })).toBeFocused();
    await settle(page);
    await page.screenshot({ path: testInfo.outputPath(`group-info-dissolve-confirm-${theme}.png`) });
    await page.keyboard.press('Escape');
    await expect(confirm).toHaveCount(0);
    await expect(info.getByRole('button', { name: 'Close group', exact: true })).toBeVisible();
    await info.getByRole('button', { name: 'Close group', exact: true }).click();
    await page.getByRole('dialog', { name: 'Close Product Team?' }).getByRole('button', { name: 'Close group', exact: true }).click();
    await expect(page.locator('body[data-dissolved="true"]')).toHaveCount(1);
  });

  test(`group Info for a member: no Manage or rename, leave from the own tile (${theme})`, async ({ page }, testInfo) => {
    await page.goto(`/tests/visual/groupInvitationGallery.html?theme=${theme}&mode=nonadmin`);
    await expect(page.locator('body[data-visual-ready="true"]')).toBeVisible();
    const info = panel(page);
    await expect(info.locator('.app-group-profile-actions').getByRole('button', { name: 'Manage' })).toHaveCount(0);
    await expect(info.getByRole('button', { name: /^Rename / })).toHaveCount(0);
    await expect(info.getByRole('button', { name: 'Leave group' })).toHaveCount(0);
    await expect(info.getByRole('button', { name: 'Close group', exact: true })).toHaveCount(0);
    await settle(page);
    await info.screenshot({ path: testInfo.outputPath(`group-info-main-member-${theme}.png`) });

    await info.getByRole('button', { name: 'Me, member' }).click();
    await info.getByRole('button', { name: 'Leave group' }).click();
    await expect(info.getByText('Leave this group?')).toBeVisible();
    await settle(page);
    await info.screenshot({ path: testInfo.outputPath(`group-info-member-leave-${theme}.png`) });
  });
}

test('submenu navigation returns focus with motion enabled or reduced', async ({ page }) => {
  await page.goto('/tests/visual/groupInvitationGallery.html?mode=admin');
  const info = panel(page);
  const add = info.locator('[data-group-profile-action="add-people"]');
  for (const reducedMotion of ['no-preference', 'reduce'] as const) {
    await page.emulateMedia({ reducedMotion });
    await add.click();
    await info.getByRole('tab', { name: 'Invite link' }).click();
    await expect(info.getByRole('tab', { name: 'Invite link' })).toHaveAttribute('aria-selected', 'true');
    await info.getByRole('button', { name: 'Back' }).click();
    await expect(add).toBeFocused();
    await expect(page.locator('html')).not.toHaveClass(/group-menu-transition/);
  }
});

test('late Grounding rows leave the Add people panel and existing controls in place', async ({ page }) => {
  await page.setViewportSize({ width: 1480, height: 980 });
  await page.goto('/tests/visual/groupInvitationGallery.html?mode=admin&grounding=deferred');
  const info = panel(page);
  await info.locator('[data-group-profile-action="add-people"]').click();
  const contacts = info.getByLabel('Contacts available to add');
  await expect(contacts.getByRole('button')).toHaveCount(2);
  await expect(info.getByRole('button', { name: 'Select people to add' })).toBeVisible();
  await expect(page.locator('body')).toHaveAttribute('data-grounding-requested', 'true');
  await settle(page);

  const changed = await info.evaluate(async (element) => {
    const controls = [
      element,
      element.querySelector('input[type="search"]')!,
      ...element.querySelectorAll('[aria-label="Contacts available to add"] button'),
      [...element.querySelectorAll('button')].find((button) => button.textContent === 'Select people to add')!,
    ];
    const positions = () => controls.map((control) => {
      const { x, y, width, height } = control.getBoundingClientRect();
      return [x, y, width, height];
    });
    const before = positions();
    let movement: { before: number[][]; after: number[][] } | undefined;
    let framesWithGrounding = 0;
    document.dispatchEvent(new Event('visual-grounding-ready'));
    for (let frame = 0; frame < 120 && framesWithGrounding < 6; frame += 1) {
      await new Promise(requestAnimationFrame);
      const after = positions();
      if (JSON.stringify(after) !== JSON.stringify(before)) movement ??= { before, after };
      if (element.querySelector('[aria-label="People from Grounding"]')) framesWithGrounding += 1;
    }
    return movement;
  });

  const grounding = info.getByLabel('People from Grounding');
  await expect(grounding.getByRole('button')).toHaveCount(12);
  expect(changed).toBeUndefined();
  await grounding.getByRole('button', { name: /Grounding person 12/ }).click();
  await expect(info.getByRole('button', { name: 'Invite 1 person' })).toBeInViewport();
});
