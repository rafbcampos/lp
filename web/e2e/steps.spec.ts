import type { Locator, Page } from '@playwright/test';
import {
  centre,
  drag,
  editTrack,
  expect,
  expectAll,
  lanesAtRest,
  longPress,
  peak,
  pressAcross,
  startKit,
  startSong,
  stopAndWait,
  test,
  turn,
} from './support.ts';
import { clearSent, recordActions, sent } from './sent-actions.ts';

function chipValue(scope: Page | Locator, name: string): Locator {
  return scope.getByTestId(`strip-${name}-value`);
}

function drawerKnob(page: Page, param: number): Locator {
  return page.getByTestId('strip-drawer').getByTestId(`knob-${param}`);
}

async function wordsOf(locator: Locator): Promise<string> {
  return (await locator.textContent()) ?? '';
}

test('the strip of a held step sets its chance, condition, nudge and commands', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await step.click();
  await expect(step).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('strip-chance')).toHaveCount(0);

  await longPress(page, step);
  await expect(page.getByTestId('strip-step')).toHaveText('step 5');
  await expect(chipValue(page, 'chance')).toHaveText('100%');

  await page.getByTestId('strip-chance').click();
  await turn(page, drawerKnob(page, 0), -40);
  await expect(chipValue(page, 'chance')).not.toHaveText('100%');
  const chance = await wordsOf(chipValue(page, 'chance'));

  await page.getByTestId('strip-condition').click();
  const everyFourth = page.getByTestId('condition-nth-1-4');
  const condition = await wordsOf(everyFourth);
  await everyFourth.click();
  await expect(chipValue(page, 'condition')).toHaveText(condition);
  await expect(everyFourth).toHaveAttribute('data-on', 'true');

  await page.getByTestId('strip-nudge').click();
  await turn(page, drawerKnob(page, 1), 30);
  await expect(chipValue(page, 'nudge')).not.toHaveText('0.0%');
  const nudge = await wordsOf(chipValue(page, 'nudge'));

  await page.getByTestId('strip-add-command').click();
  await page.getByTestId('add-retrig').click();
  const retrig = page.getByTestId('strip-command-retrig');
  await expect(retrig).toHaveAttribute('data-on', 'true');
  const fresh = await wordsOf(chipValue(page, 'command-retrig'));
  await turn(page, drawerKnob(page, 0), 40);
  await expect(chipValue(page, 'command-retrig')).not.toHaveText(fresh);
  const turned = await wordsOf(chipValue(page, 'command-retrig'));
  await page.getByTestId('remove-command').click();
  await expect(retrig).toHaveCount(0);
  await page.getByTestId('undo').click();
  await expect(chipValue(page, 'command-retrig')).toHaveText(turned);
  await expect(step).toHaveAttribute('data-selected', 'true');

  await page.keyboard.press('Escape');
  await expect(page.getByTestId('strip-drawer')).toHaveCount(0);
  await expect(step).toHaveAttribute('data-selected', 'true');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('strip-chance')).toHaveCount(0);
  await expect(step).toHaveAttribute('data-selected', 'false');

  await expect(async () => {
    await page.reload();
    await page.getByTestId('open-1').click({ timeout: 2_000 });
    await page.getByTestId('edit-track').click({ timeout: 2_000 });
    await expect(step).toHaveAttribute('data-on', 'true', { timeout: 1_000 });
  }).toPass();
  await lanesAtRest(page);
  await longPress(page, step);
  await expect(chipValue(page, 'chance')).toHaveText(chance);
  await expect(chipValue(page, 'condition')).toHaveText(condition);
  await expect(chipValue(page, 'nudge')).toHaveText(nudge);
  await expect(chipValue(page, 'command-retrig')).toHaveText(turned);
});

test('the expanded view shows the row of every step and edits any of them', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  await page.getByTestId('strip-expand').click();
  await expect(page.getByTestId('strip-table')).toBeVisible();
  await expect(page.getByTestId('kit-0-0')).toBeHidden();

  const first = page.getByTestId('strip-row-0');
  const third = page.getByTestId('strip-row-8');
  await expect(chipValue(first, 'chance')).toHaveText('100%');
  await third.getByTestId('strip-chance').click();
  await expect(third).toHaveAttribute('data-on', 'true');
  await turn(page, drawerKnob(page, 0), -40);
  await expect(chipValue(third, 'chance')).not.toHaveText('100%');
  await expect(chipValue(first, 'chance')).toHaveText('100%');

  await first.getByTestId('strip-condition').click();
  await expect(first).toHaveAttribute('data-on', 'true');
  await expect(third).toHaveAttribute('data-on', 'false');
  const firstOnly = page.getByTestId('condition-first');
  const words = await wordsOf(firstOnly);
  await firstOnly.click();
  await expect(chipValue(first, 'condition')).toHaveText(words);

  await page.getByTestId('strip-expand').click();
  await expect(page.getByTestId('strip-table')).toHaveCount(0);
  await expect(page.getByTestId('kit-0-0')).toHaveAttribute('data-selected', 'true');
  await expect(chipValue(page, 'condition')).toHaveText(words);
});

