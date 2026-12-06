import {
  centre,
  expect,
  inkedPixels,
  peak,
  pictures,
  startSong,
  stopAndWait,
  test,
  turn,
} from './support.ts';

test('the synth shapes, presets and swaps the focused sound', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('track-1').click();
  await expect(page.getByTestId('track-1')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('synth').click();
  await expect(page.getByTestId('illustration')).toBeVisible();
  await expect(page.getByTestId('engine')).toContainText('Teaches');
  await page.getByTestId('engine').click();
  await expect(page.getByTestId('engine-lp.va')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('engine-lp.va')).toContainText('Teaches');
  await page.keyboard.press('Escape');

  const shape = page.getByTestId('knob-0');
  const before = Number(await shape.getAttribute('data-value'));
  const direction = before > 0.5 ? -1 : 1;
  await turn(page, shape, 36 * direction);
  await expect
    .poll(async () => Number(await shape.getAttribute('data-value')))
    .toBeCloseTo(before + 0.2 * direction, 1);
  const turned = await shape.getAttribute('data-value');
  await page.waitForTimeout(800);
  await expect(shape).toHaveAttribute('data-value', turned ?? '');
  await page.getByTestId('undo').click();
  await expect(shape).toHaveAttribute('data-value', before.toFixed(4));

  await turn(page, shape, 20);
  await shape.dblclick();
  await expect(shape).toHaveAttribute('data-value', '0.3333');
  await shape.press('ArrowUp');
  await expect(shape).toHaveAttribute('aria-valuetext', '34.3%');

  await page.getByTestId('page-filter').click();
  await expect(page.getByTestId('illustration')).toBeVisible();
  const cutoff = page.getByTestId('knob-1');
  await turn(page, cutoff, -30);
  await expect(cutoff).toHaveAttribute('aria-valuetext', /Hz$/);
  await page.getByTestId('page-envelope').click();
  await expect(page.getByTestId('knob-7')).toBeVisible();

  await page.getByTestId('presets').click();
  await page.getByTestId('preset-va/plucky-bass').click();
  await expect(page.getByTestId('presets')).toContainText('Plucky');

  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.drum').click();
  await expect(page.getByTestId('engine')).toContainText('Drum');
  await page.getByTestId('engine').click();
  await expect(page.getByTestId('engine-lp.drum')).toHaveAttribute('data-on', 'true');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('page-envelope')).toHaveCount(0);
  await page.getByTestId('back').click();
  await expect(page.getByTestId('track-1')).toBeVisible();
});

test('hovering the preset name after a press let go elsewhere changes nothing', async ({ page }) => {
  await startSong(page);
  const name = page.getByTestId('presets');
  const before = await name.textContent();
  const at = await centre(name);
  const away = (await page.locator('.topbar').boundingBox())?.y ?? 0;
  await page.mouse.move(at.x - 30, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x - 30, away + 4);
  await page.mouse.up();
  await page.mouse.move(at.x + 30, away + 4);
  await page.mouse.move(at.x + 30, at.y);
  await page.mouse.move(at.x + 40, at.y);
  await expect(name).toHaveText(before ?? '');

  await page.mouse.move(at.x + 40, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x - 40, at.y, { steps: 6 });
  await page.mouse.up();
  await expect(name).not.toHaveText(before ?? '');
});

