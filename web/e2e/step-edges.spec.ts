import type { Locator, Page } from '@playwright/test';
import {
  centre,
  drag,
  editTrack,
  expect,
  inkedPixels,
  inTurn,
  longPress,
  pictures,
  pressAcross,
  startKit,
  startSong,
  stopAndWait,
  test,
  turn,
  turnAll,
} from './support.ts';
import { clearSent, recordActions, sent } from './sent-actions.ts';

async function focused(page: Page): Promise<string> {
  return page.evaluate(() => {
    const at = document.activeElement;
    if (at === null || at === document.body) return 'BODY';
    return at.getAttribute('data-testid') ?? at.className;
  });
}

test('a knob turned over a range that starts on an empty cell keeps what it wrote', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = (at: number): Locator => page.getByTestId(`kit-1-${at}`);
  await drag(page, await centre(step(4)), await centre(step(7)));
  await expect(step(7)).toHaveAttribute('data-on', 'true');
  await longPress(page, step(7));
  await step(2).click({ modifiers: ['Shift'] });
  await expect(page.getByTestId('strip-step')).toHaveText('steps 3 to 8');
  const knob = page.locator('.dock [data-testid^="knob-"]').first();
  const before = await knob.getAttribute('data-value');
  await turn(page, knob, 30);
  await expect(step(4)).toHaveAttribute('data-locks', '1');
  await expect(step(7)).toHaveAttribute('data-locks', '1');
  await page.waitForTimeout(1_000);
  await expect(knob).toHaveAttribute('data-locked', 'true');
  await expect(knob).not.toHaveAttribute('data-value', before ?? '');
});

test('clearing the lock of a range with one tap is one undo', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = (at: number): Locator => page.getByTestId(`kit-1-${at}`);
  const range = [2, 3, 4, 5, 6, 7].map(step);
  await drag(page, await centre(step(2)), await centre(step(7)));
  await pressAcross(page, step(2), step(7));
  const knob = page.locator('.dock [data-testid^="knob-"]').first();
  await turn(page, knob, 30);
  await Promise.all(range.map((cell) => expect(cell).toHaveAttribute('data-locks', '1')));
  await knob.click();
  await Promise.all(range.map((cell) => expect(cell).toHaveAttribute('data-locks', '0')));
  await page.getByTestId('undo').click();
  await Promise.all(range.map((cell) => expect(cell).toHaveAttribute('data-locks', '1', { timeout: 2_000 })));
});

test('Shift and an arrow at the edge of the pattern does not take steps that do not exist', async ({
  page,
}) => {
  await recordActions(page);
  await startKit(page);
  await editTrack(page);
  const step = (at: number): Locator => page.getByTestId(`kit-1-${at}`);
  await step(0).click();
  await step(15).click();
  await step(15).focus();
  await page.keyboard.press('Shift+Enter');
  await page.keyboard.press('Shift+ArrowRight');
  const atEnd = await page.getByTestId('strip-step').textContent();
  await page.keyboard.press('Escape');
  await step(0).focus();
  await page.keyboard.press('Shift+Enter');
  await page.keyboard.press('Shift+ArrowLeft');
  const atStart = await page.getByTestId('strip-step').textContent();
  await clearSent(page);
  await page.getByTestId('strip-condition').click();
  await page.getByTestId('condition-first').click();
  await page.waitForTimeout(500);
  const condition = await page.getByTestId('strip-condition-value').textContent();
  const actions = (await sent(page)).map((one) => one.json).filter((json) => json.includes('set_step_condition'));
  expect.soft(atEnd).toBe('step 16');
  expect.soft(atStart).toBe('step 1');
  expect.soft(actions.join('\n')).not.toContain('"step":-1');
  expect.soft(condition).not.toBe('Every loop');
});

test('every lock marks its step', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await longPress(page, step);
  await turnAll(page, page.locator('.dock [data-testid^="knob-"]'), 20);
  await page.getByTestId('effects').click();
  await turn(page, page.getByTestId('effects-screen').getByTestId('knob-0'), -30);
  await expect(page.getByTestId('step-marker').locator('.marker-lock')).toHaveCount(5);
  await page.getByTestId('back').click();
  await expect(step).toHaveAttribute('data-locks', '5');
  const marks = step.locator('.lock-dot');
  await expect(marks).toHaveCount(5);
  await expect(step.getByTestId('lock-more')).toHaveCount(0);
  const places = await marks.evaluateAll((all) => all.map((mark) => mark.getAttribute('data-place')));
  expect(new Set(places).size).toBe(5);
});

