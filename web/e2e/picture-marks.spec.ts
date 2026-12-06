import type { Locator, Page } from '@playwright/test';
import { catalogModules } from '../src/generated/catalog.ts';
import type { ModuleView, ParamView } from '../src/generated/protocol.ts';
import { DRAG_SPAN_PX } from '../src/ui/state/turning.ts';
import { type Point, centre, expect, startBlank, test } from './support.ts';

const UNDER_THE_POINTER_PX = 6;
const SOURCES_WITH_A_PICTURE = catalogModules.filter(
  (module) => module.kind === 'source' && module.id !== 'lp.sampler',
);
const EFFECTS = catalogModules.filter((module) => module.kind === 'effect');

function moduleOf(id: string): ModuleView {
  const module = catalogModules.find((known) => known.id === id);
  if (module === undefined) throw new Error(`${id} is not in the catalog`);
  return module;
}

function mainsOf(id: string): readonly ParamView[] {
  return moduleOf(id).params.filter((param) => param.main);
}

function paramOf(id: string, name: string): ParamView {
  const param = mainsOf(id).find((known) => known.name === name);
  if (param === undefined) throw new Error(`${id} has no main knob called ${name}`);
  return param;
}

function knobOf(page: Page, param: ParamView): Locator {
  return page.getByTestId('controls').getByTestId(`knob-${param.param}`);
}

function markOf(page: Page, param: ParamView): Locator {
  return page.getByTestId(`mark-${param.param}`);
}

async function valueOf(control: Locator): Promise<number> {
  return Number(await control.getAttribute('data-value'));
}

async function valuesOf(page: Page, params: readonly ParamView[]): Promise<number[]> {
  return Promise.all(params.map((param) => valueOf(knobOf(page, param))));
}

async function openEngine(page: Page, id: string): Promise<void> {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await expect(page.getByTestId('track-1')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId(`engine-${id}`).click();
  await expect(page.getByTestId('engine')).toContainText(moduleOf(id).name);
  await expect(page.getByTestId('illustration')).toBeVisible();
}

async function openEffect(page: Page, id: string): Promise<void> {
  await startBlank(page);
  await page.getByTestId('effects').click();
  await page.getByTestId('socket-track-0').click();
  await page.getByTestId(`add-${id}`).click();
  await expect(page.getByTestId('slot-track-0')).toHaveAttribute('data-module', id);
  await page.getByTestId('open-track-0').click();
  await expect(page.getByTestId('illustration')).toBeVisible();
}

async function drawn(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            resolve();
          });
        });
      }),
  );
}

async function shown(mark: Locator): Promise<Point> {
  await drawn(mark.page());
  await expect(mark).toHaveAttribute('data-shown', 'true');
  return centre(mark);
}

async function grab(page: Page, mark: Locator): Promise<Point> {
  const at = await shown(mark);
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await expect(mark).toHaveAttribute('data-held', 'true');
  return at;
}

async function dragMark(page: Page, mark: Locator, across: number, down: number): Promise<Point> {
  const at = await grab(page, mark);
  const to = { x: at.x + across, y: at.y + down };
  await page.mouse.move(to.x, to.y, { steps: 8 });
  return to;
}

async function awayFrom(mark: Locator, at: Point): Promise<number> {
  const now = await centre(mark);
  return Math.hypot(now.x - at.x, now.y - at.y);
}

test('dragging a mark along its path turns its knob and no other, and the mark stays under the pointer', async ({
  page,
}) => {
  await openEngine(page, 'lp.acid');
  const mains = mainsOf('lp.acid');
  const cutoff = paramOf('lp.acid', 'Cutoff');
  const mark = markOf(page, cutoff);
  const knob = knobOf(page, cutoff);
  const before = await valuesOf(page, mains);
  const at = mains.indexOf(cutoff);

  const to = await dragMark(page, mark, 70, 0);
  await expect.poll(() => valueOf(knob)).toBeGreaterThan((before[at] ?? 0) + 0.1);
  await expect.poll(() => awayFrom(mark, to)).toBeLessThan(UNDER_THE_POINTER_PX);
  await expect(mark).toHaveAttribute('data-path', 'along');
  await page.mouse.up();
  await expect(mark).not.toHaveAttribute('data-held', 'true');

  const after = await valuesOf(page, mains);
  expect(after.filter((_, index) => index !== at)).toEqual(before.filter((_, index) => index !== at));
  await expect(mark).toHaveAttribute('data-value', (after[at] ?? 0).toFixed(4));
  await expect(page.getByTestId('redo')).toBeDisabled();

  await page.getByTestId('undo').click();
  await expect(knob).toHaveAttribute('data-value', (before[at] ?? 0).toFixed(4));
  await expect(page.getByTestId('redo')).toBeEnabled();
});

