import type { Locator, Page } from '@playwright/test';
import { CHORD_TILES, fourChords, heard, names, openBoard, place, quiet, shape, undo } from './chord-board.ts';
import { centre, drag, expect, inTurn, lanesAtRest, longPress, startBlank, test } from './support.ts';
import { type TextFault, textFaults } from './text-boxes.ts';

function edgeOf(page: Page, step: number): Locator {
  return page.getByTestId(`edge-${step}`);
}

test('a palette pad sounds at once in a blank song, before any chord is placed', async ({ page }) => {
  await startBlank(page);
  await openBoard(page);
  await quiet(page);
  await page.getByTestId('palette-0').click();
  await heard(page);
  await expect(page.locator(CHORD_TILES)).toHaveCount(0);
  await expect(page.getByTestId('undo')).toBeDisabled();
});

test('four chords placed across four bars loop and sound once a Chords track plays them, and each step undoes', async ({
  page,
}) => {
  await startBlank(page);
  await openBoard(page);
  await fourChords(page);
  await expect(page.getByTestId('bar-4')).toHaveAttribute('data-grows', 'false');
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('play').click();
  await quiet(page);
  await page.getByTestId('add-chords').click();
  await heard(page);
  await undo(page);
  await page.getByTestId('open-chords').click();
  await inTurn([['C', 'Am', 'F'], ['C', 'Am'], ['C'], []], async (expected) => {
    await undo(page);
    await expect.poll(() => names(page)).toEqual(expected);
  });
});

test('a chord is lengthened by its edge, replaced from the palette, and both undo', async ({ page }) => {
  await startBlank(page);
  await openBoard(page);
  await fourChords(page);
  const lane = page.getByTestId('board-lane');
  const box = await lane.boundingBox();
  if (box === null) throw new Error('the lane is not on screen');
  const start = await centre(edgeOf(page, 0));
  await drag(page, start, { x: box.x + box.width * 0.3, y: start.y });
  await expect(page.getByTestId('board-chord-24')).toBeVisible();
  await expect(page.getByTestId('board-chord-16')).toHaveCount(0);

  await page.getByTestId('board-chord-24').click();
  await expect(page.getByTestId('board-chord-24')).toHaveAttribute('data-selected', 'true');
  await page.getByTestId('shaper-back').click();
  await place(page, 'palette-1');
  await expect.poll(() => names(page)).toEqual(['C', 'Dm', 'F', 'G']);

  await undo(page);
  await expect.poll(() => names(page)).toEqual(['C', 'Am', 'F', 'G']);
  await undo(page);
  await expect(page.getByTestId('board-chord-16')).toBeVisible();
});

test('a pad held long offers its other kinds, and one is placed', async ({ page }) => {
  await startBlank(page);
  await openBoard(page);
  await longPress(page, page.getByTestId('palette-4'));
  await page.mouse.up();
  await expect(page.getByTestId('colours')).toBeVisible();
  const seventh = page.getByTestId('colour-seventh');
  await seventh.click();
  await expect(seventh).toHaveAttribute('data-state', 'trying');
  await seventh.click();
  await expect.poll(() => names(page)).toEqual(['G7']);
  await expect(page.getByTestId('colours')).toHaveCount(0);
});

test('an idea is heard as ghost chords over the loop and kept with one more tap', async ({ page }) => {
  await startBlank(page);
  await openBoard(page);
  const idea = page.getByTestId('offer-0');
  await idea.click();
  await expect(idea).toHaveAttribute('data-state', 'trying');
  await expect(page.getByTestId('ghost-chord').first()).toBeVisible();
  await expect(page.locator(CHORD_TILES)).toHaveCount(0);
  await heard(page);
  await idea.click();
  await expect.poll(() => page.locator(CHORD_TILES).count()).toBeGreaterThan(0);
  await expect(page.getByTestId('ghost-chord')).toHaveCount(0);
});

