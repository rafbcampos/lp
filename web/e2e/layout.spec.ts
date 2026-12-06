import type { Page } from '@playwright/test';
import {
  editTrack,
  expect,
  inTurn,
  longPress,
  putChord,
  startBlank,
  startSong,
  stopAndWait,
  test,
} from './support.ts';

interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

interface Skeleton {
  readonly scroll: { readonly down: number; readonly across: number };
  readonly bar: Box;
  readonly stage: Box;
  readonly controls: Box | null;
  readonly picture: Box | null;
  readonly clipped: readonly string[];
  readonly covered: readonly string[];
}

interface Opening {
  readonly name: string;
  readonly open: (page: Page) => Promise<void>;
  readonly close: (page: Page) => Promise<void>;
}

interface Screen {
  readonly name: string;
  readonly reach: (page: Page) => Promise<void>;
  readonly openings: readonly Opening[];
}

const SIZES = [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
];
const STAGE_RATIO = 2;
const SUBTRACTIVE_AND_SHELL_PARAMS = 15 + 13;

function measure(page: Page): Promise<Skeleton> {
  return page.evaluate(() => {
    const [bar, stage, controls, picture] = [
      '.topbar',
      '[data-stage]',
      '[data-testid="controls"]',
      '.stage-picture > canvas',
    ].map((selector) => {
      const element = document.querySelector(selector);
      if (element === null) return null;
      const { x, y, width, height } = element.getBoundingClientRect();
      return { x, y, width, height };
    });
    if (bar === null || bar === undefined || stage === null || stage === undefined) {
      throw new Error('the transport or the stage is not on screen');
    }
    const rows = [...document.querySelectorAll('.topbar, [data-testid="controls"]')];
    const shown = rows.flatMap((row) =>
      [...row.querySelectorAll('button, [role="slider"], input')]
        .filter((element) => {
          const { width, height } = element.getBoundingClientRect();
          return width > 0 && height > 0 && getComputedStyle(element).visibility !== 'hidden';
        })
        .filter((element) => element.closest('[popover]') === null)
        .map((element) => ({
          element,
          row,
          name:
            element.getAttribute('data-testid') ??
            element.getAttribute('aria-label') ??
            element.tagName,
        })),
    );
    const clipped = shown.flatMap(({ element, row, name }) => {
      const box = element.getBoundingClientRect();
      const frame = row.getBoundingClientRect();
      const inside =
        box.left >= frame.left - 0.5 &&
        box.right <= frame.right + 0.5 &&
        box.top >= frame.top - 0.5 &&
        box.bottom <= frame.bottom + 0.5 &&
        box.right <= window.innerWidth &&
        box.bottom <= window.innerHeight;
      return inside ? [] : [name];
    });
    const covered = shown.flatMap(({ element, name }) => {
      const box = element.getBoundingClientRect();
      const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
      return hit !== null && (element === hit || element.contains(hit)) ? [] : [name];
    });
    return {
      scroll: {
        down: document.documentElement.scrollHeight - window.innerHeight,
        across: document.documentElement.scrollWidth - window.innerWidth,
      },
      bar,
      stage,
      controls: controls ?? null,
      picture: picture ?? null,
      clipped,
      covered,
    };
  });
}

function expectSameBox(now: Box, before: Box, what: string): void {
  expect.soft(Math.abs(now.x - before.x), `${what} x`).toBeLessThan(1);
  expect.soft(Math.abs(now.y - before.y), `${what} y`).toBeLessThan(1);
  expect.soft(Math.abs(now.width - before.width), `${what} width`).toBeLessThan(1);
  expect.soft(Math.abs(now.height - before.height), `${what} height`).toBeLessThan(1);
}

function expectSound(now: Skeleton, viewport: { width: number; height: number }, what: string): void {
  expect.soft(now.scroll.down, `${what}: the document scrolls down`).toBeLessThanOrEqual(0);
  expect.soft(now.scroll.across, `${what}: the document scrolls across`).toBeLessThanOrEqual(0);
  for (const row of [now.bar, now.controls ?? now.bar]) {
    expect.soft(row.y + row.height, `${what}: a row leaves the screen`).toBeLessThanOrEqual(viewport.height);
    expect.soft(row.x + row.width, `${what}: a row leaves the screen`).toBeLessThanOrEqual(viewport.width);
  }
  expect.soft(now.clipped, `${what}: controls cut off`).toEqual([]);
  expect.soft(now.covered, `${what}: controls covered`).toEqual([]);
  if (now.picture !== null) {
    expect.soft(now.picture.width / now.picture.height, `${what}: the picture's shape`).toBeCloseTo(STAGE_RATIO, 1);
  }
}

const escape = async (page: Page): Promise<void> => {
  await page.keyboard.press('Escape');
};

