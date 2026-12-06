import type { Locator, Page } from '@playwright/test';
import { centre, editTrack, expect, inTurn, longPress, putChord, startBlank, test } from './support.ts';
import { colourAt, contrast } from './pixels.ts';

const THEMES = ['light', 'dark'] as const;

async function inTheme(page: Page, theme: (typeof THEMES)[number]): Promise<void> {
  await page.emulateMedia({ colorScheme: 'light' });
  const html = page.locator('html');
  const dark = (await html.getAttribute('data-theme')) === 'dark';
  if (dark !== (theme === 'dark')) await page.getByTestId('theme').click();
  if (theme === 'dark') await expect(html).toHaveAttribute('data-theme', 'dark');
  else await expect(html).not.toHaveAttribute('data-theme', 'dark');
}

function tileOf(cell: Locator): Locator {
  return cell.locator('.step-tile');
}

async function openPitchEditor(page: Page): Promise<void> {
  await startBlank(page);
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await expect(page.locator('[data-testid^="track-"][data-on="true"]')).toBeVisible();
  await editTrack(page);
}

test('a note end dragged snaps to whole steps, goes by quarters with Shift, and undoes as one', async ({
  page,
}) => {
  await openPitchEditor(page);
  const cell = page.getByTestId('pitch-67-4');
  await cell.click();
  const note = page.getByTestId('note-67-4');
  await expect(note).toHaveAttribute('data-length', '1.00');

  const width = (await cell.boundingBox())?.width ?? 0;
  const handle = await centre(page.getByTestId('length-67-4'));
  await page.mouse.move(handle.x, handle.y);
  await page.mouse.down();
  await page.mouse.move(handle.x + width * 0.7, handle.y, { steps: 4 });
  await page.mouse.move(handle.x + width * 1.4, handle.y, { steps: 4 });
  await expect(note).toHaveAttribute('data-length', '2.00');
  await page.keyboard.down('Shift');
  await page.mouse.move(handle.x + width * 1.3, handle.y, { steps: 4 });
  await page.mouse.up();
  await page.keyboard.up('Shift');
  await expect(note).toHaveAttribute('data-length', '2.25');
  await expect(page.getByTestId('pitch-67-5')).toHaveAttribute('data-on', 'false');

  await page.getByTestId('undo').click();
  await expect(note).toHaveAttribute('data-length', '1.00');
});

test('a note is lengthened and shortened from the keyboard', async ({ page }) => {
  await openPitchEditor(page);
  const cell = page.getByTestId('pitch-67-4');
  await cell.click();
  const note = page.getByTestId('note-67-4');
  await expect(note).toHaveAttribute('data-length', '1.00');
  await cell.focus();
  await page.keyboard.press('BracketRight');
  await expect(note).toHaveAttribute('data-length', '2.00');
  await page.keyboard.press('Shift+BracketRight');
  await expect(note).toHaveAttribute('data-length', '2.25');
  await page.keyboard.press('BracketLeft');
  await expect(note).toHaveAttribute('data-length', '2.00');
  await expect(cell).toHaveAttribute('aria-label', /2 steps long/);
  await expect(cell).toHaveAttribute('data-on', 'true');
});

test('painting on empty cells still writes notes beside one that has a handle', async ({ page }) => {
  await openPitchEditor(page);
  await page.getByTestId('pitch-67-4').click();
  const from = await centre(page.getByTestId('pitch-65-4'));
  const to = await centre(page.getByTestId('pitch-65-6'));
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 6 });
  await page.mouse.up();
  await inTurn([4, 5, 6], (step) =>
    expect(page.getByTestId(`pitch-65-${step}`)).toHaveAttribute('data-on', 'true'),
  );
  await expect(page.getByTestId('note-67-4')).toHaveAttribute('data-length', '1.00');
});

