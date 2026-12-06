import type { Page } from '@playwright/test';

import type { Action, Event as CoreEvent, InstrumentView, TrackMix } from '../src/generated/protocol.ts';
import { Bridge } from './agent-bridge.ts';
import { editTrack, expect, startBlank, startKit, test } from './support.ts';

const STEPS = [0, 3, 6, 10];
const TURNED = 0.25;
const AGENT_TEMPO_CBPM = 9_850;

function kinds(events: readonly CoreEvent[]): string[] {
  return events.map((event) => event.type);
}

function songs(events: readonly CoreEvent[]): number[] {
  return events.flatMap((event) =>
    event.type === 'song_list' ? event.songs.map((song) => song.song) : [],
  );
}

function kit(events: readonly CoreEvent[]): TrackMix {
  const found = events.find(
    (event): event is Extract<CoreEvent, { type: 'track_mix' }> =>
      event.type === 'track_mix' && event.track === 0,
  );
  if (found === undefined) throw new Error('the state holds no kit track');
  return found;
}

function kickOf(events: readonly CoreEvent[]): number {
  const kind = kit(events).kind;
  const row = kind.type === 'kit' ? kind.rows[0] : undefined;
  if (row === undefined) throw new Error('the kit track has no first row');
  return row.instrument;
}

function instrument(events: readonly CoreEvent[], id: number): InstrumentView | undefined {
  return events.find(
    (event): event is Extract<CoreEvent, { type: 'instrument' }> =>
      event.type === 'instrument' && event.instrument === id,
  );
}

function sourceValue(events: readonly CoreEvent[], id: number): number | undefined {
  return instrument(events, id)?.source.find((value) => value.param === 0)?.value;
}

function tempo(events: readonly CoreEvent[]): number | undefined {
  return events.find((event) => event.type === 'project_meta')?.tempo_cbpm;
}

async function expectSteps(page: Page, on: 'true' | 'false'): Promise<void> {
  await Promise.all(
    STEPS.map((step) => expect(page.getByTestId(`kit-0-${step}`)).toHaveAttribute('data-on', on)),
  );
}

async function songState(bridge: Bridge): Promise<readonly CoreEvent[]> {
  return (await bridge.readState(['project_meta', 'track_mix', 'instrument'])).events;
}