test('a mark is dragged the way it travels: across it nothing turns, back along it the knob comes down', async ({
  page,
}) => {
  await openEngine(page, 'lp.acid');
  const cutoff = paramOf('lp.acid', 'Cutoff');
  const knob = knobOf(page, cutoff);
  const before = await valueOf(knob);

  await dragMark(page, markOf(page, cutoff), 0, -60);
  await page.mouse.up();
  await expect.poll(() => valueOf(knob)).toBeCloseTo(before, 3);

  await dragMark(page, markOf(page, cutoff), -50, 0);
  await page.mouse.up();
  await expect.poll(() => valueOf(knob)).toBeLessThan(before - 0.05);

  const resonance = paramOf('lp.acid', 'Resonance');
  const rising = knobOf(page, resonance);
  const low = await valueOf(rising);
  await dragMark(page, markOf(page, resonance), 0, -30);
  await page.mouse.up();
  await expect.poll(() => valueOf(rising)).toBeGreaterThan(low + 0.05);
});

test('a mark that goes down as its knob goes up is dragged down', async ({ page }) => {
  await openEngine(page, 'lp.wavetable');
  const row = paramOf('lp.wavetable', 'Row');
  const knob = knobOf(page, row);
  const before = await valueOf(knob);
  const mark = markOf(page, row);
  const to = await dragMark(page, mark, 0, 40);
  await expect.poll(() => valueOf(knob)).toBeGreaterThan(before + 0.05);
  await expect.poll(() => awayFrom(mark, to)).toBeLessThan(UNDER_THE_POINTER_PX);
  await page.mouse.up();
});

test('a mark that stands still is turned like a knob, by dragging up', async ({ page }) => {
  await openEngine(page, 'lp.fm');
  const amount = paramOf('lp.fm', 'Amount');
  const knob = knobOf(page, amount);
  const mark = markOf(page, amount);
  const before = await valueOf(knob);
  const from = await shown(mark);
  await dragMark(page, mark, 0, -40);
  await expect.poll(() => valueOf(knob)).toBeCloseTo(before + 40 / DRAG_SPAN_PX, 3);
  await expect(mark).toHaveAttribute('data-path', 'upright');
  await page.mouse.up();
  expect(await awayFrom(mark, from)).toBeLessThan(UNDER_THE_POINTER_PX);
});

test('Shift makes a drag on a mark fine, a double-click puts it back, and the keys turn it as a slider', async ({
  page,
}) => {
  await openEngine(page, 'lp.acid');
  const cutoff = paramOf('lp.acid', 'Cutoff');
  const knob = knobOf(page, cutoff);
  const mark = markOf(page, cutoff);

  const before = await valueOf(knob);
  await dragMark(page, mark, 60, 0);
  await page.mouse.up();
  const plain = (await valueOf(knob)) - before;
  await page.getByTestId('undo').click();
  await expect(knob).toHaveAttribute('data-value', before.toFixed(4));

  await page.keyboard.down('Shift');
  await dragMark(page, mark, 60, 0);
  await expect(knob).toHaveAttribute('data-fine', 'true');
  await page.mouse.up();
  await page.keyboard.up('Shift');
  const fine = (await valueOf(knob)) - before;
  expect(fine).toBeGreaterThan(0);
  expect(fine).toBeLessThan(plain / 5);

  const at = await shown(mark);
  await page.mouse.dblclick(at.x, at.y);
  await expect(knob).toHaveAttribute('data-value', cutoff.default.toFixed(4));

  await mark.focus();
  await expect(mark).toHaveAttribute('aria-label', cutoff.name);
  await page.keyboard.press('ArrowUp');
  await expect(knob).toHaveAttribute('data-value', (cutoff.default + 0.01).toFixed(4));
  await expect(mark).toHaveAttribute('aria-valuetext', (await knob.getAttribute('aria-valuetext')) ?? '');
  await page.keyboard.press('ArrowLeft');
  await expect(knob).toHaveAttribute('data-value', cutoff.default.toFixed(4));
  await page.keyboard.press('End');
  await expect(mark).toHaveAttribute('aria-valuenow', '1');
});

