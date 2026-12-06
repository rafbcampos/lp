import { join } from 'node:path';

import type { Locator, Page } from '@playwright/test';
import { centre, editTrack, expect, inTurn, loudestOver, startBlank, stopAndWait, test } from './support.ts';
import { textFaults } from './text-boxes.ts';

const LOOP = join(import.meta.dirname, 'fixtures', 'loop30.mp3');
const HEARD = 0.01;
const LISTEN_MS = 600;

async function loopOnPads(page: Page): Promise<void> {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.sampler').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('welcome-import').click();
  await (await chooser).setFiles(LOOP);
  await expect(page.getByTestId('sample')).toContainText('loop30', { timeout: 30_000 });
  await expect(page.getByTestId('import-progress')).toBeHidden({ timeout: 30_000 });
}

function slicesOf(stage: Locator): Promise<number[]> {
  return stage
    .getAttribute('data-slices')
    .then((slices) => (slices ?? '').split(' ').filter((one) => one !== '').map(Number));
}

function lit(stage: Locator): Promise<string[]> {
  return stage.getAttribute('data-lit').then((slices) => (slices ?? '').split(' ').filter((one) => one !== ''));
}

async function hitByPointer(page: Page, slice: number): Promise<void> {
  const pad = page.getByTestId(`slice-pad-${slice}`);
  const { x, y } = await centre(pad);
  await expect(async () => {
    await page.mouse.move(x, y);
    await page.mouse.down();
    try {
      await expect(pad).toHaveAttribute('data-on', 'true');
      await expect.poll(() => lit(page.getByTestId('sample-stage'))).toContain(String(slice));
      expect(await loudestOver(page, LISTEN_MS)).toBeGreaterThan(HEARD);
    } finally {
      await page.mouse.up();
    }
  }).toPass({ timeout: 20_000 });
}

async function hitByKey(page: Page, code: string, slice: number): Promise<void> {
  await expect(async () => {
    await page.keyboard.down(code);
    try {
      await expect(page.getByTestId(`slice-pad-${slice}`)).toHaveAttribute('data-on', 'true');
      await expect.poll(() => lit(page.getByTestId('sample-stage'))).toContain(String(slice));
      expect(await loudestOver(page, LISTEN_MS)).toBeGreaterThan(HEARD);
    } finally {
      await page.keyboard.up(code);
    }
  }).toPass({ timeout: 20_000 });
}

function envelope(page: Page, milliseconds: number): Promise<number[]> {
  return page.evaluate(
    (span) =>
      new Promise<number[]>((resolve) => {
        const meter = document.querySelector('[data-testid="peak"]');
        const levels: number[] = [];
        const until = performance.now() + span;
        const look = (now: number): void => {
          levels.push(Number(meter?.getAttribute('data-peak') ?? 0));
          if (now < until) requestAnimationFrame(look);
          else resolve(levels);
        };
        requestAnimationFrame(look);
      }),
    milliseconds,
  );
}

async function envelopeOfPad(page: Page, slice: number): Promise<number[]> {
  await expect.poll(() => loudestOver(page, 300), { timeout: 10_000 }).toBeLessThan(HEARD / 4);
  const pad = page.getByTestId(`slice-pad-${slice}`);
  const { x, y } = await centre(pad);
  await page.mouse.move(x, y);
  await page.mouse.down();
  const heard = await envelope(page, 1_500);
  await page.mouse.up();
  return heard;
}

function apart(one: readonly number[], other: readonly number[]): number {
  const count = Math.min(one.length, other.length);
  const at = (levels: readonly number[], index: number): number =>
    levels[Math.floor((index * levels.length) / count)] ?? 0;
  let difference = 0;
  let total = 0;
  for (let index = 0; index < count; index++) {
    difference += Math.abs(at(one, index) - at(other, index));
    total += at(one, index) + at(other, index);
  }
  return total === 0 ? 0 : difference / total;
}

