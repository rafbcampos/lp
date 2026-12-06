import type { Page } from '@playwright/test';
import {
  expect,
  openLoops,
  putChord,
  startBlank,
  startSong,
  stopAndWait,
  test,
} from './support.ts';

function sections(page: Page) {
  return page.locator('[data-testid^="section-"].section');
}

async function focused(page: Page): Promise<string> {
  return page.evaluate(() => {
    const active = document.activeElement;
    return active instanceof HTMLElement ? (active.dataset['testid'] ?? active.tagName) : '';
  });
}

test('a held Enter only tries a chip', async ({ page }) => {
  await startBlank(page);
  await openLoops(page);
  const chip = page.getByTestId('loop-house/bare-bones');
  await chip.focus();
  await page.keyboard.down('Enter');
  await page.keyboard.down('Enter');
  await page.keyboard.down('Enter');
  await page.keyboard.up('Enter');
  await expect(chip).toHaveAttribute('data-state', 'trying');
  await expect(page.getByTestId('undo')).toBeDisabled();
});

test('a triple click takes a chip once and leaves nothing sounding on trial', async ({ page }) => {
  await startBlank(page);
  await openLoops(page);
  const chip = page.getByTestId('loop-house/bare-bones');
  await chip.click({ clickCount: 3 });
  await expect(chip).toHaveAttribute('data-state', 'idle');
  await page.waitForTimeout(300);
  await expect(chip).toHaveAttribute('data-state', 'idle');
  await page.keyboard.press('Escape');
  await page.getByTestId('undo').click();
  await expect(page.getByTestId('undo')).toBeDisabled();
});

test('the keyboard is led into a shelf and back to what opened it', async ({ page }) => {
  await startSong(page);
  await page.getByTestId('opening-0').focus();
  await page.keyboard.press('Enter');
  await expect.poll(() => focused(page)).toMatch(/^palette-/);
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('shelf')).toHaveCount(0);
  await expect(page.getByTestId('opening-0')).toBeFocused();
  await page.getByTestId('section-0').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('shelf')).toBeVisible();
  await page.getByTestId('shelf-close').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('section-0')).toBeFocused();
});

test('a shelf stays with the grid: the synth keeps its own stage and the shelf waits for the way back', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await startSong(page);
  await page.getByTestId('section-0').click();
  await expect(page.getByTestId('shelf')).toBeVisible();
  await page.getByTestId('synth').click();
  await expect(page.getByTestId('synth-screen')).toBeVisible();
  await expect(page.getByTestId('shelf')).toHaveCount(0);
  const knobs = page.getByTestId('controls').locator('.knob');
  await expect(knobs).toHaveCount(4);
  const overlapping = await knobs.evaluateAll((list) => {
    const boxes = list.map((knob) => knob.getBoundingClientRect());
    return boxes.some((a, index) =>
      boxes.some(
        (b, other) =>
          other > index &&
          a.left < b.right - 1 &&
          b.left < a.right - 1 &&
          a.top < b.bottom - 1 &&
          b.top < a.bottom - 1,
      ),
    );
  });
  expect(overlapping).toBe(false);
  await page.getByTestId('back').click();
  await expect(page.getByTestId('shelf')).toBeVisible();
});

test('the strip keeps the chosen and the sounding section in view', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('section-0').click();
  await page.getByTestId('shelf').waitFor();
  await Array.from({ length: 30 }).reduce<Promise<void>>(async (before, _, index) => {
    await before;
    await page.getByTestId('duplicate-section').click();
    await expect(sections(page)).toHaveCount(index + 2);
  }, Promise.resolve());
  const inView = (row: number): Promise<boolean> =>
    page.getByTestId(`section-${row}`).evaluate((block) => {
      const strip = block.parentElement?.getBoundingClientRect();
      const box = block.getBoundingClientRect();
      return strip !== undefined && box.left >= strip.left - 1 && box.right <= strip.right + 1;
    });
  await expect(page.getByTestId('section-30')).toHaveAttribute('data-selected', 'true');
  await expect.poll(() => inView(30)).toBe(true);
  expect(await inView(0)).toBe(false);
  await page.getByTestId('play-song').click();
  await expect(page.getByTestId('section-0')).toHaveAttribute('data-sounding', 'true');
  await expect.poll(() => inView(0)).toBe(true);
});

