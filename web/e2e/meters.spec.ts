import type { Page } from '@playwright/test';
import {
  editTrack,
  expect,
  inTurn,
  longPress,
  openLoops,
  putChord,
  startBlank,
  takeChip,
  test,
} from './support.ts';

interface Frame {
  readonly stage: readonly number[];
  readonly controls: readonly number[];
  readonly scroll: readonly number[];
}

interface Column {
  readonly step: number;
  readonly group: boolean;
  readonly bar: boolean;
}

const SIZES = [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
];

const METERS = [
  { testid: 'meter-12-8', shown: '12/8', perBar: 24, groups: [0, 6, 12, 18] },
  { testid: 'meter-6-8', shown: '6/8', perBar: 12, groups: [0, 6] },
  { testid: 'meter-2-4', shown: '2/4', perBar: 8, groups: [0, 4] },
  { testid: 'meter-3-4', shown: '3/4', perBar: 12, groups: [0, 4, 8] },
  { testid: 'meter-7-8', shown: '7/8', perBar: 14, groups: [0, 4, 8] },
];

async function box(page: Page, selector: string): Promise<number[]> {
  const found = await page.locator(selector).boundingBox();
  return found === null ? [] : [found.x, found.y, found.width, found.height].map(Math.round);
}

async function frame(page: Page): Promise<Frame> {
  const scroll = await page.evaluate(() => {
    const root = document.documentElement;
    return [root.scrollWidth - window.innerWidth, root.scrollHeight - window.innerHeight];
  });
  return {
    stage: await box(page, '[data-stage]'),
    controls: await box(page, '[data-testid="controls"]'),
    scroll,
  };
}

function shownColumns(page: Page): Promise<Column[]> {
  return page.locator('[data-testid^="kit-0-"]').evaluateAll((cells) =>
    cells.map((cell) => ({
      step: Number(cell.getAttribute('data-testid')?.split('-')[2]),
      group: cell.getAttribute('data-group-start') === 'true',
      bar: cell.getAttribute('data-bar-start') === 'true',
    })),
  );
}

async function everyColumn(page: Page): Promise<Column[]> {
  const pages = await page.locator('[data-testid^="grid-page-"]:visible').count();
  if (pages === 0) return shownColumns(page);
  const all: Column[] = [];
  const numbers = Array.from({ length: pages }, (_, index) => index + 1);
  await inTurn(numbers, async (number) => {
    await page.getByTestId(`grid-page-${number}`).click({ timeout: 2000 });
    all.push(...(await shownColumns(page)));
  });
  await page.getByTestId('grid-page-1').click({ timeout: 2000 });
  return all;
}

async function kitEditor(page: Page): Promise<void> {
  await page.getByTestId('track-0').click();
  await editTrack(page);
  await expect(page.getByTestId('kit-row-0')).toBeVisible();
}

for (const viewport of SIZES) {
  test(`at ${viewport.width}x${viewport.height} the kit editor draws every meter by its grouping and keeps the stage`, async ({
    page,
  }) => {
    await page.setViewportSize(viewport);
    await startBlank(page);
    await kitEditor(page);
    const fourFour = await frame(page);
    await inTurn(METERS, async (meter) => {
      await page.getByTestId('pattern').click();
      await page.getByTestId('bars-2').click();
      await page.getByTestId(meter.testid).click();
      await expect(page.getByTestId('pattern')).toContainText(meter.shown);
      await page.keyboard.press('Escape');
      const every = Array.from({ length: meter.perBar * 2 }, (_, step) => step);
      await expect
        .poll(
          async () => {
            try {
              return (await everyColumn(page)).map((column) => column.step);
            } catch (error) {
              return String(error).split('\n')[0];
            }
          },
          { message: meter.shown },
        )
        .toEqual(every);
      const columns = await everyColumn(page);
      const bars = columns.filter((column) => column.bar).map((column) => column.step);
      expect(bars, meter.shown).toEqual([0, meter.perBar]);
      const groups = columns.filter((column) => column.group).map((column) => column.step);
      expect(groups, meter.shown).toEqual([...meter.groups, ...meter.groups.map((at) => at + meter.perBar)]);
      const now = await frame(page);
      expect(now, meter.shown).toEqual(fourFour);
      await longPress(page, page.getByTestId('kit-0-1'));
      await expect(page.getByTestId('step-strip')).toBeVisible();
      expect(await frame(page), `${meter.shown} with the step strip`).toEqual(fourFour);
      await page.keyboard.press('Escape');
      await expect(page.getByTestId('step-strip')).toHaveCount(0);
    });
  });
}

test('a loop says its meter on its card, and taking it into a blank song sets the meter, one undo away', async ({
  page,
}) => {
  await startBlank(page);
  await openLoops(page);
  const card = page.getByTestId('loop-afrobeat/lagos');
  await expect(card).toContainText('twelve-eight');
  await expect(page.getByTestId('loop-house/bare-bones')).not.toContainText('In four');
  await expect(card).not.toContainText('new pattern');
  await takeChip(page, 'loop-afrobeat/lagos');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('pattern')).toContainText('12/8');
  await expect(page.getByTestId('kit-6-0')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('kit-6-10')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('kit-0-0')).toHaveAttribute('data-group-start', 'true');
  await expect(page.getByTestId('kit-0-6')).toHaveAttribute('data-group-start', 'true');
  await page.getByTestId('undo').click();
  await expect(page.getByTestId('pattern')).not.toContainText('12/8');
});

test('a loop in another meter goes into a new pattern when the pattern holds chords', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('overview').click();
  await putChord(page);
  await kitEditor(page);
  await openLoops(page);
  const card = page.getByTestId('loop-samba/batucada');
  await expect(card).toContainText('In two');
  await expect(card).toContainText('new pattern');
  await takeChip(page, 'loop-samba/batucada');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('pattern')).toHaveAttribute('aria-label', 'Pattern: B, 2/4');
  await page.getByTestId('undo').click();
  await expect(page.getByTestId('pattern')).toHaveAttribute('aria-label', 'Pattern: A, 4/4');
});

test('triplet grids are drawn six to a beat and a retriggered step shows its strikes', async ({ page }) => {
  await startBlank(page);
  await kitEditor(page);
  await openLoops(page);
  await takeChip(page, 'loop-trap/triplet-feel');
  await page.keyboard.press('Escape');
  await expect.poll(async () => (await everyColumn(page)).length).toBe(48);
  const columns = await everyColumn(page);
  expect(columns.filter((column) => column.group).map((column) => column.step)).toEqual([
    0, 6, 12, 18, 24, 30, 36, 42,
  ]);
  await openLoops(page);
  await takeChip(page, 'loop-trap/rolling-hats');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('strikes-kit-3-6')).toHaveAttribute('data-count', '3');
  await expect(page.getByTestId('strikes-kit-3-10')).toHaveAttribute('data-count', '2');
  await expect(page.getByTestId('strikes-kit-3-0')).toHaveCount(0);
  await longPress(page, page.getByTestId('kit-3-6'));
  await expect(page.getByTestId('strip-command-retrig')).toBeVisible();
});