test('a drum loop arrives cut into slices on pads that play, re-cut, chopped by hand, reversed, recorded and laid on the pattern as slice rows', async ({
  page,
}) => {
  test.setTimeout(240_000);
  await loopOnPads(page);
  await expect(page.getByTestId('sample-slices')).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByTestId('cut-hits')).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByTestId('rail-words')).toContainText('slices at the hits');
  await expect(page.getByTestId('slice-pad-0')).toBeVisible();

  await inTurn([0, 1, 2], (slice) => hitByPointer(page, slice));
  const row: readonly (readonly [string, number])[] = [
    ['KeyA', 0],
    ['KeyS', 1],
    ['KeyD', 2],
  ];
  await inTurn(row, ([code, slice]) => hitByKey(page, code, slice));

  await page.getByTestId('cut-equal').click();
  await page.getByTestId('parts-16').click();
  await expect(page.locator('[data-testid^="slice-pad-"]')).toHaveCount(16);
  await expect(page.getByTestId('pad-bank')).toContainText('1–16');

  const stage = page.getByTestId('sample-stage');
  const before = await slicesOf(stage);
  const box = await stage.boundingBox();
  if (box === null) throw new Error('the waveform has no box');
  const total = (before[1] ?? 0) * 16;
  const xOf = (frame: number): number => box.x + (frame / total) * box.width;
  const y = box.y + box.height * 0.04;
  await page.mouse.move(xOf(before[1] ?? 0), y);
  await page.mouse.down();
  await page.mouse.move(xOf(before[1] ?? 0) + box.width * 0.02, y, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => (await slicesOf(stage))[1] ?? 0).toBeGreaterThan((before[1] ?? 0) + 1_000);
  await hitByPointer(page, 0);

  const forwards = await envelopeOfPad(page, 3);
  const third = await slicesOf(stage);
  await page.mouse.click(xOf(((third[3] ?? 0) + (third[4] ?? 0)) / 2), box.y + box.height * 0.3);
  await expect(stage).toHaveAttribute('data-chosen', '3');
  await page.getByTestId('slice-reverse').click();
  await expect(page.getByTestId('slice-reverse')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId('slice-pad-3')).toHaveAttribute('data-reversed', 'true');
  const backwards = await envelopeOfPad(page, 3);
  expect(Math.max(...backwards)).toBeGreaterThan(HEARD);
  expect(apart(forwards, backwards), 'the reversed slice sounds otherwise').toBeGreaterThan(0.2);

  await page.getByTestId('back').click();
  await editTrack(page);
  await expect(page.locator('.pitch-row[data-slice="0"] .row-title')).toHaveText('Slice 1');
  await page.getByTestId('dock-play').click();
  await page.getByTestId('arm').click();
  await page.getByTestId('play').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await page.keyboard.down('KeyA');
  await page.waitForTimeout(150);
  await page.keyboard.up('KeyA');
  await page.waitForTimeout(400);
  await page.keyboard.down('KeyS');
  await page.waitForTimeout(150);
  await page.keyboard.up('KeyS');
  await stopAndWait(page);
  await page.getByTestId('arm').click();
  await expect(page.locator('.pitch-area .note')).toHaveCount(2);
  await page.getByTestId('undo').click();
  await expect(page.locator('.pitch-area .note'), 'one take is one undo').toHaveCount(0);

  await page.getByTestId('dock-sound').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('sample-to-pattern').click();
  await page.getByTestId('back').click();
  await editTrack(page);
  await expect(page.locator('.pitch-row[data-slice]').first()).toBeVisible();
  await expect.poll(() => page.locator('.pitch-area .note').count()).toBeGreaterThan(0);
  await page.getByTestId('undo').click();
  await expect(page.locator('.pitch-area .note')).toHaveCount(0);
});

for (const size of [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
]) {
  test(`at ${size.width}x${size.height} no words on the Sampler screen with pads overlap or are cut off`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await loopOnPads(page);
    const stage = page.getByTestId('sample-stage');
    const box = await stage.boundingBox();
    if (box === null) throw new Error('the waveform has no box');
    const faults: string[] = [];
    const record = async (name: string): Promise<void> => {
      const found = [
        ...(await textFaults(page, '[data-screen="synth"]')),
        ...(await textFaults(page, '[data-testid="rail"]')),
      ];
      faults.push(...found.map((fault) => `${name}: ${fault.kind} "${fault.text}" / "${fault.other}"`));
    };
    await record('hits');
    await page.getByTestId('cut-equal').click();
    await page.getByTestId('parts-32').click();
    await record('thirty-two parts');
    await page.mouse.click(box.x + box.width * 0.1, box.y + box.height * 0.3);
    await page.getByTestId('slice-reverse').click();
    await record('a slice chosen and reversed');
    await page.getByTestId('sample-zoom').click();
    await record('zoomed to the slice');
    await page.getByTestId('cut-grid').click();
    await record('on the grid');
    await page.getByTestId('pads-forward').click();
    await record('the second bank');
    expect(faults).toEqual([]);
  });
}
