import type { Locator, Page } from '@playwright/test';

import { chooseLoop, editTrack, expect, inTurn, loudestOver, startBlank, stopAndWait, test } from './support.ts';

const LOOP = 'house/bare-bones';
const SYNTHESISED_ROWS = ['Kick', 'Snare', 'Clap', 'Closed hat', 'Open hat', 'Tom', 'Rim', 'Shaker'];
const ACOUSTIC_ROWS = [
  'Kick',
  'Snare',
  'Clap',
  'Closed hat',
  'Open hat',
  'Side stick',
  'Tambourine',
  'Low tom',
  'High tom',
  'Ride',
  'Crash',
  'Cowbell',
];

function rowNames(page: Page): Promise<string[]> {
  return page.locator('.row-title').allTextContents();
}

function stepsOn(page: Page): Promise<string[]> {
  return page
    .locator('.grid-body [data-cell][data-on="true"]')
    .evaluateAll((cells) => cells.map((cell) => cell.getAttribute('data-testid') ?? ''));
}

async function openKits(page: Page): Promise<Locator> {
  await page.getByTestId('kit').click();
  const list = page.getByTestId('kit-list');
  await expect(list).toBeVisible();
  return list;
}

async function hear(page: Page, kit: string): Promise<Locator> {
  const choice = page.getByTestId(`kit-${kit}`);
  await choice.click();
  await expect(choice).toHaveAttribute('data-heard', 'true', { timeout: 30_000 });
  return choice;
}

async function take(page: Page, kit: string, rows: readonly string[]): Promise<void> {
  await openKits(page);
  const choice = await hear(page, kit);
  await choice.click();
  await expect.poll(() => rowNames(page), { timeout: 30_000 }).toEqual(rows);
  await expect(page.getByTestId('kit-list')).toBeHidden();
}

async function withALoop(page: Page): Promise<string[]> {
  await startBlank(page);
  await chooseLoop(page, LOOP);
  await stopAndWait(page);
  const written = await stepsOn(page);
  expect(written.length).toBeGreaterThan(3);
  return written;
}

test('a kit is heard on the beat without touching the song, then taken in place with every step where it was, and one undo brings the sounds back', async ({
  page,
}) => {
  const written = await withALoop(page);
  expect(await rowNames(page)).toEqual(SYNTHESISED_ROWS);

  const list = await openKits(page);
  await expect(page.getByTestId('kit-note')).toBeVisible();
  await expect(list.locator('.kit-choice')).toHaveCount(3);
  await expect(list.locator('.kit-choice[data-in-use="true"]')).toHaveAttribute('data-testid', 'kit-synthesised');
  const acoustic = page.getByTestId('kit-acoustic');
  await expect(acoustic).toContainText('Side stick');
  await acoustic.click();
  await expect(page.getByTestId('kit-fetching')).toBeVisible();
  await expect(acoustic).toHaveAttribute('data-heard', 'true', { timeout: 30_000 });
  await expect(page.getByTestId('kit-fetching')).toBeHidden();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  expect(await loudestOver(page, 2_500)).toBeGreaterThan(0.01);
  expect(await rowNames(page)).toEqual(SYNTHESISED_ROWS);
  expect(await stepsOn(page)).toEqual(written);

  await page.keyboard.press('Escape');
  await expect(list).toBeHidden();
  await expect(page.getByTestId('kit')).toBeFocused();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
  await page.getByTestId('undo').click();
  await expect.poll(() => stepsOn(page)).toEqual([]);
  await expect(page.getByTestId('undo')).toBeDisabled();
  await page.getByTestId('redo').click();
  await expect.poll(() => stepsOn(page)).toEqual(written);

  await take(page, 'acoustic', ACOUSTIC_ROWS);
  expect(await stepsOn(page)).toEqual(written);
  await page.getByTestId('kit-row-5').click();
  await expect(page.getByTestId('controls')).toContainText('Side stick');

  await page.getByTestId('undo').click();
  await expect.poll(() => rowNames(page)).toEqual(SYNTHESISED_ROWS);
  expect(await stepsOn(page)).toEqual(written);
  await page.getByTestId('undo').click();
  await expect.poll(() => stepsOn(page)).toEqual([]);
});