test('a step that plays only in a fill is marked on the grid and in its name, in both themes', async ({
  page,
}) => {
  await startBlank(page);
  await editTrack(page);
  const plain = page.getByTestId('kit-0-0');
  const fill = page.getByTestId('kit-0-4');
  await plain.click();
  await fill.click();
  await expect(fill).toHaveAttribute('data-sometimes', 'false');
  await longPress(page, fill);
  await page.getByTestId('strip-condition').click();
  const whenFilling = page.getByTestId('condition-fill');
  const words = (await whenFilling.textContent()) ?? '';
  await whenFilling.click();
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');

  await expect(fill).toHaveAttribute('data-sometimes', 'true');
  await expect(plain).toHaveAttribute('data-sometimes', 'false');
  await expect(fill).toHaveAttribute('aria-label', new RegExp(`${words.trim()}$`));
  await inTurn(THEMES, async (theme) => {
    await inTheme(page, theme);
    await expect(tileOf(fill)).toHaveCSS('border-top-style', 'dashed');
    await expect(tileOf(plain)).toHaveCSS('border-top-style', 'solid');
    await expect(tileOf(fill)).not.toHaveCSS('background-image', 'none');
  });
});

const HINT_SELECTOR = '.pitch-row[data-tonic="false"][data-outside="false"] .step';

test('a chord tone is hinted by a light row band, not drawn like a written note, in both themes', async ({
  page,
}) => {
  await startBlank(page);
  await putChord(page);
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await expect(page.locator('[data-testid^="track-"][data-on="true"]')).toBeVisible();
  await editTrack(page);

  const hints = page.locator(`${HINT_SELECTOR}[data-tone="true"]`);
  const plain = page.locator(`${HINT_SELECTOR}[data-tone="false"]`).first();
  const hint = hints.first();
  const written = hints.nth(1);
  await written.click();
  await expect(written).toHaveAttribute('data-on', 'true');
  const note = written.locator('.note');

  await inTurn(THEMES, async (theme) => {
    await inTheme(page, theme);
    const tileOfHint = await tileOf(hint).evaluate((tile) => getComputedStyle(tile).backgroundColor);
    const tileOfPlain = await tileOf(plain).evaluate((tile) => getComputedStyle(tile).backgroundColor);
    expect(tileOfHint).toBe(tileOfPlain);
    const hinted = await colourAt(tileOf(hint), { x: 0.5, y: 0.3 });
    const noted = await colourAt(note, { x: 0.3, y: 0.5 });
    expect(contrast(hinted, noted)).toBeGreaterThan(1.6);
  });
});

interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

function overlaps(a: Box, b: Box): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

function inside(inner: Box, outer: Box): boolean {
  return (
    inner.x >= outer.x &&
    inner.y >= outer.y &&
    inner.x + inner.width <= outer.x + outer.width &&
    inner.y + inner.height <= outer.y + outer.height
  );
}

