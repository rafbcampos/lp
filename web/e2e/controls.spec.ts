import type { Locator, Page } from '@playwright/test';
import { centre, drag, editTrack, expect, inTurn, longPress, startKit, test } from './support.ts';

const DRAG_SPAN_PX = 200;
const FINE = 0.1;

function decay(page: Page): Locator {
  return page.locator('.dock').getByTestId('knob-2');
}

function tune(page: Page): Locator {
  return page.locator('.dock').getByTestId('knob-1');
}

async function valueOf(knob: Locator): Promise<number> {
  return Number(await knob.getAttribute('aria-valuenow'));
}

async function grab(page: Page, knob: Locator): Promise<{ x: number; y: number }> {
  const at = await centre(knob.locator('.knob-dial'));
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  return at;
}

async function settled(page: Page, knob: Locator, value: number): Promise<void> {
  await expect.poll(() => valueOf(knob)).toBeCloseTo(value, 6);
  await page.waitForTimeout(700);
  expect(await valueOf(knob)).toBeCloseTo(value, 6);
}

test('a drag turns a knob in proportion to the pixels moved, finer than a percent', async ({ page }) => {
  await startKit(page);
  const knob = decay(page);
  const before = await valueOf(knob);
  const at = await grab(page, knob);
  await page.mouse.move(at.x, at.y - 3);
  await page.mouse.up();
  await settled(page, knob, before + 3 / DRAG_SPAN_PX);
  await expect(knob).toHaveAttribute('aria-valuetext', `${((before + 3 / DRAG_SPAN_PX) * 100).toFixed(1)}%`);

  const from = await valueOf(knob);
  const again = await grab(page, knob);
  await page.mouse.move(again.x, again.y - 37, { steps: 9 });
  await page.mouse.up();
  await settled(page, knob, from + 37 / DRAG_SPAN_PX);
});

test('Shift pressed in the middle of a drag makes it fine from there on, without a jump', async ({ page }) => {
  await startKit(page);
  const knob = decay(page);
  const before = await valueOf(knob);
  const at = await grab(page, knob);
  await page.mouse.move(at.x, at.y - 20, { steps: 4 });
  await expect.poll(() => valueOf(knob)).toBeCloseTo(before + 20 / DRAG_SPAN_PX, 6);
  await page.keyboard.down('Shift');
  await page.mouse.move(at.x, at.y - 20);
  await expect.poll(() => valueOf(knob)).toBeCloseTo(before + 20 / DRAG_SPAN_PX, 6);
  await page.mouse.move(at.x, at.y - 40, { steps: 4 });
  await expect(knob).toHaveAttribute('data-fine', 'true');
  await page.keyboard.up('Shift');
  await page.mouse.move(at.x, at.y - 50, { steps: 2 });
  await page.mouse.up();
  await expect(knob).toHaveAttribute('data-fine', 'false');
  await settled(page, knob, before + (20 + 20 * FINE + 10) / DRAG_SPAN_PX);
});

test('the wheel over a knob turns it, never scrolls the page, and one burst is one undo', async ({ page }) => {
  await startKit(page);
  const knob = decay(page);
  const before = await valueOf(knob);
  const box = await knob.boundingBox();
  const at = await centre(knob);
  await page.mouse.move(at.x, at.y);
  await inTurn([0, 1, 2, 3, 4], () => page.mouse.wheel(0, -60));
  await expect.poll(() => valueOf(knob)).toBeGreaterThan(before + 0.03);
  const turned = await valueOf(knob);
  await page.waitForTimeout(700);
  expect(await valueOf(knob)).toBeCloseTo(turned, 6);
  expect(await page.evaluate(() => [window.scrollY, document.scrollingElement?.scrollTop ?? 0])).toEqual([0, 0]);
  expect(await knob.boundingBox()).toEqual(box);

  await page.keyboard.down('Shift');
  await page.mouse.wheel(0, 60);
  await page.keyboard.up('Shift');
  await expect.poll(() => valueOf(knob)).toBeLessThan(turned);
  const fine = turned - (await valueOf(knob));
  expect(fine).toBeLessThan((turned - before) / 20);
  await page.waitForTimeout(700);

  await page.getByTestId('undo').click();
  await settled(page, knob, turned);
  await page.getByTestId('undo').click();
  await settled(page, knob, before);
});

test('a value is typed in real units, and text that is not one is refused', async ({ page }) => {
  await startKit(page);
  const knob = decay(page);
  const before = await valueOf(knob);
  await knob.locator('.knob-value').click();
  const entry = knob.getByTestId('value-entry');
  await expect(entry).toBeFocused();
  await entry.fill('loud');
  await entry.press('Enter');
  await expect(entry).toHaveAttribute('aria-invalid', 'true');
  expect(await valueOf(knob)).toBe(before);
  await entry.press('Escape');
  await expect(entry).toHaveCount(0);
  await expect(knob).toBeFocused();
  expect(await valueOf(knob)).toBe(before);

  await knob.press('Enter');
  await entry.fill('61.5%');
  await entry.press('Enter');
  await expect(entry).toHaveCount(0);
  await settled(page, knob, 0.615);
  await expect(knob).toHaveAttribute('aria-valuetext', '61.5%');

  const pitch = tune(page);
  await pitch.locator('.knob-value').click();
  await pitch.getByTestId('value-entry').fill('-7');
  await pitch.getByTestId('value-entry').press('Enter');
  await expect(pitch).toHaveAttribute('aria-valuetext', '−7.0 st');

  await page.getByTestId('undo').click();
  await expect(pitch).not.toHaveAttribute('aria-valuetext', '−7.0 st');
  await page.getByTestId('undo').click();
  await settled(page, knob, before);
});

