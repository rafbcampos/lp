import type { Locator, Page } from '@playwright/test';
import { expect, startBlank, startSong, test } from './support.ts';
import { textFaults } from './text-boxes.ts';

const SOURCE = 0;
const AFTER_FIRST = 1;
const AFTER_SECOND = 2;
const AFTER_FADER = 6;

async function openEffects(page: Page): Promise<void> {
  await page.getByTestId('effects').click();
  await expect(page.getByTestId('effects-screen')).toBeVisible();
}

async function add(page: Page, chain: string, slot: number, module: string): Promise<Locator> {
  await page.getByTestId(`socket-${chain}-${slot}`).click();
  await page.getByTestId(`add-${module}`).click();
  const tile = page.getByTestId(`slot-${chain}-${slot}`);
  await expect(tile).toHaveAttribute('data-module', module);
  return tile;
}

async function turnRightDown(page: Page, knob: Locator): Promise<void> {
  await knob.focus();
  await page.keyboard.press('Home');
  await expect(knob).toHaveAttribute('aria-valuenow', '0');
}

function modulesOf(page: Page, chain: string): Promise<(string | null)[]> {
  return page
    .locator(`[data-testid^="slot-${chain}-"]`)
    .evaluateAll((tiles) => tiles.map((tile) => tile.getAttribute('data-module')));
}

function ordersOf(page: Page, chain: string): Promise<string[]> {
  return page.locator(`[data-testid^="order-${chain}-"]`).allInnerTexts();
}

function level(page: Page, stage: number): Promise<number> {
  return page
    .getByTestId(`stage-${stage}`)
    .getAttribute('data-level')
    .then((shown) => Number(shown));
}

function loudest(page: Page, stage: number, milliseconds: number): Promise<number> {
  return page.evaluate(
    ([id, wait]) =>
      new Promise<number>((resolve) => {
        const meter = document.querySelector(`[data-testid="stage-${id}"]`);
        const until = performance.now() + (wait ?? 0);
        let most = 0;
        const look = (): void => {
          most = Math.max(most, Number(meter?.getAttribute('data-level') ?? 0));
          if (performance.now() < until) requestAnimationFrame(look);
          else resolve(most);
        };
        requestAnimationFrame(look);
      }),
    [stage, milliseconds],
  );
}

test('the order of a chain is numbered, follows a reorder, and the rail says where an effect sits', async ({
  page,
}) => {
  await startBlank(page);
  await openEffects(page);
  await expect(page.getByTestId('rail-here')).toContainText('in the order shown');
  await add(page, 'track', 0, 'lp.filter');
  await add(page, 'track', 1, 'lp.drive');
  await add(page, 'track', 2, 'lp.delay');
  expect(await ordersOf(page, 'track')).toEqual(['1', '2', '3']);
  expect(await ordersOf(page, 'bus-0')).toEqual(['1']);

  await page.getByTestId('open-track-1').hover();
  await expect(page.getByTestId('rail-words')).toContainText(
    'Second in the chain: it hears Filter and feeds Delay.',
  );
  await expect(page.getByTestId('rail-hint')).toContainText('Shift');

  await page.getByTestId('open-track-1').focus();
  await page.keyboard.press('Shift+ArrowLeft');
  await expect.poll(() => modulesOf(page, 'track')).toEqual(['lp.drive', 'lp.filter', 'lp.delay']);
  expect(await ordersOf(page, 'track')).toEqual(['1', '2', '3']);
  await expect(page.getByTestId('slot-track-0')).toHaveAttribute('data-order', '1');
  await expect(page.getByTestId('rail-words')).toContainText(
    'First in the chain: it hears the instrument and feeds Filter.',
  );
  await page.getByTestId('open-track-2').hover();
  await expect(page.getByTestId('rail-words')).toContainText(
    'Third in the chain: it hears Filter and feeds the EQ.',
  );
  await page.getByTestId('open-master-eq').hover();
  await expect(page.getByTestId('rail-words')).toContainText('after the effects');
});

test('each stage shows the level that leaves it, and the stage that loses the sound is marked until it is bypassed', async ({
  page,
}) => {
  await startSong(page);
  await openEffects(page);
  await add(page, 'track', 0, 'lp.drive');
  await add(page, 'track', 1, 'lp.filter');
  await Promise.all(
    [SOURCE, AFTER_FIRST, AFTER_SECOND, AFTER_FADER].map((stage) =>
      expect.poll(() => loudest(page, stage, 600), { timeout: 15_000 }).toBeGreaterThan(0.2),
    ),
  );
  await expect(page.getByTestId(`stage-${AFTER_SECOND}`)).toHaveAttribute('data-mark', 'steady');
  await expect(page.getByTestId(`mark-${AFTER_SECOND}`)).toBeEmpty();

  await page.getByTestId('open-track-1').click();
  await turnRightDown(page, page.getByTestId('knob-1'));
  await page.getByTestId('back').click();
  const lost = page.getByTestId(`stage-${AFTER_SECOND}`);
  await expect(lost).toHaveAttribute('data-mark', /quiet|silent/, { timeout: 15_000 });
  await expect(page.getByTestId(`mark-${AFTER_SECOND}`)).toHaveText(/^(−\d+ dB|Silent)$/);
  await expect(page.getByTestId(`stage-${AFTER_FIRST}`)).toHaveAttribute('data-mark', 'steady');
  const before = await loudest(page, AFTER_FIRST, 1200);
  const after = await loudest(page, AFTER_SECOND, 1200);
  expect(after).toBeLessThan(before - 0.2);
  await page.getByTestId('open-track-1').hover();
  await expect(page.getByTestId('rail-words')).toContainText(
    /dB quieter than it went in|nothing comes out/,
  );
  await expect(page.getByTestId('rail-words')).toContainText('fully wet');

  await page.getByTestId('bypass-track-1').click();
  await expect(page.getByTestId('slot-track-1')).toHaveAttribute('data-bypass', 'true');
  await expect(lost).toHaveAttribute('data-mark', 'steady', { timeout: 15_000 });
  await expect(page.getByTestId(`mark-${AFTER_SECOND}`)).toBeEmpty();
  await expect.poll(() => loudest(page, AFTER_SECOND, 600), { timeout: 15_000 }).toBeGreaterThan(
    before - 0.1,
  );
  await page.getByTestId('open-track-1').hover();
  await expect(page.getByTestId('rail-words')).toContainText('switched off');

  await turnRightDown(page, page.getByTestId('knob-0'));
  await expect(page.getByTestId(`stage-${AFTER_FADER}`)).toHaveAttribute(
    'data-mark',
    /quiet|silent/,
    { timeout: 15_000 },
  );
  await expect.poll(() => level(page, AFTER_FADER), { timeout: 15_000 }).toBe(0);
});

