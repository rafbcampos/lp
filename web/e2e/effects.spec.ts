import type { Locator, Page } from '@playwright/test';
import {
  centre,
  drag,
  expect,
  fingersOn,
  follow,
  peak,
  startBlank,
  startSong,
  stopAndWait,
  test,
  turn,
} from './support.ts';

async function startTwoTracks(page: Page): Promise<void> {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await expect(page.getByTestId('track-1')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('effects').click();
  await expect(page.getByTestId('effects-screen')).toBeVisible();
}

async function add(page: Page, chain: string, slot: number, module: string): Promise<Locator> {
  await page.getByTestId(`socket-${chain}-${slot}`).click();
  await page.getByTestId(`add-${module}`).click();
  const tile = page.getByTestId(`slot-${chain}-${slot}`);
  await expect(tile).toHaveAttribute('data-module', module);
  return tile;
}

async function modulesOf(page: Page, chain: string): Promise<(string | undefined)[]> {
  return page
    .locator(`[data-testid^="slot-${chain}-"]`)
    .evaluateAll((tiles) =>
      tiles.map((tile) => (tile instanceof HTMLElement ? tile.dataset['module'] : undefined)),
    );
}

test('an effect is added, opened, turned, mixed, bypassed and removed, and every step undone', async ({
  page,
}) => {
  await startTwoTracks(page);
  await page.getByTestId('socket-track-0').click();
  await expect(page.getByTestId('add-lp.filter')).toContainText('resonant cutoff');
  await page.keyboard.press('Escape');
  const tile = await add(page, 'track', 0, 'lp.filter');
  await expect(page.getByTestId('socket-track-0')).toHaveCount(0);
  await expect(page.getByTestId('socket-track-3')).toBeVisible();

  await page.getByTestId('open-track-0').click();
  await expect(page.getByTestId('effect-title')).toHaveText('Filter');
  await expect(page.getByTestId('illustration')).toBeVisible();
  const cutoff = page.getByTestId('knob-1');
  const before = await cutoff.getAttribute('data-value');
  await turn(page, cutoff, -36);
  await expect
    .poll(async () => Number(await cutoff.getAttribute('data-value')))
    .toBeLessThan(Number(before) - 0.1);
  await expect(page.getByTestId('rail-words')).not.toBeEmpty();
  await page.getByTestId('undo').click();
  await expect(cutoff).toHaveAttribute('data-value', before ?? '');

  await page.getByTestId('page-slope').click();
  await expect(page.getByTestId('knob-4')).toBeVisible();
  await expect(page.getByTestId('knob-1')).toHaveCount(0);
  await page.getByTestId('page-main').click();

  const wet = page.getByTestId('wet');
  const rail = wet.locator('.fader-rail');
  const box = await rail.boundingBox();
  if (box === null) throw new Error('the wet fader is not on screen');
  const y = box.y + box.height / 2;
  const x = box.x + box.width / 2;
  await drag(page, { x, y }, { x: x - 120, y });
  await expect(wet).toHaveAttribute('aria-valuenow', '40');
  await expect(page.getByTestId('rail-words')).toContainText('mixed in');
  await page.waitForTimeout(800);
  await expect(wet).toHaveAttribute('aria-valuenow', '40');

  await page.getByTestId('preset-next').click();
  await expect(page.getByTestId('presets')).not.toContainText('Custom');

  await page.getByTestId('bypass').click();
  await expect(page.getByTestId('bypass')).toHaveAttribute('aria-pressed', 'true');
  await page.getByTestId('back').click();
  await expect(tile).toHaveAttribute('data-bypass', 'true');
  await page.getByTestId('bypass-track-0').click();
  await expect(tile).toHaveAttribute('data-bypass', 'false');

  await page.getByTestId('open-track-0').click();
  await page.getByTestId('effect-menu').click();
  await page.getByTestId('remove-effect').click();
  await expect(page.getByTestId('effects-screen')).toBeVisible();
  await expect(page.getByTestId('socket-track-0')).toBeVisible();
  await page.getByTestId('undo').click();
  await expect(tile).toHaveAttribute('data-module', 'lp.filter');
  await expect(page.getByTestId('effects-screen')).toBeVisible();
  await page.getByTestId('back').click();
  await expect(page.getByTestId('track-1')).toBeVisible();
});

test('effects are reordered by dragging, by touch, by keys and from the menu', async ({
  page,
  browserName,
}) => {
  await startTwoTracks(page);
  await add(page, 'track', 0, 'lp.filter');
  await add(page, 'track', 1, 'lp.drive');
  await add(page, 'track', 2, 'lp.delay');
  const faces = [0, 1, 2].map((slot) => page.getByTestId(`open-track-${slot}`));
  const [first, second, third] = await Promise.all(faces.map(centre));
  if (first === undefined || second === undefined || third === undefined) {
    throw new Error('the slots are not on screen');
  }
  await drag(page, first, third);
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.drive', 'lp.delay', 'lp.filter']);
  await expect(page.getByTestId('effects-screen')).toBeVisible();
  await expect(page.locator('.slot[style*="translate"]')).toHaveCount(0);

  if (browserName === 'chromium') {
    const fingers = await fingersOn(page, browserName);
    await fingers.press({ id: 1, ...third });
    await follow(fingers, [0.3, 0.6, 1].map((share) => [
      { id: 1, x: third.x + (second.x - third.x) * share, y: third.y },
    ]));
    await fingers.lift({ id: 1, ...second });
  } else {
    await drag(page, third, second);
  }
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.drive', 'lp.filter', 'lp.delay']);

  await page.getByTestId('open-track-1').focus();
  await page.keyboard.press('Shift+ArrowLeft');
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.filter', 'lp.drive', 'lp.delay']);
  await expect(page.getByTestId('open-track-0')).toBeFocused();
  await page.getByTestId('undo').click();
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.drive', 'lp.filter', 'lp.delay']);

  await page.getByTestId('open-track-1').click();
  await page.getByTestId('effect-menu').click();
  await page.getByTestId('move-later').click();
  await expect(page.getByTestId('effect-title')).toHaveText('Filter');
  await expect(page.getByTestId('chain-tab-2')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('chain-tab-0').click();
  await expect(page.getByTestId('effect-title')).toHaveText('Drive');
  await page.getByTestId('back').click();
  await page.getByTestId('open-track-0').focus();
  await page.keyboard.press('Delete');
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.delay', 'lp.filter']);
});

test('an undo during a drag ends the drag and leaves the chain in working order', async ({
  page,
}) => {
  await startTwoTracks(page);
  await add(page, 'track', 0, 'lp.filter');
  await add(page, 'track', 1, 'lp.drive');
  await add(page, 'track', 2, 'lp.delay');
  const faces = [0, 1, 2].map((slot) => page.getByTestId(`open-track-${slot}`));
  const [first, second, third] = await Promise.all(faces.map(centre));
  if (first === undefined || second === undefined || third === undefined) {
    throw new Error('the slots are not on screen');
  }
  const undoWhileDragging = async (from: typeof first, to: typeof first): Promise<void> => {
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(to.x, to.y, { steps: 8 });
    await expect(page.locator('.slot[data-dragged]')).toHaveCount(1);
    await page.keyboard.press('Control+z');
  };
  const settled = page.locator('.slot[style*="translate"], .slot[data-dragged]');

  await undoWhileDragging(third, first);
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.filter', 'lp.drive']);
  await expect(settled).toHaveCount(0);
  await page.mouse.up();
  await drag(page, first, second);
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.drive', 'lp.filter']);

  await undoWhileDragging(first, second);
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.filter', 'lp.drive']);
  await expect(settled).toHaveCount(0);
  await page.mouse.up();
  await page.waitForTimeout(300);
  expect(await modulesOf(page, 'track')).toEqual(['lp.filter', 'lp.drive']);
  await expect(page.getByTestId('effects-screen')).toBeVisible();
  await expect(settled).toHaveCount(0);
  await page.getByTestId('open-track-0').click();
  await expect(page.getByTestId('effect-title')).toHaveText('Filter');
});

test('levels, pan, sends, mute and solo of every track and kit sound are on the picture', async ({
  page,
}) => {
  await startTwoTracks(page);
  const sendA = page.getByTestId('knob-2');
  const level = page.getByTestId('knob-0');
  await expect(sendA).toHaveAttribute('aria-label', 'Send A');
  const quiet = Number(await sendA.getAttribute('data-value'));
  await turn(page, sendA, 60);
  await expect
    .poll(async () => Number(await sendA.getAttribute('data-value')))
    .toBeGreaterThan(quiet + 0.2);
  const sent = await sendA.getAttribute('data-value');
  await turn(page, page.getByTestId('knob-1'), 52);
  await expect(page.getByTestId('knob-1')).toHaveAttribute('aria-valuetext', '50.0%');

  await page.getByTestId('flow-mute').click();
  await expect(page.getByTestId('flow-mute')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId('stream-1')).toHaveAttribute('data-mute', 'true');
  await page.getByTestId('flow-solo').click();
  await expect(page.getByTestId('flow-solo')).toHaveAttribute('aria-pressed', 'true');

  await page.getByTestId('stream-0').click();
  await expect(page.getByTestId('stream-0')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('flow-mute')).toHaveAttribute('aria-pressed', 'false');
  await expect(sendA).not.toHaveAttribute('data-value', sent ?? '');
  const whole = await level.getAttribute('data-value');
  await page.getByTestId('mix-row-1').click();
  await expect(page.getByTestId('mix-row-1')).toHaveAttribute('data-on', 'true');
  await turn(page, level, -54);
  const row = await level.getAttribute('data-value');
  expect(row).not.toBe(whole);
  await page.waitForTimeout(800);
  await expect(level).toHaveAttribute('data-value', row ?? '');
  await page.getByTestId('mix-kit').click();
  await expect(level).toHaveAttribute('data-value', whole ?? '');
  await page.getByTestId('mix-row-1').click();
  await expect(level).toHaveAttribute('data-value', row ?? '');

  await page.getByTestId('stream-1').click();
  await expect(sendA).toHaveAttribute('data-value', sent ?? '');
});

test('the EQ, the buses and the master open from the same picture', async ({ page }) => {
  await startTwoTracks(page);
  await page.getByTestId('open-track-eq').click();
  const low = page.getByTestId('knob-1');
  await expect(low).toHaveAttribute('aria-valuetext', '0.00 dB');
  await turn(page, low, 53);
  await expect(low).toHaveAttribute('aria-valuetext', /^9\.\d+ dB$/);
  await page.getByTestId('page-eq').click();
  const detail = page.getByTestId('controls').getByRole('slider');
  await expect(detail).toHaveCount(4);
  await page.getByTestId('page-part-2').click();
  await expect(detail).toHaveCount(4);
  await page.getByTestId('back').click();

  await page.getByTestId('open-bus-0-eq').click();
  await expect(page.getByTestId('effect-chain')).toHaveText('Bus A');
  const other = await low.getAttribute('data-value');
  await page.getByTestId('back').click();
  await page.getByTestId('open-bus-1-eq').click();
  await expect(page.getByTestId('effect-chain')).toHaveText('Bus B');
  const cut = await low.getAttribute('data-value');
  await turn(page, low, 30);
  await expect(low).toHaveAttribute('data-value', (Number(cut) + 0.15).toFixed(4));
  await page.getByTestId('back').click();
  await page.getByTestId('open-bus-0-eq').click();
  await expect(page.getByTestId('effect-chain')).toHaveText('Bus A');
  await expect(low).toHaveAttribute('data-value', other ?? '');
  await page.getByTestId('back').click();

  const picture = page.getByTestId('effects-screen');
  const before = await modulesOf(page, 'master');
  await add(page, 'master', before.length, 'lp.drive');
  await page.getByTestId(`open-master-${before.length}`).click();
  await expect(page.getByTestId('effect-chain')).toHaveText('Master');
  await expect(page.getByTestId('effect-title')).toHaveText('Drive');
  await page.getByTestId('back').click();
  await expect(picture).toBeVisible();
});

test('a compressor listens to another track', async ({ page }) => {
  await startTwoTracks(page);
  const tile = await add(page, 'track', 0, 'lp.compressor');
  await expect(tile).toHaveAttribute('data-key', '');
  await page.getByTestId('open-track-0').click();
  const picker = page.getByTestId('sidechain');
  await expect(picker).toContainText('Its own sound');
  await picker.click();
  await page.getByTestId('sidechain-0').click();
  await expect(picker).not.toContainText('Its own sound');
  await page.getByTestId('back').click();
  await expect(tile).toHaveAttribute('data-key', '0');
  await page.getByTestId('undo').click();
  await expect(tile).toHaveAttribute('data-key', '');
  await add(page, 'track', 1, 'lp.chorus');
  await page.getByTestId('open-track-1').click();
  await expect(page.getByTestId('sidechain')).toHaveCount(0);
});

test('the picture is reached from the synth, shows the levels, and fits its screen', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await startSong(page);
  await page.getByTestId('synth').click();
  await page.getByTestId('effects').click();
  await expect(page.getByTestId('effects-screen')).toBeVisible();
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
  const fill = page.getByTestId('out-meter').locator('.meter-fill').first();
  const filled = (): Promise<number> =>
    fill.evaluate((element) => new DOMMatrix(getComputedStyle(element).transform).a);
  await expect.poll(filled).toBeGreaterThan(0.1);
  await stopAndWait(page);
  await expect.poll(filled, { timeout: 20_000 }).toBeLessThan(0.02);

  const overflow = await page.evaluate(() => [
    document.documentElement.scrollWidth - window.innerWidth,
    ...[...document.querySelectorAll('.flow-scroll, .flow-strip')].map(
      (element) => element.scrollWidth - element.clientWidth,
    ),
  ]);
  expect(overflow).toEqual([0, 0, 0]);
  const small = await page
    .getByTestId('effects-screen')
    .locator('button:visible')
    .evaluateAll((buttons) =>
      buttons.flatMap((button) => {
        const { width, height } = button.getBoundingClientRect();
        return width < 43.5 || height < 43.5 ? [button.getAttribute('data-testid')] : [];
      }),
    );
  expect(small).toEqual([]);
  expect(await page.locator('canvas').count()).toBeLessThanOrEqual(4);
});
