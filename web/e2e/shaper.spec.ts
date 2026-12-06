import type { Page } from '@playwright/test';
import { fourChords, heard, names, openBoard, place, quiet, shape, undo } from './chord-board.ts';
import { expect, inTurn, startBlank, test } from './support.ts';
import { textFaults } from './text-boxes.ts';

async function withC(page: Page): Promise<void> {
  await startBlank(page);
  await openBoard(page);
  await place(page, 'palette-0');
  await expect.poll(() => names(page)).toEqual(['C']);
}

test('a tapped chord sounds and opens into its notes in the palette’s place, with the lane still in view', async ({
  page,
}) => {
  await withC(page);
  await quiet(page);
  await page.getByTestId('board-chord-0').click();
  await heard(page);
  await expect(page.getByTestId('shaper')).toBeVisible();
  await expect(page.getByTestId('palette')).toHaveCount(0);
  await expect(page.getByTestId('board-lane')).toBeVisible();
  await expect(page.getByTestId('shaper-name')).toHaveText('C');
  await expect(page.getByTestId('shaper-said')).not.toHaveText('');
  await expect(page.locator('.tone[aria-pressed="true"] .tone-name')).toHaveText(['C', 'E', 'G']);
  await expect(page.locator('.tone[data-in-key="false"] .tone-name')).toHaveText(['D♭', 'D♯', 'F♯', 'A♭', 'B♭']);
  await quiet(page);
  await page.getByTestId('hear-chord').click();
  await heard(page);
});

test('a note says what it would make before it is tapped, and the tap renames the chord, sounds, and undoes in one', async ({
  page,
}) => {
  await withC(page);
  await shape(page, 0);
  const said = (await page.getByTestId('shaper-said').textContent()) ?? '';
  const seventh = page.getByTestId('tone-10');
  await seventh.hover();
  await expect(page.getByTestId('shaper-move')).toHaveText('Adding B♭ makes C7.');
  await expect(page.getByTestId('rail-words')).toContainText('Adding B♭ makes C7.');
  await expect.poll(() => names(page)).toEqual(['C']);
  await quiet(page);
  await seventh.click();
  await expect(page.getByTestId('shaper-name')).toHaveText('C7');
  await expect.poll(() => names(page)).toEqual(['C7']);
  await heard(page);
  await expect(seventh).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId('shaper-move')).toHaveText('Removing B♭ makes C.');
  await expect(page.getByTestId('shaper-said')).not.toHaveText(said);
  await undo(page);
  await expect(page.getByTestId('shaper-name')).toHaveText('C');
  await expect(page.getByTestId('shaper-said')).toHaveText(said);
  await undo(page);
  await expect.poll(() => names(page)).toEqual([]);
});

test('the root cannot be taken out, and the shaper says why', async ({ page }) => {
  await withC(page);
  await shape(page, 0);
  await page.mouse.move(0, 0);
  await expect(page.getByTestId('shaper-move')).toHaveText('');
  await quiet(page);
  await page.getByTestId('tone-0').dispatchEvent('click');
  await expect(page.getByTestId('shaper-move')).toContainText('C is the root');
  await heard(page);
  await expect(page.getByTestId('tone-0')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId('shaper-name')).toHaveText('C');
  await undo(page);
  await expect.poll(() => names(page)).toEqual([]);
});

test('choosing the lowest note renames the chord, sounds, and one undo puts the root back below', async ({
  page,
}) => {
  await withC(page);
  await shape(page, 0);
  await expect(page.getByTestId('lowest-c')).toHaveAttribute('aria-checked', 'true');
  await quiet(page);
  await page.getByTestId('lowest-e').click();
  await expect(page.getByTestId('shaper-name')).toHaveText('C/E');
  await expect.poll(() => names(page)).toEqual(['C/E']);
  await heard(page);
  await expect(page.getByTestId('lowest-e')).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByTestId('lowest-c')).toHaveAttribute('aria-checked', 'false');
  await undo(page);
  await expect(page.getByTestId('shaper-name')).toHaveText('C');
  await expect(page.getByTestId('lowest-c')).toHaveAttribute('aria-checked', 'true');
});

test('a kind says what it would make, keeps the added note and the lowest note, sounds, and undoes in one', async ({
  page,
}) => {
  await withC(page);
  await shape(page, 0);
  await page.getByTestId('tone-9').click();
  await expect(page.getByTestId('shaper-name')).toHaveText('C6');
  await page.getByTestId('lowest-e').click();
  await expect(page.getByTestId('shaper-name')).toHaveText('C6/E');
  await expect(page.getByTestId('kind-major')).toHaveAttribute('aria-checked', 'true');
  const minor = page.getByTestId('kind-minor');
  await minor.hover();
  await expect(page.getByTestId('shaper-move')).toHaveText('Minor makes Cm6/E.');
  await expect(page.getByTestId('rail-words')).toContainText('Minor makes Cm6/E.');
  await expect.poll(() => names(page)).toEqual(['C6/E']);
  await quiet(page);
  await minor.click();
  await expect(page.getByTestId('shaper-name')).toHaveText('Cm6/E');
  await expect.poll(() => names(page)).toEqual(['Cm6/E']);
  await heard(page);
  await expect(minor).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByTestId('kind-major')).toHaveAttribute('aria-checked', 'false');
  await expect(page.getByTestId('tone-9')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId('lowest-e')).toHaveAttribute('aria-checked', 'true');
  await page.getByTestId('kind-sus4').click();
  await expect(page.getByTestId('shaper-name')).toHaveText('Csus4(add6)/E');
  await undo(page);
  await undo(page);
  await expect(page.getByTestId('shaper-name')).toHaveText('C6/E');
  await expect(page.getByTestId('kind-major')).toHaveAttribute('aria-checked', 'true');
});