test('the rail explains the control whose mark is under the pointer, held or in focus', async ({ page }) => {
  await openEngine(page, 'lp.acid');
  const words = page.getByTestId('rail-words');
  const picture = await page.getByTestId('picture-play').boundingBox();
  if (picture === null) throw new Error('the picture is not on screen');
  await page.mouse.move(picture.x + 3, picture.y + 3);
  await expect(page.getByTestId('rail-here')).toContainText('Drag a mark');
  const cutoff = paramOf('lp.acid', 'Cutoff');
  const decay = paramOf('lp.acid', 'Decay');
  const mark = markOf(page, cutoff);

  const at = await shown(mark);
  await page.mouse.move(at.x + 4, at.y + 4);
  await expect(mark).toHaveAttribute('data-hover', 'true');
  await expect(words).toContainText(cutoff.help.what);
  await expect(page.getByTestId('rail-hint')).toBeVisible();

  await page.mouse.move(picture.x + 3, picture.y + 3);
  await expect(mark).not.toHaveAttribute('data-hover', 'true');
  await expect(page.getByTestId('rail-here')).toContainText('Drag a mark');

  await dragMark(page, markOf(page, decay), 30, 0);
  await expect(words).toContainText(decay.help.what);
  await page.mouse.up();

  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  await expect(markOf(page, decay)).toBeFocused();
  await expect(words).toContainText(decay.help.what);
});

test('pressing the picture away from every mark turns nothing', async ({ page }) => {
  await openEngine(page, 'lp.acid');
  const mains = mainsOf('lp.acid');
  const before = await valuesOf(page, mains);
  await shown(markOf(page, paramOf('lp.acid', 'Cutoff')));
  const picture = await page.getByTestId('picture-play').boundingBox();
  if (picture === null) throw new Error('the picture is not on screen');
  await page.mouse.move(picture.x + 5, picture.y + 5);
  await page.mouse.down();
  await page.mouse.move(picture.x + 80, picture.y + 60, { steps: 5 });
  await page.mouse.up();
  expect(await valuesOf(page, mains)).toEqual(before);
  await expect(page.locator('.picture-mark[data-held="true"]')).toHaveCount(0);
});

test('between two marks that sit close together, the nearer one is taken', async ({ page }) => {
  await openEngine(page, 'lp.acid');
  const resonance = markOf(page, paramOf('lp.acid', 'Resonance'));
  const sweep = markOf(page, paramOf('lp.acid', 'Sweep'));
  const left = await shown(resonance);
  const right = await shown(sweep);
  const between = (share: number): Point => ({
    x: left.x + (right.x - left.x) * share,
    y: left.y + (right.y - left.y) * share,
  });
  const nearLeft = between(0.4);
  await page.mouse.move(nearLeft.x, nearLeft.y);
  await expect(resonance).toHaveAttribute('data-hover', 'true');
  await expect(sweep).not.toHaveAttribute('data-hover', 'true');
  const nearRight = between(0.6);
  await page.mouse.move(nearRight.x, nearRight.y);
  await expect(sweep).toHaveAttribute('data-hover', 'true');
  await expect(resonance).not.toHaveAttribute('data-hover', 'true');
  await page.mouse.down();
  await expect(sweep).toHaveAttribute('data-held', 'true');
  await page.mouse.up();
});

test('the marks of a page past the first are handles too', async ({ page }) => {
  await openEngine(page, 'lp.va');
  await page.getByTestId('page-filter').click();
  const knobs = page.getByTestId('controls').locator('.knob');
  await expect(knobs.first()).toBeVisible();
  const marks = page.locator('.picture-mark[data-shown="true"]');
  await expect(marks).toHaveCount(await knobs.count());
  const mark = marks.first();
  const knob = page.getByTestId('controls').getByRole('slider', {
    name: (await mark.getAttribute('aria-label')) ?? '',
    exact: true,
  });
  const before = await valueOf(knob);
  await dragMark(page, mark, 0, before > 0.5 ? 40 : -40);
  await expect.poll(() => valueOf(knob)).not.toBeCloseTo(before, 2);
  await page.mouse.up();
});

