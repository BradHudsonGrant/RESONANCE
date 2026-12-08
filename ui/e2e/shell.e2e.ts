import { expect, type Locator, type Page, test } from '@playwright/test';

test.describe.configure({ mode: 'serial' });

/** Mean brightness, 0 to 1, of the lower quarter of an element as it is painted on screen. */
async function brightness(page: Page, element: Locator): Promise<number> {
  const png = await element.screenshot();
  return page.evaluate(async (data) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = new OffscreenCanvas(image.width, image.height);
    const context = canvas.getContext('2d');
    if (!context) throw new Error('no 2D context');
    context.drawImage(image, 0, 0);
    const top = Math.floor(image.height * 0.75);
    const pixels = context.getImageData(0, top, image.width, image.height - top).data;
    let sum = 0;
    for (const [index, value] of pixels.entries()) if (index % 4 !== 3) sum += value;
    return sum / (pixels.length / 4) / 765;
  }, png.toString('base64'));
}

async function open(page: Page, width: number, height: number) {
  await page.setViewportSize({ width, height });
  await page.goto('/');
  await expect(page.getByRole('navigation', { name: 'Spaces' })).toBeVisible();
}

async function width(element: Locator): Promise<number> {
  const box = await element.boundingBox();
  if (!box) throw new Error('the element is not laid out');
  return Math.round(box.width);
}

const layouts = [
  { width: 1100, height: 700, sidebar: 52, inspector: null },
  { width: 1280, height: 720, sidebar: 52, inspector: 340 },
  { width: 1400, height: 900, sidebar: 256, inspector: 371 },
  { width: 1586, height: 992, sidebar: 256, inspector: 420 },
  { width: 2560, height: 1440, sidebar: 256, inspector: 440 },
  { width: 5120, height: 2160, sidebar: 256, inspector: 440 },
];

for (const layout of layouts) {
  test(`at ${layout.width} by ${layout.height} the shell keeps to the layout rules in both themes`, async ({
    page,
  }) => {
    await open(page, layout.width, layout.height);

    for (const theme of ['dark', 'light'] as const) {
      await page.evaluate((next) => {
        document.documentElement.dataset.theme = next;
      }, theme);

      const sidebar = page.getByRole('navigation', { name: 'Spaces' });
      const inspector = page.getByRole('complementary', { name: 'Inspector' });
      expect(await width(sidebar)).toBe(layout.sidebar);
      await expect(page.getByRole('dialog')).toHaveCount(0);
      if (layout.inspector === null) await expect(inspector).toBeHidden();
      else expect(await width(inspector)).toBe(layout.inspector);

      const search = await page.getByRole('combobox', { name: 'Commands' }).boundingBox();
      const content = await page.getByRole('main').boundingBox();
      const player = await page.getByRole('contentinfo', { name: 'Player' }).boundingBox();
      expect(content && player && Math.abs(content.y + content.height - player.y) <= 1).toBe(true);
      expect(search && content && search.x + search.width <= content.x + content.width).toBe(true);

      const sideways = await page.evaluate(() =>
        [document.documentElement, ...document.querySelectorAll('nav *')].filter(
          (element) => element.scrollWidth > element.clientWidth + 1,
        ),
      );
      expect(sideways).toHaveLength(0);
    }
  });
}

test('sidebar tooltips show whole, beside the sidebar and in the collapsed rail', async ({
  page,
}) => {
  await open(page, 1586, 992);
  await page.getByRole('button', { name: 'Mix', exact: true }).hover();
  const wide = page.getByRole('tooltip', { name: 'Mix 4' });
  await expect(wide).toBeVisible();
  await expect(wide).toBeInViewport({ ratio: 1 });
  expect(await wide.evaluate((tip) => tip.matches(':popover-open'))).toBe(true);

  await open(page, 1280, 720);
  const rail = page.getByRole('button', { name: 'Mix', exact: true });
  await rail.hover();
  const mix = page.getByRole('tooltip', { name: 'Mix 4' });
  await expect(mix).toBeInViewport({ ratio: 1 });
  const [tip, button] = await Promise.all([mix.boundingBox(), rail.boundingBox()]);
  expect(tip && button && tip.x >= button.x + button.width).toBe(true);
});

test('the sidebar and inspector follow their buttons and shortcuts', async ({ page }) => {
  await open(page, 1586, 992);
  const sidebar = page.getByRole('navigation', { name: 'Spaces' });

  await page.getByRole('button', { name: 'Collapse the sidebar' }).click();
  await expect(page.getByRole('button', { name: 'Expand the sidebar' })).toBeVisible();
  expect(await width(sidebar)).toBe(52);
  await page.keyboard.press('[');
  await expect(page.getByRole('button', { name: 'Collapse the sidebar' })).toBeVisible();
  expect(await width(sidebar)).toBe(256);

  const inspector = page.getByRole('complementary', { name: 'Inspector' });
  await page.keyboard.press('i');
  await expect(inspector).toBeHidden();
  await page.keyboard.press('i');
  await expect(inspector).toBeVisible();
  await inspector.getByRole('button', { name: 'Hide the inspector' }).click();
  await expect(inspector).toBeHidden();
});