test('the locks of the four main knobs differ in shape as well as in colour', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await longPress(page, step);
  await turnAll(page, page.locator('.dock [data-testid^="knob-"]'), 20);
  const marks = step.locator('.lock-dot');
  await expect(marks).toHaveCount(4);
  const shapes = await marks.locator('path').evaluateAll((all) => all.map((path) => path.getAttribute('d')));
  const colours = await marks.evaluateAll((all) => all.map((mark) => getComputedStyle(mark).fill));
  expect(new Set(shapes).size).toBe(4);
  expect(new Set(colours).size).toBe(4);
  const knobShapes = await page
    .locator('.dock .knob .marker path')
    .evaluateAll((all) => all.map((path) => path.getAttribute('d')));
  expect(new Set(shapes)).toEqual(new Set(knobShapes));
});

test('a step with more locks than its tile holds shows how many more there are', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await longPress(page, step);
  await turnAll(page, page.locator('.dock [data-testid^="knob-"]'), 20);
  await page.getByTestId('effects').click();
  const mix = page.getByTestId('effects-screen').locator('[data-testid^="knob-"]');
  await turn(page, mix.nth(0), -30);
  await inTurn([1, 2, 3], (at) => turn(page, mix.nth(at), 30));
  await expect(page.getByTestId('step-marker').locator('.marker-lock')).toHaveCount(8);
  await page.getByTestId('back').click();
  await expect(step).toHaveAttribute('data-locks', '8');
  await expect(step.locator('.lock-dot')).toHaveCount(5);
  await expect(step.getByTestId('lock-more')).toHaveText('+3');
});

async function noteWithItsOwnSound(page: Page): Promise<Locator> {
  await startKit(page);
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await expect(page.locator('[data-testid^="track-"][data-on="true"]')).toBeVisible();
  await editTrack(page);
  const note = page.getByTestId('pitch-67-4');
  await note.click();
  await longPress(page, note);
  await page.getByTestId('strip-sound').click();
  await page.locator('[data-testid^="step-sound-"]').nth(1).click();
  await expect(page.getByTestId('strip-sound-value')).toHaveText('Punchy Kick');
  return note;
}

async function turnsSent(page: Page): Promise<string[]> {
  return (await sent(page)).map((one) => one.json).filter((json) => json.includes('gesture_id'));
}

test('with a step that plays another sound selected, the synth shows that sound and its knobs lock the step', async ({
  page,
}) => {
  await recordActions(page);
  const note = await noteWithItsOwnSound(page);
  await page.getByTestId('synth').click();
  await expect(page.getByTestId('step-marker')).toContainText('Knobs lock this step');
  await expect(page.getByTestId('synth-sound')).toHaveText('Lead / Punchy Kick');
  const knob = page.getByTestId('controls').locator('[data-testid^="knob-"]').first();
  await expect(knob).toHaveAttribute('aria-label', 'Tune');
  await expect(knob.getByTestId('lock-step')).toHaveText('5');
  const base = await knob.getAttribute('data-value');
  await clearSent(page);
  await turn(page, knob, 30);
  await expect(knob).toHaveAttribute('data-locked', 'true');
  const turned = await turnsSent(page);
  expect(turned.length).toBeGreaterThan(0);
  for (const json of turned) expect(json).toContain('"type":"write_lock"');
  const lock = page.getByTestId('step-marker').locator('.marker-lock');
  await expect(lock).toHaveCount(1);
  await expect(lock).toContainText('Tune');
  await expect(lock).toContainText('st');

  await page.getByTestId('page-filter').click();
  const cutoff = page.getByTestId('controls').getByTestId('knob-1');
  await turn(page, cutoff, -30);
  await expect(page.getByTestId('step-marker').getByTestId('marker-lock-shell-1')).toContainText('Hz');

  await page.getByTestId('back').click();
  await expect(note).toHaveAttribute('data-locks', '2');
  await page.getByTestId('strip-done').click();
  await page.getByTestId('synth').click();
  await expect(page.getByTestId('synth-sound')).toHaveText('Lead');
  await page.getByTestId('back').click();
  await page.getByTestId('overview').click();
  await page.getByTestId('track-0').click();
  await expect(page.locator('.dock [data-testid^="knob-"]').first()).toHaveAttribute(
    'data-value',
    base ?? '',
  );
});

