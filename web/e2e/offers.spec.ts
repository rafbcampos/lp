import type { Page } from '@playwright/test';
import {
  chooseLoop,
  editTrack,
  expect,
  inTurn,
  putChord,
  startBlank,
  startSong,
  stopAndWait,
  test,
} from './support.ts';

const PRESSES = [0, 1, 2, 3, 4, 5];
const OFFERS = '[data-testid="shelf"] [data-offer]';

async function openIdeas(page: Page, testid: string): Promise<void> {
  await page.getByTestId(testid).click();
  await expect(page.getByTestId('shelf')).toBeVisible();
  await expect(page.locator(OFFERS).first()).toBeVisible();
}

async function shownOffers(page: Page): Promise<string[]> {
  const shown: string[] = [];
  await inTurn(await page.locator(OFFERS).all(), async (card) => {
    await card.hover();
    const words = (await page.getByTestId('rail-words').textContent()) ?? '';
    shown.push(`${words}|${(await card.textContent()) ?? ''}`);
  });
  return shown;
}

async function reasons(page: Page): Promise<string[]> {
  const said: string[] = [];
  await inTurn(await page.locator(OFFERS).all(), async (card) => {
    await card.hover();
    await expect(page.getByTestId('rail-words')).not.toHaveText('');
    said.push((await page.getByTestId('rail-words').textContent()) ?? '');
  });
  return said;
}

async function more(page: Page): Promise<void> {
  const before = await page.locator(OFFERS).first().getAttribute('data-offer');
  await page.getByTestId('more-offers').click();
  await expect(page.locator(OFFERS).first()).not.toHaveAttribute('data-offer', before ?? '');
}

async function take(page: Page, testid: string): Promise<void> {
  const card = page.getByTestId('shelf').getByTestId(testid);
  const offer = await card.getAttribute('data-offer');
  if (offer === null) throw new Error(`${testid} is not an offer`);
  await card.click();
  await expect(card).toHaveAttribute('data-state', 'trying');
  await card.click();
  await expect(page.locator(`[data-testid="shelf"] [data-offer="${offer}"]`)).toHaveCount(0);
  await expect(page.getByTestId('undo')).toBeEnabled();
}

test('from a blank song a progression is offered, heard, taken and undone', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('overview').click();
  await openIdeas(page, 'open-chords');
  const card = page.getByTestId('offer-0');
  await expect(card.getByTestId('spice')).toBeVisible();
  await card.click();
  await expect(card).toHaveAttribute('data-state', 'trying');
  await expect(page.getByTestId('rail-words')).not.toHaveText('');
  await expect(page.getByTestId('ghost-chord').first()).toBeVisible();
  await expect(page.locator('.chord:not(.opening):not(.ghost)')).toHaveCount(0);
  await card.click();
  await expect(page.getByTestId('undo')).toBeEnabled();
  await page.getByTestId('shelf-close').click();
  await expect(page.locator('.chord:not(.opening):not(.ghost)').first()).toBeVisible();
  await page.getByTestId('undo').click();
  await expect(page.locator('.chord:not(.opening):not(.ghost)')).toHaveCount(0);
});

test('offers after two chords name those chords in their reasons', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('pattern').click();
  await page.getByTestId('bars-2').click();
  await page.getByTestId('meter-4-4').click();
  await page.getByTestId('overview').click();
  const tiles = page.locator('.chord:not(.opening):not(.ghost) .chord-name');
  await putChord(page);
  const first = await tiles.allTextContents();
  await page.getByTestId('grid-page-2').click();
  await putChord(page);
  const written = [...first, ...(await tiles.allTextContents())];
  expect(written.length).toBe(2);
  await openIdeas(page, 'open-chords');
  for (const reason of await reasons(page)) {
    expect(written.some((name) => reason.includes(name)), `${reason} / ${written.join(' ')}`).toBe(true);
  }
});

test('more draws again and never shows the same offer twice', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('overview').click();
  await openIdeas(page, 'open-chords');
  const seen = new Set<string>();
  await inTurn(PRESSES.slice(0, 6), async () => {
    for (const offer of await shownOffers(page)) {
      expect(seen.has(offer), offer).toBe(false);
      seen.add(offer);
    }
    await more(page);
  });
});

test('a bass line and a melody are taken against the chords', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await putChord(page);
  await page.getByTestId('track-1').click();
  await editTrack(page);
  const notes = page.locator('[data-testid^="note-"]');
  await openIdeas(page, 'line-ideas');
  await expect(notes).toHaveCount(0);
  await take(page, 'offer-0');
  await page.getByTestId('shelf-close').click();
  await expect(notes.first()).toBeVisible();
  await page.getByTestId('overview').click();
  await page.getByTestId('add-bass').click();
  await page.getByTestId('track-2').click();
  await editTrack(page);
  await expect(notes).toHaveCount(0);
  await openIdeas(page, 'line-ideas');
  await expect(page.getByTestId('offers-shelf-bass')).toBeVisible();
  await take(page, 'offer-0');
  await page.getByTestId('shelf-close').click();
  await expect(notes.first()).toBeVisible();
});

test('a fill is taken from the breaks and fills beside the loop menu', async ({ page }) => {
  await startBlank(page);
  await chooseLoop(page, 'house/bare-bones');
  await stopAndWait(page);
  const undoable = await page.getByTestId('undo').isEnabled();
  expect(undoable).toBe(true);
  await openIdeas(page, 'drum-ideas');
  await take(page, 'offer-0');
  await page.getByTestId('shelf-close').click();
  await page.getByTestId('undo').click();
  await page.getByTestId('undo').click();
  await expect(page.getByTestId('undo')).toBeDisabled();
});

test('a scale or key is offered in the key menu', async ({ page }) => {
  await startBlank(page);
  await page.getByTestId('key').click();
  const offers = page.locator('.key-offers [data-offer]');
  await expect(offers.first()).toBeVisible();
  const before = await page.getByTestId('key').getAttribute('aria-label');
  await offers.first().click();
  await offers.first().click();
  await expect(page.getByTestId('key')).not.toHaveAttribute('aria-label', before ?? '');
});

test('twenty sessions from the same blank song never repeat a run of offers, each saying why', async ({
  freshContext,
}) => {
  test.slow();
  const runs = new Set<string>();
  const sessions = Array.from({ length: 20 }, (_, session) => session);
  await inTurn(sessions, async () => {
    const context = await freshContext();
    const page = await context.newPage();
    await startBlank(page);
    await page.getByTestId('overview').click();
    await openIdeas(page, 'open-chords');
    const run: string[] = [];
    await inTurn(PRESSES.slice(0, 3), async () => {
      run.push(...(await shownOffers(page)));
      for (const reason of await reasons(page)) expect(reason, reason).toContain('C');
      await more(page);
    });
    runs.add(run.join('\n'));
    await context.close();
  });
  expect(runs.size).toBe(20);
});