const menu = (name: string, testid: string): Opening => ({
  name,
  open: async (page) => {
    await page.getByTestId(testid).click();
    await expect(page.locator('.menu:popover-open')).toBeVisible();
  },
  close: escape,
});

const typedEntry: Opening = {
  name: 'typed entry on a knob',
  open: async (page) => {
    const knob = page.getByTestId('controls').getByRole('slider').nth(2);
    await knob.focus();
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('controls').locator('.value-entry')).toBeVisible();
    await page.keyboard.type('12345.678');
  },
  close: async (page) => {
    await escape(page);
    await expect(page.locator('.value-entry')).toHaveCount(0);
  },
};

const offerShelf = (name: string, testid: string): Opening => ({
  name,
  open: async (page) => {
    await page.getByTestId(testid).click();
    await expect(page.getByTestId('shelf')).toBeVisible();
    await page.getByTestId('offer-0').click();
    await expect(page.getByTestId('offer-0')).toHaveAttribute('data-state', 'trying');
  },
  close: async (page) => {
    await page.getByTestId('shelf-close').click();
    await expect(page.getByTestId('shelf')).toHaveCount(0);
  },
});

const SCREENS: readonly Screen[] = [
  {
    name: 'kit editor',
    reach: async (page) => {
      await page.getByTestId('track-0').click();
      await editTrack(page);
    },
    openings: [
      typedEntry,
      menu('pattern menu', 'pattern'),
      menu('key menu', 'key'),
      menu('loop menu', 'drum-loops'),
      offerShelf('breaks and fills on trial', 'drum-ideas'),
      menu('preset menu', 'presets'),
      menu('agent menu', 'agent'),
      {
        name: 'step strip and a chip drawer',
        open: async (page) => {
          await longPress(page, page.getByTestId('kit-0-4'));
          await page.getByTestId('strip-chance').click();
          await expect(page.getByTestId('strip-drawer')).toBeVisible();
        },
        close: async (page) => {
          await escape(page);
          await escape(page);
          await expect(page.getByTestId('step-strip')).toHaveCount(0);
        },
      },
      {
        name: 'expanded view',
        open: async (page) => {
          await longPress(page, page.getByTestId('kit-0-4'));
          await page.getByTestId('strip-expand').click();
        },
        close: async (page) => {
          await page.getByTestId('strip-expand').click();
          await escape(page);
        },
      },
      {
        name: 'pads',
        open: async (page) => {
          await page.getByTestId('dock-play').click();
        },
        close: async (page) => {
          await page.getByTestId('dock-sound').click();
        },
      },
    ],
  },
  {
    name: 'pitch editor',
    reach: async (page) => {
      await page.getByTestId('overview').click();
      await putChord(page);
      await page.getByTestId('track-1').click();
      await editTrack(page);
    },
    openings: [offerShelf('bass ideas on trial', 'line-ideas'), menu('key menu with scale offers', 'key')],
  },
  {
    name: 'overview',
    reach: async (page) => {
      await page.getByTestId('overview').click();
      await page.getByTestId('add-section').click();
      await page.getByTestId('add-section-0').click();
    },
    openings: [
      offerShelf('chord ideas on trial', 'open-chords'),
      {
        name: 'chord shelf',
        open: async (page) => {
          await page.locator('.chord.opening').first().click();
          await expect(page.getByTestId('shelf')).toBeVisible();
        },
        close: async (page) => {
          await page.getByTestId('shelf-close').click();
        },
      },
      {
        name: 'section shelf',
        open: async (page) => {
          await page.getByTestId('section-0').click();
          await expect(page.getByTestId('shelf')).toBeVisible();
        },
        close: async (page) => {
          await page.getByTestId('shelf-close').click();
        },
      },
      {
        name: 'help in the rail',
        open: async (page) => {
          await page.getByTestId('knob-1').hover();
          await expect(page.getByTestId('rail-words')).not.toHaveText('');
        },
        close: async (page) => {
          await page.locator('.ruler').hover();
        },
      },
    ],
  },
  {
    name: 'synth',
    reach: async (page) => {
      await page.getByTestId('track-1').click();
      await page.getByTestId('synth').click();
    },
    openings: [
      typedEntry,
      menu('engine picker', 'engine'),
      menu('preset picker', 'presets'),
      {
        name: 'a page of the filter in two parts',
        open: async (page) => {
          await page.getByTestId('page-filter').click();
          await page.getByTestId('page-part-2').click();
        },
        close: async (page) => {
          await page.getByTestId('page-main').click();
        },
      },
      {
        name: 'a modulation slot',
        open: async (page) => {
          await page.getByTestId('mod-open-0').click();
          await expect(page.getByTestId('mod-page')).toBeVisible();
        },
        close: async (page) => {
          await page.getByTestId('mod-open-0').click();
        },
      },
      menu('modulation target', 'mod-socket-2'),
    ],
  },
  {
    name: 'effects',
    reach: async (page) => {
      await page.getByTestId('effects').click();
    },
    openings: [menu('effect picker', 'socket-track-0')],
  },
  {
    name: 'effect page',
    reach: async (page) => {
      await page.getByTestId('effects').click();
      await page.getByTestId('socket-track-0').click();
      await page.getByTestId('add-lp.compressor').click();
      await page.getByTestId('open-track-0').click();
    },
    openings: [
      typedEntry,
      menu('effect preset', 'presets'),
      menu('effect menu', 'effect-menu'),
      {
        name: 'the detail page, second part',
        open: async (page) => {
          await page.getByTestId('page-detail').click();
          await page.getByTestId('page-part-2').click();
        },
        close: async (page) => {
          await page.getByTestId('page-main').click();
        },
      },
    ],
  },
];

