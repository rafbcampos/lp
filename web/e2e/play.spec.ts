import type { Page } from '@playwright/test';
import {
  centre,
  drag,
  editTrack,
  expect,
  fingersOn,
  peak,
  startBlank,
  startKit,
  startSong,
  test,
} from './support.ts';

async function openKeys(page: Page, role = 'lead'): Promise<void> {
  await startBlank(page);
  await page.getByTestId(`add-${role}`).click();
  await page.getByTestId('dock-play').click();
  await expect(page.getByTestId('key-60')).toBeVisible();
}

test('a held key sounds through the engine and a released key falls silent', async ({ page }) => {
  await openKeys(page);
  const voices = page.getByTestId('voices');
  const key = page.getByTestId('key-60');
  await expect(key).toHaveAttribute('data-on', 'false');

  const { x, y } = await centre(key);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await expect(key).toHaveAttribute('data-on', 'true');
  await expect(voices).toHaveText('1');
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);

  await page.mouse.up();
  await expect(key).toHaveAttribute('data-on', 'false');
  await expect(voices).toHaveText('0');
  await expect.poll(() => peak(page), { timeout: 20_000 }).toBe(0);
});

test('two fingers hold two keys at once', async ({ freshContext, browserName }) => {
  const context = await freshContext({ hasTouch: true });
  const page = await context.newPage();
  await openKeys(page, 'chords');
  const first = page.getByTestId('key-60');
  const second = page.getByTestId('key-67');
  const a = await centre(first);
  const b = await centre(second);

  const fingers = await fingersOn(page, browserName);
  await fingers.press({ ...a, id: 1 }, { ...b, id: 2 });
  await expect(first).toHaveAttribute('data-on', 'true');
  await expect(second).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('voices')).toHaveText('2');

  await fingers.lift({ ...b, id: 2 });
  await expect(second).toHaveAttribute('data-on', 'false');
  await expect(first).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('voices')).toHaveText('1');

  await fingers.lift({ ...a, id: 1 });
  await expect(first).toHaveAttribute('data-on', 'false');
  await expect(page.getByTestId('voices')).toHaveText('0');
  await context.close();
});

async function playAndReadOffsets(page: Page, codes: readonly string[]): Promise<number[]> {
  await page.getByTestId('play').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await codes.reduce(async (before, code) => {
    await before;
    await page.waitForTimeout(170);
    await page.keyboard.down(code);
    await page.waitForTimeout(90);
    await page.keyboard.up(code);
  }, Promise.resolve());
  await editTrack(page);
  const notes = page.locator('.note');
  await expect(notes).toHaveCount(codes.length);
  await page.getByTestId('stop').click();
  return notes.evaluateAll((list) =>
    list.map((note) => {
      const cell = note.closest('.step')?.getBoundingClientRect();
      return note.getBoundingClientRect().left - (cell?.left ?? 0);
    }),
  );
}

test('the quantise amount decides where recorded notes land', async ({ page }) => {
  await openKeys(page);
  const quantise = page.getByTestId('quantise');
  await expect(quantise).toHaveAttribute('aria-valuenow', '100');
  await page.getByTestId('arm').click();
  await expect(page.getByTestId('record')).toHaveAttribute('data-on', 'true');
  const onGrid = await playAndReadOffsets(page, ['KeyF', 'KeyG', 'KeyH']);
  expect(Math.max(...onGrid) - Math.min(...onGrid)).toBeLessThan(0.5);

  await page.getByTestId('undo').click();
  await expect(page.locator('.note')).toHaveCount(0);
  const rail = await quantise.locator('.fader-rail').boundingBox();
  if (rail === null) throw new Error('the quantise control is not on screen');
  const middle = rail.y + rail.height / 2;
  const start = rail.x + rail.width / 2;
  await drag(page, { x: start, y: middle }, { x: start - 250, y: middle });
  await expect(quantise).toHaveAttribute('aria-valuenow', '0');
  const asPlayed = await playAndReadOffsets(page, ['KeyF', 'KeyG', 'KeyH']);
  const [grid] = onGrid;
  expect(asPlayed.some((left) => Math.abs(left - (grid ?? 0)) > 1)).toBe(true);
});

test('kit pads play and record hits', async ({ page }) => {
  await startKit(page);
  await page.getByTestId('dock-play').click();
  await page.getByTestId('arm').click();
  await page.getByTestId('play').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  const { x, y } = await centre(page.getByTestId('pad-1'));
  await page.mouse.move(x, y);
  await page.mouse.down();
  await expect(page.getByTestId('pad-1')).toHaveAttribute('data-on', 'true');
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
  await page.mouse.up();
  await editTrack(page);
  await expect(page.locator('[data-testid^="kit-1-"][data-on="true"]')).toHaveCount(1);
});

test('the engine reports how much of real time it spends', async ({ page }) => {
  await startSong(page);
  const status = page.getByTestId('engine-status');
  await expect
    .poll(async () => Number(await status.getAttribute('data-load')), { timeout: 10_000 })
    .toBeGreaterThan(0);
  expect(Number(await status.getAttribute('data-load'))).toBeLessThan(1);
});