test('a knob turned over a range of steps writes a ramp of locks, undone as one', async ({
  page,
}) => {
  await startKit(page);
  await editTrack(page);
  const step = (at: number): Locator => page.getByTestId(`kit-1-${at}`);
  const range = [2, 3, 4, 5, 6, 7].map(step);
  await drag(page, await centre(step(2)), await centre(step(7)));
  await expectAll(range, 'data-on', 'true');

  await pressAcross(page, step(2), step(7));
  await expectAll(range, 'data-selected', 'true');
  await expect(step(8)).toHaveAttribute('data-selected', 'false');
  await expect(page.getByTestId('strip-step')).toHaveText('steps 3 to 8');
  await expect(page.getByTestId('way-same')).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByTestId('strip-velocity')).toHaveCount(0);

  const knob = page.locator('.dock [data-testid^="knob-"]').first();
  const lock = page.locator('button[data-testid^="strip-lock-source-"]');
  await turn(page, knob, 30);
  await expectAll(range, 'data-locks', '1');
  await expect(lock).toContainText('moved to');
  await page.getByTestId('undo').click();
  await expectAll(range, 'data-locks', '0');
  await expectAll(range, 'data-selected', 'true');

  await page.getByTestId('way-ramp').click();
  await expect(knob.getByTestId('lock-step')).toHaveText('3–8');
  await turn(page, knob, 60);
  await expectAll(range, 'data-locks', '1');
  await Promise.all(
    range.map((cell) => expect(cell.locator('[data-testid^="lock-mark-source-"]')).toBeVisible()),
  );
  await expect(knob).toHaveAttribute('data-locked', 'true');

  await longPress(page, step(2));
  await expect(lock).toContainText('glides on');
  const low = await wordsOf(lock);
  await longPress(page, step(7));
  await expect(lock).toBeVisible();
  await expect(lock).not.toContainText('glides on');
  expect(await wordsOf(lock)).not.toBe(low);

  await page.getByTestId('undo').click();
  await expectAll(range, 'data-locks', '0');
  await expectAll(range, 'data-on', 'true');
  await expect(lock).toHaveCount(0);
});

test('a range is also taken with Shift, by pointer and from the keyboard', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = (at: number): Locator => page.getByTestId(`kit-1-${at}`);
  await drag(page, await centre(step(2)), await centre(step(7)));
  await longPress(page, step(2));
  await step(5).click({ modifiers: ['Shift'] });
  await expect(page.getByTestId('strip-step')).toHaveText('steps 3 to 6');
  await expectAll([2, 3, 4, 5].map(step), 'data-selected', 'true');
  await expectAll([2, 3, 4, 5, 6, 7].map(step), 'data-on', 'true');
  await page.keyboard.press('Escape');
  await expect(step(2)).toHaveAttribute('data-selected', 'false');

  await step(3).focus();
  await page.keyboard.press('Shift+Enter');
  await expect(page.getByTestId('strip-step')).toHaveText('step 4');
  await page.keyboard.press('Shift+ArrowRight');
  await page.keyboard.press('Shift+ArrowRight');
  await expect(page.getByTestId('strip-step')).toHaveText('steps 4 to 6');
  await expect(step(5)).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('strip-nudge')).toBeFocused();
  await page.keyboard.press('Enter');
  await drawerKnob(page, 1).focus();
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowUp');
  await expect(chipValue(page, 'nudge')).not.toHaveText('0.0%');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await longPress(page, step(5));
  await expect(chipValue(page, 'nudge')).not.toHaveText('0.0%');
  await longPress(page, step(6));
  await expect(chipValue(page, 'nudge')).toHaveText('0.0%');
});