test('a modulation slot is filled, aimed, turned and emptied', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await expect(page.getByTestId('mod-open-0')).toHaveAttribute('data-kind', 'envelope');
  await expect(page.getByTestId('mod-open-1')).toHaveAttribute('data-kind', 'lfo');

  await page.getByTestId('mod-socket-2').click();
  await expect(page.getByTestId('mod-add-2-envelope')).toBeVisible();
  await page.getByTestId('mod-add-2-lfo').click();
  const slot = page.getByTestId('mod-open-2');
  await expect(slot).toHaveAttribute('data-kind', 'lfo');
  await expect(slot).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('mod-socket-2')).toHaveCount(0);
  await expect(page.getByTestId('mod-name')).toHaveText('LFO 3');
  const aim = page.getByTestId('mod-aim-2');
  await expect(aim).toHaveText(/\S · \S/);
  const firstAim = (await aim.textContent()) ?? '';

  const amount = page.getByTestId('controls').getByTestId('knob-3');
  await expect(amount).toHaveAttribute('data-value', '0.5000');
  await expect(amount).toHaveAttribute('aria-valuetext', '0.0%');
  await turn(page, amount, 36);
  await expect
    .poll(async () => Number(await amount.getAttribute('data-value')))
    .toBeCloseTo(0.7, 1);
  await expect(amount).toHaveAttribute('aria-valuetext', /^\d+\.\d%$/);
  const turned = (await amount.getAttribute('data-value')) ?? '';
  await page.getByTestId('page-main').click();
  await expect(page.getByTestId('mod-page')).toHaveCount(0);
  await slot.click();
  await expect(amount).toHaveAttribute('data-value', turned);
  await page.getByTestId('undo').click();
  await expect(amount).toHaveAttribute('data-value', '0.5000');
  await page.getByTestId('redo').click();
  await expect(amount).toHaveAttribute('data-value', turned);

  await page.getByTestId('mod-target').click();
  await page.getByTestId('mod-targets').getByRole('button', { name: 'Resonance' }).click();
  await expect(page.getByTestId('mod-target-name')).toHaveText('Resonance');
  await expect(aim).toHaveText(/ · Resonance$/);
  await expect(aim).not.toHaveText(firstAim);
  await expect(amount).toHaveAttribute('data-value', turned);

  await page.getByTestId('mod-empty').click();
  await expect(page.getByTestId('mod-socket-2')).toBeVisible();
  await expect(page.getByTestId('mod-page')).toHaveCount(0);
  await expect(page.getByTestId('page-main')).toHaveAttribute('data-on', 'true');

  await page.getByTestId('undo').click();
  await expect(slot).toHaveAttribute('data-kind', 'lfo');
  await expect(aim).toHaveText(/ · Resonance$/);
  await expect(amount).toHaveAttribute('data-value', turned);

  await slot.press('Delete');
  await expect(page.getByTestId('mod-socket-2')).toBeVisible();
});

test('the picture of a modulation slot is drawn, and its point moves only while its sound plays', async ({
  page,
}) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('mod-open-0').click();
  await expect(page.getByTestId('mod-page')).toHaveAttribute('data-kind', 'envelope');
  const canvas = page.getByTestId('mod-page').locator('canvas');
  await expect.poll(() => inkedPixels(canvas)).toBeGreaterThan(500);
  await expect.poll(() => peak(page), { timeout: 20_000 }).toBeLessThan(0.001);
  await page.waitForTimeout(500);
  expect((await pictures(page, canvas, 6)).size).toBe(1);

  await page.keyboard.down('KeyA');
  expect((await pictures(page, canvas, 12)).size).toBeGreaterThan(2);
  await page.keyboard.up('KeyA');

  await expect.poll(() => peak(page), { timeout: 20_000 }).toBeLessThan(0.001);
  await page.waitForTimeout(500);
  expect((await pictures(page, canvas, 6)).size).toBe(1);
  expect(await inkedPixels(canvas)).toBeGreaterThan(500);
});

test('a knob that goes both ways draws its arc from the middle, not from the left end', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('mod-socket-2').click();
  await page.getByTestId('mod-add-2-lfo').click();
  const amount = page.getByTestId('controls').getByTestId('knob-3');
  await expect(amount).toHaveAttribute('data-value', '0.5000');
  const arc = amount.locator('.knob-arc');
  const drawn = (): Promise<{ from: number; length: number; shown: boolean }> =>
    arc.evaluate((path) => {
      const style = getComputedStyle(path);
      return {
        from: -Number.parseFloat(style.strokeDashoffset),
        length: Number.parseFloat(style.strokeDasharray),
        shown: style.visibility !== 'hidden',
      };
    });
  expect((await drawn()).shown).toBe(false);

  await turn(page, amount, 36);
  const up = Number(await amount.getAttribute('data-value'));
  expect(up).toBeGreaterThan(0.6);
  const raised = await drawn();
  expect(raised.shown).toBe(true);
  expect(raised.from).toBeCloseTo(50, 0);
  expect(raised.length).toBeCloseTo((up - 0.5) * 100, 0);

  await turn(page, amount, -72);
  const down = Number(await amount.getAttribute('data-value'));
  expect(down).toBeLessThan(0.4);
  const lowered = await drawn();
  expect(lowered.from).toBeCloseTo(down * 100, 0);
  expect(lowered.length).toBeCloseTo((0.5 - down) * 100, 0);
});