test('the inspector edge drags, moves from the keyboard, resets and is kept', async ({ page }) => {
  const inspector = page.getByRole('complementary', { name: 'Inspector' });
  const edge = page.getByRole('separator', { name: 'Width of the inspector' });
  const shown = async () => Math.round((await inspector.boundingBox())?.width ?? 0);
  const dragTo = async (x: number) => {
    const box = (await edge.boundingBox())!;
    await page.mouse.move(box.x + 2, box.y + 200);
    await page.mouse.down();
    await page.mouse.move(x + 2, box.y + 200, { steps: 5 });
    await page.mouse.up();
  };

  await page.setViewportSize({ width: 2560, height: 1440 });
  await page.goto('/');
  await expect.poll(shown).toBe(440);
  await dragTo(2560 - 600);
  await expect.poll(shown).toBe(600);
  await dragTo(200);
  await expect.poll(shown).toBe(720);
  await expect(edge).toHaveAttribute('aria-valuenow', '720');

  // A smaller window holds it to half, and a wider sidebar leaves the table its room.
  await page.setViewportSize({ width: 1280, height: 720 });
  await expect.poll(shown).toBe(640);
  await expect(edge).toHaveAttribute('aria-valuemax', '640');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(1280);
  await page.keyboard.press('[');
  await expect.poll(shown).toBe(504);
  await page.keyboard.press('[');

  await dragTo(1280 - 100);
  await expect.poll(shown).toBe(340);
  await edge.focus();
  await page.keyboard.press('ArrowLeft');
  await expect.poll(shown).toBe(348);

  await page.reload();
  await expect.poll(shown).toBe(348);

  await page.setViewportSize({ width: 2560, height: 1440 });
  await edge.dblclick();
  await expect.poll(shown).toBe(440);
  await page.reload();
  await expect.poll(shown).toBe(440);
});

test('below 1280 wide the inspector is a sheet that opens only when asked', async ({ page }) => {
  await open(page, 1100, 700);
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await page.keyboard.press('i');
  const sheet = page.getByRole('dialog', { name: 'Inspector' });
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('complementary', { name: 'Inspector' })).toHaveCount(1);
  await expect(sheet.getByRole('button', { name: 'Close' })).toHaveCount(1);
  await expect(sheet.getByRole('button', { name: 'Hide the inspector' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(sheet).toBeHidden();

  await page.setViewportSize({ width: 1586, height: 992 });
  await expect(page.getByRole('complementary', { name: 'Inspector' })).toBeVisible();
});

test('closing Settings with Escape leaves no tooltip open', async ({ page }) => {
  await open(page, 1586, 992);
  const opener = page.getByRole('button', { name: 'Settings' });
  const openTooltips = page.locator('[role="tooltip"]:popover-open');

  await opener.focus();
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Tab');
  await expect(opener).toBeFocused();
  await expect(openTooltips).toHaveCount(1);

  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog', { name: 'Settings' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(opener).toBeFocused();
  await expect(openTooltips).toHaveCount(0);

  // The pointer still rests on the button when the sheet goes.
  await opener.click();
  await page.keyboard.press('Escape');
  await expect(opener).toBeFocused();
  await page.waitForTimeout(600);
  await expect(openTooltips).toHaveCount(0);
});

test('a sheet closes on a click outside or Escape and gives focus back', async ({ page }) => {
  await open(page, 1586, 992);
  const opener = page.getByRole('button', { name: 'Settings' });
  const settings = page.getByRole('dialog', { name: 'Settings' });

  await opener.click();
  await settings.getByText('Appearance').click();
  await expect(settings).toBeVisible();
  await page.mouse.click(400, 400);
  await expect(settings).toBeHidden();
  await expect(opener).toBeFocused();

  await opener.press('Enter');
  await expect(settings).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(settings).toBeHidden();
  await expect(opener).toBeFocused();
});

test('? lists the shortcuts, outside a text field only', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/');
  const search = page.getByRole('combobox').first();
  await search.focus();
  await page.keyboard.type('?');
  await expect(search).toHaveValue('?');
  const sheet = page.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(sheet).toBeHidden();
  await search.fill('');
  await search.blur();

  await page.keyboard.press('?');
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('searchbox', { name: 'Find a shortcut' })).toBeFocused();
  await page.keyboard.type('favourites');
  await expect(sheet.getByText('Add to or remove from favourites')).toBeVisible();
  await expect(sheet.getByText('Go to Prep')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(sheet).toBeHidden();

  await page.keyboard.press('?');
  await expect(sheet.getByText('Go to Prep')).toBeVisible();
  await page.mouse.click(5, 5);
  await expect(sheet).toBeHidden();
});

test('shortcuts do nothing behind the Settings sheet', async ({ page }) => {
  await open(page, 1586, 992);
  await page.getByRole('button', { name: 'Settings' }).click();
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await expect(settings).toBeVisible();
  for (const key of ['i', '[', '4']) await page.keyboard.press(key);
  await settings.getByRole('button', { name: 'Close' }).click();

  await expect(page.getByRole('complementary', { name: 'Inspector' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Collapse the sidebar' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Library', exact: true })).toHaveAttribute(
    'aria-current',
    'page',
  );
});

test('Mix leaves out the player until the decks arrive in M7', async ({ page }) => {
  await open(page, 1586, 992);
  await page.getByRole('button', { name: 'Mix', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Mix', exact: true })).toHaveAttribute(
    'aria-current',
    'page',
  );
  await expect(page.getByRole('contentinfo', { name: 'Player' })).toHaveCount(0);
});

test('a theme chosen in Settings repaints the canvas art', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' });
  await open(page, 1586, 992);
  const wave = page.locator('nav canvas');
  const settings = page.getByRole('dialog', { name: 'Settings' });

  async function choose(theme: string) {
    await page.getByRole('button', { name: 'Settings' }).click();
    await settings.getByRole('tab', { name: theme }).click();
    await settings.getByRole('button', { name: 'Close' }).click();
    await expect(settings).toBeHidden();
  }

  await choose('Light');
  await expect.poll(() => brightness(page, wave)).toBeGreaterThan(0.6);
  await choose('Dark');
  await expect.poll(() => brightness(page, wave)).toBeLessThan(0.4);
  await choose('System');
  await expect(page.locator('html')).not.toHaveAttribute('data-theme');
});

test('with forced colours the scrub tracks stay distinct', async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active' });
  await open(page, 1586, 992);

  const track = await page
    .getByRole('slider', { name: 'Scrub' })
    .evaluate(
      (input) =>
        getComputedStyle(input.previousElementSibling?.previousElementSibling as Element)
          .borderTopStyle,
    );
  expect(track).toBe('solid');
});

