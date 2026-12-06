import type { Locator } from '@playwright/test';
import {
  centre,
  drag,
  editTrack,
  expect,
  expectAll,
  fingersOn,
  follow,
  longPress,
  startBlank,
  startKit,
  startSong,
  stopAndWait,
  test,
  turn,
} from './support.ts';

async function writeSteps(cells: Locator[]): Promise<void> {
  await cells.reduce(async (before, cell) => {
    await before;
    if ((await cell.getAttribute('data-on')) === 'false') await cell.click();
    await expect(cell).toHaveAttribute('data-on', 'true');
  }, Promise.resolve());
}

test('the overview shows every track, the playhead and mutes', async ({ page }) => {
  await startSong(page);
  await expect(page.getByTestId('cell-0-0')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('playhead')).toBeVisible({ timeout: 8_000 });
  const before = await page.getByTestId('playhead').evaluate((head) => head.style.transform);
  await expect
    .poll(() => page.getByTestId('playhead').evaluate((head) => head.style.transform))
    .not.toBe(before);

  const mute = page.getByTestId('mute-1');
  await mute.click();
  await expect(mute).toHaveAttribute('data-on', 'true');
  await page.getByTestId('undo').click();
  await expect(mute).toHaveAttribute('data-on', 'false');

  await page.getByTestId('add-lead').click();
  await expect(page.getByTestId('track-2')).toBeVisible();
  await page.getByTestId('track-1').click();
  await expect(page.getByTestId('track-1')).toHaveAttribute('data-on', 'true');
  await page.keyboard.press('Space');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
  await expect(page.getByTestId('playhead')).toBeHidden();
});

test('kit steps toggle, paint, erase and take velocity', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = (row: number, at: number) => page.getByTestId(`kit-${row}-${at}`);

  await step(0, 0).click();
  await expect(step(0, 0)).toHaveAttribute('data-on', 'true');
  await step(0, 0).click();
  await expect(step(0, 0)).toHaveAttribute('data-on', 'false');

  await drag(page, await centre(step(1, 2)), await centre(step(1, 7)));
  await expectAll(
    [2, 3, 4, 5, 6, 7].map((at) => step(1, at)),
    'data-on',
    'true',
  );
  await page.getByTestId('undo').click();
  await expect(step(1, 2)).toHaveAttribute('data-on', 'false');
  await expect(step(1, 7)).toHaveAttribute('data-on', 'false');
  await page.getByTestId('redo').click();
  await expect(step(1, 7)).toHaveAttribute('data-on', 'true');
  await drag(page, await centre(step(1, 5)), await centre(step(1, 7)));
  await expect(step(1, 6)).toHaveAttribute('data-on', 'false');
  await expect(step(1, 4)).toHaveAttribute('data-on', 'true');

  const velocity = async (row: number, at: number): Promise<number> =>
    Number(await step(row, at).getAttribute('data-velocity'));
  const ordinary = await velocity(1, 4);
  const at = await centre(step(1, 3));
  await drag(page, at, { x: at.x, y: at.y + 60 });
  await expect.poll(() => velocity(1, 3)).toBeLessThan(ordinary - 40);
  await page.waitForTimeout(1_300);
  const lowered = await velocity(1, 3);
  expect(lowered).toBeLessThan(ordinary - 40);
  expect(lowered).toBeGreaterThan(ordinary - 54);

  await page.keyboard.press('Control+z');
  await expect.poll(() => velocity(1, 3)).toBe(ordinary);
  await page.keyboard.press('Control+Shift+z');
  await expect.poll(() => velocity(1, 3)).toBe(lowered);
});

test('holding a step and turning a knob locks that step only', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  const knob = page.getByTestId('knob-2');
  const base = await knob.getAttribute('data-value');

  await longPress(page, step);
  await expect(step).toHaveAttribute('data-selected', 'true');
  await turn(page, knob, 45);
  await expect(step).toHaveAttribute('data-locks', '1');
  await expect(knob).not.toHaveAttribute('data-value', base ?? '');
  await page.keyboard.press('Escape');
  await expect(step).toHaveAttribute('data-selected', 'false');
  await expect(knob).toHaveAttribute('data-value', base ?? '');

  await longPress(page, step);
  await expect(knob).toHaveAttribute('data-locked', 'true');
  await knob.click();
  await expect(step).toHaveAttribute('data-locks', '0');
  await expect(knob).toHaveAttribute('data-value', base ?? '');
});

