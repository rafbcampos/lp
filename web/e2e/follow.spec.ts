import type { Page } from '@playwright/test';
import type { Action } from '../src/generated/protocol.ts';
import { type Point, centre, chooseLoop, expect, inTurn, startBlank, test } from './support.ts';

declare global {
  interface Window {
    actionPort?: Worker;
  }
}

const KEEP_ACTION_PORT = `
  const post = Worker.prototype.postMessage;
  Worker.prototype.postMessage = function (message, ...rest) {
    if (message && message.kind === 'action') window.actionPort = this;
    return post.call(this, message, ...rest);
  };
`;

const BAR_MS = 1_000;
const FOUR_FOUR = { numerator: 4, denominator: 4, grouping: [1, 1, 1, 1] };

async function act(page: Page, action: Action): Promise<void> {
  const sent = await page.evaluate((json) => {
    if (window.actionPort === undefined) return false;
    window.actionPort.postMessage({ kind: 'action', json }, { transfer: [] });
    return true;
  }, JSON.stringify(action));
  expect(sent, 'the app has not sent an action yet').toBe(true);
}

async function eightBarsPlaying(page: Page): Promise<void> {
  await page.addInitScript({ content: KEEP_ACTION_PORT });
  await startBlank(page);
  await act(page, { type: 'set_tempo', cbpm: 24_000 });
  await act(page, { type: 'new_pattern', meter: FOUR_FOUR, bars: 8 });
  await expect(page.getByTestId('grid-page-8')).toBeVisible();
  await expect(page.getByTestId('grid-page-1')).toHaveAttribute('aria-selected', 'true');
  await page.getByTestId('play').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
}

function pageTab(page: Page, number: number) {
  return page.getByTestId(`grid-page-${number}`);
}

function lit(page: Page) {
  return page.locator('.page-tab:has(.lamp[data-lit="true"])');
}

const follow = (page: Page) => page.getByTestId('follow-playhead');

function places(page: Page): Promise<{ readonly shown: number; readonly playing: number }> {
  return page.evaluate(() => ({
    shown: Number(document.querySelector('.page-tab[aria-selected="true"]')?.textContent),
    playing: Number(document.querySelector('.page-tab:has(.lamp[data-lit="true"])')?.textContent),
  }));
}

function inView(page: Page, step: number) {
  return page.evaluate((first) => {
    const playhead = document.querySelector('[data-testid="playhead"]');
    return {
      shown: Number(document.querySelector('.page-tab[aria-selected="true"]')?.textContent),
      firstCell: document.querySelector(`[data-testid="cell-0-${first}"]`) !== null,
      playhead: playhead !== null && getComputedStyle(playhead).visibility === 'visible',
    };
  }, step);
}

function underPointer(page: Page, at: Point): Promise<string | null> {
  return page.evaluate(
    ({ x, y }) => document.elementFromPoint(x, y)?.closest('[data-testid^="kit-"]')?.getAttribute('data-testid') ?? null,
    at,
  );
}

async function justTurned(page: Page): Promise<number> {
  const before = (await places(page)).playing;
  await expect.poll(async () => (await places(page)).playing, { timeout: 3 * BAR_MS }).not.toBe(before);
  return (await places(page)).playing;
}

test('an eight-bar pattern turns its pages with the playhead, which stays in view on every bar', async ({
  page,
}) => {
  await eightBarsPlaying(page);
  await expect(follow(page)).toHaveAttribute('aria-pressed', 'true');
  await inTurn([1, 2, 3, 4, 5, 6, 7, 8], async (bar) => {
    await expect
      .poll(() => inView(page, (bar - 1) * 16), { timeout: 4 * BAR_MS, intervals: [50] })
      .toEqual({ shown: bar, firstCell: true, playhead: true });
  });
  await expect(pageTab(page, 1)).toHaveAttribute('aria-selected', 'true', { timeout: 4 * BAR_MS });
});

test('turning a page holds it, even the playing one, the toggle says so, and Follow takes it back', async ({
  page,
}) => {
  await eightBarsPlaying(page);
  await expect(pageTab(page, 2)).toHaveAttribute('aria-selected', 'true', { timeout: 4 * BAR_MS });
  await pageTab(page, 6).click();
  await expect(follow(page)).toHaveAttribute('aria-pressed', 'false');
  await expect(page.getByRole('button', { name: 'Follow the playhead', pressed: false })).toBeVisible();
  await expect(lit(page)).toHaveText('4', { timeout: 4 * BAR_MS });
  await expect(pageTab(page, 6)).toHaveAttribute('aria-selected', 'true');

  await follow(page).focus();
  await page.keyboard.press('Enter');
  await expect(follow(page)).toHaveAttribute('aria-pressed', 'true');
  await expect(follow(page)).toBeFocused();
  await expect.poll(async () => {
    const { shown, playing } = await places(page);
    return shown === playing;
  }).toBe(true);

  const playing = await justTurned(page);
  await pageTab(page, playing).click();
  await expect(follow(page)).toHaveAttribute('aria-pressed', 'false');
  await expect(lit(page)).not.toHaveText(String(playing), { timeout: 3 * BAR_MS });
  await expect(pageTab(page, playing)).toHaveAttribute('aria-selected', 'true');
});