test('an agent edits beside the person, is undone in one step, points, and asks first', async ({
  page,
  baseURL,
}) => {
  await startKit(page);
  await editTrack(page);
  await expectSteps(page, 'false');
  const bridge = await Bridge.start(baseURL ?? '');
  try {
    expect(await bridge.text('status', {})).toContain('"paired":false');
    await bridge.pair(page);
    expect(await bridge.text('status', {})).toContain('"open_song":{"song":1');

    const state = await bridge.readState(['project_meta', 'track_mix', 'instrument', 'song_list']);
    expect(new Set(kinds(state.events))).toEqual(
      new Set(['project_meta', 'track_mix', 'instrument', 'song_list']),
    );
    expect(songs(state.events)).toEqual([1]);
    const kick = kickOf(state.events);
    const before = {
      tempo: tempo(state.events),
      sound: sourceValue(state.events, kick),
      inserts: kit(state.events).inserts.length,
    };
    expect(before.tempo).not.toBe(AGENT_TEMPO_CBPM);
    expect(before.sound).not.toBe(TURNED);

    const idea: Action[] = [
      ...STEPS.map((step): Action => ({ type: 'put_step', track: 0, row: 0, step })),
      {
        type: 'set_param',
        address: { type: 'instrument_source', instrument: kick, param: 0 },
        value: TURNED,
      },
      { type: 'set_tempo', cbpm: AGENT_TEMPO_CBPM },
      { type: 'add_insert', chain: { type: 'track', track: 0 }, module: 'lp.delay' },
    ];
    const turn = await bridge.act(idea);
    expect(kinds(turn.events)).not.toContain('rejected');
    expect(kinds(turn.events)).toEqual(
      expect.arrayContaining(['clip', 'instrument', 'project_meta', 'track_mix']),
    );
    await expectSteps(page, 'true');
    await expect(page.getByTestId('tempo')).toHaveAttribute('aria-valuenow', '98.50');
    const after = await songState(bridge);
    expect([tempo(after), sourceValue(after, kick), kit(after).inserts.length]).toEqual([
      AGENT_TEMPO_CBPM,
      TURNED,
      before.inserts + 1,
    ]);

    await page.getByTestId('undo').click();
    await expectSteps(page, 'false');
    const undone = await songState(bridge);
    expect({
      tempo: tempo(undone),
      sound: sourceValue(undone, kick),
      inserts: kit(undone).inserts.length,
    }).toEqual(before);
    await expect(page.getByTestId('undo')).toBeDisabled();
    await page.getByTestId('redo').click();
    await expectSteps(page, 'true');

    const refused = await bridge.act([{ type: 'put_step', track: 9, row: 0, step: 0 }]);
    expect(refused.events).toMatchObject([
      { type: 'rejected', reason: { type: 'unknown_track' }, turn: refused.turn },
    ]);
    const hostOnly = await bridge.act([{ type: 'tap_tempo', at_ms: 1 }]);
    expect(hostOnly.events).toMatchObject([
      { type: 'rejected', reason: { type: 'agent_may_not' }, turn: hostOnly.turn },
    ]);

    await bridge.show({ type: 'synth', track: 0, row: 0, page: { type: 'main' } });
    await expect(page.getByTestId('synth-screen')).toBeVisible();
    await bridge.show({ type: 'effect', chain: { type: 'track', track: 0 }, slot: 0 });
    await expect(page.locator('[data-screen="effect"]')).toBeVisible();
    await expect(page.getByTestId('chain-tab-0')).toHaveAttribute('data-on', 'true');
    await bridge.show({ type: 'kit_editor', track: 0 });
    await expect(page.getByTestId('kit-0-0')).toBeVisible();

    await bridge.act([{ type: 'new_song' }]);
    const asked = await bridge.act([{ type: 'delete_song', song: 1 }]);
    expect(kinds(asked.events)).toEqual(['approval']);
    await expect(page.getByTestId('approval')).toBeVisible();
    await expect(page.getByTestId('approval-text')).not.toBeEmpty();
    expect(songs((await bridge.readState(['song_list'])).events)).toEqual([2, 1]);

    await page.getByTestId('approve').click();
    await expect(page.getByTestId('approval')).toHaveCount(0);
    const heard: string[] = [];
    await expect
      .poll(async () => {
        heard.push(await bridge.text('read_state', { kinds: ['song_list'] }));
        return heard.join('');
      })
      .toContain('"answer":"approved"');
    expect(songs((await bridge.readState(['song_list'])).events)).toEqual([2]);

    await page.getByTestId('agent').click();
    await page.getByTestId('agent-disconnect').click();
    await expect(page.getByTestId('agent-mark')).toHaveAttribute('data-state', 'off');
    await expect.poll(() => bridge.text('status', {})).toContain('"paired":false');
  } finally {
    await bridge.stop();
  }
});

function offersOf(events: readonly CoreEvent[]): Extract<CoreEvent, { type: 'offers' }> {
  const found = events.find(
    (event): event is Extract<CoreEvent, { type: 'offers' }> => event.type === 'offers',
  );
  if (found === undefined) throw new Error('the state holds no offers');
  return found;
}

test('an agent asks for offers, hears one and takes it like a person, and one undo takes it back', async ({
  page,
  baseURL,
}) => {
  await startKit(page);
  await page.getByTestId('overview').click();
  const bridge = await Bridge.start(baseURL ?? '');
  try {
    await bridge.pair(page);
    const asked = await bridge.act([{ type: 'more_offers', place: { type: 'chords' } }]);
    expect(kinds(asked.events)).not.toContain('rejected');
    const chords = offersOf((await bridge.readState(['offers'])).events).lanes.find(
      (lane) => lane.place.type === 'chords',
    );
    const offer = chords?.offers[0];
    if (offer === undefined) throw new Error('no chords are offered');
    expect(offer.reason).not.toBe('');
    const heard = await bridge.act([{ type: 'audition', action: offer.action }]);
    expect(kinds(heard.events)).toContain('transport');
    await expect(page.getByTestId('ghost-chord').first()).toBeVisible();
    const taken = await bridge.act([offer.action]);
    expect(kinds(taken.events)).toEqual(expect.arrayContaining(['harmony', 'offers']));
    await expect(page.locator('.chord:not(.opening):not(.ghost)').first()).toBeVisible();
    await page.getByTestId('undo').click();
    await expect(page.locator('.chord:not(.opening):not(.ghost)')).toHaveCount(0);
    await expect(page.getByTestId('undo')).toBeDisabled();
  } finally {
    await bridge.stop();
  }
});

