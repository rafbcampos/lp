import { centre, drag, editTrack, expect, peak, startSong, stopAndWait, test } from './support.ts';

test('a first visit opens a new song with a kit ready to fill', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByTestId('new-song')).toBeVisible();
  await expect(page.locator('[data-testid^="song-card-"]')).toHaveCount(0);
  await expect(page.getByTestId('engine-status')).toHaveAttribute('data-running', 'false');
  await page.getByTestId('new-song-card').click();
  await expect(page.getByTestId('engine-status')).toHaveAttribute('data-running', 'true');
  await expect(page.getByTestId('track-0')).toHaveAttribute('data-on', 'true');
  await expect(page.getByTestId('play')).toHaveAttribute('data-on', 'false');
  await editTrack(page);
  await expect(page.getByTestId('kit-row-0')).toBeVisible();
  await expect(page.locator('.step[data-on="true"]')).toHaveCount(0);
});

test('songs play from their card, are renamed, and are deleted', async ({ page }) => {
  await startSong(page);
  await page.getByTestId('home').click();
  const card = page.getByTestId('song-card-1');
  await card.click();
  await expect(card).toHaveAttribute('data-playing', 'true');
  await expect(page.getByTestId('home-screen')).toBeVisible();
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
  await card.click();
  await expect(card).toHaveAttribute('data-playing', 'false');

  await page.getByTestId('song-menu-1').click();
  await page.getByRole('button', { name: 'Rename' }).click();
  const name = page.getByTestId('rename-1');
  await name.fill('Late bus home');
  await name.press('Enter');
  await expect(page.getByText('Late bus home')).toBeVisible();

  await page.getByTestId('song-menu-1').click();
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  expect((await download).suggestedFilename()).toBe('Late bus home.lnp');

  await page.getByTestId('song-menu-1').click();
  await page.getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByRole('button', { name: 'Delete for good' })).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByTestId('song-menu-1').click();
  await expect(page.getByRole('button', { name: 'Delete for good' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Delete' }).click();
  await page.getByRole('button', { name: 'Delete for good' }).click();
  await expect(card).toHaveCount(0);
});

test('a song and the theme survive a reload', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const step = page.getByTestId('kit-1-2');
  await expect(step).toHaveAttribute('data-on', 'false');
  await step.click();
  await expect(step).toHaveAttribute('data-on', 'true');
  const tempo = page.getByTestId('tempo');
  const from = await centre(tempo);
  await drag(page, from, { x: from.x, y: from.y - 40 });
  await expect(tempo).toHaveAttribute('aria-valuenow', '130.00');
  await page.getByTestId('theme').click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.getByTestId('home').click();
  await expect(page.getByTestId('song-card-1')).toBeVisible();

  await expect(async () => {
    await page.reload();
    await page.getByTestId('open-1').click({ timeout: 2_000 });
    await expect(page.getByTestId('tempo')).toHaveAttribute('aria-valuenow', '130.00', {
      timeout: 1_000,
    });
  }).toPass();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await editTrack(page);
  await expect(page.getByTestId('kit-1-2')).toHaveAttribute('data-on', 'true');
});

test('a second tab says the app is open elsewhere and takes over when the first closes', async ({
  context,
}) => {
  const first = await context.newPage();
  await first.goto('/');
  await expect(first.getByTestId('new-song')).toBeVisible();
  const second = await context.newPage();
  await second.goto('/');
  await expect(second.getByTestId('unavailable')).toHaveAttribute('data-reason', 'other_tab');
  await first.close();
  await expect(second.getByTestId('new-song')).toBeVisible();
  await expect(second.getByTestId('unavailable')).toHaveCount(0);
});

test('an edit survives a reload straight after it', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  const steps = [2, 3, 6, 7, 10];
  await steps.reduce(async (before, step) => {
    await before;
    const cell = page.getByTestId(`kit-1-${step}`);
    await cell.click();
    await expect(cell).toHaveAttribute('data-on', 'true');
    await page.reload();
    await page.getByTestId('open-1').click();
    await editTrack(page);
    await expect(page.getByTestId(`kit-1-${step}`)).toHaveAttribute('data-on', 'true');
  }, Promise.resolve());
});