for (const viewport of SIZES) {
  for (const screen of SCREENS) {
    test(`at ${viewport.width}x${viewport.height} the ${screen.name} keeps its stage, controls and transport whatever opens`, async ({
      page,
    }) => {
      await page.setViewportSize(viewport);
      await startSong(page);
      await stopAndWait(page);
      await screen.reach(page);
      await page.waitForTimeout(200);
      const before = await measure(page);
      expectSound(before, viewport, screen.name);
      await inTurn(screen.openings, async (opening) => {
        await opening.open(page);
        await page.waitForTimeout(150);
        const now = await measure(page);
        const what = `${screen.name} with ${opening.name}`;
        expectSound(now, viewport, what);
        expectSameBox(now.stage, before.stage, `${what}: stage`);
        if (now.controls !== null && before.controls !== null) {
          expectSameBox(now.controls, before.controls, `${what}: controls`);
        }
        expect.soft(now.controls === null, `${what}: the controls come and go`).toBe(before.controls === null);
        expectSameBox(now.bar, before.bar, `${what}: transport`);
        if (now.picture !== null && before.picture !== null) {
          expectSameBox(now.picture, before.picture, `${what}: picture`);
        }
        await opening.close(page);
      });
    });
  }
}

function cellsOutside(page: Page, bar: string): Promise<string[]> {
  return page.evaluate((selector) => {
    const row = document.querySelector(selector);
    if (row === null) throw new Error('the bar is not on screen');
    const frame = row.getBoundingClientRect();
    return [...row.querySelectorAll(':scope > :not([popover])')].flatMap((cell) => {
      const box = cell.getBoundingClientRect();
      const inside =
        box.width > 0 &&
        box.left >= frame.left - 0.5 &&
        box.right <= frame.right + 0.5 &&
        box.right <= window.innerWidth &&
        box.bottom <= window.innerHeight;
      return inside ? [] : [cell.getAttribute('data-testid') ?? cell.textContent ?? cell.tagName];
    });
  }, bar);
}

for (const viewport of SIZES) {
  test(`at ${viewport.width}x${viewport.height} the agent cell sits in the top bar and the home bar beside every other cell`, async ({
    page,
  }) => {
    await page.setViewportSize(viewport);
    await startBlank(page);
    await expect(page.locator('.topbar').getByTestId('agent')).toBeVisible();
    expect(await cellsOutside(page, '.topbar > .bar')).toEqual([]);
    await page.getByTestId('home').click();
    await expect(page.getByTestId('home-screen').getByTestId('agent')).toBeVisible();
    expect(await cellsOutside(page, '.home > header > .bar')).toEqual([]);
  });
}

test('a menu opens over the stage and leaves the controls and transport uncovered', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await startSong(page);
  await page.getByTestId('pattern').click();
  const opened = page.locator('.menu:popover-open');
  await expect(opened).toBeVisible();
  const [panel, stage] = await Promise.all([
    opened.boundingBox(),
    page.locator('[data-stage]').boundingBox(),
  ]);
  if (panel === null || stage === null) throw new Error('the menu or the stage is not on screen');
  expectSameBox(panel, stage, 'menu');
});

for (const viewport of SIZES) {
  test(`at ${viewport.width}x${viewport.height} the loop menu covers exactly the stage and reaches its last loop inside it`, async ({
    page,
  }) => {
    await page.setViewportSize(viewport);
    await startSong(page);
    await page.getByTestId('track-0').click();
    await editTrack(page);
    await page.getByTestId('drum-loops').click();
    const opened = page.locator('.menu:popover-open');
    await expect(opened.locator('.loop-list')).toBeVisible();
    const [panel, stage] = await Promise.all([
      opened.boundingBox(),
      page.locator('[data-stage]').boundingBox(),
    ]);
    if (panel === null || stage === null) throw new Error('the loop menu or the stage is not on screen');
    expectSameBox(panel, stage, 'loop menu');
    const last = opened.locator('[data-chip]').last();
    await last.scrollIntoViewIfNeeded();
    const shown = await last.boundingBox();
    if (shown === null) throw new Error('the last loop is not on screen');
    expect(shown.y).toBeGreaterThanOrEqual(stage.y);
    expect(shown.y + shown.height).toBeLessThanOrEqual(stage.y + stage.height + 1);
  });
}