test.describe(() => {
  test.use({
    provokedErrors: {
      allowed: [
        { provokedBy: 'a wrong pairing code, refused in Chromium', message: /WebSocket connection .* 403/ },
        {
          provokedBy: 'a wrong pairing code, refused in Firefox',
          message: /can’t establish a connection to the server at ws:\/\/127\.0\.0\.1/,
        },
      ],
    },
  });

  test('a request the person declines changes nothing, and a wrong code connects nothing', async ({
    page,
    baseURL,
  }) => {
    await startKit(page);
    const bridge = await Bridge.start(baseURL ?? '');
    try {
      const code = await bridge.code();
      await page.getByTestId('agent').click();
      await expect(page.getByTestId('agent-allows')).not.toBeEmpty();
      await page.getByTestId('agent-code').fill(`${code.slice(0, -8)}AAAAAAAA`);
      await page.getByTestId('agent-connect').click();
      await expect(page.getByTestId('agent-menu')).toHaveAttribute('data-state', 'failed');
      await page.getByTestId('agent-code').fill(code);
      await page.getByTestId('agent-connect').click();
      await expect(page.getByTestId('agent-mark')).toHaveAttribute('data-state', 'connected');
      await page.keyboard.press('Escape');

      const download = page.waitForEvent('download', { timeout: 1_500 }).then(
        () => 'a file left the app',
        () => 'nothing left the app',
      );
      const asked = await bridge.act([{ type: 'export_song', song: 1 }]);
      expect(kinds(asked.events)).toEqual(['approval']);
      await page.getByTestId('decline').click();
      await expect(page.getByTestId('approval')).toHaveCount(0);
      expect(await download).toBe('nothing left the app');
      expect(await bridge.text('status', {})).toContain('"answer":"declined"');
    } finally {
      await bridge.stop();
    }
  });
});