test.describe(() => {
  test.use({
    provokedErrors: { allowed: [{ provokedBy: 'refusing the core to the worker', message: /Failed to fetch|NetworkError when attempting to fetch resource/ }] },
  });

  test('a page whose core cannot load says so', async ({ page }) => {
    await page.route(/lp_web_core.*\.wasm/, (route) => route.abort());
    await page.goto('/');
    await expect(page.getByTestId('unavailable')).toHaveAttribute('data-reason', 'failed');
  });
});

test('a page whose worker script cannot load says so', async ({ page }) => {
  await page.route(/core-worker/, (route) => route.abort());
  await page.goto('/');
  await expect(page.getByTestId('unavailable')).toHaveAttribute('data-reason', 'failed');
});

test('an exported song comes back when it is imported', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await editTrack(page);
  await page.getByTestId('kit-1-2').click();
  await expect(page.getByTestId('kit-1-2')).toHaveAttribute('data-on', 'true');
  await page.getByTestId('home').click();
  await page.getByTestId('song-menu-1').click();
  const downloading = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  const path = await (await downloading).path();

  const choosing = page.waitForEvent('filechooser');
  await page.getByTestId('import-song').click();
  await (await choosing).setFiles(path);
  await page.getByTestId('open-2').click();
  await editTrack(page);
  await expect(page.getByTestId('kit-1-2')).toHaveAttribute('data-on', 'true');
});

test('a file that is not a song is refused in plain words', async ({ page }) => {
  await startSong(page);
  await page.getByTestId('home').click();
  const choosing = page.waitForEvent('filechooser');
  await page.getByTestId('import-song').click();
  await (await choosing).setFiles({
    name: 'shopping.lnp',
    mimeType: 'application/octet-stream',
    buffer: Buffer.from('milk, bread'),
  });
  await expect(page.getByText('This file cannot be read')).toBeVisible();
  await expect(page.getByTestId('song-card-2')).toHaveCount(0);
});

test('a playing card keeps still for people who ask for less motion', async ({ page }) => {
  await startSong(page);
  await stopAndWait(page);
  await page.getByTestId('home').click();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const card = page.getByTestId('song-card-1');
  const lines = card.locator('.contour-lines');
  const drawing = (): Promise<string> => lines.evaluate((group) => group.getAttribute('style') ?? '');
  const still = await drawing();
  await card.click();
  await expect(card).toHaveAttribute('data-playing', 'true');
  await expect.poll(() => peak(page)).toBeGreaterThan(0.05);
  const watched = await page.evaluate(
    ({ levelsWanted, shortestMs, longestMs }) =>
      new Promise<{ drawings: string[]; levels: number[] }>((done) => {
        const contour = document.querySelector('[data-testid="song-card-1"] .contour-lines');
        const meter = document.querySelector('[data-testid="peak"]');
        const drawings: string[] = [];
        const levels: number[] = [];
        const began = performance.now();
        const look = (): void => {
          drawings.push(contour?.getAttribute('style') ?? '');
          levels.push(Math.round(Number(meter?.getAttribute('data-peak')) * 50));
          const watchedMs = performance.now() - began;
          const enough = new Set(levels).size >= levelsWanted && watchedMs >= shortestMs;
          if (enough || watchedMs > longestMs) done({ drawings, levels });
          else requestAnimationFrame(look);
        };
        requestAnimationFrame(look);
      }),
    { levelsWanted: 4, shortestMs: 1_000, longestMs: 20_000 },
  );
  expect(new Set(watched.levels).size).toBeGreaterThanOrEqual(4);
  expect(new Set(watched.drawings)).toEqual(new Set([still]));
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await expect.poll(drawing).not.toBe(still);
});