for (const size of [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
]) {
  test(`the play surface's two rows of keys stand apart and inside the dock at ${size.width}×${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await startBlank(page);
    await page.getByTestId('add-lead').click();
    await page.getByTestId('dock-play').click();
    const keys = page.locator('.play-keys .key');
    await expect(keys).toHaveCount(16);
    const surface = await page.locator('.play-keys').boundingBox();
    if (surface === null) throw new Error('the play surface is not on screen');
    const boxes = await keys.evaluateAll((elements) =>
      elements.map((element) => {
        const { x, y, width, height } = element.getBoundingClientRect();
        return { x, y, width, height };
      }),
    );
    for (const [index, box] of boxes.entries()) {
      expect(inside(box, surface), `key ${index} inside the surface`).toBe(true);
      expect(box.height).toBeGreaterThanOrEqual(44);
      for (const other of boxes.slice(index + 1)) expect(overlaps(box, other)).toBe(false);
    }
  });
}

test('an empty track opens its keys in its role\'s range, and a track with notes where its notes are', async ({
  page,
}) => {
  await startBlank(page);
  await page.getByTestId('add-bass').click();
  await page.getByTestId('dock-play').click();
  await expect(page.locator('.play-keys .key').first()).toHaveAttribute('data-testid', 'key-24');
  await page.getByTestId('overview').click();
  await page.getByTestId('add-lead').click();
  await expect(page.locator('.play-keys .key').first()).toHaveAttribute('data-testid', 'key-60');
  await editTrack(page);
  await page.getByTestId('pitch-67-4').click();
  await page.getByTestId('overview').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('track-2').click();
  await expect(page.locator('.play-keys .key').first()).toHaveAttribute('data-testid', 'key-60');
});

async function stageBox(page: Page): Promise<Box> {
  const box = await page.locator('[data-stage]').boundingBox();
  if (box === null) throw new Error('the stage is not on screen');
  return box;
}

interface Edges {
  readonly right: number;
  readonly top: number;
}

async function closeAndCover(cover: Locator, closeId: string): Promise<{ close: Edges; cover: Edges } | null> {
  return cover.evaluate((covered, id) => {
    const close = covered.querySelector(`[data-testid="${id}"]`);
    if (close === null) return null;
    const closeBox = close.getBoundingClientRect();
    const coverBox = covered.getBoundingClientRect();
    return {
      close: { right: closeBox.right, top: closeBox.top },
      cover: { right: coverBox.right, top: coverBox.top },
    };
  }, closeId);
}

async function expectCloseAtTopRight(page: Page, cover: Locator, closeId: string, opened: string): Promise<void> {
  await expect(cover.getByTestId(closeId), opened).toBeVisible();
  const stage = await stageBox(page);
  const measured = await closeAndCover(cover, closeId);
  if (measured === null) throw new Error(`${opened}: the close control is not on screen`);
  expect(Math.abs(measured.close.right - (stage.x + stage.width)), opened).toBeLessThan(3);
  expect(measured.close.top - measured.cover.top, opened).toBeLessThan(3);
}

const MENUS: readonly { readonly opener: string; readonly reach: (page: Page) => Promise<void> }[] = [
  { opener: 'drum-loops', reach: (page) => page.getByTestId('edit-track').click() },
  { opener: 'add-section', reach: async () => {} },
  { opener: 'pattern', reach: async () => {} },
  { opener: 'key', reach: async () => {} },
  { opener: 'presets', reach: async () => {} },
  {
    opener: 'engine',
    reach: async (page) => {
      await page.getByTestId('overview').click();
      await page.getByTestId('add-lead').click();
      await page.getByTestId('synth').click();
    },
  },
];

test('every menu has the same close control at the top right, keeps Escape and gives focus back', async ({
  page,
}) => {
  await startBlank(page);
  await inTurn(MENUS, async ({ opener, reach }) => {
    await reach(page);
    const face = page.getByTestId(opener);
    await face.click();
    const menu = page.locator('.menu:popover-open');
    await expect(menu, opener).toHaveCount(1);
    await expectCloseAtTopRight(page, menu, 'menu-close', opener);
    await menu.getByTestId('menu-close').click();
    await expect(page.locator('.menu:popover-open'), opener).toHaveCount(0);
    await expect(face, opener).toBeFocused();

    await face.click();
    await expect(page.locator('.menu:popover-open')).toHaveCount(1);
    await page.keyboard.press('Escape');
    await expect(page.locator('.menu:popover-open')).toHaveCount(0);
  });
});

test('every shelf has its close control at the top right of what it covers', async ({ page }) => {
  await startBlank(page);
  await inTurn(['open-chords', 'opening-0'], async (opener) => {
    await page.getByTestId(opener).click();
    const shelf = page.getByTestId('shelf');
    await expectCloseAtTopRight(page, shelf, 'shelf-close', opener);
    await shelf.getByTestId('shelf-close').click();
    await expect(shelf).toHaveCount(0);
  });
  await editTrack(page);
  await page.getByTestId('kit-0-0').click();
  await page.getByTestId('drum-ideas').click();
  const shelf = page.getByTestId('shelf');
  await expectCloseAtTopRight(page, shelf, 'shelf-close', 'drum-ideas');
});

test('a loop taken says so, closes its menu and hands focus back to the loop button', async ({
  page,
}) => {
  await startBlank(page);
  await editTrack(page);
  const face = page.getByTestId('drum-loops');
  await face.click();
  const card = page.getByTestId('loop-house/bare-bones');
  await card.click();
  await expect(card).toHaveAttribute('data-state', 'trying');
  await card.click();
  await expect(card).toHaveAttribute('data-taken', 'true');
  await expect(card.getByTestId('taken')).toBeVisible();
  await expect(page.locator('.menu:popover-open')).toHaveCount(0);
  await expect(face).toBeFocused();
  await expect(page.getByTestId('kit-0-0')).toHaveAttribute('data-on', 'true');
});

test('an offer taken from a shelf is named as taken in the shelf head', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('open-chords').click();
  const card = page.getByTestId('shelf').getByTestId('offer-0');
  const name = (await card.getAttribute('aria-label')) ?? '';
  await card.click();
  await expect(card).toHaveAttribute('data-state', 'trying');
  await card.click();
  await expect(page.getByTestId('taken-note')).toContainText(name);
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('open-chords').click();
  await expect(page.getByTestId('taken-note')).toHaveCount(0);
});

test('a new engine shows its own starting sound, and the preset menu marks the sound in use', async ({
  page,
}) => {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('synth').click();
  const presets = page.getByTestId('presets');
  await presets.click();
  await page.getByTestId('preset-va/plucky-bass').click();
  await expect(presets).toContainText('Plucky Bass');
  await presets.click();
  const plucky = page.getByTestId('preset-va/plucky-bass');
  await expect(plucky).toHaveAttribute('aria-current', 'true');
  await expect(plucky).toHaveAttribute('data-changed', 'false');
  await page.keyboard.press('Escape');
  await page.getByTestId('controls').locator('.knob').first().hover();
  await page.mouse.wheel(0, -200);
  await presets.click();
  await expect(plucky).toHaveAttribute('aria-current', 'true');
  await expect(plucky).toHaveAttribute('data-changed', 'true');
  await page.keyboard.press('Escape');

  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.fm').click();
  await expect(presets).toContainText('Init');
  await expect(presets).not.toContainText('Plucky');
  await presets.click();
  await expect(page.getByTestId('preset-fm/init')).toHaveAttribute('aria-current', 'true');
});

test('every loop, fill, chord idea and line idea shows a small picture of what it writes', async ({
  page,
}) => {
  await startBlank(page);
  await editTrack(page);
  await page.getByTestId('drum-loops').click();
  const loop = page.getByTestId('loop-house/four-and-open');
  await expect(loop.getByTestId('offer-picture')).toHaveAttribute('data-kind', 'grid');
  await expect(loop.locator('.grid-picture-hit')).toHaveCount(8 + 4 + 24 + 8 + 9 + 32);
  await page.locator('.menu:popover-open').getByTestId('menu-close').click();

  await page.getByTestId('kit-0-0').click();
  await page.getByTestId('kit-0-8').click();
  await page.getByTestId('drum-ideas').click();
  const fills = page.getByTestId('shelf').locator('[data-offer]');
  await expect(fills.first()).toBeVisible();
  await inTurn(await fills.all(), async (card) => {
    await expect(card.getByTestId('offer-picture')).toHaveAttribute('data-kind', 'grid');
    await expect(card.locator('.grid-picture-hit:not([data-mark="own"])').first()).toBeAttached();
  });
  await page.getByTestId('shelf-close').click();

  await page.getByTestId('overview').click();
  await page.getByTestId('open-chords').click();
  const chords = page.getByTestId('shelf').locator('[data-offer]');
  await expect(chords.first()).toBeVisible();
  await inTurn(await chords.all(), async (card) => {
    const named = ((await card.getAttribute('aria-label')) ?? '').split(/\s{2}/);
    await expect(card.locator('.chord-picture-box')).toHaveText(named);
  });
  await chords.first().click();
  await chords.first().click();
  await page.getByTestId('shelf-close').click();

  await page.getByTestId('add-lead').click();
  await editTrack(page);
  await page.getByTestId('line-ideas').click();
  const lines = page.getByTestId('shelf').locator('[data-offer]');
  await expect(lines.first()).toBeVisible();
  await inTurn(await lines.all(), (card) =>
    expect(card.getByTestId('offer-picture')).toHaveAttribute('data-kind', 'contour'),
  );
});

test('a loop says before it is taken that it replaces the beat written, and the rail says how to get it back', async ({
  page,
}) => {
  await startBlank(page);
  await editTrack(page);
  await page.getByTestId('drum-loops').click();
  const card = page.getByTestId('loop-house/bare-bones');
  const replaces = page.getByTestId('loop-replaces');
  await expect(replaces).toHaveCount(0);
  await page.locator('.menu:popover-open').getByTestId('menu-close').click();

  await inTurn([0, 4, 9], (step) => page.getByTestId(`kit-0-${step}`).click());
  await page.getByTestId('drum-loops').click();
  await expect(replaces).toHaveCount(1);
  await expect(replaces).toHaveText(/\b3\b/);
  await card.scrollIntoViewIfNeeded();
  await expect(replaces).toBeInViewport();
  await expect(page.locator('.loop-list .suggestion-note', { hasText: /\b3\b/ })).toHaveCount(0);
  await card.click();
  await card.click();
  await expect(page.locator('.menu:popover-open')).toHaveCount(0);
  await expect(page.getByTestId('rail-words')).toHaveText(/\b3\b.*Undo/);
  await expect(page.getByTestId('kit-0-9')).toHaveAttribute('data-on', 'false');
  await page.getByTestId('undo').click();
  await inTurn([0, 4, 9], (step) =>
    expect(page.getByTestId(`kit-0-${step}`)).toHaveAttribute('data-on', 'true'),
  );
});

test('the chord lane shows in the pitch editor of a blank song, and a trial draws a ghost on every bar it fills', async ({
  page,
}) => {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await editTrack(page);
  await expect(page.getByTestId('chord-lane')).toHaveAttribute('data-shown', 'true');
  await expect(page.getByTestId('open-chords')).toBeVisible();

  await page.getByTestId('overview').click();
  await page.getByTestId('pattern').click();
  await page.getByTestId('bars-4').click();
  await page.getByTestId('meter-4-4').click();
  await page.getByTestId('open-chords').click();
  const progression = page
    .getByTestId('shelf')
    .locator('[data-offer]')
    .filter({ has: page.locator('.chord-picture-box:nth-child(8)') })
    .first();
  await expect(async () => {
    if ((await progression.count()) === 0) await page.getByTestId('more-offers').click();
    await expect(progression).toBeVisible({ timeout: 500 });
  }).toPass();
  const named = await progression.locator('.chord-picture-box').allTextContents();
  await progression.click();
  await expect(progression).toHaveAttribute('data-state', 'trying');
  await expect(page.getByTestId('ghost-chord'), 'the board shows every bar the trial fills').toHaveText(named);
  await inTurn([...named.keys()], async (index) => {
    await page.getByTestId(`grid-page-${index + 1}`).click();
    await expect(progression, 'turning the page keeps the trial').toHaveAttribute('data-state', 'trying');
  });
});

test('the pattern cell says the pattern, its length and its meter', async ({ page }) => {
  await startBlank(page);
  await expect(page.getByTestId('pattern-words')).toHaveText('A · 1 bar · 4/4');
  await page.getByTestId('pattern').click();
  await expect(page.getByTestId('bars-4')).toHaveText('4 bars');
  await page.getByTestId('bars-4').click();
  await page.getByTestId('meter-3-4').click();
  await expect(page.getByTestId('pattern-words')).toHaveText('B · 4 bars · 3/4');
});

test('filling a socket puts its Amount in hand, with its help in the rail', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('mod-socket-2').click();
  await page.getByTestId('mod-add-2-lfo').click();
  await expect(page.getByTestId('mod-page')).toHaveAttribute('data-slot', '2');
  const amount = page.getByTestId('controls').getByRole('slider', { name: 'Amount' });
  await expect(amount).toBeFocused();
  const said = (await page.getByTestId('rail-words').textContent()) ?? '';
  expect(said).not.toBe('');
  await amount.hover();
  await expect(page.getByTestId('rail-words')).toHaveText(said);
});

const FIXED_DIAGNOSTICS = /\[(STRICT_READ_UNTRACKED|UNSTABLE_LIST_IDENTITY|EFFECT_RELAY_TEAR|EFFECT_WRITES_OWN_SOURCE)\]/;

test('knobs, faders, the key menu, the pitch editor and the strips raise none of the reactivity warnings fixed here', async ({
  page,
}) => {
  const warned: string[] = [];
  page.on('console', (message) => {
    if (FIXED_DIAGNOSTICS.test(message.text())) warned.push(message.text().split('\n')[0] ?? '');
  });
  await startBlank(page);
  await page.getByTestId('key').click();
  await page.getByTestId('tonic-d').click();
  await page.getByTestId('tonic-c').click();
  await page.keyboard.press('Escape');
  await page.getByTestId('add-lead').click();
  await editTrack(page);
  const cell = page.getByTestId('pitch-67-4');
  await cell.click();
  await longPress(page, cell);
  await page.keyboard.press('Escape');
  await page.getByTestId('synth').click();
  await page.getByTestId('controls').locator('.knob').first().hover();
  await page.mouse.wheel(0, -120);
  await page.getByTestId('mod-socket-2').click();
  await page.getByTestId('mod-add-2-lfo').click();
  await page.getByTestId('effects').click();
  await page.getByTestId('effects-screen').locator('[data-testid^="knob-"]').first().hover();
  await page.mouse.wheel(0, -120);
  await expect(page.getByTestId('effects-screen')).toBeVisible();
  expect(warned).toEqual([]);
});