test('removing a section by a double click removes one and keeps one selected', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('section-0').click();
  await page.getByTestId('duplicate-section').click();
  await expect(sections(page)).toHaveCount(2);
  await page.getByTestId('duplicate-section').click();
  await expect(sections(page)).toHaveCount(3);
  await expect(page.getByTestId('section-2')).toHaveAttribute('data-selected', 'true');
  await page.getByTestId('remove-section').dblclick();
  await expect(sections(page)).toHaveCount(2);
  await page.waitForTimeout(300);
  await expect(sections(page)).toHaveCount(2);
  if ((await page.getByTestId('shelf').count()) > 0) {
    await expect(page.locator('.section[data-selected="true"]')).toHaveCount(1);
  } else {
    await expect(page.locator('.section[data-selected="true"]')).toHaveCount(0);
  }
});

test('quick taps on repeats and mutes all count', async ({ page }) => {
  await startSong(page);
  await page.getByTestId('section-0').click();
  await page.getByTestId('repeats-up').waitFor();
  await page.evaluate(() => {
    for (const id of ['repeats-up', 'repeats-up', 'repeats-up', 'section-track-0', 'section-track-0']) {
      const button = document.querySelector(`[data-testid="${id}"]`);
      if (button instanceof HTMLElement) button.click();
    }
  });
  await expect(page.getByTestId('section-0')).toHaveAttribute('data-repeats', '4');
  await expect(page.getByTestId('section-0')).toHaveAttribute('data-muted', '');
});

test('choosing a section shows its pattern while the song plays on', async ({ page }) => {
  await startSong(page);
  await page.getByTestId('pattern').click();
  await page.getByTestId('duplicate-pattern').click();
  await expect(page.getByTestId('pattern')).toContainText('B');
  await page.keyboard.press('Escape');
  await page.getByTestId('add-section').click();
  await page.getByTestId('add-section-1').click();
  await expect(sections(page)).toHaveCount(2);
  await page.getByTestId('play-song').click();
  await expect(page.getByTestId('play-song')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('section-0').click();
  await expect(page.getByTestId('pattern')).toContainText('A');
  await expect(page.getByTestId('play-song')).toHaveAttribute('data-on', 'true');
});

const RAIL_SENTENCE =
  'The kick marks every beat and the open hat answers halfway between, so the ear always knows where it is and always has somewhere to lean, bar after bar.';

const SIZES: readonly [number, number, number][] = [
  [1280, 800, 1],
  [1024, 700, 2],
];

for (const [width, height, lines] of SIZES) {
  test(`rail text fits ${lines === 1 ? 'one line' : 'two lines'} at ${width} by ${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await startSong(page);
    const words = page.getByTestId('rail-here');
    await expect(words).toBeVisible();
    await words.evaluate((element, text) => {
      element.textContent = text;
    }, RAIL_SENTENCE);
    const shape = await words.evaluate((element) => {
      const range = document.createRange();
      range.selectNodeContents(element);
      const box = range.getBoundingClientRect();
      const rail = element.closest('.rail')?.getBoundingClientRect();
      return {
        lines: Math.round(box.height / parseFloat(getComputedStyle(element).lineHeight)),
        inside: rail !== undefined && box.top >= rail.top + 2 && box.bottom <= rail.bottom - 2,
      };
    });
    expect(shape.lines).toBeLessThanOrEqual(lines);
    expect(shape.inside).toBe(true);
  });
}

test('a notice leaves the rail readable', async ({ page }) => {
  await startSong(page);
  const [notice, rail] = await Promise.all([
    page.locator('.notice').evaluate((element) => element.getBoundingClientRect().bottom),
    page.getByTestId('rail').boundingBox(),
  ]);
  expect(notice).toBeLessThanOrEqual(rail?.y ?? 0);
});

test('the rail forgets a control that has gone', async ({ page }) => {
  await startSong(page);
  await putChord(page);
  await page.getByTestId('grid-page-2').click();
  await putChord(page);
  await page.locator('.chord:not(.opening)').last().click();
  const words = page.getByTestId('rail-words');
  const placed = page.locator('[data-testid="board-lane"] .board-chord');
  const second = placed.last();
  await second.focus();
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowRight');
  await expect(second).toBeFocused();
  await expect(words).not.toHaveText('');
  const reason = (await words.textContent()) ?? '';
  await page.keyboard.press('Control+z');
  await expect(placed).toHaveCount(1);
  await expect(words).not.toHaveText(reason);
});
