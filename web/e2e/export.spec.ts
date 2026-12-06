import { readFile } from 'node:fs/promises';
import type { Page } from '@playwright/test';
import { closeShelf, expect, startSong, stopAndWait, test } from './support.ts';

interface Wav {
  readonly format: number;
  readonly channels: number;
  readonly rate: number;
  readonly bytesPerSecond: number;
  readonly frameBytes: number;
  readonly bits: number;
  readonly dataBytes: number;
  readonly seconds: number;
  readonly loudest: number;
}

function readWav(file: Buffer): Wav {
  expect(file.toString('latin1', 0, 4)).toBe('RIFF');
  expect(file.toString('latin1', 8, 16)).toBe('WAVEfmt ');
  expect(file.readUInt32LE(16)).toBe(16);
  expect(file.toString('latin1', 36, 40)).toBe('data');
  expect(file.readUInt32LE(4)).toBe(file.length - 8);
  const dataBytes = file.readUInt32LE(40);
  expect(dataBytes).toBe(file.length - 44);
  const frameBytes = file.readUInt16LE(32);
  let loudest = 0;
  for (let at = 44; at + 3 <= file.length; at += 3) {
    loudest = Math.max(loudest, Math.abs(file.readIntLE(at, 3)) / 8_388_608);
  }
  return {
    format: file.readUInt16LE(20),
    channels: file.readUInt16LE(22),
    rate: file.readUInt32LE(24),
    bytesPerSecond: file.readUInt32LE(28),
    frameBytes,
    bits: file.readUInt16LE(34),
    dataBytes,
    seconds: dataBytes / frameBytes / file.readUInt32LE(24),
    loudest,
  };
}

async function exportedWav(page: Page, start: () => Promise<void>): Promise<{ name: string; wav: Wav }> {
  const downloading = page.waitForEvent('download', { timeout: 90_000 });
  await start();
  const download = await downloading;
  return { name: download.suggestedFilename(), wav: readWav(await readFile(await download.path())) };
}

async function makeSong(page: Page): Promise<void> {
  await startSong(page);
  await page.getByTestId('section-0').click();
  await page.getByTestId('duplicate-section').click();
  await page.getByTestId('duplicate-section').click();
  await expect(page.getByTestId('section-2')).toBeVisible();
}

test('a song is exported as a 24-bit WAV file that plays', async ({ page }) => {
  test.slow();
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('home').click();
  await page.getByTestId('song-menu-1').click();
  const { name, wav } = await exportedWav(page, async () => {
    await page.getByTestId('export-wav-1').click();
    await expect(page.getByTestId('export-progress')).toBeVisible();
  });
  expect(name).toMatch(/\.wav$/);
  expect(wav).toMatchObject({
    format: 1,
    channels: 2,
    rate: 48_000,
    bytesPerSecond: 288_000,
    frameBytes: 6,
    bits: 24,
  });
  expect(wav.seconds).toBeGreaterThan(2);
  expect(wav.loudest).toBeGreaterThan(0.05);
  expect(wav.loudest).toBeLessThanOrEqual(1);
  await expect(page.getByTestId('export-progress')).toHaveCount(0);
});

test('an export runs on wherever the user goes, and cancelling it saves nothing', async ({
  page,
}) => {
  test.slow();
  await makeSong(page);
  let downloads = 0;
  page.on('download', () => {
    downloads += 1;
  });
  const button = page.getByTestId('export-wav');
  await button.click();
  const progress = page.getByTestId('export-progress');
  await expect(progress).toBeVisible();
  await expect(progress.getByRole('progressbar')).toHaveAttribute('aria-valuetext', /%$|Ringing/);
  await expect(button).toBeDisabled();
  await page.getByTestId('cancel-export').click();
  await expect(progress).toHaveCount(0);
  await expect(button).toBeEnabled();
  await page.waitForTimeout(1_500);
  expect(downloads).toBe(0);

  const { wav } = await exportedWav(page, async () => {
    await button.click();
    await expect(progress).toBeVisible();
    await closeShelf(page);
    await expect(progress).toBeVisible();
  });
  expect(wav.loudest).toBeGreaterThan(0.05);
  await expect(progress).toHaveCount(0);
});