interface Box {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

interface PromptFit {
  readonly box: Box;
  readonly unreachable: readonly string[];
  readonly cutWords: readonly string[];
}

const SIZES = [
  { width: 1024, height: 768 },
  { width: 1440, height: 900 },
];

const SKELETON = ['.topbar', '[data-stage]', '[data-testid="controls"]', '[data-testid="rail"]'];

async function boxOf(page: Page, selector: string): Promise<Box> {
  const box = await page.locator(selector).boundingBox();
  if (box === null) throw new Error(`${selector} is not on screen`);
  return box;
}

function expectSameBox(now: Box, before: Box, what: string): void {
  expect.soft(Math.abs(now.x - before.x), `${what} x`).toBeLessThan(1);
  expect.soft(Math.abs(now.y - before.y), `${what} y`).toBeLessThan(1);
  expect.soft(Math.abs(now.width - before.width), `${what} width`).toBeLessThan(1);
  expect.soft(Math.abs(now.height - before.height), `${what} height`).toBeLessThan(1);
}

function promptFit(page: Page): Promise<PromptFit> {
  return page.evaluate(() => {
    const prompt = document.querySelector('[data-testid="approval"]');
    if (prompt === null) throw new Error('no prompt is showing');
    const { x, y, width, height } = prompt.getBoundingClientRect();
    const unreachable = ['decline', 'approve'].filter((answer) => {
      const button = prompt.querySelector(`[data-testid="${answer}"]`);
      if (button === null) return true;
      const box = button.getBoundingClientRect();
      const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
      return hit === null || !button.contains(hit);
    });
    const cutWords = [...prompt.querySelectorAll('p')]
      .filter((words) => {
        const range = document.createRange();
        range.selectNodeContents(words);
        const lines = new Set([...range.getClientRects()].map((line) => Math.round(line.top))).size;
        const shown = Math.floor(words.clientHeight / Number.parseFloat(getComputedStyle(words).lineHeight));
        return lines > shown || words.scrollWidth > words.clientWidth + 1;
      })
      .map((words) => words.id);
    return { box: { x, y, width, height }, unreachable, cutWords };
  });
}

function expectPromptFits(
  fit: PromptFit,
  viewport: { width: number; height: number },
  what: string,
): void {
  const leaves = `${what}: the prompt leaves the screen`;
  expect.soft(fit.box.x, leaves).toBeGreaterThanOrEqual(0);
  expect.soft(fit.box.y, leaves).toBeGreaterThanOrEqual(0);
  expect.soft(fit.box.x + fit.box.width, leaves).toBeLessThanOrEqual(viewport.width);
  expect.soft(fit.box.y + fit.box.height, leaves).toBeLessThanOrEqual(viewport.height);
  expect.soft(fit.unreachable, `${what}: answers covered`).toEqual([]);
  expect.soft(fit.cutWords, `${what}: words cut off`).toEqual([]);
}

for (const viewport of SIZES) {
  test(`at ${viewport.width}x${viewport.height} the approval prompt takes the rail's room and moves nothing`, async ({
    page,
    baseURL,
  }) => {
    await page.setViewportSize(viewport);
    await startKit(page);
    await editTrack(page);
    const bridge = await Bridge.start(baseURL ?? '');
    try {
      await bridge.pair(page);
      const before = await Promise.all(SKELETON.map((selector) => boxOf(page, selector)));

      await bridge.act([{ type: 'export_audio', song: 1 }]);
      await expect(page.getByTestId('rail').getByTestId('approval')).toBeVisible();
      await expect(page.getByTestId('approval-subject')).not.toBeEmpty();
      const during = await Promise.all(SKELETON.map((selector) => boxOf(page, selector)));
      SKELETON.forEach((selector, index) => {
        const [now, then] = [during[index], before[index]];
        if (now === undefined || then === undefined) throw new Error(`${selector} was not measured`);
        expectSameBox(now, then, `${selector} while the agent asks`);
      });
      expectPromptFits(await promptFit(page), viewport, 'on the kit editor');
      await page.getByTestId('decline').click();
      await expect(page.getByTestId('approval')).toHaveCount(0);

      await bridge.act([{ type: 'new_song' }]);
      await page.getByTestId('home').click();
      await expect(page.getByTestId('home-screen')).toBeVisible();
      const homeBar = await boxOf(page, '.home > header');
      await bridge.act([{ type: 'delete_song', song: 1 }]);
      await expect(page.getByTestId('approval')).toBeVisible();
      expectSameBox(await boxOf(page, '.home > header'), homeBar, 'the home bar while the agent asks');
      expectPromptFits(await promptFit(page), viewport, 'at home');
      await page.getByTestId('decline').click();
      await expect(page.getByTestId('approval')).toHaveCount(0);
    } finally {
      await bridge.stop();
    }
  });
}

function toneWav(): Buffer {
  const rate = 48_000;
  const data = rate * 4;
  const file = Buffer.alloc(44 + data);
  file.write('RIFF', 0, 'ascii');
  file.writeUInt32LE(36 + data, 4);
  file.write('WAVEfmt ', 8, 'ascii');
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(3, 20);
  file.writeUInt16LE(1, 22);
  file.writeUInt32LE(rate, 24);
  file.writeUInt32LE(rate * 4, 28);
  file.writeUInt16LE(4, 32);
  file.writeUInt16LE(32, 34);
  file.write('data', 36, 'ascii');
  file.writeUInt32LE(data, 40);
  for (let frame = 0; frame < rate; frame++) {
    file.writeFloatLE(0.5 * Math.sin((2 * Math.PI * 220 * frame) / rate), 44 + frame * 4);
  }
  return file;
}

test('an agent slices a sample the person imported, and the person takes it back with one undo', async ({
  page,
  baseURL,
}) => {
  await startBlank(page);
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-1').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.sampler').click();
  await page.getByTestId('sample').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('sample-import').click();
  await (await chooser).setFiles({ name: 'tone.wav', mimeType: 'audio/wav', buffer: toneWav() });
  await expect(page.getByTestId('sample')).toContainText('tone');
  const bridge = await Bridge.start(baseURL ?? '');
  try {
    await bridge.pair(page);
    const state = (await bridge.readState(['instrument'])).events;
    const sampler = state.find(
      (event): event is Extract<CoreEvent, { type: 'instrument' }> =>
        event.type === 'instrument' && event.module === 'lp.sampler' && event.sample !== null,
    );
    if (sampler === undefined) throw new Error('the agent sees no sampler playing the imported sample');
    const turn = await bridge.act([
      { type: 'slice_sample', instrument: sampler.instrument, by: { type: 'equal', parts: 4 } },
    ]);
    expect(kinds(turn.events)).not.toContain('rejected');
    await expect(page.getByTestId('sample-stage')).toHaveAttribute('data-slices', '0 12000 24000 36000');
    await page.getByTestId('undo').click();
    await expect(page.getByTestId('sample-stage')).toHaveAttribute('data-slices', '');
  } finally {
    await bridge.stop();
  }
});
