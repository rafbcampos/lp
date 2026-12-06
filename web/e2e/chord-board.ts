import type { Page } from '@playwright/test';
import { expect, inTurn, peak } from './support.ts';

export const CHORD_TILES = '[data-testid="board-lane"] .board-chord';

export async function openBoard(page: Page): Promise<void> {
  await page.getByTestId('overview').click();
  await page.getByTestId('open-chords').click();
  await expect(page.getByTestId('chord-board')).toBeVisible();
}

export async function place(page: Page, pad: string): Promise<void> {
  const button = page.getByTestId(pad);
  await button.click();
  await expect(button).toHaveAttribute('data-state', 'trying');
  const before = await page.locator(CHORD_TILES).count();
  await button.click();
  await expect(button).toHaveAttribute('data-state', 'idle');
  await expect.poll(() => page.locator(CHORD_TILES).count()).toBeGreaterThanOrEqual(Math.max(before, 1));
}

export async function names(page: Page): Promise<string[]> {
  return page.locator(`${CHORD_TILES} .chord-name`).allTextContents();
}

export async function heard(page: Page): Promise<void> {
  await expect.poll(() => peak(page), { timeout: 5_000 }).toBeGreaterThan(0.01);
}

export async function quiet(page: Page): Promise<void> {
  await expect.poll(() => peak(page), { timeout: 8_000 }).toBeLessThan(0.001);
}

export async function fourChords(page: Page): Promise<void> {
  await inTurn(['palette-0', 'palette-5', 'palette-3', 'palette-4'], async (pad) => {
    await place(page, pad);
  });
  await expect.poll(() => names(page)).toEqual(['C', 'Am', 'F', 'G']);
}

export async function undo(page: Page): Promise<void> {
  await page.getByTestId('undo').click();
}

export async function shape(page: Page, step: number): Promise<void> {
  await page.getByTestId(`board-chord-${step}`).click();
  await expect(page.getByTestId('shaper')).toBeVisible();
}