test('the docked knobs of a step that plays another sound are that sound’s, and lock the step', async ({
  page,
}) => {
  await recordActions(page);
  const note = await noteWithItsOwnSound(page);
  await page.keyboard.press('Escape');
  await expect(page.locator('.dock .dock-name')).toHaveText('Lead / Punchy Kick');
  const knob = page.locator('.dock [data-testid^="knob-"]').first();
  await expect(knob).toHaveAttribute('aria-label', 'Tune');
  await expect(knob.getByTestId('lock-step')).toHaveText('5');
  await clearSent(page);
  await turn(page, knob, 30);
  await expect(note).toHaveAttribute('data-locks', '1');
  for (const json of await turnsSent(page)) expect(json).toContain('"type":"write_lock"');
  await page.keyboard.press('Escape');
  await expect(note).toHaveAttribute('data-selected', 'false');
  await expect(page.locator('.dock .dock-name')).toHaveText('Lead');
});

async function silenceRow(page: Page, row: number): Promise<void> {
  const lit = page.locator(`[data-testid^="kit-${row}-"][data-on="true"]`);
  const left = await lit.count();
  if (left === 0) return;
  await lit.first().click();
  await expect(lit).toHaveCount(left - 1);
  await silenceRow(page, row);
}

test('the slot picture of a kit sound that does not play stays at rest', async ({ page }) => {
  await startSong(page);
  await editTrack(page);
  const pages = await page.locator('[data-testid^="grid-page-"]').all();
  if (pages.length === 0) await silenceRow(page, 1);
  await inTurn(pages, async (tab) => {
    await tab.click();
    await silenceRow(page, 1);
  });
  await page.getByTestId('synth').click();
  await page.getByTestId('sound-1').click();
  await expect(page.getByTestId('sound-1')).toHaveAttribute('data-on', 'true');
  await page.locator('[data-testid^="mod-open-"]').first().click();
  await expect(page.getByTestId('mod-page')).toHaveAttribute('data-kind', 'envelope');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  const canvas = page.locator('.mod-page canvas');
  await expect.poll(() => inkedPixels(canvas)).toBeGreaterThan(500);
  expect((await pictures(page, canvas, 16)).size).toBe(1);
});

test('focus stays on a control after a command, a lock or a slot is added or removed by key', async ({
  page,
}) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await step.focus();
  await page.keyboard.press('Shift+Enter');
  await page.getByTestId('strip-add-command').focus();
  await page.keyboard.press('Enter');
  await page.getByTestId('add-retrig').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('strip-command-retrig')).toBeVisible();
  const afterAdd = await focused(page);
  await page.getByTestId('remove-command').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('strip-command-retrig')).toHaveCount(0);
  const afterRemove = await focused(page);
  const knob = page.locator('.dock [data-testid^="knob-"]').first();
  await knob.focus();
  await page.keyboard.press('ArrowUp');
  const lock = page.locator('button[data-testid^="strip-lock-source-"]').first();
  await lock.focus();
  await page.keyboard.press('Enter');
  await page.getByTestId('remove-lock').focus();
  await page.keyboard.press('Enter');
  await expect(lock).toHaveCount(0);
  const afterLock = await focused(page);
  await page.getByTestId('synth').focus();
  await page.keyboard.press('Enter');
  await page.getByTestId('mod-open-0').focus();
  await page.keyboard.press('Enter');
  await page.getByTestId('mod-empty').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('mod-page')).toHaveCount(0);
  const afterSlot = await focused(page);
  expect.soft(afterAdd, 'after adding a command').toBe('strip-command-retrig');
  expect.soft(afterRemove, 'after removing a command').toBe('strip-add-command');
  expect.soft(afterLock, 'after removing a lock').toBe('strip-add-command');
  expect.soft(afterSlot, 'after emptying a slot').toBe('mod-socket-0');
});

test('focus moves on from a lock removed in the marker row, and from Done to the screen under it', async ({
  page,
}) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await step.focus();
  await page.keyboard.press('Shift+Enter');
  const knobs = page.locator('.dock [data-testid^="knob-"]');
  await inTurn([0, 1], async (at) => {
    await knobs.nth(at).focus();
    await page.keyboard.press('ArrowUp');
  });
  await expect(step).toHaveAttribute('data-locks', '2');
  await page.getByTestId('synth').focus();
  await page.keyboard.press('Enter');
  const locks = page.getByTestId('step-marker').locator('.marker-lock');
  await expect(locks).toHaveCount(2);
  await locks.first().focus();
  await page.keyboard.press('Enter');
  await expect(locks).toHaveCount(1);
  expect(await focused(page)).toMatch(/^marker-lock-/);
  await page.keyboard.press('Enter');
  await expect(locks).toHaveCount(0);
  expect(await focused(page)).toBe('marker-done');
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('step-marker')).toHaveCount(0);
  expect(await focused(page)).toBe('back');
});