test('a track on a recorded kit goes back to the synthesised one and its steps hold', async ({ page }) => {
  const written = await withALoop(page);
  await take(page, 'acoustic', ACOUSTIC_ROWS);
  await expect(page.getByTestId('kit-row-sound-0')).toBeHidden();

  const back = [...SYNTHESISED_ROWS.slice(0, 5), ...ACOUSTIC_ROWS.slice(5)];
  await openKits(page);
  const synthesised = page.getByTestId('kit-synthesised');
  const acoustic = page.getByTestId('kit-acoustic');
  await expect(acoustic).toHaveAttribute('data-in-use', 'true');
  await expect(acoustic).toContainText('In use on this track');
  await expect(synthesised).toHaveAttribute('data-in-use', 'false');
  await acoustic.click();
  await expect(acoustic).toHaveAttribute('data-heard', 'false');
  await expect(acoustic).toHaveAttribute('data-state', 'current');
  expect(await rowNames(page)).toEqual(ACOUSTIC_ROWS);
  await synthesised.click();
  await expect(synthesised).toHaveAttribute('data-heard', 'true');
  await synthesised.click();
  await expect(synthesised).toHaveAttribute('data-taken', 'true');
  await expect(page.getByTestId('kit-row-sound-0')).toBeVisible({ timeout: 10_000 });
  expect((await rowNames(page)).slice(0, 5)).toEqual(back.slice(0, 5));
  expect(await rowNames(page)).toHaveLength(ACOUSTIC_ROWS.length);
  expect(await stepsOn(page)).toEqual(written);
  await expect(page.getByTestId('kit-list')).toBeHidden();
  await openKits(page);
  await expect(synthesised).toHaveAttribute('data-in-use', 'true');
  await expect(acoustic).toHaveAttribute('data-in-use', 'false');
  await page.keyboard.press('Escape');
  await page.getByTestId('undo').click();
  await expect.poll(() => rowNames(page)).toEqual(ACOUSTIC_ROWS);
  await openKits(page);
  await expect(acoustic).toHaveAttribute('data-in-use', 'true');
});

test('a row is removed from the track menu with its hits and falls silent, and undo brings the hits and the sound back', async ({
  page,
}) => {
  await startBlank(page);
  await editTrack(page);
  const kicks = ['kit-0-0', 'kit-0-4', 'kit-0-8', 'kit-0-12'];
  await inTurn(kicks, (kick) => page.getByTestId(kick).click());
  await expect.poll(() => stepsOn(page)).toEqual(kicks);
  await page.getByTestId('play').click();
  await expect(async () => {
    expect(await loudestOver(page, 600)).toBeGreaterThan(0.01);
  }).toPass({ timeout: 20_000 });

  await page.getByTestId('kit-row-0').click();
  await page.getByTestId('track-menu').click();
  const remove = page.getByTestId('remove-row');
  await expect(remove).toHaveText('Remove this row (Kick)');
  await expect(page.getByTestId('remove-row-note')).toContainText('Undo');
  await remove.click();
  await expect.poll(() => rowNames(page)).toEqual(SYNTHESISED_ROWS.slice(1));
  await expect.poll(() => stepsOn(page)).toEqual([]);
  await expect(async () => {
    expect(await loudestOver(page, 600)).toBeLessThan(0.001);
  }).toPass({ timeout: 20_000 });
  await expect(page.getByTestId('kit-row-0')).toHaveAttribute('data-on', 'true');

  await page.getByTestId('undo').click();
  await expect.poll(() => rowNames(page)).toEqual(SYNTHESISED_ROWS);
  await expect.poll(() => stepsOn(page)).toEqual(kicks);
  await expect(async () => {
    expect(await loudestOver(page, 600)).toBeGreaterThan(0.01);
  }).toPass({ timeout: 20_000 });
});