test('notes are written, lengthened and given velocity on the pitch rows', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await expect(page.locator('[data-testid^="track-"][data-on="true"]')).toBeVisible();
  await editTrack(page);
  const note = page.getByTestId('pitch-67-4');
  await note.click();
  await expect(note).toHaveAttribute('data-on', 'true');

  const bar = page.getByTestId('note-67-4');
  await expect(bar).toHaveAttribute('data-length', '1.00');
  const handle = await centre(page.getByTestId('length-67-4'));
  const width = (await note.boundingBox())?.width ?? 0;
  await drag(page, handle, { x: handle.x + width * 2, y: handle.y });
  await expect(bar).toHaveAttribute('data-length', '3.00');

  const lane = await page.getByTestId('velocity-4').boundingBox();
  if (lane === null) throw new Error('the velocity lane is not on screen');
  await page.mouse.click(lane.x + lane.width / 2, lane.y + lane.height / 2);
  await expect
    .poll(async () => Number(await note.getAttribute('data-velocity')))
    .toBeLessThan(70);

  await expect(page.getByTestId('pitch-70-4')).toHaveCount(0);
  await page.getByTestId('scale-lock').click();
  await expect(page.getByTestId('pitch-70-4')).toBeVisible();
  await page.getByTestId('scale-lock').click();
  await expect(page.getByTestId('pitch-70-4')).toHaveCount(0);

  await note.click({ position: { x: 12, y: 20 } });
  await expect(note).toHaveAttribute('data-on', 'false');
});

test('the pitch rows show where they sit among all the notes, count the notes outside them and go to them', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await editTrack(page);
  const rows = page.locator('.pitch-row');
  await expect(rows.nth(8)).toBeVisible();
  const heights = await rows.evaluateAll((all) => all.map((row) => row.getBoundingClientRect().height));
  expect(Math.min(...heights)).toBeGreaterThanOrEqual(32);

  const higher = page.getByTestId('pitch-higher');
  const lower = page.getByTestId('pitch-lower');
  const range = page.getByTestId('pitch-range');
  const shownFrom = async (): Promise<number> => Number(await range.getAttribute('aria-valuenow'));
  await expect(higher).toBeEnabled();
  await expect(lower).toBeEnabled();
  await expect(higher).toHaveAttribute('data-notes', '0');

  const topCell = rows.first().locator('.step').first();
  const written = (await topCell.getAttribute('data-testid')) ?? '';
  await topCell.click();
  await expect(page.getByTestId(written)).toHaveAttribute('data-on', 'true');
  const start = await shownFrom();

  await topCell.focus();
  await page.keyboard.press('PageDown');
  await expect.poll(shownFrom).toBe(start + 8);
  await page.keyboard.press('PageDown');
  await expect(page.getByTestId(written)).toHaveCount(0);
  await expect(higher).toHaveAttribute('data-notes', '1');
  await expect(lower).toHaveAttribute('data-notes', '0');
  await higher.hover();
  await expect(page.getByTestId('rail-words')).toHaveText(/\b1\b/);
  await higher.click();
  await expect(page.getByTestId(written)).toBeVisible();
  await expect(higher).toHaveAttribute('data-notes', '0');

  await page.getByTestId(written).focus();
  await page.keyboard.press('ArrowUp');
  await expect(page.getByTestId(written)).toBeVisible();
  const afterJump = await shownFrom();
  await page.locator('.pitch-row').first().locator('.step').first().focus();
  await page.keyboard.press('ArrowUp');
  await expect.poll(shownFrom).toBe(afterJump - 1);

  await range.focus();
  await page.keyboard.press('End');
  await expect(lower).toBeDisabled();
  await expect(higher).toHaveAttribute('data-notes', '1');
  await page.keyboard.press('Home');
  await expect(higher).toBeDisabled();
  await expect(lower).toHaveAttribute('data-notes', '1');

  const strip = await range.boundingBox();
  if (strip === null) throw new Error('the strip of notes is not on screen');
  await drag(
    page,
    { x: strip.x + strip.width / 2, y: strip.y + 4 },
    { x: strip.x + strip.width / 2, y: strip.y + strip.height / 2 },
  );
  const max = Number(await range.getAttribute('aria-valuemax'));
  expect(Math.abs((await shownFrom()) - max / 2)).toBeLessThanOrEqual(2);
});