test('focus returns to the step when the strip lets go of it by key', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await step.click();
  await step.focus();
  await page.keyboard.press('Shift+Enter');
  await page.getByTestId('strip-condition').focus();
  await page.keyboard.press('Escape');
  await expect(step).toHaveAttribute('data-selected', 'false');
  expect(await focused(page)).toBe('kit-0-4');
});

async function lockFourKnobs(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1024, height: 768 });
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  await longPress(page, page.getByTestId('kit-0-4'));
  await turnAll(page, page.locator('.dock [data-testid^="knob-"]'), 20);
  await expect(page.getByTestId('kit-0-4')).toHaveAttribute('data-locks', '4');
}

const MOST_PAGES = 8;

async function scrollAtRest(row: Locator): Promise<void> {
  const track = row.locator('.scroll-track');
  let before = Number.NaN;
  await expect
    .poll(async () => {
      const now = await track.evaluate((element) => element.scrollLeft);
      const still = now === before;
      before = now;
      return still;
    })
    .toBe(true);
}

async function pageToEnd(row: Locator, side: 'before' | 'after', pages = 0): Promise<void> {
  await scrollAtRest(row);
  const edge = row.getByTestId(`scroll-${side}`);
  if (!(await edge.isVisible())) return;
  if (pages === MOST_PAGES) throw new Error(`the row did not reach its end ${side} in ${MOST_PAGES} pages`);
  await edge.click();
  await pageToEnd(row, side, pages + 1);
}

function isInView(chip: Locator, clip: string): Promise<boolean> {
  return chip.evaluate((element, within) => {
    const box = element.getBoundingClientRect();
    const frame = element.closest(within)?.getBoundingClientRect();
    return frame !== undefined && box.left >= frame.left - 1 && box.right <= frame.right + 1;
  }, clip);
}

test('at 1024x768 a wheel over the strip brings the chips past its edge into view', async ({ page }) => {
  await lockFourKnobs(page);
  const add = page.getByTestId('strip-add-command');
  expect(await isInView(add, '.scroll-track')).toBe(false);
  const at = await centre(page.locator('.step-strip .scroll-track'));
  await page.mouse.move(at.x, at.y);
  await page.mouse.wheel(0, 600);
  await expect.poll(() => isInView(add, '.scroll-track')).toBe(true);
  await page.mouse.wheel(0, -600);
  await expect.poll(() => isInView(page.getByTestId('strip-velocity'), '.scroll-track')).toBe(true);
});

test('at 1024x768 a tap on the edge of the strip pages to the chips past it, and back', async ({ page }) => {
  await lockFourKnobs(page);
  const strip = page.getByTestId('step-strip');
  const add = page.getByTestId('strip-add-command');
  const onward = strip.getByTestId('scroll-after');
  const back = strip.getByTestId('scroll-before');
  await expect(back).toBeHidden();
  const size = await onward.boundingBox();
  expect(size?.width).toBeGreaterThanOrEqual(44);
  expect(size?.height).toBeGreaterThanOrEqual(44);
  await onward.click();
  await expect(back).toBeVisible();
  await pageToEnd(strip, 'after');
  expect(await isInView(add, '.scroll-track')).toBe(true);
  await expect(onward).toBeHidden();
  await add.click();
  await expect(page.getByTestId('strip-drawer')).toHaveAttribute('data-chip', 'add_command');
  await expect(page.getByTestId('kit-0-4')).toHaveAttribute('data-selected', 'true');
  await back.click();
  await pageToEnd(strip, 'before');
  await expect.poll(() => isInView(page.getByTestId('strip-velocity'), '.scroll-track')).toBe(true);
});

test('at 1024x768 the expanded rows wrap their chips and the marker row pages through its locks', async ({
  page,
}) => {
  await lockFourKnobs(page);
  await page.getByTestId('strip-expand').click();
  const row = page.getByTestId('strip-row-4');
  const add = row.getByTestId('strip-add-command');
  await expect(add).toBeVisible();
  expect(await isInView(add, '.strip-row')).toBe(true);
  const chip = await add.boundingBox();
  expect(chip?.height).toBeGreaterThanOrEqual(44);
  await page.getByTestId('strip-expand').click();

  await page.getByTestId('effects').click();
  const mix = page.getByTestId('effects-screen').locator('[data-testid^="knob-"]');
  await turn(page, mix.nth(0), -30);
  await inTurn([1, 2, 3], (at) => turn(page, mix.nth(at), 30));
  const marker = page.getByTestId('step-marker');
  const locks = marker.locator('.marker-lock');
  await expect(locks).toHaveCount(8);
  expect(await isInView(locks.last(), '.scroll-track')).toBe(false);
  await pageToEnd(marker, 'after');
  expect(await isInView(locks.last(), '.scroll-track')).toBe(true);
  const target = await locks.last().boundingBox();
  expect(target?.height).toBeGreaterThanOrEqual(44);
  await locks.last().click();
  await expect(locks).toHaveCount(7);
});

