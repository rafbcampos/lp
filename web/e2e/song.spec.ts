import type { Page } from '@playwright/test';
import {
  editTrack,
  expect,
  inTurn,
  openLoops,
  peak,
  putChord,
  startBlank,
  startSong,
  stopAndWait,
  takeChip,
  test,
  tryChip,
} from './support.ts';

function chords(page: Page) {
  return page.locator('.chord:not(.opening)');
}

function sections(page: Page) {
  return page.locator('[data-testid^="section-"].section');
}

test('drum loops of every genre are offered in the kit editor, tried in place and kept', async ({
  page,
}) => {
  await startBlank(page);
  await openLoops(page);
  const groups = page.locator('.loop-list section');
  await expect(groups).toHaveCount(21);
  await expect(groups.locator('.menu-title').first()).toHaveText('Acid');
  await expect(groups.locator('.menu-title').last()).toHaveText('UK garage');
  const loop = page.getByTestId('loop-hip-hop/head-nod');
  await expect(loop.locator('.suggestion-why')).not.toHaveText('');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');

  await tryChip(page, 'loop-hip-hop/head-nod');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
  await expect(page.getByTestId('undo')).toBeDisabled();
  await expect(page.locator('.step[data-on="true"]')).toHaveCount(0);

  await takeChip(page, 'loop-house/four-and-open');
  await page.keyboard.press('Escape');
  await expect(page.locator('.loop-list')).toBeHidden();
  await expect(page.getByTestId('kit-0-0')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('undo').click();
  await expect(page.getByTestId('kit-0-0')).toHaveAttribute('data-on', 'false');
});

test('the loop menu fills the stage with a grid of loops, and a genre narrows it by pointer and by keyboard', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await startBlank(page);
  await openLoops(page);
  const list = page.getByTestId('loop-list');
  const cards = list.locator('[data-chip]');
  await expect(cards).toHaveCount(76);
  const firstRow = await cards.evaluateAll((all) => {
    const top = all[0]?.getBoundingClientRect().top ?? 0;
    return all.filter((card) => Math.abs(card.getBoundingClientRect().top - top) < 2).length;
  });
  expect(firstRow).toBeGreaterThanOrEqual(2);
  const [listBox, stage] = await Promise.all([list.boundingBox(), page.locator('[data-stage]').boundingBox()]);
  if (listBox === null || stage === null) throw new Error('the loop list or the stage is not on screen');
  expect(stage.x + stage.width - (listBox.x + listBox.width)).toBeLessThan(4);

  const all = page.getByTestId('loop-genre-all');
  await expect(all).toHaveAttribute('aria-selected', 'true');
  await page.getByTestId('loop-genre-House').click();
  await expect(page.getByTestId('loop-genre-House')).toHaveAttribute('aria-selected', 'true');
  await expect(list.locator('section')).toHaveCount(1);
  await expect(cards).toHaveCount(8);
  await expect(page.getByTestId('loop-house/four-and-open')).toBeInViewport();

  await page.getByTestId('loop-genre-House').focus();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByTestId('loop-genre-Jungle')).toBeFocused();
  await expect(page.getByTestId('loop-genre-Jungle')).toHaveAttribute('aria-selected', 'true');
  await expect(list.locator('section .menu-title')).toHaveText('Jungle');
  await page.keyboard.press('Tab');
  const onScroller = await list.evaluate((scroller) => scroller === document.activeElement);
  if (onScroller) await page.keyboard.press('Tab');
  await expect(cards.first()).toBeFocused();

  await all.click();
  await expect(cards).toHaveCount(76);
  await page.keyboard.press('Escape');
  await page.getByTestId('drum-loops').click();
  await expect(all).toHaveAttribute('aria-selected', 'true');
});

test('a loop on trial ends when the menu closes', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await expect.poll(() => peak(page), { timeout: 20_000 }).toBeLessThan(0.001);
  await page.getByTestId('track-0').click();
  await openLoops(page);
  const chip = await tryChip(page, 'loop-house/jacking');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
  await page.keyboard.press('Escape');
  await expect(chip).toHaveAttribute('data-state', 'idle');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
});

