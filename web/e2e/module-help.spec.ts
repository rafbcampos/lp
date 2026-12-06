import { catalogModules } from '../src/generated/catalog.ts';
import { expect, startBlank, startSong, stopAndWait, test } from './support.ts';

function helpOf(id: string): string {
  const help = catalogModules.find((module) => module.id === id)?.help;
  if (help === undefined || help === null) throw new Error(`${id} has no help`);
  return help.what;
}

function saidOnItsTile(id: string): string {
  const module = catalogModules.find((one) => one.id === id);
  if (module === undefined) throw new Error(`${id} is not a module`);
  return `${module.name}: ${module.teaches}`;
}

test('the rail says what the engine is when its name or a choice of engine is touched', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  const engine = page.getByTestId('engine');
  const words = page.getByTestId('rail-words');
  const current = await engine.textContent();
  const shown = catalogModules.find((module) => module.kind === 'source' && (current ?? '').includes(module.name));
  if (shown === undefined) throw new Error('the engine face names no engine');
  await engine.hover();
  await expect(words).toContainText(helpOf(shown.id));
  await engine.click();
  await page.getByTestId('engine-lp.fm').hover();
  await expect(words).toContainText(helpOf('lp.fm'));
  await page.keyboard.press('Escape');
});

test('the rail says what an effect is on its tile and in the list it is added from', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('effects').click();
  await expect(page.getByTestId('effects-screen')).toBeVisible();
  const words = page.getByTestId('rail-words');
  await page.getByTestId('socket-track-0').click();
  await page.getByTestId('add-lp.delay').hover();
  await expect(words).toContainText(helpOf('lp.delay'));
  await page.getByTestId('add-lp.resonator').click();
  await expect(page.getByTestId('slot-track-0')).toHaveAttribute('data-module', 'lp.resonator');
  await page.mouse.move(0, 0);
  await page.getByTestId('open-track-0').hover();
  await expect(words).toContainText(saidOnItsTile('lp.resonator'));
  await expect(page.getByTestId('rail-hint')).toBeVisible();
});
