import type { Locator, Page } from '@playwright/test';
import { centre, editTrack, expect, inTurn, peak, startBlank, test } from './support.ts';
import { colourAt, type Rgb } from './pixels.ts';
import { type TextFault, textFaults } from './text-boxes.ts';

const THEMES = ['light', 'dark'];
const CHORD_TILES = '[data-testid="board-lane"] .board-chord';

async function inTheme(page: Page, theme: string): Promise<void> {
  await page.emulateMedia({ colorScheme: 'light' });
  const html = page.locator('html');
  const dark = (await html.getAttribute('data-theme')) === 'dark';
  if (dark !== (theme === 'dark')) await page.getByTestId('theme').click();
  if (theme === 'dark') await expect(html).toHaveAttribute('data-theme', 'dark');
  else await expect(html).not.toHaveAttribute('data-theme', 'dark');
}

async function openBoard(page: Page): Promise<void> {
  await page.getByTestId('overview').click();
  await page.getByTestId('open-chords').click();
  await expect(page.getByTestId('chord-board')).toBeVisible();
}

async function place(page: Page, pad: string): Promise<void> {
  const button = page.getByTestId(pad);
  await button.click();
  await expect(button).toHaveAttribute('data-state', 'trying');
  await button.click();
  await expect(button).toHaveAttribute('data-state', 'idle');
}

async function leadWithFourChords(page: Page): Promise<void> {
  await startBlank(page);
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await openBoard(page);
  await inTurn(['palette-0', 'palette-5', 'palette-3', 'palette-4'], async (pad) => {
    await place(page, pad);
  });
  await expect(page.locator(`${CHORD_TILES} .chord-name`)).toHaveText(['C', 'Am', 'F', 'G']);
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('track-1').click();
  await editTrack(page);
}

function pitchOf(testid: string | null): number {
  return Number(testid?.split('-')[1] ?? Number.NaN);
}

async function rowsAt(page: Page, column: number, guide: string): Promise<number[]> {
  const cells = page.locator(`[data-testid^="pitch-"][data-testid$="-${column}"][data-guide="${guide}"]`);
  const ids = await cells.evaluateAll((all) => all.map((cell) => cell.getAttribute('data-testid')));
  return ids.map(pitchOf);
}

async function showRoot(page: Page, column: number): Promise<void> {
  const area = page.locator('.pitch-area');
  const box = await area.boundingBox();
  if (box === null) throw new Error('the pitch editor is not on screen');
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(async () => {
    if ((await rowsAt(page, column, 'root')).length === 0) await page.mouse.wheel(0, 40);
    expect((await rowsAt(page, column, 'root')).length).toBeGreaterThan(0);
  }).toPass({ intervals: [100] });
}

function classes(pitches: readonly number[]): number[] {
  return [...new Set(pitches.map((pitch) => pitch % 12))].toSorted((a, b) => a - b);
}

function distance(a: Rgb, b: Rgb): number {
  return Math.hypot(a.r - b.r, a.g - b.g, a.b - b.b);
}

function cellAt(page: Page, column: number, guide: string): Locator {
  return page.locator(`[data-testid^="pitch-"][data-testid$="-${column}"][data-guide="${guide}"][data-on="false"]`).first();
}

test('four kept chords colour a Lead track\'s rows, changing at each bar line', async ({ page }) => {
  await leadWithFourChords(page);
  await showRoot(page, 0);
  await expect.poll(async () => classes(await rowsAt(page, 0, 'root'))).toEqual([0]);
  expect(classes(await rowsAt(page, 0, 'tone'))).toEqual([4, 7]);
  expect(classes(await rowsAt(page, 15, 'root'))).toEqual([0]);
  expect((await rowsAt(page, 0, 'scale')).length).toBeGreaterThan(0);
  await page.getByTestId('grid-page-2').click();
  await showRoot(page, 16);
  await expect.poll(async () => classes(await rowsAt(page, 16, 'root'))).toEqual([9]);
  expect(classes(await rowsAt(page, 16, 'tone'))).toEqual([0, 4]);
  await page.getByTestId('grid-page-4').click();
  await showRoot(page, 48);
  await expect.poll(async () => classes(await rowsAt(page, 48, 'root'))).toEqual([7]);
  const row = page.locator('[data-testid^="pitch-"][data-testid$="-48"][data-guide="tone"]').first();
  await row.hover();
  await expect(page.getByTestId('rail-words')).toContainText(/is the (third|fifth) of G/);
});

test('root, chord tone and scale are three levels apart from each other, from a note and from an empty cell, in both themes', async ({
  page,
}) => {
  await leadWithFourChords(page);
  await page.getByTestId('grid-stage').getByTestId('scale-lock').click();
  const empty = cellAt(page, 2, 'outside');
  await expect(empty).toBeVisible();
  await showRoot(page, 2);
  const root = cellAt(page, 2, 'root');
  const tone = cellAt(page, 2, 'tone');
  const scale = cellAt(page, 2, 'scale');
  const writtenId = (await cellAt(page, 3, 'scale').getAttribute('data-testid')) ?? '';
  const written = page.getByTestId(writtenId);
  await written.click();
  await expect(written).toHaveAttribute('data-on', 'true');
  const note = written.locator('.note');
  await page.getByTestId('grid-page-2').click();
  await page.getByTestId('grid-page-1').click();
  await inTurn(THEMES, async (theme) => {
    await inTheme(page, theme);
    const at = { x: 0.03, y: 0.5 };
    const shades = [
      await colourAt(root, at),
      await colourAt(tone, at),
      await colourAt(scale, at),
      await colourAt(note, { x: 0.3, y: 0.5 }),
      await colourAt(empty, at),
    ];
    for (const [index, one] of shades.entries()) {
      for (const other of shades.slice(index + 1)) {
        expect(distance(one, other), `${theme}: ${index} against another level`).toBeGreaterThan(6);
      }
    }
  });
});