test('with nothing written yet a kit is still heard by tapping its sounds', async ({ page }) => {
  await startBlank(page);
  await editTrack(page);
  await openKits(page);
  await hear(page, 'acoustic');
  const sound = page.getByTestId('kit-sound-0');
  await expect(sound).toHaveText('Kick');
  await expect(async () => {
    const heard = loudestOver(page, 600);
    await sound.dispatchEvent('pointerdown', { button: 0, pointerId: 7 });
    const loudest = await heard;
    await sound.dispatchEvent('pointerup', { button: 0, pointerId: 7 });
    expect(loudest).toBeGreaterThan(0.01);
  }).toPass({ timeout: 20_000 });
  await expect(page.getByTestId('kit-acoustic')).toHaveAttribute('data-heard', 'true');
  expect(await rowNames(page)).toEqual(SYNTHESISED_ROWS);
  await page.locator('[popover]:popover-open').getByTestId('menu-close').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
  await expect(page.getByTestId('undo')).toBeDisabled();
});

test('twelve rows stay reachable in the kit grid at 1024 by 768 and the ruler stays in view', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await withALoop(page);
  await take(page, 'acoustic', ACOUSTIC_ROWS);

  const body = page.locator('.grid-body');
  const last = page.getByTestId(`kit-row-${ACOUSTIC_ROWS.length - 1}`);
  const inBody = async (row: Locator): Promise<boolean> => {
    const stage = await body.boundingBox();
    const box = await row.boundingBox();
    if (stage === null || box === null) return false;
    return box.y >= stage.y - 1 && box.y + box.height <= stage.y + stage.height + 1;
  };
  expect(await inBody(last)).toBe(false);
  const more = page.getByTestId('rows-below');
  await expect(more).toBeVisible();
  await expect(async () => {
    if (await more.isVisible()) await more.click();
    await expect(more).toBeHidden({ timeout: 1_500 });
  }).toPass({ timeout: 15_000 });
  expect(await inBody(last)).toBe(true);
  const ruler = await page.locator('.grid-body .ruler').boundingBox();
  const stage = await body.boundingBox();
  expect(Math.abs((ruler?.y ?? -100) - (stage?.y ?? 0))).toBeLessThanOrEqual(1);
  await page.getByTestId(`kit-${ACOUSTIC_ROWS.length - 1}-0`).click();
  await expect(page.getByTestId(`kit-${ACOUSTIC_ROWS.length - 1}-0`)).toHaveAttribute('data-on', 'true');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

  const list = await openKits(page);
  const fits = await list.evaluate((element) => element.scrollWidth <= element.clientWidth + 1);
  expect(fits).toBe(true);
});

test('the sampler screen swaps the kit of a kit track with the same picker and only adds a track from a melodic one', async ({
  page,
}) => {
  await withALoop(page);
  await take(page, 'acoustic', ACOUSTIC_ROWS);
  await page.getByTestId('kit-row-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('kits').click();
  await expect(page.getByTestId('kit-note')).toBeVisible();
  await expect(page.getByTestId('kit-percussion')).toBeVisible();
  await expect(page.getByTestId('kit-add-percussion')).toBeVisible();
  await page.keyboard.press('Escape');

  await page.getByTestId('back').click();
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.sampler').click();
  await page.getByTestId('kits').click();
  await expect(page.getByTestId('kit-list')).toHaveAttribute('data-swaps', 'false');
  await expect(page.getByTestId('kit-note')).toBeHidden();
  await expect(page.getByTestId('kit-synthesised')).toHaveCount(0);
  await page.getByTestId('kit-add-synthesised').click();
  await expect(page.getByTestId('synth-sound')).toContainText('Drums', { timeout: 10_000 });
  await page.getByTestId('back').click();
  await page.getByTestId('overview').click();
  await expect(page.getByTestId('track-2')).toHaveAttribute('data-on', 'true');
});