test('an effect is shaped by its picture: the cutoff mark of the filter is dragged along the spectrum', async ({
  page,
}) => {
  await openEffect(page, 'lp.filter');
  const mains = mainsOf('lp.filter');
  const cutoff = paramOf('lp.filter', 'Cutoff');
  const at = mains.indexOf(cutoff);
  const knob = knobOf(page, cutoff);
  const mark = markOf(page, cutoff);
  const before = await valuesOf(page, mains);

  const to = await dragMark(page, mark, -90, 0);
  await expect.poll(() => valueOf(knob)).toBeLessThan((before[at] ?? 0) - 0.05);
  await expect.poll(() => awayFrom(mark, to)).toBeLessThan(UNDER_THE_POINTER_PX);
  await expect(page.getByTestId('rail-words')).toContainText(cutoff.help.what);
  await page.mouse.up();

  const after = await valuesOf(page, mains);
  expect(after.filter((_, index) => index !== at)).toEqual(before.filter((_, index) => index !== at));
  await page.getByTestId('undo').click();
  await expect(knob).toHaveAttribute('data-value', (before[at] ?? 0).toFixed(4));
});

async function everyMainMarkIsAHandle(page: Page, module: ModuleView): Promise<void> {
  const picture = await page.getByTestId('picture-play').boundingBox();
  if (picture === null) throw new Error('the picture is not on screen');
  const mains = module.params.filter((param) => param.main);
  const before = await valuesOf(page, mains);
  await expect(page.locator('.picture-mark')).toHaveCount(mains.length);
  await mains.reduce(async (earlier, param) => {
    await earlier;
    const mark = markOf(page, param);
    const at = await shown(mark);
    expect(at.x, `${module.id} ${param.name}`).toBeGreaterThan(picture.x);
    expect(at.x, `${module.id} ${param.name}`).toBeLessThan(picture.x + picture.width);
    expect(at.y, `${module.id} ${param.name}`).toBeGreaterThan(picture.y);
    expect(at.y, `${module.id} ${param.name}`).toBeLessThan(picture.y + picture.height);
    await expect(mark).toHaveAttribute('aria-label', param.name);
    const box = await mark.boundingBox();
    expect(Math.round(box?.width ?? 0), `${module.id} ${param.name}`).toBeGreaterThanOrEqual(44);
    expect(Math.round(box?.height ?? 0), `${module.id} ${param.name}`).toBeGreaterThanOrEqual(44);
    await page.mouse.move(at.x, at.y);
    await expect(mark, `${module.id} ${param.name}`).toHaveAttribute('data-hover', 'true');
    await page.mouse.down();
    await expect(mark, `${module.id} ${param.name}`).toHaveAttribute('data-held', 'true');
    await page.mouse.up();
    await expect(mark).not.toHaveAttribute('data-held', 'true');
  }, Promise.resolve());
  expect(await valuesOf(page, mains)).toEqual(before);
}

for (const module of SOURCES_WITH_A_PICTURE) {
  test(`every main knob of ${module.id} has a mark in its picture that can be taken`, async ({ page }) => {
    await openEngine(page, module.id);
    await everyMainMarkIsAHandle(page, module);
  });
}

for (const module of EFFECTS) {
  test(`every main knob of ${module.id} has a mark in its picture that can be taken`, async ({ page }) => {
    await openEffect(page, module.id);
    await everyMainMarkIsAHandle(page, module);
  });
}

test('a drum of the kit is shaped by the marks of its picture, row by row', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('synth').click();
  await expect(page.getByTestId('sound-0')).toHaveAttribute('data-on', 'true');
  const decay = paramOf('lp.drum', 'Decay');
  const knob = knobOf(page, decay);
  const mark = markOf(page, decay);
  const before = await valueOf(knob);
  const to = await dragMark(page, mark, -40, 0);
  await expect.poll(() => valueOf(knob)).toBeGreaterThan(before + 0.05);
  await expect.poll(() => awayFrom(mark, to)).toBeLessThan(UNDER_THE_POINTER_PX);
  await page.mouse.up();

  const dragged = await valueOf(knob);
  await page.getByTestId('sound-1').click();
  await expect(page.getByTestId('sound-1')).toHaveAttribute('data-on', 'true');
  await expect.poll(() => valueOf(knob)).not.toBeCloseTo(dragged, 3);
  await drawn(page);
  const other = await valueOf(knob);
  await dragMark(page, mark, 30, 0);
  await expect.poll(() => valueOf(knob)).toBeLessThan(other - 0.03);
  await page.mouse.up();
  await page.getByTestId('sound-0').click();
  await expect.poll(() => valueOf(knob)).toBeCloseTo(dragged, 3);
});