test('the guide only colours: rows are clicked, a note is dragged long, and two notes are recorded live with it in view', async ({
  page,
}) => {
  await leadWithFourChords(page);
  await showRoot(page, 0);
  const picks: readonly (readonly [number, string])[] = [
    [0, 'root'],
    [4, 'tone'],
    [8, 'scale'],
  ];
  await inTurn(
    picks,
    async ([column, guide]) => {
      const id = (await cellAt(page, column, guide).getAttribute('data-testid')) ?? '';
      await page.getByTestId(id).click();
      await expect(page.getByTestId(id)).toHaveAttribute('data-on', 'true');
    },
  );
  const first = await page.locator('[data-testid^="note-"]').first().getAttribute('data-testid');
  const pitch = pitchOf(first);
  const step = Number(first?.split('-')[2]);
  const cell = page.getByTestId(`pitch-${pitch}-${step}`);
  const width = (await cell.boundingBox())?.width ?? 0;
  await expect(page.getByTestId(`note-${pitch}-${step}`)).toHaveAttribute('data-length', '1.00');
  const handle = await centre(page.getByTestId(`length-${pitch}-${step}`));
  await page.mouse.move(handle.x, handle.y);
  await page.mouse.down();
  await page.mouse.move(handle.x + width * 1.4, handle.y, { steps: 6 });
  await page.mouse.up();
  await expect(page.getByTestId(`note-${pitch}-${step}`)).toHaveAttribute('data-length', '2.00');

  await page.getByTestId('overview').click();
  const lit = page.locator('[data-testid^="cell-1-"][data-on="true"]');
  const before = await lit.count();
  await page.getByTestId('track-1').click();
  await editTrack(page);
  await page.getByTestId('dock-play').click();
  await page.getByTestId('arm').click();
  await page.getByTestId('play').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  const presses: readonly (readonly [string, number])[] = [
    ['KeyG', 280],
    ['KeyJ', 520],
  ];
  await inTurn(presses, async ([code, wait]) => {
    await page.waitForTimeout(wait);
    await page.keyboard.down(code);
    await page.waitForTimeout(90);
    await page.keyboard.up(code);
  });
  await expect(page.locator('.play-keys .key[data-guide="root"]').first()).toBeVisible();
  await page.getByTestId('stop').click();
  expect((await rowsAt(page, 0, 'root')).length).toBeGreaterThan(0);
  await page.getByTestId('overview').click();
  await page.getByTestId('grid-page-1').click();
  await expect.poll(() => lit.count()).toBe(before + 2);
});

test('write the notes puts a kept chord on the track as steps, and one undo takes them back', async ({ page }) => {
  await leadWithFourChords(page);
  await openBoard(page);
  await page.getByTestId('board-chord-16').click();
  await page.getByTestId('write-notes').click();
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('overview').click();
  await page.getByTestId('grid-page-2').click();
  const written = page.getByTestId('cell-1-16');
  await expect(written).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('cell-1-17')).toHaveAttribute('data-on', 'false');
  await page.getByTestId('undo').click();
  await page.getByTestId('grid-page-2').click();
  await expect(written).toHaveAttribute('data-on', 'false');
});

test('an idea on trial colours the keys before it is kept, and its notes are written by its button', async ({
  page,
}) => {
  await startBlank(page);
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await page.getByTestId('dock-play').click();
  await expect(page.locator('.play-keys .key[data-guide="root"]')).toHaveCount(0);
  await page.getByTestId('open-chords').click();
  await expect(page.getByTestId('board-guide-words')).not.toHaveText('');
  const idea = page.getByTestId('offer-0');
  await idea.click();
  await expect(idea).toHaveAttribute('data-state', 'trying');
  await expect(page.locator('.play-keys .key[data-guide="root"]').first()).toBeVisible();
  await expect(page.locator(CHORD_TILES)).toHaveCount(0);
  await page.getByTestId('write-idea-notes').click();
  await expect.poll(() => page.locator(CHORD_TILES).count()).toBeGreaterThan(0);
  await page.getByTestId('shelf-close').click();
  const first = page.getByTestId('cell-1-0');
  await expect(first).toHaveAttribute('data-on', 'true');
  await page.getByTestId('undo').click();
  await expect(first).toHaveAttribute('data-on', 'false');
  await expect(page.locator(CHORD_TILES)).toHaveCount(0);
});

test('kept chords play nothing until a Chords track is added from + track', async ({ page }) => {
  await startBlank(page);
  await openBoard(page);
  await place(page, 'palette-0');
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('play').click();
  await expect.poll(() => peak(page), { timeout: 10_000 }).toBeLessThan(0.000_1);
  await page.waitForTimeout(1_000);
  expect(await peak(page)).toBeLessThan(0.000_1);
  await page.getByTestId('add-chords').click();
  await expect.poll(() => peak(page), { timeout: 5_000 }).toBeGreaterThan(0.01);
});

for (const size of [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
]) {
  test(`the board's guide line and its buttons keep every word whole at ${size.width}×${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await leadWithFourChords(page);
    await openBoard(page);
    const faults: TextFault[] = [...(await textFaults(page, '[data-testid="grid-stage"]'))];
    await page.getByTestId('board-chord-16').click();
    faults.push(...(await textFaults(page, '[data-testid="grid-stage"]')));
    expect(faults).toEqual([]);
  });
}