test('the strip of a melodic step shows its notes, length and sound', async ({ page }) => {
  await startKit(page);
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await expect(page.locator('[data-testid^="track-"][data-on="true"]')).toBeVisible();
  await editTrack(page);
  const note = page.getByTestId('pitch-67-4');
  await note.click();
  await page.getByTestId('pitch-65-4').click();
  await expect(page.getByTestId('velocity-lane')).toBeVisible();
  const top = (await note.boundingBox())?.y;

  await longPress(page, note);
  await expect(page.getByTestId('velocity-lane')).toBeHidden();
  expect((await note.boundingBox())?.y).toBe(top);
  await expect(chipValue(page, 'notes')).toHaveText('G4 F4');

  await page.getByTestId('strip-gate').click();
  await expect(page.getByTestId('gate-length')).toHaveText('1 step');
  await page.getByTestId('gate-longer').click();
  await page.getByTestId('gate-longer').click();
  await expect(chipValue(page, 'gate')).toHaveText('3 steps');
  await expect(page.getByTestId('gate-length')).toHaveText('3 steps');
  await page.getByTestId('gate-shorter').click({ modifiers: ['Shift'] });
  await expect(chipValue(page, 'gate')).toHaveText('2.75 steps');
  await expect(page.getByTestId('note-67-4')).toHaveAttribute('data-length', '2.75');

  await page.getByTestId('strip-velocity').click();
  const loud = await wordsOf(chipValue(page, 'velocity'));
  const fader = await centre(page.getByTestId('step-velocity').locator('.fader-rail'));
  await drag(page, fader, { x: fader.x - 40, y: fader.y });
  await expect(chipValue(page, 'velocity')).not.toHaveText(loud);

  await page.getByTestId('strip-sound').click();
  const own = await wordsOf(chipValue(page, 'sound'));
  const other = page.locator('[data-testid^="step-sound-"]').nth(1);
  const name = await wordsOf(other);
  await other.click();
  await expect(chipValue(page, 'sound')).toHaveText(name);
  await page.getByTestId('step-sound-own').click();
  await expect(chipValue(page, 'sound')).toHaveText(own);

  await page.getByTestId('strip-notes').click();
  await page.getByTestId('remove-note-65').click();
  await expect(chipValue(page, 'notes')).toHaveText('G4');
  await expect(page.getByTestId('pitch-65-4')).toHaveAttribute('data-on', 'false');
  await expect(note).toHaveAttribute('data-selected', 'true');
});

test('a selected step takes locks from the effects and the synth screens', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const step = page.getByTestId('kit-0-4');
  await longPress(page, step);
  await expect(step).toHaveAttribute('data-selected', 'true');

  await page.getByTestId('effects').click();
  const marker = page.getByTestId('step-marker');
  await expect(page.getByTestId('marker-step')).toContainText('step 5');
  const level = page.getByTestId('effects-screen').getByTestId('knob-0');
  const base = await level.getAttribute('data-value');
  await expect(level.getByTestId('lock-step')).toHaveText('5');
  await turn(page, level, -30);
  await expect(level).toHaveAttribute('data-locked', 'true');
  await expect(marker.getByTestId('marker-lock-track_mix-0')).toContainText('dB');

  await page.getByTestId('socket-track-0').click();
  await page.getByTestId('add-lp.drive').click();
  await page.getByTestId('open-track-0').click();
  const insert = page.getByTestId('controls').getByTestId('knob-0');
  await turn(page, insert, 30);
  await expect(insert).toHaveAttribute('data-locked', 'true');
  await expect(marker.locator('[data-testid^="marker-lock-insert-0-"]')).toBeVisible();
  await page.getByTestId('back').click();

  await page.getByTestId('synth').click();
  await expect(marker).toBeVisible();
  await page.getByTestId('page-filter').click();
  const cutoff = page.getByTestId('controls').getByTestId('knob-1');
  await turn(page, cutoff, -30);
  await expect(cutoff).toHaveAttribute('data-locked', 'true');
  await expect(marker.getByTestId('marker-lock-shell-1')).toContainText('Hz');
  await page.getByTestId('mod-open-0').click();
  const amount = page.getByTestId('controls').locator('[data-testid^="knob-"]').last();
  await turn(page, amount, 30);
  await expect(marker.locator('[data-testid^="marker-lock-mod-0-"]')).toBeVisible();

  await page.getByTestId('back').click();
  await expect(step).toHaveAttribute('data-selected', 'true');
  await expect(step).toHaveAttribute('data-locks', '4');
  await expect(step.locator('[data-testid="lock-mark-track_mix-0"]')).toBeVisible();
  const mixLock = page.getByTestId('strip-lock-track_mix-0');
  await expect(mixLock).toContainText('Level');
  await expect(mixLock).toContainText('dB');
  await expect(page.getByTestId('strip-lock-shell-1')).toContainText('Hz');
  await page.getByTestId('strip-lock-shell-1').click();
  await page.getByTestId('remove-lock').click();
  await expect(page.getByTestId('strip-lock-shell-1')).toHaveCount(0);
  await expect(step).toHaveAttribute('data-locks', '3');

  await page.getByTestId('effects').click();
  await level.click();
  await expect(level).toHaveAttribute('data-locked', 'false');
  await expect(level).toHaveAttribute('data-value', base ?? '');
  await expect(marker.getByTestId('marker-lock-track_mix-0')).toHaveCount(0);
  await marker.locator('[data-testid^="marker-lock-insert-0-"]').click();
  await expect(marker.locator('[data-testid^="marker-lock-insert-0-"]')).toHaveCount(0);

  await page.getByTestId('marker-done').click();
  await expect(marker).toHaveCount(0);
  await expect(level.getByTestId('lock-step')).toHaveCount(0);
  await turn(page, level, -30);
  await expect(level).toHaveAttribute('data-locked', 'false');
  await expect(level).not.toHaveAttribute('data-value', base ?? '');
  await page.getByTestId('back').click();
  await expect(step).toHaveAttribute('data-locks', '1');
});