test('Tab from a typed value keeps it and moves on to the next control', async ({ page }) => {
  await startKit(page);
  const knob = decay(page);
  await knob.focus();
  await page.keyboard.press('Enter');
  const entry = knob.getByTestId('value-entry');
  await expect(entry).toBeFocused();
  await entry.fill('42%');
  await page.keyboard.press('Tab');
  await expect(entry).toHaveCount(0);
  await settled(page, knob, 0.42);
  await expect(knob).not.toBeFocused();
  await expect(page.locator('.dock').getByTestId('knob-3')).toBeFocused();
});

test('keys step finely, finer with Shift, coarsely by page, and reach both ends', async ({ page }) => {
  await startKit(page);
  const knob = decay(page);
  const before = await valueOf(knob);
  await knob.focus();
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('Shift+ArrowUp');
  await expect.poll(() => valueOf(knob)).toBeCloseTo(before + 0.011, 6);
  await page.keyboard.press('PageDown');
  await expect.poll(() => valueOf(knob)).toBeCloseTo(before + 0.011 - 0.1, 6);
  await page.keyboard.press('End');
  await expect(knob).toHaveAttribute('aria-valuetext', '100.0%');
  await page.keyboard.press('Home');
  await expect(knob).toHaveAttribute('aria-valuetext', '0.0%');
});

test('a double-click puts a knob back where it starts', async ({ page }) => {
  await startKit(page);
  const knob = tune(page);
  await expect(knob).not.toHaveAttribute('aria-valuetext', '0.0 st');
  await knob.locator('.knob-dial').dblclick();
  await expect(knob).toHaveAttribute('aria-valuetext', '0.0 st');
});

test('the help line says how to turn the touched control', async ({ page }) => {
  await startKit(page);
  await decay(page).hover();
  await expect(page.getByTestId('rail-hint')).toContainText('Shift');
  await page.getByTestId('tempo').hover();
  await expect(page.getByTestId('rail-hint')).toContainText('tap');
});

test('a held step takes a lock from the wheel, fine with Shift', async ({ page }) => {
  await startKit(page);
  await editTrack(page);
  const step = page.getByTestId('kit-1-4');
  await step.click();
  await expect(step).toHaveAttribute('data-on', 'true');
  await longPress(page, step);
  await expect(step).toHaveAttribute('data-selected', 'true');
  const knob = decay(page);
  const base = await valueOf(knob);
  const at = await centre(knob);
  await page.mouse.move(at.x, at.y);
  await page.keyboard.down('Shift');
  await page.mouse.wheel(0, -100);
  await page.keyboard.up('Shift');
  await expect(step).toHaveAttribute('data-locks', '1');
  await expect(knob).toHaveAttribute('data-locked', 'true');
  const locked = await valueOf(knob);
  expect(locked).toBeGreaterThan(base);
  expect(locked - base).toBeLessThan(0.01);
});

test('the tempo turns with the wheel and takes a typed tempo', async ({ page }) => {
  await startKit(page);
  const tempo = page.getByTestId('tempo');
  const before = Number(await tempo.getAttribute('aria-valuenow'));
  await tempo.hover();
  await page.mouse.wheel(0, -100);
  await expect.poll(async () => Number(await tempo.getAttribute('aria-valuenow'))).toBeGreaterThan(before);
  await tempo.press('Enter');
  await tempo.getByTestId('value-entry').fill('128.5');
  await tempo.getByTestId('value-entry').press('Enter');
  await expect(tempo).toHaveAttribute('aria-valuenow', '128.50');
  await expect(tempo.locator('.tempo-value')).toHaveText('128.50');
});

test('a fader turns relatively, by drag and by wheel, and takes a typed value', async ({ page }) => {
  await startKit(page);
  await page.getByTestId('dock-play').click();
  const quantise = page.getByTestId('quantise');
  await expect(quantise).toHaveAttribute('aria-valuenow', '100');
  const rail = await centre(quantise.locator('.fader-rail'));
  await drag(page, rail, { x: rail.x - 40, y: rail.y });
  await expect(quantise).toHaveAttribute('aria-valuenow', '80');
  await quantise.hover();
  await page.mouse.wheel(0, 200);
  await expect.poll(async () => Number(await quantise.getAttribute('aria-valuenow'))).toBeLessThan(80);
  await quantise.locator('.fader-value').click();
  await quantise.getByTestId('value-entry').fill('35');
  await quantise.getByTestId('value-entry').press('Enter');
  await expect(quantise).toHaveAttribute('aria-valuenow', '35');
  await expect(quantise).toHaveAttribute('aria-valuetext', '35%');
});