test('the shaper is worked from the keyboard: the focused note stays focused through its edits, and Escape leads back to the chord', async ({
  page,
}) => {
  await withC(page);
  await page.getByTestId('board-chord-0').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('hear-chord')).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('kind-major')).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByTestId('shaper-move')).toHaveText('Minor makes Cm.');
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('shaper-name')).toHaveText('Cm');
  await expect(page.getByTestId('kind-minor')).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Space');
  await expect(page.getByTestId('shaper-name')).toHaveText('C');
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('instead-0')).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByTestId('instead-1')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('tone-0')).toBeFocused();
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowLeft');
  const seventh = page.getByTestId('tone-10');
  await expect(seventh).toBeFocused();
  await expect(page.getByTestId('shaper-move')).toHaveText('Adding B♭ makes C7.');
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('shaper-name')).toHaveText('C7');
  await expect(seventh).toBeFocused();
  await page.keyboard.press('Space');
  await expect(page.getByTestId('shaper-name')).toHaveText('C');
  await expect(seventh).toBeFocused();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('lowest-c')).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('shaper-name')).toHaveText('C/E');
  await expect(page.getByTestId('lowest-e')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('shaper')).toHaveCount(0);
  await expect(page.getByTestId('palette')).toBeVisible();
  await expect(page.getByTestId('board-chord-0')).toBeFocused();
});

test('a chord to try instead is heard in the loop before a second tap swaps it in, and one undo brings the shaped chord back', async ({
  page,
}) => {
  await withC(page);
  await shape(page, 0);
  await page.getByTestId('tone-10').click();
  await expect(page.getByTestId('shaper-name')).toHaveText('C7');
  await quiet(page);
  const swap = page.getByTestId('instead-0');
  const offered = (await swap.textContent()) ?? '';
  await swap.click();
  await expect(swap).toHaveAttribute('data-state', 'trying');
  await expect(page.getByTestId('rail-words')).not.toHaveText('');
  await heard(page);
  await expect.poll(() => names(page)).toEqual(['C7']);
  await page.getByTestId('instead-0').click();
  await expect.poll(() => names(page)).toEqual([offered]);
  await expect(page.getByTestId('shaper-name')).toHaveText(offered);
  await undo(page);
  await expect.poll(() => names(page)).toEqual(['C7']);
});

test('a chord dragged along the lane keeps its shaper open', async ({ page }) => {
  await withC(page);
  await shape(page, 0);
  await page.getByTestId('lowest-g').click();
  await expect(page.getByTestId('shaper-name')).toHaveText('C/G');
  const tile = await page.getByTestId('board-chord-0').boundingBox();
  const bar = await page.getByTestId('bar-1').boundingBox();
  if (tile === null || bar === null) throw new Error('the lane is not on screen');
  await page.mouse.move(tile.x + 12, tile.y + tile.height / 2);
  await page.mouse.down();
  await page.mouse.move(bar.x + bar.width * 0.55, tile.y + tile.height / 2, { steps: 6 });
  await page.mouse.up();
  await expect(page.getByTestId('board-chord-8')).toHaveAttribute('data-selected', 'true');
  await expect(page.getByTestId('shaper-name')).toHaveText('C/G');
});

for (const size of [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
]) {
  test(`the shaper fits the board at ${size.width}×${size.height} with a chord of many notes, and nothing around the stage moves`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await startBlank(page);
    await openBoard(page);
    await fourChords(page);
    const boxes = (): Promise<number[][]> =>
      page.evaluate(() =>
        ['[data-stage]', '[data-testid="controls"]', '[data-testid="rail"]', '[data-testid="board-lane"]'].map(
          (selector) => {
            const box = document.querySelector(selector)?.getBoundingClientRect();
            return box === undefined ? [] : [box.x, box.y, box.width, box.height].map(Math.round);
          },
        ),
      );
    const before = await boxes();
    await shape(page, 0);
    await inTurn(['tone-1', 'tone-3', 'tone-6', 'tone-8', 'tone-10'], async (tone) => {
      await page.getByTestId(tone).click();
      await expect(page.getByTestId(tone)).toHaveAttribute('aria-pressed', 'true');
    });
    await page.getByTestId('lowest-fs').click();
    await expect(page.getByTestId('lowest-fs')).toHaveAttribute('aria-checked', 'true');
    await page.getByTestId('tone-11').hover();
    await expect(page.getByTestId('shaper-move')).not.toHaveText('');
    expect(await boxes()).toEqual(before);
    const stage = await page.locator('[data-stage]').boundingBox();
    if (stage === null) throw new Error('the stage is not on screen');
    const inside = await page
      .locator('[data-testid="shaper"] button, [data-testid="shaper-said"], [data-testid="shaper-move"]')
      .evaluateAll((parts) =>
        parts.map((part) => {
          const box = part.getBoundingClientRect();
          return { left: box.left, right: box.right, bottom: box.bottom };
        }),
      );
    for (const part of inside) {
      expect(part.bottom).toBeLessThanOrEqual(stage.y + stage.height + 0.5);
      expect(part.left).toBeGreaterThanOrEqual(stage.x - 0.5);
      expect(part.right).toBeLessThanOrEqual(stage.x + stage.width + 0.5);
    }
    const smallest = await page
      .locator('.tone, .kind, .lowest, .swap, [data-testid="hear-chord"]')
      .evaluateAll((targets) =>
        Math.min(
          ...targets.map((target) => {
            const box = target.getBoundingClientRect();
            return Math.min(box.width, box.height);
          }),
        ),
      );
    expect(smallest).toBeGreaterThanOrEqual(44);
    expect(await textFaults(page, '[data-testid="grid-stage"]')).toEqual([]);
  });
}