test('touching a chord shows its number in the key in the rail, never in the lane', async ({ page }) => {
  await startBlank(page);
  await openBoard(page);
  await place(page, 'palette-4');
  const tile = page.getByTestId('board-chord-0');
  await expect(tile).toHaveText('G');
  await tile.hover();
  await expect(page.getByTestId('rail-words')).toContainText('V');
  await page.getByTestId('shelf-close').click();
  const lane = page.getByTestId('chord-lane');
  await expect(lane).not.toContainText('V');
  await page.getByTestId('palette-0').waitFor({ state: 'detached' });
  await expect(lane.locator('.chord:not(.opening)').first()).toHaveText('G');
});

test('a bass track added by its role brings a bass sound and keys down low', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('overview').click();
  await page.getByTestId('add-bass').hover();
  await expect(page.getByTestId('rail-words')).not.toHaveText('');
  await page.getByTestId('add-bass').click();
  await expect(page.getByTestId('track-1')).toHaveAttribute('data-on', 'true');
  await expect(page.locator('.dock .dock-name')).toHaveText('Bass');
  await expect(page.getByTestId('presets')).toContainText('Round Analog Bass');
  await page.getByTestId('presets').click();
  await expect(page.getByTestId('preset-va/round-analog-bass')).toHaveAttribute('data-on', 'true');
  await page.keyboard.press('Escape');
  await page.getByTestId('dock-play').click();
  await expect(page.getByTestId('key-24')).toBeVisible();
  await expect(page.getByTestId('key-23')).toHaveCount(0);
});

for (const size of [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
]) {
  test(`the chord board keeps the stage, the controls and the rail where they were at ${size.width}×${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await startBlank(page);
    await page.getByTestId('overview').click();
    const boxes = (): Promise<number[][]> =>
      page.evaluate(() =>
        ['[data-stage]', '[data-testid="controls"]', '[data-testid="rail"]'].map((selector) => {
          const box = document.querySelector(selector)?.getBoundingClientRect();
          return box === undefined ? [] : [box.x, box.y, box.width, box.height].map(Math.round);
        }),
      );
    const before = await boxes();
    await page.getByTestId('open-chords').click();
    await longPress(page, page.getByTestId('palette-1'));
    await page.mouse.up();
    await expect(page.getByTestId('colours')).toBeVisible();
    expect(await boxes()).toEqual(before);
    const board = await page.getByTestId('chord-board').boundingBox();
    const stage = await page.locator('[data-stage]').boundingBox();
    if (board === null || stage === null) throw new Error('the board is not on screen');
    expect(board.y + board.height).toBeLessThanOrEqual(stage.y + stage.height + 0.5);
    const sizes = await page
      .locator('.pad')
      .evaluateAll((pads) => pads.map((pad) => Math.min(pad.clientWidth, pad.clientHeight)));
    expect(Math.min(...sizes)).toBeGreaterThanOrEqual(44);
  });
}

test('the overview draws a chords track as the chords it plays', async ({ page }) => {
  await startBlank(page);
  await openBoard(page);
  await fourChords(page);
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('add-chords').click();
  const row = page.locator('[data-testid^="chords-row-"]');
  await expect(row.locator('.chords-row-chord').first()).toHaveText('C');
  await page.getByTestId('chords-row-chord-0').click();
  await expect(page.getByTestId('chord-board')).toBeVisible();
  await expect(page.getByTestId('shaper-name')).toHaveText('C');
  await expect(page.getByTestId('board-chord-0')).toHaveAttribute('data-selected', 'true');
});

test('a chords track sets its register and spread from its row of controls', async ({ page }) => {
  await startBlank(page);
  await openBoard(page);
  await place(page, 'palette-0');
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('add-chords').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('dock-voicing').click();
  const register = page.getByTestId('register');
  const before = await register.getAttribute('aria-valuenow');
  await page.getByTestId('register-higher').click();
  await expect(register).toHaveAttribute('aria-valuenow', String(Number(before) + 1));
  await register.hover();
  await expect(page.getByTestId('rail-words')).not.toHaveText('');
  await page.getByTestId('spread-open').click();
  await expect(page.getByTestId('spread-open')).toHaveAttribute('aria-checked', 'true');
  await undo(page);
  await expect(page.getByTestId('spread-close')).toHaveAttribute('aria-checked', 'true');
  await undo(page);
  await expect(register).toHaveAttribute('aria-valuenow', before ?? '');
});

async function words(page: Page): Promise<TextFault[]> {
  return [
    ...(await textFaults(page, '[data-testid="grid-stage"]')),
    ...(await textFaults(page, '[data-testid="controls"]')),
  ];
}

for (const size of [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
]) {
  test(`no two words overlap and none is cut short on the chord screens at ${size.width}×${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await startBlank(page);
    await page.getByTestId('overview').click();
    const faults: TextFault[] = [...(await words(page))];
    await openBoard(page);
    await lanesAtRest(page);
    await fourChords(page);
    await page.getByTestId('offer-0').click();
    await expect(page.getByTestId('offer-0')).toHaveAttribute('data-state', 'trying');
    await longPress(page, page.getByTestId('palette-1'));
    await page.mouse.up();
    await expect(page.getByTestId('colours')).toBeVisible();
    faults.push(...(await words(page)));
    await shape(page, 16);
    await inTurn(['tone-1', 'tone-5', 'tone-8', 'tone-10'], async (tone) => {
      await page.getByTestId(tone).click();
      await expect(page.getByTestId(tone)).toHaveAttribute('aria-pressed', 'true');
    });
    await page.getByTestId('lowest-f').click();
    await expect(page.getByTestId('lowest-f')).toHaveAttribute('aria-checked', 'true');
    await page.getByTestId('tone-6').hover();
    await expect(page.getByTestId('shaper-move')).not.toHaveText('');
    faults.push(...(await words(page)));
    await page.getByTestId('shaper-back').click();
    await page.getByTestId('offer-0').click();
    await expect(page.getByTestId('offer-0')).toHaveAttribute('data-state', 'trying');
    await page.getByTestId('offer-0').click();
    await expect(page.getByTestId('taken-note')).toBeVisible();
    faults.push(...(await words(page)));
    await page.getByTestId('shelf-close').click();
    await lanesAtRest(page);
    await page.getByTestId('add-chords').click();
    faults.push(...(await words(page)));
    await page.getByTestId('track-1').click();
    await page.getByTestId('dock-voicing').click();
    faults.push(...(await words(page)));
    expect(faults).toEqual([]);
  });
}

