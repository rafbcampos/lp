import type { Page } from '@playwright/test';

import { editTrack, expect, inTurn, startBlank, test } from './support.ts';
import { textFaults } from './text-boxes.ts';

interface Opened {
  readonly name: string;
  readonly open: (page: Page) => Promise<void>;
}

interface Screen {
  readonly name: string;
  readonly reach: (page: Page) => Promise<void>;
  readonly menus: readonly Opened[];
}

const RATE = 48_000;

function hitsWav(): Buffer {
  const frames = RATE * 2;
  const file = Buffer.alloc(44 + frames * 4);
  file.write('RIFF', 0, 'ascii');
  file.writeUInt32LE(36 + frames * 4, 4);
  file.write('WAVEfmt ', 8, 'ascii');
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(3, 20);
  file.writeUInt16LE(1, 22);
  file.writeUInt32LE(RATE, 24);
  file.writeUInt32LE(RATE * 4, 28);
  file.writeUInt16LE(4, 32);
  file.writeUInt16LE(32, 34);
  file.write('data', 36, 'ascii');
  file.writeUInt32LE(frames * 4, 40);
  for (let frame = 0; frame < frames; frame++) {
    file.writeFloatLE(0.5 * Math.sin(frame / 7) * Math.exp(-(frame % 12_000) / 3_000), 44 + frame * 4);
  }
  return file;
}

const byTestId =
  (testid: string) =>
  async (page: Page): Promise<void> => {
    await page.getByTestId(testid).click({ timeout: 10_000 });
  };

const SCREENS: readonly Screen[] = [
  {
    name: 'home',
    reach: async (page) => {
      await page.getByTestId('home').click();
      await expect(page.getByTestId('song-card-1')).toBeVisible();
    },
    menus: [{ name: 'song', open: byTestId('song-menu-1') }],
  },
  {
    name: 'sequencer',
    reach: async (page) => {
      await page.getByTestId('open-1').click();
      await expect(page.getByTestId('track-0')).toBeVisible();
    },
    menus: [
      { name: 'key', open: byTestId('key') },
      { name: 'pattern', open: byTestId('pattern') },
      { name: 'add a section', open: byTestId('add-section') },
    ],
  },
  {
    name: 'kit editor',
    reach: editTrack,
    menus: [
      { name: 'track', open: byTestId('track-menu') },
      { name: 'drum loops', open: byTestId('drum-loops') },
      { name: 'kit', open: byTestId('kit') },
    ],
  },
  {
    name: 'synth',
    reach: async (page) => {
      await page.getByTestId('overview').click();
      await page.getByTestId('add-lead').click();
      await page.getByTestId('track-1').click();
      await page.getByTestId('synth').click();
    },
    menus: [
      { name: 'engine', open: byTestId('engine') },
      { name: 'presets', open: byTestId('presets') },
      { name: 'modulation socket', open: byTestId('mod-socket-2') },
    ],
  },
  {
    name: 'sampler',
    reach: async (page) => {
      await page.getByTestId('engine').click();
      await page.getByTestId('engine-lp.sampler').click();
      await page.getByTestId('sample').click();
      const chooser = page.waitForEvent('filechooser');
      await page.getByTestId('sample-import').click();
      await (await chooser).setFiles({ name: 'hits.wav', mimeType: 'audio/wav', buffer: hitsWav() });
      await expect(page.getByTestId('sample-stage')).toBeVisible();
    },
    menus: [
      { name: 'sample', open: byTestId('sample') },
      { name: 'bank', open: byTestId('bank') },
      { name: 'kits', open: byTestId('kits') },
    ],
  },
  {
    name: 'effects',
    reach: async (page) => {
      await page.getByTestId('effects').click();
      await expect(page.getByTestId('effects-screen')).toBeVisible();
    },
    menus: [{ name: 'add an effect', open: byTestId('socket-track-0') }],
  },
];

async function menuFaults(page: Page, name: string): Promise<string[]> {
  const menu = page.locator('[popover]:popover-open');
  await expect(menu).toBeVisible();
  const faults: string[] = [];
  for (const fault of await textFaults(page, '[popover]:popover-open')) {
    faults.push(`${name}: ${fault.kind} "${fault.text}" / "${fault.other}"`);
  }
  const placed = await menu.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const close = element.querySelector('[data-testid="menu-close"]')?.getBoundingClientRect();
    const body = element.querySelector('.menu-body');
    const stage = document.querySelector('[data-stage]')?.getBoundingClientRect();
    const scrolls = body !== null && body.scrollHeight > body.clientHeight + 1;
    return {
      onScreen: box.bottom <= window.innerHeight + 1 && box.right <= window.innerWidth + 1,
      coversStage:
        stage === undefined ||
        [box.top - stage.top, stage.bottom - box.bottom, box.left - stage.left, stage.right - box.right].every(
          (room) => room >= -1,
        ),
      closeInView:
        close !== undefined &&
        [close.top - box.top, box.bottom - close.bottom, close.left - box.left, box.right - close.right].every(
          (room) => room >= -1,
        ),
      scrolls,
      scrollbarShown:
        body !== null &&
        Array.from(document.styleSheets)
          .flatMap((sheet) => Array.from(sheet.cssRules))
          .filter((rule) => rule instanceof CSSStyleRule && body.matches(rule.selectorText))
          .every((rule) => !(rule instanceof CSSStyleRule) || rule.style.getPropertyValue('scrollbar-width') !== 'none'),
    };
  });
  if (!placed.onScreen) faults.push(`${name}: the menu runs off the window`);
  if (!placed.coversStage) faults.push(`${name}: the menu leaves the stage`);
  if (!placed.closeInView) faults.push(`${name}: the close control is out of view`);
  if (placed.scrolls) {
    if (!placed.scrollbarShown) faults.push(`${name}: the list scrolls with no scrollbar`);
    const last = menu.locator('.menu-body button:not([disabled])').last();
    await last.focus();
    await expect(last, `${name}: the last choice is reached by the keyboard`).toBeInViewport();
    const closed = await menu.evaluate((element) => {
      const close = element.querySelector('[data-testid="menu-close"]')?.getBoundingClientRect();
      const box = element.getBoundingClientRect();
      return close !== undefined && close.top >= box.top - 1 && close.bottom <= box.bottom + 1;
    });
    if (!closed) faults.push(`${name}: the close control scrolls away with the list`);
  }
  return faults;
}

for (const width of [1024, 1440]) {
  test(`at ${width} by 700 every menu covers the stage, keeps its close control in view, and scrolls what does not fit without cutting a word`, async ({
    page,
  }) => {
    test.setTimeout(240_000);
    await page.setViewportSize({ width, height: 700 });
    await startBlank(page);
    const faults: string[] = [];
    await inTurn(SCREENS, async (screen) => {
      await screen.reach(page);
      await inTurn(screen.menus, async (menu) => {
        await menu.open(page);
        faults.push(...(await menuFaults(page, `${screen.name} ${menu.name}`)));
        await page.keyboard.press('Escape');
        await expect(page.locator('[popover]:popover-open')).toHaveCount(0);
      });
    });
    expect(faults).toEqual([]);
  });
}