test('a provider key saved in Settings shows as configured, then clears', async ({ page }) => {
  await open(page, 1586, 992);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const settings = page.getByRole('dialog', { name: 'Settings' });
  const acoustid = settings.getByRole('group', { name: 'AcoustID application key' });
  await expect(acoustid.getByText('Not set')).toBeVisible();

  const field = acoustid.getByLabel('AcoustID application key');
  await expect(field).toHaveAttribute('type', 'password');
  await field.fill('e2e-test-key');
  await field.press('Enter');
  await expect(acoustid.getByText('Configured')).toBeVisible();
  await expect(field).toHaveValue('');

  await settings.getByRole('button', { name: 'Close' }).click();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(acoustid.getByText('Configured')).toBeVisible();

  await acoustid.getByRole('button', { name: 'Clear AcoustID key' }).click();
  await expect(acoustid.getByText('Not set')).toBeVisible();

  const verifyToggle = settings.getByRole('checkbox', {
    name: 'Verify uncertain matches against 30 s audio previews',
  });
  await expect(verifyToggle).toBeChecked();
  await verifyToggle.uncheck();
  await expect(verifyToggle).not.toBeChecked();
  await settings.getByRole('button', { name: 'Close' }).click();

  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(
    settings.getByRole('checkbox', {
      name: 'Verify uncertain matches against 30 s audio previews',
    }),
  ).not.toBeChecked();
  await settings.getByRole('button', { name: 'Close' }).click();
});

test('Prep has no horizontal page overflow at compact desktop viewports in both themes', async ({
  page,
}) => {
  for (const scheme of ['dark', 'light'] as const) {
    await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' });
    for (const [width, height] of [[1100, 700] as const, [760, 480] as const]) {
      await open(page, width, height);
      await page.getByRole('button', { name: 'Prep', exact: true }).click();
      await expect(page.getByRole('toolbar', { name: 'Prep controls' })).toBeVisible();
      await expect(page.getByRole('combobox', { name: 'Filter tracks' })).toHaveValue('');
      await expect(page.getByRole('combobox', { name: 'Commands' })).toBeHidden();
      await page.keyboard.press('Control+k');
      await expect(page.getByRole('combobox', { name: 'Commands' })).toBeFocused();
      await page.keyboard.press('Escape');
      await expect(page.getByRole('combobox', { name: 'Commands' })).toBeHidden();
      await expect(page.getByRole('slider', { name: 'Confidence threshold' })).toHaveCount(0);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
      );
      expect(overflow).toBe(false);
    }
  }
});