const FIXED_DIAGNOSTICS = /\[(STRICT_READ_UNTRACKED|UNSTABLE_LIST_IDENTITY|EFFECT_RELAY_TEAR|EFFECT_WRITES_OWN_SOURCE)\]/;

test('the chord board, its pads, ideas, the chords row and the voicing raise no reactivity warning', async ({
  page,
}) => {
  const warned: string[] = [];
  page.on('console', (message) => {
    if (FIXED_DIAGNOSTICS.test(message.text())) warned.push(message.text().split('\n')[0] ?? '');
  });
  await startBlank(page);
  await openBoard(page);
  await fourChords(page);
  await longPress(page, page.getByTestId('palette-2'));
  await page.mouse.up();
  await shape(page, 16);
  await page.getByTestId('tone-10').click();
  await expect(page.getByTestId('shaper-name')).toHaveText('Am7');
  await page.getByTestId('lowest-c').click();
  await expect(page.getByTestId('lowest-c')).toHaveAttribute('aria-checked', 'true');
  await page.getByTestId('instead-0').click();
  await page.getByTestId('hear-chord').click();
  const start = await centre(edgeOf(page, 0));
  await drag(page, start, { x: start.x + 40, y: start.y });
  await page.getByTestId('shaper-back').click();
  await page.getByTestId('offer-0').click();
  await page.getByTestId('offer-0').click();
  await page.getByTestId('more-offers').click();
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('add-chords').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('dock-voicing').click();
  await page.getByTestId('register-higher').click();
  await page.getByTestId('spread-open').click();
  await expect(page.getByTestId('spread-open')).toHaveAttribute('aria-checked', 'true');
  expect(warned).toEqual([]);
});