const MOST_TABS = 40;

async function tabTo(page: Page, testid: string, presses = 1): Promise<number> {
  if (presses > MOST_TABS) throw new Error(`${testid} is not reached by the keyboard`);
  await page.keyboard.press('Tab');
  const focused = await page.evaluate(() => document.activeElement?.getAttribute('data-testid') ?? null);
  return focused === testid ? presses : tabTo(page, testid, presses + 1);
}

for (const viewport of SIZES) {
  test(`at ${viewport.width}x${viewport.height} the preset menu covers exactly the stage, groups presets by what they are for and is reached by keyboard`, async ({
    page,
  }) => {
    await page.setViewportSize(viewport);
    await startSong(page);
    await stopAndWait(page);
    await page.getByTestId('track-1').click();
    await page.getByTestId('synth').click();
    const face = page.getByTestId('presets');
    await face.focus();
    await page.keyboard.press('Enter');
    const opened = page.locator('.menu:popover-open');
    await expect(opened.locator('.preset-list')).toBeVisible();
    const [panel, stage] = await Promise.all([
      opened.boundingBox(),
      page.locator('[data-stage]').boundingBox(),
    ]);
    if (panel === null || stage === null) throw new Error('the preset menu or the stage is not on screen');
    expectSameBox(panel, stage, 'preset menu');

    const groups = opened.getByRole('region');
    await expect(groups).toHaveCount(6);
    expect(await groups.evaluateAll((sections) => sections.map((section) => section.getAttribute('aria-label')))).toEqual(
      ['Bass', 'Keys', 'Pad', 'Lead', 'Pluck', 'Texture'],
    );
    await expect(opened.getByRole('region', { name: 'Pad' }).getByTestId('preset-va/warm-slow-pad')).toBeVisible();
    await expect(opened.getByRole('region', { name: 'Bass' }).getByTestId('preset-va/plucky-bass')).toBeVisible();

    expect(await tabTo(page, 'preset-va/deep-sub-bass')).toBe(1);
    await tabTo(page, 'preset-va/warm-slow-pad');
    const last = opened.locator('.menu-item').last();
    await last.scrollIntoViewIfNeeded();
    const shown = await last.boundingBox();
    if (shown === null) throw new Error('the last preset is not on screen');
    expect(shown.y + shown.height).toBeLessThanOrEqual(stage.y + stage.height + 1);
    await page.keyboard.press('Enter');
    await expect(opened).toHaveCount(0);
    await expect(face).toContainText('Warm Slow Pad');

    await page.getByTestId('preset-next').click();
    await expect(face).toContainText('Classic Sync Lead');
    await page.getByTestId('preset-previous').click();
    await expect(face).toContainText('Warm Slow Pad');
  });
}

test('every parameter of an engine and its shell is reached through pages of at most four', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1024, height: 768 });
  await startSong(page);
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  const controls = page.getByTestId('controls');
  const knobs = controls.locator('[role="slider"]');
  const seen = new Set<string>();
  const record = async (tab: number): Promise<void> => {
    const shown = await knobs.evaluateAll((list) =>
      list.map((knob) => knob.getAttribute('aria-label') ?? ''),
    );
    expect(shown.length).toBeGreaterThan(0);
    expect(shown.length).toBeLessThanOrEqual(4);
    for (const name of shown) seen.add(`${tab}/${name}`);
  };
  const tabs = controls.locator('.page-tabs [role="tab"]');
  const count = await tabs.count();
  await inTurn(
    Array.from({ length: count }, (_, tab) => tab),
    async (tab) => {
      await tabs.nth(tab).click();
      const parts = Math.max(1, await page.locator('.page-part').count());
      await inTurn(
        Array.from({ length: parts }, (_, part) => part),
        async (part) => {
          if (parts > 1) await page.getByTestId(`page-part-${part + 1}`).click();
          await record(tab);
        },
      );
    },
  );
  const names = new Set([...seen].map((key) => key.slice(key.indexOf('/') + 1)));
  expect(names.size).toBe(seen.size);
  expect(seen.size).toBe(SUBTRACTIVE_AND_SHELL_PARAMS);
  expect(await page.locator('canvas').count()).toBeLessThanOrEqual(4);
});