test('stopping leaves the page where it was, and playing again follows from the start or keeps a held page', async ({
  page,
}) => {
  await eightBarsPlaying(page);
  await expect(pageTab(page, 3)).toHaveAttribute('aria-selected', 'true', { timeout: 6 * BAR_MS });
  await page.getByTestId('stop').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
  const stoppedOn = await page.locator('.page-tab[aria-selected="true"]').textContent();
  await page.waitForTimeout(2 * BAR_MS);
  await expect(page.locator('.page-tab[aria-selected="true"]')).toHaveText(stoppedOn ?? '');

  await page.getByTestId('play').click();
  await expect(follow(page)).toHaveAttribute('aria-pressed', 'true');
  await expect(pageTab(page, 1)).toHaveAttribute('aria-selected', 'true', { timeout: 2 * BAR_MS });

  await pageTab(page, 7).click();
  await page.getByTestId('stop').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
  await page.getByTestId('play').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await expect(lit(page)).toHaveText('2', { timeout: 3 * BAR_MS });
  await expect(pageTab(page, 7)).toHaveAttribute('aria-selected', 'true');
  await expect(follow(page)).toHaveAttribute('aria-pressed', 'false');
});

test('a step held across a page boundary and a paint stroke stay under the pointer', async ({ page }) => {
  await eightBarsPlaying(page);
  await page.getByTestId('edit-track').click();
  const at = await centre(page.locator('[data-testid^="kit-0-"]').nth(3));
  await page.mouse.move(at.x, at.y);
  await justTurned(page);
  await page.mouse.down();
  const before = await places(page);
  const under = await underPointer(page, at);
  expect(under).not.toBeNull();
  await expect(lit(page)).not.toHaveText(String(before.playing), { timeout: 3 * BAR_MS });
  expect((await places(page)).shown).toBe(before.shown);
  expect(await underPointer(page, at)).toBe(under);
  await page.mouse.up();
  await expect(follow(page)).toHaveAttribute('aria-pressed', 'false');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');

  const columns = await Promise.all(
    [1, 2, 3, 4, 5, 6].map((column) => centre(page.locator(`[data-testid^="kit-2-"]`).nth(column))),
  );
  await follow(page).click();
  await expect(follow(page)).toHaveAttribute('aria-pressed', 'true');
  await justTurned(page);
  const [strokeStart, ...stroke] = columns;
  if (strokeStart === undefined) throw new Error('the row has no columns');
  await page.mouse.move(strokeStart.x, strokeStart.y);
  await page.mouse.down();
  const { shown } = await places(page);
  const first = (shown - 1) * 16;
  await inTurn(stroke, async (next) => {
    await page.mouse.move(next.x, next.y, { steps: 4 });
    await page.waitForTimeout(BAR_MS / 3);
  });
  await page.mouse.up();
  await expect(pageTab(page, shown)).toHaveAttribute('aria-selected', 'true');
  await inTurn([1, 2, 3, 4, 5, 6], async (offset) => {
    await expect(page.getByTestId(`kit-2-${first + offset}`)).toHaveAttribute('data-on', 'true');
  });
});

test('a one-bar beat in a two-bar pattern pages the whole pattern and is drawn repeating where it plays', async ({
  page,
}) => {
  await startBlank(page);
  await page.getByTestId('pattern').click();
  await page.getByTestId('bars-2').click();
  await page.getByTestId('meter-4-4').click();
  await chooseLoop(page, 'disco/four-and-open');
  await expect(pageTab(page, 2)).toBeVisible();
  await pageTab(page, 2).click();
  await expect(page.getByTestId('kit-0-16')).toHaveAttribute('data-repeat', 'true');
  await expect(page.getByTestId('kit-0-16')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('kit-1-20')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('kit-1-17')).toHaveAttribute('data-on', 'false');

  await page.getByTestId('kit-1-17').click();
  await expect(page.getByTestId('kit-1-17')).toHaveAttribute('data-on', 'true');
  await pageTab(page, 1).click();
  await expect(page.getByTestId('kit-1-1')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('kit-1-1')).toHaveAttribute('data-repeat', 'false');

  await page.getByTestId('overview').click();
  await pageTab(page, 2).click();
  await expect(page.getByTestId('cell-0-16')).toHaveAttribute('data-repeat', 'true');
  await expect(page.getByTestId('cell-0-16')).toHaveAttribute('data-on', 'true');
  await expect(page.locator('.chord.opening').first()).toBeVisible();
});
