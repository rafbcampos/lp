import { expect, openLoops, peak, test, tryChip } from './support.ts';

test('the first click starts the sound where the browser blocks autoplay', async ({ page }) => {
  await page.addInitScript(() => {
    const context = new AudioContext();
    setTimeout(() => {
      document.documentElement.dataset.autoplay = context.state;
      void context.close();
    }, 400);
  });
  await page.goto('/');
  await page.waitForTimeout(1_000);
  await expect(page.locator('html')).toHaveAttribute('data-autoplay', 'suspended');

  await page.getByTestId('new-song').click();
  await openLoops(page);
  await tryChip(page, 'loop-house/four-and-open');
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
});