test('fill steps sound only while the fill control is held', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = (at: number): Locator => page.getByTestId(`kit-0-${at}`);
  await drag(page, await centre(step(0)), await centre(step(15)));
  await expect(step(15)).toHaveAttribute('data-on', 'true');
  await pressAcross(page, step(0), step(15));
  await page.getByTestId('strip-condition').click();
  const whenFilling = page.getByTestId('condition-fill');
  const words = await wordsOf(whenFilling);
  await whenFilling.click();
  await expect(chipValue(page, 'condition')).toHaveText(words);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');

  const fill = page.getByTestId('fill');
  await page.getByTestId('play').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await expect(fill).toHaveAttribute('data-on', 'false');
  await page.waitForTimeout(1_500);
  expect(await peak(page)).toBeLessThan(0.001);

  const at = await centre(fill);
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await expect(fill).toHaveAttribute('data-on', 'true');
  await expect.poll(() => peak(page), { timeout: 10_000 }).toBeGreaterThan(0.01);
  await page.mouse.up();
  await expect(fill).toHaveAttribute('data-on', 'false');
  await expect.poll(() => peak(page), { timeout: 20_000 }).toBeLessThan(0.001);

  await fill.focus();
  await page.keyboard.down('Space');
  await expect(fill).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await expect.poll(() => peak(page), { timeout: 10_000 }).toBeGreaterThan(0.01);
  await page.keyboard.up('Space');
  await expect(fill).toHaveAttribute('data-on', 'false');
});

async function holdFillByKey(page: Page): Promise<Locator> {
  await startKit(page);
  const fill = page.getByTestId('fill');
  await fill.focus();
  await page.keyboard.down('Space');
  await expect(fill).toHaveAttribute('data-on', 'true');
  return fill;
}

async function pressFillByTouch(page: Page): Promise<Locator> {
  await startKit(page);
  const fill = page.getByTestId('fill');
  await fill.dispatchEvent('pointerdown', { pointerId: 31, pointerType: 'touch', button: 0, buttons: 1 });
  await expect(fill).toHaveAttribute('data-on', 'true');
  return fill;
}

test('fill is let go when its pointer is cancelled', async ({ page }) => {
  const fill = await pressFillByTouch(page);
  await fill.dispatchEvent('pointercancel', { pointerId: 31, pointerType: 'touch' });
  await expect(fill).toHaveAttribute('data-on', 'false');
});

test('fill is let go when it loses its pointer', async ({ page }) => {
  const fill = await pressFillByTouch(page);
  await fill.dispatchEvent('lostpointercapture', { pointerId: 31, pointerType: 'touch' });
  await expect(fill).toHaveAttribute('data-on', 'false');
});

test('fill is let go when focus leaves it', async ({ page }) => {
  const fill = await holdFillByKey(page);
  await fill.blur();
  await expect(fill).toHaveAttribute('data-on', 'false');
});

test('fill is let go when the window loses focus', async ({ page }) => {
  const fill = await pressFillByTouch(page);
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await expect(fill).toHaveAttribute('data-on', 'false');
});

test('fill is let go when the page is hidden', async ({ page }) => {
  const fill = await pressFillByTouch(page);
  await page.evaluate(() => {
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await expect(fill).toHaveAttribute('data-on', 'false');
});

test('fill is let go when the song is left', async ({ page }) => {
  await recordActions(page);
  await pressFillByTouch(page);
  await clearSent(page);
  await page.evaluate(() => {
    const home = document.querySelector('[data-testid="home"]');
    if (home instanceof HTMLElement) home.click();
  });
  await expect(page.getByTestId('home-screen')).toBeVisible();
  const fills = (await sent(page)).map((one) => one.json).filter((json) => json.includes('set_fill'));
  expect(fills).toEqual(['{"type":"set_fill","held":false}']);
});
