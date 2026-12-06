import { readFileSync } from 'node:fs';

import type { Page } from '@playwright/test';
import { centre, expect, loudestOver, peak, startBlank, stopAndWait, test } from './support.ts';

const RATE = 48_000;
const HITS = [0, 12_000, 24_000, 36_000];
const LOOP_MS = 2_500;

function hitsWav(): Buffer {
  const frames = RATE;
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
  let state = 0x2545f491;
  for (let frame = 0; frame < frames; frame++) {
    const start = HITS.findLast((hit) => hit <= frame) ?? 0;
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    const noise = ((state >>> 0) / 0xffffffff) * 2 - 1;
    file.writeFloatLE(0.8 * Math.exp(-(frame - start) / 2_000) * noise, 44 + frame * 4);
  }
  return file;
}

test('a sound file is imported, played by pitch and in slices, and heard again after a reload', async ({
  page,
}) => {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.sampler').click();
  await page.getByTestId('presets').click();
  await page.getByTestId('preset-sampler/init').click();
  await expect(page.getByTestId('sample')).toContainText('No sample');

  await page.getByTestId('sample').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('sample-import').click();
  await (await chooser).setFiles({ name: 'four hits.wav', mimeType: 'audio/wav', buffer: hitsWav() });
  await expect(page.getByTestId('sample')).toContainText('four hits');
  await expect(page.getByTestId('sample-slices')).toHaveAttribute('aria-checked', 'true');
  await page.getByTestId('sample-whole').click();

  const key = page.getByTestId('key-60');
  const { x, y } = await centre(key);
  await expect(async () => {
    await page.mouse.move(x, y);
    await page.mouse.down();
    await expect(key).toHaveAttribute('data-on', 'true');
    try {
      await expect.poll(() => peak(page), { timeout: 1_500 }).toBeGreaterThan(0.01);
    } finally {
      await page.mouse.up();
    }
  }).toPass({ timeout: 20_000 });

  await page.getByTestId('sample-slices').click();
  await expect(page.getByTestId('sample-slices')).toHaveAttribute('aria-checked', 'true');
  await page.getByTestId('sample-to-pattern').click();
  await page.getByTestId('back').click();
  await page.getByTestId('play').click();
  await expect.poll(() => loudestOver(page, LOOP_MS), { timeout: 10_000 }).toBeGreaterThan(0.01);
  await stopAndWait(page);
  await page.getByTestId('home').click();
  await expect(page.getByTestId('song-card-1')).toBeVisible();

  await expect(async () => {
    await page.reload();
    await page.getByTestId('open-1').click({ timeout: 2_000 });
    await expect(page.getByTestId('play')).toBeVisible({ timeout: 1_000 });
  }).toPass();
  await page.getByTestId('play').click();
  await expect.poll(() => loudestOver(page, LOOP_MS), { timeout: 15_000 }).toBeGreaterThan(0.01);
  await stopAndWait(page);
});

async function importedHits(page: Page): Promise<void> {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.sampler').click();
  await page.getByTestId('presets').click();
  await page.getByTestId('preset-sampler/init').click();
  await page.getByTestId('sample').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('sample-import').click();
  await (await chooser).setFiles({ name: 'four hits.wav', mimeType: 'audio/wav', buffer: hitsWav() });
  await expect(page.getByTestId('sample')).toContainText('four hits');
}

async function keepsItsLayoutAt(page: Page, size: { width: number; height: number }): Promise<void> {
  await page.setViewportSize(size);
  const row = page.locator('.stage-context');
  await expect.poll(() => row.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true);
  const stage = await page.getByTestId('synth-screen').boundingBox();
  const picture = await page.locator('.stage-picture').boundingBox();
  expect((picture?.width ?? 0) / (picture?.height ?? 1), `${size.width} px`).toBeGreaterThan(1.5);
  expect(stage?.width ?? 0).toBeLessThanOrEqual(size.width);
}

async function importsCleanly(page: Page, name: string, buffer: Buffer, shown: string): Promise<void> {
  await page.getByTestId('sample').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('sample-import').click();
  await (await chooser).setFiles({ name, mimeType: 'application/octet-stream', buffer });
  await expect(page.getByTestId('sample')).toContainText(shown, { timeout: 30_000 });
  await expect(page.locator('.notice')).toHaveAttribute('data-shown', 'false');
}

function sliceFrames(slices: string | null): number[] {
  return (slices ?? '').split(' ').filter((one) => one !== '').map(Number);
}

