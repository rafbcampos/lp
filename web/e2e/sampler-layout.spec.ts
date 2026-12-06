import type { Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';

import { expect, startBlank, test } from './support.ts';
import { type TextFault, textFaults } from './text-boxes.ts';

const RATE = 48_000;
const LONG_NAME = 'a field recording of rain on a tin roof with a passing train and birds.wav';
const SHOTS = process.env.LP_SHOTS;

function noiseWav(seconds: number): Buffer {
  const frames = RATE * seconds;
  const data = frames * 4;
  const file = Buffer.alloc(44 + data);
  file.write('RIFF', 0, 'ascii');
  file.writeUInt32LE(36 + data, 4);
  file.write('WAVEfmt ', 8, 'ascii');
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(3, 20);
  file.writeUInt16LE(1, 22);
  file.writeUInt32LE(RATE, 24);
  file.writeUInt32LE(RATE * 4, 28);
  file.writeUInt16LE(4, 32);
  file.writeUInt16LE(32, 34);
  file.write('data', 36, 'ascii');
  file.writeUInt32LE(data, 40);
  for (let frame = 0; frame < frames; frame++) {
    file.writeFloatLE(0.5 * Math.sin(frame / 7) * Math.exp(-(frame % 12_000) / 3_000), 44 + frame * 4);
  }
  return file;
}

async function samplerWithLongName(page: Page): Promise<void> {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.sampler').click();
  await page.getByTestId('sample').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('sample-import').click();
  await (await chooser).setFiles({ name: LONG_NAME, mimeType: 'audio/wav', buffer: noiseWav(2) });
  await expect(page.getByTestId('sample-stage')).toBeVisible();
}

async function shot(page: Page, name: string): Promise<void> {
  if (SHOTS === undefined) return;
  mkdirSync(SHOTS, { recursive: true });
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

async function faultsOf(page: Page, name: string): Promise<TextFault[]> {
  await shot(page, name);
  const faults = [
    ...(await textFaults(page, '[data-screen="synth"]')),
    ...(await textFaults(page, 'header.topbar')),
    ...(await textFaults(page, '[data-testid="rail"]')),
  ];
  const outside = await page.evaluate(() => {
    const bar = document.querySelector('header.topbar');
    if (bar === null) return ['no top bar'];
    const frame = bar.getBoundingClientRect();
    return [...bar.querySelectorAll(':scope > * > .cell, :scope > .cell')].flatMap((cell) => {
      const box = cell.getBoundingClientRect();
      const inside = box.width === 0 || (box.left >= frame.left - 0.5 && box.right <= frame.right + 0.5);
      return inside ? [] : [cell.getAttribute('data-testid') ?? cell.textContent ?? ''];
    });
  });
  faults.push(...outside.map((cell) => ({ kind: 'clipped' as const, text: cell, other: 'top bar' })));
  const menus = await textFaults(page, '[popover]:popover-open');
  return [...faults, ...menus];
}

async function inMenu(page: Page, testid: string, name: string): Promise<TextFault[]> {
  await page.getByTestId(testid).click();
  const faults = await faultsOf(page, name);
  await page.keyboard.press('Escape');
  return faults;
}

async function whileImporting(page: Page, label: string): Promise<TextFault[]> {
  await page.getByTestId('sample').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('sample-import').click();
  await (await chooser).setFiles({ name: LONG_NAME, mimeType: 'audio/wav', buffer: noiseWav(12) });
  await page.getByTestId('import-progress').waitFor();
  const faults = await faultsOf(page, `${label}-importing`);
  await page.getByTestId('import-progress').waitFor({ state: 'hidden', timeout: 60_000 });
  return faults;
}

async function everyState(page: Page, label: string): Promise<TextFault[]> {
  const found: TextFault[] = [];
  found.push(...(await whileImporting(page, label)));
  found.push(...(await faultsOf(page, `${label}-no-slices`)));
  found.push(...(await inMenu(page, 'sample', `${label}-sample-menu`)));
  found.push(...(await inMenu(page, 'bank', `${label}-bank-menu`)));
  found.push(...(await inMenu(page, 'kits', `${label}-kits-menu`)));
  await page.getByTestId('sample-slices').click();
  await page.getByTestId('cut-equal').click();
  await page.getByTestId('parts-8').click();
  found.push(...(await faultsOf(page, `${label}-eight-slices`)));
  await page.getByTestId('parts-32').click();
  found.push(...(await faultsOf(page, `${label}-many-slices`)));
  await page.getByTestId('cut-grid').click();
  found.push(...(await faultsOf(page, `${label}-grid`)));
  await page.getByTestId('cut-hits').click();
  found.push(...(await faultsOf(page, `${label}-hits`)));
  await page.getByTestId('sample-whole').click();
  return found;
}

const WIDTHS = [1024, 1280, 1600, 1920];
const HEIGHTS = [700, 900, 1200];

for (const width of WIDTHS) {
  test(`at ${width} wide, no words on the Sampler screen or its menus overlap or are cut off, in either theme and at any height`, async ({
    page,
  }) => {
    test.setTimeout(600_000);
    await page.setViewportSize({ width, height: 900 });
    await samplerWithLongName(page);
    const faults: string[] = [];
    const record = (size: string, found: readonly TextFault[]): void => {
      faults.push(...found.map((fault) => `${size}: ${fault.kind} "${fault.text}" / "${fault.other}"`));
    };
    await HEIGHTS.reduce(async (before, height) => {
      await before;
      await page.setViewportSize({ width, height });
      record(`${width}x${height} light`, await everyState(page, `${width}x${height}-light`));
      await page.getByTestId('theme').click();
      record(`${width}x${height} dark`, await everyState(page, `${width}x${height}-dark`));
      await page.getByTestId('theme').click();
    }, Promise.resolve());
    expect(faults).toEqual([]);
  });
}