test('songs that cannot be listed are not shown as none, and can be tried again', async ({
  page,
}) => {
  let storageWorks = false;
  let refusals = 0;
  await page.route('**/storage-state', (route) => {
    if (!storageWorks) refusals += 1;
    return route.fulfill({ status: storageWorks ? 200 : 503 });
  });
  await page.route(/core-worker/, async (route) => {
    const response = await route.fetch();
    const breakStorage = `
      const list = FileSystemDirectoryHandle.prototype.keys;
      FileSystemDirectoryHandle.prototype.keys = async function* () {
        const state = await fetch('/storage-state');
        if (!state.ok) throw new DOMException('refused', 'InvalidStateError');
        yield* list.call(this);
      };
    `;
    await route.fulfill({ response, body: breakStorage + (await response.text()) });
  });
  await page.goto('/');
  const panel = page.getByTestId('unavailable');
  await expect(panel).toHaveAttribute('data-reason', 'storage');
  await expect(page.getByTestId('new-song')).toHaveCount(0);
  const before = refusals;
  await page.getByTestId('try-again').click();
  await expect.poll(() => refusals).toBeGreaterThan(before);
  await expect(panel).toHaveAttribute('data-reason', 'storage');
  storageWorks = true;
  await expect(panel).toHaveCount(0);
  await expect(page.getByTestId('new-song')).toBeVisible();
});

test.describe(() => {
  test.use({
    provokedErrors: { allowed: [{ provokedBy: 'a worker that throws on a theme change', message: /crash/ }] },
  });

  test('an editor that crashes while a loop plays silences it', async ({ page }) => {
    await page.addInitScript(`
      window.contexts = [];
      const Context = window.AudioContext;
      window.AudioContext = class extends Context {
        constructor(options) {
          super(options);
          window.contexts.push(this);
        }
      };
    `);
    await page.route(/core-worker/, async (route) => {
      const response = await route.fetch();
      const crashOnTheme = `
        addEventListener('message', ({ data }) => {
          if (data.kind === 'action' && data.json.includes('set_theme')) throw new Error('crash');
        });
      `;
      await route.fulfill({ response, body: crashOnTheme + (await response.text()) });
    });
    await startSong(page);
    await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
    const states = (): Promise<string[]> =>
      page.evaluate<string[]>('window.contexts.map((context) => context.state)');
    expect(await states()).toEqual(['running']);
    await page.getByTestId('theme').click();
    await expect(page.getByTestId('unavailable')).toHaveAttribute('data-reason', 'failed');
    await expect.poll(states).toEqual(['closed']);
    await page.mouse.click(5, 5);
    await page.keyboard.press('Space');
    expect(await states()).toEqual(['closed']);
  });
});

test('a failed engine says so and the next tap starts it again', async ({ page }) => {
  await page.addInitScript(() => {
    const opened: AudioWorkletNode[] = [];
    window.addEventListener('fail-audio', () => {
      for (const node of opened) node.dispatchEvent(new Event('processorerror'));
    });
    window.AudioWorkletNode = class extends AudioWorkletNode {
      constructor(context: BaseAudioContext, name: string, options?: AudioWorkletNodeOptions) {
        super(context, name, options);
        opened.push(this);
      }
    };
  });
  await startSong(page);
  const status = page.getByTestId('engine-status');
  await expect(status).toHaveAttribute('data-running', 'true');
  await page.evaluate(() => window.dispatchEvent(new Event('fail-audio')));
  await expect(status).toHaveAttribute('data-running', 'false');
  await expect(page.getByText('Sound stopped')).toBeVisible();
  await page.getByTestId('track-1').click();
  await expect(status).toHaveAttribute('data-running', 'true');
  await expect.poll(() => peak(page)).toBeGreaterThan(0.01);
});