test('pages, patterns, key and swing are reachable from the grid', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('grid-page-2').click();
  await expect(page.getByTestId('cell-0-16')).toBeVisible();
  await expect(page.getByTestId('cell-0-0')).toHaveCount(0);

  await page.getByTestId('pattern').click();
  await page.getByTestId('swing').press('ArrowRight');
  await page.getByTestId('duplicate-pattern').click();
  await expect(page.getByTestId('pattern')).toContainText('B');
  await editTrack(page);
  await page.getByTestId('track-menu').click();
  await page.getByTestId('make-unique').click();
  await expect(page.getByTestId('make-unique')).toHaveCount(0);
  await page.getByTestId('pattern').click();
  await page.getByTestId('meter-7-8').click();
  await expect(page.getByTestId('pattern')).toContainText('7/8');
  await expect(page.getByTestId('kit-0-13')).toBeVisible();
  await expect(page.getByTestId('kit-0-14')).toHaveCount(0);

  await page.getByTestId('key').click();
  await page.getByTestId('tonic-d').click();
  await page.getByTestId('scale-dorian').click();
  await expect(page.getByTestId('key')).toContainText('D dorian');
});

test('the track menu never opens empty: any track can be removed from it, the only one included, and Undo brings it back', async ({
  page,
}) => {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-1').click();
  await editTrack(page);
  await page.getByTestId('track-menu').click();
  await expect(page.getByTestId('remove-track')).toBeEnabled();
  await expect(page.getByTestId('remove-track-note')).not.toHaveText('');
  await page.getByTestId('remove-track').click();
  await expect(page.getByTestId('track-1')).toHaveCount(0);
  await expect(page.getByTestId('track-0')).toBeVisible();

  await page.getByTestId('track-0').click();
  await editTrack(page);
  await page.getByTestId('track-menu').click();
  await expect(page.getByTestId('remove-track')).toBeEnabled();
  await page.getByTestId('remove-track').click();
  await expect(page.getByTestId('track-0')).toHaveCount(0);
  await page.getByTestId('undo').click();
  await expect(page.getByTestId('track-0')).toBeVisible();
});

test('a track is removed from its row on the overview, the only one included, and undo brings it back', async ({
  page,
}) => {
  await startBlank(page);
  await page.getByTestId('add-chords').click();
  await page.getByTestId('add-lead').click();
  await expect(page.getByTestId('track-2')).toBeVisible();

  await page.getByTestId('remove-1').click();
  await expect(page.getByTestId('track-1')).toHaveCount(0);
  await expect(page.getByTestId('track-0')).toBeVisible();
  await expect(page.getByTestId('track-2')).toBeVisible();

  await page.getByTestId('undo').click();
  await expect(page.getByTestId('track-1')).toBeVisible();

  await page.getByTestId('remove-2').click();
  await page.getByTestId('remove-1').click();
  await page.getByTestId('remove-0').click();
  await expect(page.locator('[data-testid^="track-"]')).toHaveCount(0);
  await expect(page.getByTestId('add-drums')).toBeVisible();

  await page.getByTestId('undo').click();
  await expect(page.getByTestId('track-0')).toBeVisible();
});

test('two fingers paint two rows at once', async ({ freshContext, browserName }) => {
  const context = await freshContext({ hasTouch: true });
  const page = await context.newPage();
  await startKit(page);
  await editTrack(page);
  const at = (row: number, step: number) => centre(page.getByTestId(`kit-${row}-${step}`));
  await expect(page.getByTestId('kit-3-11')).toBeVisible();
  const fingers = await fingersOn(page, browserName);
  await fingers.press({ ...(await at(0, 1)), id: 1 }, { ...(await at(3, 8)), id: 2 });
  const path = await Promise.all(
    [1, 2, 3].map(async (move) => [
      { ...(await at(0, 1 + move)), id: 1 },
      { ...(await at(3, 8 + move)), id: 2 },
    ]),
  );
  await follow(fingers, path);
  await fingers.lift(...(path.at(-1) ?? []));
  await expectAll(
    ['0-1', '0-2', '0-3', '0-4', '3-8', '3-9', '3-10', '3-11'].map((cell) =>
      page.getByTestId(`kit-${cell}`),
    ),
    'data-on',
    'true',
  );
  await page.waitForTimeout(1_300);
  await expect(page.locator('[data-testid^="kit-"][data-on="true"][data-cell]')).toHaveCount(8);
  await context.close();
});