test('Escape lets go of the step once its drawer has closed by itself', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await step.click();
  await longPress(page, step);
  await turn(page, page.locator('.dock [data-testid^="knob-"]').first(), 30);
  const lock = page.locator('button[data-testid^="strip-lock-source-"]');
  await lock.click();
  await page.getByTestId('remove-lock').click();
  await expect(lock).toHaveCount(0);
  await expect(page.getByTestId('strip-drawer')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(step).toHaveAttribute('data-selected', 'false', { timeout: 2_000 });
});

test('a selected step is let go when undo takes its pattern away', async ({ page }) => {
  await recordActions(page);
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await step.click();
  await page.getByTestId('pattern').click();
  await page.getByTestId('duplicate-pattern').click();
  await expect(page.getByTestId('pattern')).toContainText('B');
  await longPress(page, step);
  await expect(step).toHaveAttribute('data-selected', 'true');
  await page.keyboard.press('Control+z');
  await expect(page.getByTestId('pattern')).toContainText('A');
  await expect(step).toHaveAttribute('data-selected', 'false', { timeout: 2_000 });
});

test('a step only pressed, not yet held long, is let go on the way to the synth', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await step.click();
  await expect(step).toHaveAttribute('data-on', 'true');
  const at = await centre(step);
  await page.evaluate(({ x, y }) => {
    const cell = document.elementFromPoint(x, y);
    cell?.dispatchEvent(
      new PointerEvent('pointerdown', {
        bubbles: true,
        cancelable: true,
        pointerId: 41,
        pointerType: 'touch',
        button: 0,
        buttons: 1,
        clientX: x,
        clientY: y,
      }),
    );
    const synth = document.querySelector('[data-testid="synth"]');
    if (synth instanceof HTMLElement) synth.click();
  }, at);
  await expect(page.getByTestId('synth-screen')).toBeVisible();
  await expect(page.getByTestId('step-marker')).toHaveCount(0);
  const knob = page.getByTestId('controls').locator('[data-testid^="knob-"]').first();
  await expect(knob.getByTestId('lock-step')).toHaveCount(0);
  await turn(page, knob, 30);
  await expect(knob).toHaveAttribute('data-locked', 'false');
  await page.getByTestId('back').click();
  await expect(step).toHaveAttribute('data-locks', '0');
  await expect(step).toHaveAttribute('data-selected', 'false');
});

test('a pointer put down away from the step and its controls lets go of the step', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await step.click();
  await longPress(page, step);
  await expect(step).toHaveAttribute('data-selected', 'true');
  await turn(page, page.locator('.dock [data-testid^="knob-"]').first(), 20);
  await expect(step).toHaveAttribute('data-selected', 'true');
  await page.getByTestId('kit-1-9').click();
  await expect(step).toHaveAttribute('data-selected', 'false');
  await expect(page.getByTestId('strip-step')).toHaveCount(0);
});

test('the next song starts with the strip collapsed and a range changing every step alike', async ({
  page,
}) => {
  await startKit(page);
  await editTrack(page);
  const step = (at: number): Locator => page.getByTestId(`kit-1-${at}`);
  await drag(page, await centre(step(2)), await centre(step(5)));
  await pressAcross(page, step(2), step(5));
  await page.getByTestId('way-ramp').click();
  await expect(page.getByTestId('way-ramp')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('strip-expand').click();
  await expect(page.getByTestId('strip-table')).toBeVisible();

  await page.getByTestId('home').click();
  await page.getByTestId('new-song').click();
  await editTrack(page);
  await expect(page.getByTestId('strip-expand')).toHaveAttribute('data-on', 'false');
  await expect(page.getByTestId('strip-table')).toHaveCount(0);
  await drag(page, await centre(step(2)), await centre(step(5)));
  await pressAcross(page, step(2), step(5));
  await expect(page.getByTestId('strip-step')).toHaveText('steps 3 to 6');
  await expect(page.getByTestId('way-same')).toHaveAttribute('data-on', 'true');
});