test('an effect says what it costs where it is chosen and where it sits, and the screen shows the engine load', async ({
  page,
  browserName,
}) => {
  await startSong(page);
  await openEffects(page);
  await page.getByTestId('socket-track-0').click();
  await expect(page.getByTestId('cost-of-lp.drive')).toHaveAttribute('data-cost', 'heavy');
  await expect(page.getByTestId('cost-of-lp.drive')).toContainText('Heavy');
  await expect(page.getByTestId('cost-of-lp.reverb')).toContainText('Medium');
  await expect(page.getByTestId('cost-of-lp.chorus')).toContainText('Light');
  await page.getByTestId('add-lp.drive').hover();
  await expect(page.getByTestId('rail-hint')).toHaveText('Heavy on the processor.');
  await page.keyboard.press('Escape');

  await add(page, 'track', 0, 'lp.reverb');
  await expect(page.getByTestId('cost-track-0')).toHaveAttribute('data-cost', 'medium');
  await page.getByTestId('open-track-0').hover();
  await expect(page.getByTestId('rail-words')).toContainText('Medium on the processor.');
  await page.getByTestId('stream-1').click();
  await add(page, 'track', 0, 'lp.reverb');
  await page.getByTestId('open-track-0').hover();
  await expect(page.getByTestId('rail-words')).toContainText(
    'Reverb sits on 2 tracks. One on a send bus would do the work once for all of them.',
  );

  const load = page.getByTestId('engine-load');
  await expect(load).toBeVisible();
  await expect(load).toHaveAttribute('data-near', 'false');
  await load.hover();
  if (browserName === 'chromium') {
    await expect(load).toHaveAttribute('data-measured', 'true', { timeout: 15_000 });
    await expect.poll(async () => Number(await load.getAttribute('data-load'))).toBeGreaterThan(0);
    await expect(load).toContainText('%');
  }
  const measured = (await load.getAttribute('data-measured')) === 'true';
  await expect(page.getByTestId('rail-words')).toContainText(
    measured ? 'drops the quietest notes' : 'no clock fine enough',
  );
});

test('the full path fits 1024 by 768 without one text on another', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await startSong(page);
  await openEffects(page);
  await add(page, 'track', 0, 'lp.compressor');
  await add(page, 'track', 1, 'lp.distortion');
  await add(page, 'track', 2, 'lp.resonator');
  await add(page, 'track', 3, 'lp.filter');
  await add(page, 'master', 0, 'lp.compressor');
  await add(page, 'master', 1, 'lp.distortion');
  await page.getByTestId('open-track-3').click();
  await turnRightDown(page, page.getByTestId('knob-1'));
  await page.getByTestId('back').click();
  await expect(page.getByTestId('stage-4')).toHaveAttribute('data-mark', /quiet|silent/, {
    timeout: 15_000,
  });
  await page.mouse.move(2, 2);
  expect(await textFaults(page, '[data-testid="effects-screen"]')).toEqual([]);
  const overflow = await page.evaluate(() => [
    document.documentElement.scrollWidth - window.innerWidth,
    ...[...document.querySelectorAll('.flow-scroll, .flow-strip, .stage-bar')].map(
      (element) => element.scrollWidth - element.clientWidth,
    ),
  ]);
  expect(overflow).toEqual([0, 0, 0, 0]);
  const small = await page
    .getByTestId('effects-screen')
    .locator('button:visible')
    .evaluateAll((buttons) =>
      buttons.flatMap((button) => {
        const { width, height } = button.getBoundingClientRect();
        return width < 43.5 || height < 43.5 ? [button.getAttribute('data-testid')] : [];
      }),
    );
  expect(small).toEqual([]);
  const marks = await page.locator('.stage-meter').evaluateAll((meters) =>
    meters.flatMap((meter) => {
      const tile = meter.closest('[data-flow]')?.getBoundingClientRect();
      const box = meter.getBoundingClientRect();
      const inside =
        tile !== undefined &&
        box.left >= tile.left - 1 &&
        box.right <= tile.right + 1 &&
        box.top >= tile.top - 1 &&
        box.bottom <= tile.bottom + 1;
      return inside && box.width > 0 && box.height > 0 ? [] : [meter.parentElement?.dataset['testid']];
    }),
  );
  expect(marks).toEqual([]);
});