test('one finger holds a step while another turns a knob', async ({ freshContext, browserName }) => {
  const context = await freshContext({ hasTouch: true });
  const page = await context.newPage();
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-0');
  await step.click();
  await expect(step).toHaveAttribute('data-on', 'true');
  const hold = { ...(await centre(step)), id: 1 };
  const knob = await centre(page.getByTestId('knob-1'));
  const fingers = await fingersOn(page, browserName);
  await fingers.press(hold);
  await expect(step).toHaveAttribute('data-selected', 'true');
  await fingers.press({ ...knob, id: 2 });
  await follow(
    fingers,
    [15, 30, 45].map((up) => [{ x: knob.x, y: knob.y - up, id: 2 }]),
  );
  await fingers.lift({ x: knob.x, y: knob.y - 45, id: 2 }, hold);
  await expect(step).toHaveAttribute('data-locks', '1');
  await expect(step).toHaveAttribute('data-selected', 'false');
  await expect(step).toHaveAttribute('data-on', 'true');
  await context.close();
});

test('releasing the held step before the knob leaves the sound itself alone', async ({
  freshContext,
  browserName,
}) => {
  const context = await freshContext({ hasTouch: true });
  const page = await context.newPage();
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-0');
  await step.click();
  await expect(step).toHaveAttribute('data-on', 'true');
  const knob = page.getByTestId('knob-1');
  const base = await knob.getAttribute('data-value');
  if (base === null) throw new Error('the knob shows no value');
  const hold = { ...(await centre(step)), id: 1 };
  const grip = await centre(knob);
  const fingers = await fingersOn(page, browserName);
  await fingers.press(hold);
  await expect(step).toHaveAttribute('data-selected', 'true');
  await fingers.press({ ...grip, id: 2 });
  await fingers.move({ x: grip.x, y: grip.y - 20, id: 2 });
  await fingers.lift(hold);
  await fingers.move({ x: grip.x, y: grip.y - 45, id: 2 });
  await fingers.lift({ x: grip.x, y: grip.y - 45, id: 2 });
  await expect(step).toHaveAttribute('data-locks', '1');
  await page.waitForTimeout(800);
  await expect(knob).toHaveAttribute('data-value', base);
  await context.close();
});

test('undoing the hit of a sticky step lets go of it', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await longPress(page, step);
  await expect(step).toHaveAttribute('data-selected', 'true');
  await page.keyboard.press('Control+z');
  await expect(step).toHaveAttribute('data-on', 'false');
  const knob = page.getByTestId('knob-1');
  const base = Number(await knob.getAttribute('data-value'));
  await turn(page, knob, base > 0.5 ? -30 : 30);
  await page.waitForTimeout(800);
  expect(Number(await knob.getAttribute('data-value'))).not.toBeCloseTo(base, 2);
});

test('a held arrow key on a knob is one undo entry', async ({ page }) => {
  await startKit(page);
  const knob = page.getByTestId('knob-1');
  const base = await knob.getAttribute('data-value');
  await knob.focus();
  await page.keyboard.down('ArrowUp');
  await page.keyboard.down('ArrowUp');
  await page.keyboard.down('ArrowUp');
  await page.keyboard.up('ArrowUp');
  await expect(knob).toHaveAttribute('data-value', (Number(base) + 0.03).toFixed(4));
  await page.waitForTimeout(800);
  await page.getByTestId('undo').click();
  await expect(knob).toHaveAttribute('data-value', base ?? '');
});