test('the rail speaks for what is touched, says what the screen is for otherwise, and folds away', async ({
  page,
}) => {
  await startSong(page);
  const words = page.getByTestId('rail-words');
  const here = page.getByTestId('rail-here');
  await expect(words).toHaveText('');
  await expect(here).toBeVisible();
  const said = new Set<string>();
  const sayHere = async (): Promise<void> => {
    const line = ((await here.textContent()) ?? '').trim();
    expect(line).not.toBe('');
    said.add(line);
  };
  await sayHere();
  await page.getByTestId('knob-2').hover();
  await expect(words).not.toHaveText('');
  await expect(here).toHaveCount(0);
  await page.locator('.ruler').hover();
  await expect(words).toHaveText('');
  await expect(here).toBeVisible();

  await page.getByTestId('track-0').click();
  await editTrack(page);
  await sayHere();
  await page.getByTestId('overview').click();
  await page.getByTestId('track-1').click();
  await editTrack(page);
  await sayHere();
  await page.getByTestId('synth').click();
  await expect(page.locator('[data-screen="synth"]')).toBeVisible();
  await sayHere();
  await page.getByTestId('effects').click();
  await expect(page.getByTestId('effects-screen')).toBeVisible();
  await sayHere();
  expect(said.size).toBe(5);

  await page.getByTestId('rail-fold').click();
  await expect(words).toHaveCount(0);
  await expect(here).toHaveCount(0);
  await page.getByTestId('rail-fold').click();
  await expect(here).toBeVisible();
});

test('a chord is put, changed and removed without touching the notes', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('track-1').click();
  await editTrack(page);
  const mine = page.locator('.step[data-cell][data-on="false"]').first();
  const id = (await mine.getAttribute('data-testid')) ?? '';
  await page.getByTestId(id).click();
  await expect(page.getByTestId(id)).toHaveAttribute('data-on', 'true');
  await page.getByTestId('overview').click();
  await putChord(page);
  await editTrack(page);
  const chord = page.getByTestId('chord-0');
  const name = (await chord.locator('.chord-name').textContent()) ?? '';
  await chord.click();
  await page.getByTestId('board-chord-0').hover();
  await expect(page.getByTestId('rail-words')).not.toHaveText('');
  await page.getByTestId('shaper-back').click();
  await takeChip(page, 'palette-1');
  await expect(chord.locator('.chord-name')).not.toHaveText(name);
  await expect(page.getByTestId(id)).toHaveAttribute('data-on', 'true');

  await page.getByTestId('board-chord-0').click();
  await page.getByTestId('remove-chord').click();
  await expect(chord).toHaveCount(0);
  await expect(page.getByTestId(id)).toHaveAttribute('data-on', 'true');
  await page.getByTestId('undo').click();
  await expect(page.getByTestId('board-chord-0')).toBeVisible();
});

test('a note outside the chord is counted on the lane, and each note says what it does', async ({
  page,
}) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('track-1').click();
  await editTrack(page);
  await page.getByTestId('overview').click();
  await putChord(page);
  await editTrack(page);
  const chord = page.getByTestId('chord-0');
  await expect(chord).toHaveAttribute('data-out', '0');
  await expect(page.locator('.step[data-tone="true"]').first()).toBeVisible();
  const outside = page.locator('.step[data-cell][data-on="false"][data-tone="false"][data-testid$="-0"]');
  await page.getByTestId((await outside.first().getAttribute('data-testid')) ?? '').click();
  await expect(chord).not.toHaveAttribute('data-out', '0');
  await expect(chord.locator('.out-mark')).toBeVisible();

  const note = page.locator('.note[data-role]').first();
  await expect(note.locator('.role-mark')).toBeVisible();
  await page.mouse.move(0, 0);
  const box = await note.boundingBox();
  if (box === null) throw new Error('the note is not on screen');
  await page.mouse.move(box.x + 8, box.y + box.height / 2);
  await expect(page.getByTestId('rail-words')).not.toHaveText('');
});