test('the waveform shows the slices, a dragged marker moves its slice, a marker is added and removed, and undo brings them back', async ({
  page,
}) => {
  await importedHits(page);
  const stage = page.getByTestId('sample-stage');
  await expect(stage).toBeVisible();
  await page.getByTestId('cut-equal').click();
  await page.getByTestId('parts-8').click();
  await expect.poll(async () => sliceFrames(await stage.getAttribute('data-slices')).length).toBe(8);
  const before = sliceFrames(await stage.getAttribute('data-slices'));

  const picture = page.getByTestId('sample-wave');
  const box = await picture.boundingBox();
  if (box === null) throw new Error('the waveform has no box');
  const xOf = (frame: number): number => box.x + (frame / RATE) * box.width;
  const markerY = box.y + box.height * 0.02;
  await page.mouse.move(xOf(before[1] ?? 0), markerY);
  await page.mouse.down();
  await page.mouse.move(xOf(before[1] ?? 0) + box.width * 0.04, markerY, { steps: 4 });
  await page.mouse.up();
  await expect.poll(async () => sliceFrames(await stage.getAttribute('data-slices'))[1] ?? 0).toBeGreaterThan((before[1] ?? 0) + 1_000);

  await stage.focus();
  await page.keyboard.press('Delete');
  await expect.poll(async () => sliceFrames(await stage.getAttribute('data-slices')).length).toBe(7);
  await page.mouse.dblclick(xOf(3_000), box.y + box.height * 0.5);
  await expect.poll(async () => sliceFrames(await stage.getAttribute('data-slices')).length).toBe(8);

  await page.getByTestId('undo').click();
  await page.getByTestId('undo').click();
  await page.getByTestId('undo').click();
  await expect.poll(async () => sliceFrames(await stage.getAttribute('data-slices'))).toEqual(before);

  await expect(async () => {
    await page.mouse.click(xOf(before[4] ?? 0) + box.width * 0.05, box.y + box.height * 0.5);
    await expect.poll(() => peak(page), { timeout: 1_500 }).toBeGreaterThan(0.01);
  }).toPass({ timeout: 20_000 });
});

test('the bank shows the budget, a used sample is removed only after asking and undo brings it back, an unused one is deleted outright, and a sampled kit is taken', async ({
  page,
}) => {
  await importedHits(page);
  await page.getByTestId('bank').click();
  await expect(page.getByTestId('bank-budget').first()).toContainText('held');
  await page.getByTestId('bank-delete-four hits').click();
  await expect(page.getByTestId('bank-confirm-four hits')).toBeVisible();
  await page.getByTestId('bank-keep-four hits').click();
  await expect(page.getByTestId('sample')).toContainText('four hits');
  await page.getByTestId('bank-delete-four hits').click();
  await page.getByTestId('bank-confirm-four hits').click();
  await expect(page.getByTestId('sample')).toContainText('No sample');
  await page.keyboard.press('Escape');
  await page.getByTestId('undo').click();
  await expect(page.getByTestId('sample')).toContainText('four hits');

  await page.getByTestId('kits').click();
  await page.getByTestId('kit-add-acoustic').click();
  await expect(page.getByTestId('import-progress')).toBeVisible();
  await expect(page.getByTestId('import-progress')).toBeHidden({ timeout: 30_000 });
  await expect(page.getByTestId('synth-sound')).toContainText('Kick', { timeout: 10_000 });

  await keepsItsLayoutAt(page, { width: 1024, height: 768 });
  await keepsItsLayoutAt(page, { width: 1440, height: 900 });
});

function claimingHours(): Buffer {
  const file = Buffer.alloc(44 + 64);
  file.write('RIFF', 0, 'ascii');
  file.writeUInt32LE(0xffffffff, 4);
  file.write('WAVEfmt ', 8, 'ascii');
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(1, 20);
  file.writeUInt16LE(1, 22);
  file.writeUInt32LE(RATE, 24);
  file.writeUInt32LE(RATE * 2, 28);
  file.writeUInt16LE(2, 32);
  file.writeUInt16LE(16, 34);
  file.write('data', 36, 'ascii');
  file.writeUInt32LE(0xfffffff0, 40);
  return file;
}

function threeChannels(): Buffer {
  const file = claimingHours();
  file.writeUInt16LE(3, 22);
  file.writeUInt32LE(64, 40);
  return file;
}

test('each kind of bad file is refused with its reason and the song is left as it was', async ({ page }) => {
  await importedHits(page);
  const notice = page.locator('.notice');
  const cases: [string, string, Buffer][] = [
    ['notes.txt', 'not audio', Buffer.from('just words, not audio at all'.repeat(20))],
    ['long.wav', 'longer than a minute', claimingHours()],
    ['surround.wav', 'more than two channels', threeChannels()],
  ];
  await cases.reduce(async (before, [name, reason, buffer]) => {
    await before;
    await page.getByTestId('sample').click();
    const chooser = page.waitForEvent('filechooser');
    await page.getByTestId('sample-import').click();
    await (await chooser).setFiles({ name, mimeType: 'application/octet-stream', buffer });
    await expect(notice).toContainText(reason);
    await expect(page.getByTestId('sample')).toContainText('four hits');
  }, Promise.resolve());
});

test('a real compressed file of half a megabyte and a short WAV are imported on a fresh profile', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.sampler').click();
  const mp3 = readFileSync(new URL('fixtures/loop30.mp3', import.meta.url));
  expect(mp3.length).toBeGreaterThan(400_000);
  await importsCleanly(page, 'loop30.mp3', mp3, 'loop30');
  await importsCleanly(page, 'four hits.wav', hitsWav(), 'four hits');
});

test('a profile that already holds a song with a sample takes another import after a reload', async ({ page }) => {
  await importedHits(page);
  await page.getByTestId('home').click();
  await expect(async () => {
    await page.reload();
    await page.getByTestId('open-1').click({ timeout: 2_000 });
    await expect(page.getByTestId('play')).toBeVisible({ timeout: 1_000 });
  }).toPass();
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  const mp3 = readFileSync(new URL('fixtures/loop30.mp3', import.meta.url));
  await page.getByTestId('sample').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('sample-import').click();
  await (await chooser).setFiles({ name: 'loop30.mp3', mimeType: 'audio/mpeg', buffer: mp3 });
  await expect(page.getByTestId('sample')).toContainText('loop30', { timeout: 30_000 });
  expect(await page.locator('.notice').textContent()).toBe('');
});