test('Space presses the focused button and otherwise plays', async ({ page }) => {
  await startKit(page);
  const play = page.getByTestId('play');
  const mute = page.getByTestId('mute-0');
  await mute.focus();
  await page.keyboard.press('Space');
  await expect(mute).toHaveAttribute('data-on', 'true');
  await expect(play).toHaveAttribute('data-on', 'false');
  await mute.click();
  await expect(mute).toHaveAttribute('data-on', 'false');
  await page.keyboard.press('Space');
  await expect(play).toHaveAttribute('data-on', 'true');
  await expect(mute).toHaveAttribute('data-on', 'false');

  await editTrack(page);
  const step = page.getByTestId('kit-0-0');
  await step.focus();
  await page.keyboard.press('Space');
  await expect(step).toHaveAttribute('data-on', 'true');
  await expect(play).toHaveAttribute('data-on', 'true');
});

test('menus tell assistive technology what they are set to', async ({ page }) => {
  await startSong(page);
  await expect(page.getByRole('button', { name: 'Key: C major' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Pattern: A, 4/4' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Preset: Punchy Kick' })).toBeVisible();
});

test('a pattern shows as many steps as its columns are wide enough for', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 700 });
  await startSong(page);
  await stopAndWait(page);
  await expect(page.getByTestId('cell-0-15')).toBeVisible();
  const wide = await page.getByTestId('cell-0-0').boundingBox();
  expect(wide?.width ?? 0).toBeGreaterThanOrEqual(44);
  await page.setViewportSize({ width: 800, height: 700 });
  await expect(page.getByTestId('cell-0-15')).toHaveCount(0);
  await expect(page.getByTestId('cell-0-0')).toBeVisible();
  const narrow = await page.getByTestId('cell-0-0').boundingBox();
  expect(narrow?.width ?? 0).toBeGreaterThanOrEqual(44);
});

test('a touch tap toggles a step', async ({ freshContext }) => {
  const context = await freshContext({ hasTouch: true });
  const page = await context.newPage();
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-2-6');
  const { x, y } = await centre(step);
  await page.touchscreen.tap(x, y);
  await expect(step).toHaveAttribute('data-on', 'true');
  await page.touchscreen.tap(x, y);
  await expect(step).toHaveAttribute('data-on', 'false');
  await context.close();
});

test('a cancelled erase gives the steps back with their locks', async ({ freshContext, browserName }) => {
  const context = await freshContext({ hasTouch: true });
  const page = await context.newPage();
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const locked = page.getByTestId('kit-4-1');
  const beside = page.getByTestId('kit-4-2');
  await writeSteps([locked, beside]);
  await longPress(page, locked);
  await turn(page, page.getByTestId('knob-2'), 30);
  await expect(locked).toHaveAttribute('data-locks', '1');
  await page.keyboard.press('Escape');
  const velocity = await locked.getAttribute('data-velocity');

  const from = { ...(await centre(locked)), id: 1 };
  const to = { ...(await centre(beside)), id: 1 };
  const fingers = await fingersOn(page, browserName);
  await fingers.press(from);
  await fingers.move(to);
  await expect(locked).toHaveAttribute('data-on', 'false');
  await expect(beside).toHaveAttribute('data-on', 'false');
  await page.waitForTimeout(300);
  await fingers.cancelAll();
  await expect(locked).toHaveAttribute('data-on', 'true');
  await expect(beside).toHaveAttribute('data-on', 'true');
  await expect(locked).toHaveAttribute('data-locks', '1');
  await expect(locked).toHaveAttribute('data-velocity', velocity ?? '');
  await context.close();
});

test('a cancelled knob drag gives the sound back', async ({ freshContext, browserName }) => {
  const context = await freshContext({ hasTouch: true });
  const page = await context.newPage();
  await startKit(page);
  const knob = page.getByTestId('knob-1');
  const base = await knob.getAttribute('data-value');
  const at = { ...(await centre(knob)), id: 1 };
  const fingers = await fingersOn(page, browserName);
  await fingers.press(at);
  await fingers.move({ ...at, y: at.y - 20 });
  await fingers.move({ ...at, y: at.y - 40 });
  await expect(knob).not.toHaveAttribute('data-value', base ?? '');
  await page.waitForTimeout(300);
  await fingers.cancelAll();
  await expect(knob).toHaveAttribute('data-value', base ?? '');
  await page.waitForTimeout(800);
  await expect(knob).toHaveAttribute('data-value', base ?? '');
  await context.close();
});