test('sections are repeated, silenced, copied, removed and added', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  const first = page.getByTestId('section-0');
  await first.click();
  await expect(first).toHaveAttribute('data-selected', 'true');
  await page.getByTestId('repeats-up').click();
  await expect(first).toHaveAttribute('data-repeats', '2');
  await page.getByTestId('section-track-0').click();
  await expect(first).toHaveAttribute('data-muted', '0');
  await page.getByTestId('duplicate-section').click();
  await expect(sections(page)).toHaveCount(2);
  const second = page.getByTestId('section-1');
  await expect(second).toHaveAttribute('data-muted', '0');
  await expect(second).toHaveAttribute('data-selected', 'true');
  await page.getByTestId('section-track-0').click();
  await expect(second).toHaveAttribute('data-muted', '');
  await expect(first).toHaveAttribute('data-muted', '0');
  await page.getByTestId('play-from-here').click();
  await expect(second).toHaveAttribute('data-sounding', 'true');
  await expect(first).toHaveAttribute('data-sounding', 'false');
  await page.getByTestId('play').click();
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'true');
  await expect(second).toHaveAttribute('data-sounding', 'false');
  await page.getByTestId('remove-section').click();
  await expect(sections(page)).toHaveCount(1);
  await expect(page.getByTestId('shelf')).toHaveCount(0);
  await first.click();
  await expect(page.getByTestId('remove-section')).toBeDisabled();
  await page.getByTestId('add-section').click();
  await page.getByTestId('add-section-0').click();
  await expect(sections(page)).toHaveCount(2);
});

test('an open shelf takes the place of the grid in the stage and leaves the dock where it was', async ({
  page,
}) => {
  await inTurn(
    [
      { width: 1024, height: 768 },
      { width: 1440, height: 900 },
    ],
    async (size) => {
      await page.setViewportSize(size);
      await startSong(page);
      const dock = await page.getByTestId('controls').boundingBox();
      await page.getByTestId('section-0').click();
      const shelf = page.getByTestId('grid-stage').getByTestId('shelf');
      await expect(shelf).toBeVisible();
      await expect(page.locator('.grid-body')).toBeHidden();
      await expect(page.getByTestId('dock-sound')).toBeVisible();
      expect(await page.getByTestId('controls').boundingBox()).toEqual(dock);
    },
  );
});

test('leaving a pattern closes the shelf of its chord', async ({ page }) => {
  await startSong(page);
  await putChord(page);
  await stopAndWait(page);
  await page.getByTestId('pattern').click();
  await page.getByTestId('duplicate-pattern').click();
  await expect(page.getByTestId('pattern')).toContainText('B');
  await page.getByTestId('chord-0').click();
  await expect(page.getByTestId('remove-chord')).toBeVisible();
  await page.getByTestId('pattern').click();
  await page.getByTestId('pattern-0').click();
  await expect(page.getByTestId('pattern')).toContainText('A');
  await expect(page.getByTestId('shelf')).toHaveCount(0);
  await expect(chords(page).first()).toBeVisible();
});

test('a song without sections still opens, and its strip offers to add one', async ({ page }) => {
  await page.route(/core-worker/, async (route) => {
    const response = await route.fetch();
    const emptySong = `
      const send = self.postMessage.bind(self);
      self.postMessage = (message, transfer) => {
        if (message.kind === 'events') {
          message.events = message.events.map((json) => {
            const event = JSON.parse(json);
            return event.type === 'song' ? JSON.stringify({ ...event, rows: [] }) : json;
          });
        }
        send(message, transfer);
      };
    `;
    await route.fulfill({ response, body: emptySong + (await response.text()) });
  });
  await startBlank(page);
  await expect(page.getByTestId('song-strip')).toContainText('No sections yet');
  await expect(sections(page)).toHaveCount(0);
  await expect(page.getByTestId('play-song')).toBeDisabled();
  await expect(page.getByTestId('dock-sound')).toBeVisible();
  await page.getByTestId('add-section').click();
  await expect(page.getByTestId('add-section-0')).toBeVisible();
});
