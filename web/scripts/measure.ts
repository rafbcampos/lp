import { type ChildProcess, spawn } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { setTimeout as wait } from 'node:timers/promises';
import { type Browser, type Locator, type Page, chromium, firefox } from '@playwright/test';

const PORT = 4174;
const APP = `http://localhost:${PORT}/`;
const SLOWDOWN = 4;
const THROTTLE_PERIOD_US = 4_000;
const QUOTA_STEP_US = 50;
const LONG_FRAME_MS = 25;
const TRIALS = 15;

type BrowserName = 'chromium' | 'firefox';

interface Throttle {
  on(page: Page): Promise<void>;
}

interface Onset {
  readonly pointerSeconds: number;
  readonly soundSeconds: number;
}

interface PointerMark {
  readonly seconds: number;
  changedInHandler: boolean;
  toFrame: number;
}

interface LevelMark {
  readonly seconds: number;
  readonly level: number;
}

interface Probe {
  frames: number[];
  pointers: PointerMark[];
  levels: LevelMark[];
  context: AudioContext | null;
}

declare global {
  interface Window {
    probe: Probe;
  }
}

async function inTurn(count: number, work: (index: number) => Promise<void>, index = 0): Promise<void> {
  if (index >= count) return;
  await work(index);
  await inTurn(count, work, index + 1);
}

async function eventually(attempts: number, check: () => Promise<boolean>): Promise<boolean> {
  if (attempts === 0) return false;
  if (await check()) return true;
  await wait(100);
  return eventually(attempts - 1, check);
}

function percentile(values: readonly number[], fraction: number): number {
  const sorted = values.toSorted((a, b) => a - b);
  return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * fraction))] ?? Number.NaN;
}

function spread(values: readonly number[]): string {
  const show = (fraction: number): string => percentile(values, fraction).toFixed(1);
  return `p50 ${show(0.5)}  p95 ${show(0.95)}  max ${show(1)} ms (n ${values.length})`;
}

function say(line: string): void {
  process.stdout.write(`${line}\n`);
}

async function serve(): Promise<ChildProcess> {
  const server = spawn('pnpm', ['exec', 'vite', 'preview', '--port', String(PORT), '--strictPort'], {
    stdio: 'ignore',
    detached: true,
  });
  const started = await eventually(100, () =>
    fetch(APP).then(
      () => true,
      () => false,
    ),
  );
  if (!started) throw new Error('the preview server did not start');
  return server;
}

class DevToolsThrottle implements Throttle {
  async on(page: Page): Promise<void> {
    const session = await page.context().newCDPSession(page);
    await session.send('Emulation.setCPUThrottlingRate', { rate: SLOWDOWN });
  }
}

class CgroupThrottle implements Throttle {
  private readonly scope: string;
  private readonly group: string;

  constructor() {
    const line = readFileSync('/proc/self/cgroup', 'utf8').trim();
    this.scope = `/sys/fs/cgroup${line.slice(line.indexOf('::') + 2)}`;
    this.group = `${this.scope}/throttle-${Date.now()}`;
  }

  async on(page: Page): Promise<void> {
    const free = await spinMs(page);
    mkdirSync(this.group);
    writeFileSync(`${this.group}/cgroup.type`, 'threaded');
    writeFileSync(`${this.scope}/cgroup.subtree_control`, '+cpu');
    for (const process of readFileSync(`${this.scope}/cgroup.procs`, 'utf8').trim().split('\n')) {
      const command = readFileSync(`/proc/${process}/cmdline`, 'utf8');
      if (command.includes('-contentproc') && command.endsWith('tab\0')) {
        writeFileSync(`${this.group}/cgroup.threads`, process);
      }
    }
    await this.tighten(page, free, (THROTTLE_PERIOD_US / SLOWDOWN) * 1.4);
  }

  private async tighten(page: Page, free: number, quota: number): Promise<void> {
    writeFileSync(`${this.group}/cpu.max`, `${Math.round(quota)} ${THROTTLE_PERIOD_US}`);
    if ((await spinMs(page)) >= free * SLOWDOWN) return;
    await this.tighten(page, free, quota - QUOTA_STEP_US);
  }
}

function spinMs(page: Page): Promise<number> {
  return page.evaluate(() => {
    const start = performance.now();
    let x = 0;
    for (let i = 0; i < 100_000_000; i++) x = Math.imul(x, 31) + i;
    return x === 0.5 ? 0 : performance.now() - start;
  });
}

async function instrument(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const probe: Probe = { frames: [], pointers: [], levels: [], context: null };
    window.probe = probe;
    let previous = 0;
    const frame = (time: number): void => {
      if (previous !== 0) probe.frames.push(time - previous);
      previous = time;
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);

    const meter = `registerProcessor('meter', class extends AudioWorkletProcessor {
      process(inputs) {
        const input = inputs[0]?.[0];
        let sum = 0;
        if (input) for (const sample of input) sum += sample * sample;
        this.port.postMessage({ seconds: currentTime, level: Math.sqrt(sum / 128) });
        return true;
      }
    });`;
    const PlainNode = AudioWorkletNode;
    const tap = async (engine: AudioNode, context: AudioContext): Promise<void> => {
      probe.context = context;
      await context.audioWorklet.addModule(
        URL.createObjectURL(new Blob([meter], { type: 'text/javascript' })),
      );
      const node = new PlainNode(context, 'meter');
      node.port.addEventListener('message', (event: MessageEvent<LevelMark>) => {
        probe.levels.push(event.data);
      });
      node.port.start();
      engine.connect(node);
      node.connect(context.destination);
    };
    globalThis.AudioWorkletNode = class extends PlainNode {
      constructor(context: BaseAudioContext, name: string, options?: AudioWorkletNodeOptions) {
        super(context, name, options);
        if (context instanceof AudioContext) void tap(this, context);
      }
    };
    const types: ('pointermove' | 'pointerdown')[] = ['pointermove', 'pointerdown'];
    for (const type of types) {
      window.addEventListener(
        type,
        (event) => {
          const target = event.target instanceof Element ? event.target : null;
          const knob = target?.closest('[data-testid^="knob-"]') ?? null;
          const before = knob?.getAttribute('data-value');
          const started = performance.now();
          const mark = {
            seconds: probe.context?.currentTime ?? 0,
            changedInHandler: false,
            toFrame: 0,
          };
          window.addEventListener(
            type,
            () => {
              mark.changedInHandler = knob !== null && knob.getAttribute('data-value') !== before;
            },
            { once: true },
          );
          requestAnimationFrame(() => {
            mark.toFrame = performance.now() - started;
          });
          probe.pointers.push(mark);
        },
        { capture: true },
      );
    }
  });
}

async function centre(locator: Locator): Promise<{ x: number; y: number }> {
  const box = await locator.boundingBox();
  if (box === null) throw new Error('the element is not on screen');
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function startSong(page: Page): Promise<void> {
  await page.goto(APP);
  await page.getByTestId('new-song').click();
  await page.locator('[data-testid="engine-status"][data-running="true"]').waitFor();
  await page.getByTestId('add-lead').click();
  await page.getByTestId('add-lead').click();
  await page.getByTestId('track-0').click();
  await page.getByTestId('edit-track').click();
  await page.getByTestId('drum-loops').click();
  await takeChip(page, 'loop-house/four-and-open');
  await page.keyboard.press('Escape');
  await page.getByTestId('overview').click();
  await page.locator('[data-testid="play"][data-on="true"]').waitFor();
  await page.getByTestId('opening-0').click();
  await takeChip(page, 'palette-0');
  await page.locator('.chord:not(.opening)').first().waitFor();
  await page.getByTestId('shelf-close').click();
}

async function takeChip(page: Page, testid: string): Promise<void> {
  const chip = page.getByTestId(testid);
  await chip.click();
  await page.locator(`[data-testid="${testid}"][data-state="trying"]`).waitFor();
  await chip.click();
  await page.locator(`[data-testid="${testid}"]:not([data-state="trying"])`).waitFor();
}

async function makeSong(page: Page): Promise<void> {
  await page.getByTestId('section-0').click();
  await page.getByTestId('duplicate-section').click();
  await page.getByTestId('duplicate-section').click();
  await page.getByTestId('section-2').waitFor();
}

async function waggle(page: Page, at: { x: number; y: number }, seconds: number): Promise<void> {
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await inTurn(Math.round(seconds * 60), async (index) => {
    await page.mouse.move(at.x, at.y + Math.sin(index / 14) * 60);
    await wait(16);
  });
  await page.mouse.up();
}

interface Stroke {
  readonly from: { x: number; y: number };
  readonly to: { x: number; y: number };
}

function strokesAcross(page: Page, rows: number): Promise<Stroke[]> {
  return Promise.all(
    Array.from({ length: rows }, async (_, row) => ({
      from: await centre(page.getByTestId(`kit-${row}-1`)),
      to: await centre(page.getByTestId(`kit-${row}-14`)),
    })),
  );
}

async function paint(page: Page, strokes: readonly Stroke[]): Promise<void> {
  await inTurn(strokes.length, async (index) => {
    const stroke = strokes[index];
    if (stroke === undefined) return;
    await page.mouse.move(stroke.from.x, stroke.from.y);
    await page.mouse.down();
    await page.mouse.move(stroke.to.x, stroke.to.y, { steps: 40 });
    await page.mouse.up();
  });
}

async function frames(page: Page, label: string, work: () => Promise<void>): Promise<boolean> {
  await wait(500);
  await page.evaluate(() => {
    window.probe.frames = [];
  });
  await work();
  const times = await page.evaluate(() => window.probe.frames);
  const long = times.filter((time) => time > LONG_FRAME_MS).length;
  const fps = 1000 / (times.reduce((sum, time) => sum + time, 0) / times.length);
  say(`    ${label.padEnd(26)} ${fps.toFixed(1)} fps  ${spread(times)}  long ${long}`);
  return fps >= 59 && long === 0;
}

async function addEffect(page: Page, module: string): Promise<void> {
  await page.locator('[data-testid^="socket-track-"]').first().click();
  await page.getByTestId(`add-${module}`).click();
  await page.locator(`.slot[data-testid^="slot-track-"][data-module="${module}"]`).first().waitFor();
}

async function emptyChain(page: Page): Promise<void> {
  const first = page.getByTestId('open-track-0');
  if ((await first.count()) === 0) return;
  await first.focus();
  await page.keyboard.press('Delete');
  await wait(150);
  await emptyChain(page);
}

async function reorder(page: Page, from: string, to: string, times: number): Promise<void> {
  const start = await centre(page.getByTestId(from));
  const end = await centre(page.getByTestId(to));
  await inTurn(times, async (index) => {
    const [a, b] = index % 2 === 0 ? [start, end] : [end, start];
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await inTurn(40, async (step) => {
      await page.mouse.move(a.x + ((b.x - a.x) * step) / 39, a.y);
      await wait(16);
    });
    await page.mouse.up();
    await wait(200);
  });
}

async function effectsHold(page: Page): Promise<boolean[]> {
  const held: boolean[] = [];
  await page.getByTestId('effects').click();
  await page.getByTestId('effects-screen').waitFor();
  await emptyChain(page);
  await addEffect(page, 'lp.chorus');
  await addEffect(page, 'lp.filter');
  await addEffect(page, 'lp.distortion');
  held.push(await frames(page, 'effects playing', () => wait(4000)));
  const send = await centre(page.getByTestId('knob-2'));
  held.push(await frames(page, 'effects + send knob', () => waggle(page, send, 4)));
  held.push(
    await frames(page, 'effects + dragging', () =>
      reorder(page, 'open-track-0', 'open-track-2', 4),
    ),
  );
  const pages = await page
    .locator('[data-testid^="open-track-"], [data-testid^="open-bus-"], [data-testid^="open-master-"]')
    .evaluateAll((faces) => faces.map((face) => face.getAttribute('data-testid') ?? ''));
  await inTurn(pages.length, async (index) => {
    await page.getByTestId(pages[index] ?? '').click();
    await page.getByTestId('effect-screen').waitFor();
    const name = await page.locator('.chain-tab[data-on="true"]').textContent();
    held.push(await frames(page, `effect page: ${name}`, () => wait(2000)));
    const knob = await centre(page.locator('[data-testid="controls"] [data-testid^="knob-"]').nth(1));
    held.push(await frames(page, `effect page: ${name} + knob`, () => waggle(page, knob, 2)));
    await page.getByTestId('back').click();
    await page.getByTestId('effects-screen').waitFor();
  });
  return held;
}

async function slotsHold(page: Page): Promise<boolean[]> {
  const held: boolean[] = [];
  const slots = await page
    .locator('[data-testid^="mod-open-"]')
    .evaluateAll((faces) => faces.map((face) => face.getAttribute('data-testid') ?? ''));
  await inTurn(slots.length, async (index) => {
    await page.getByTestId(slots[index] ?? '').click();
    await page.getByTestId('mod-page').waitFor();
    const name = await page.getByTestId('mod-name').textContent();
    held.push(await frames(page, `slot: ${name}`, () => wait(2000)));
    const amount = await centre(page.locator('[data-testid="controls"] [data-testid^="knob-"]').last());
    held.push(await frames(page, `slot: ${name} + knob`, () => waggle(page, amount, 2)));
  });
  await page.getByTestId('page-main').click();
  await page.getByTestId('knob-6').waitFor();
  return held;
}

async function holdStep(page: Page, step: string): Promise<void> {
  const at = await centre(page.getByTestId(step));
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await wait(400);
  await page.mouse.up();
  await page.getByTestId('strip-chance').waitFor();
}

async function scroll(page: Page, table: Locator, seconds: number): Promise<void> {
  const at = await centre(table);
  await page.mouse.move(at.x, at.y);
  await inTurn(Math.round(seconds * 60), async (index) => {
    await page.mouse.wheel(0, Math.sin(index / 20) > 0 ? 24 : -24);
    await wait(16);
  });
}

async function stepsHold(page: Page): Promise<boolean[]> {
  const held: boolean[] = [];
  const steps = ['kit-0-0', 'kit-2-0', 'kit-0-15', 'kit-2-15', 'kit-0-0'];
  held.push(
    await frames(page, 'step strip, opening', () =>
      inTurn(steps.length, async (index) => {
        await holdStep(page, steps[index] ?? '');
        await page.keyboard.press('Escape');
        await wait(200);
      }),
    ),
  );
  const strokes = await strokesAcross(page, 4);
  held.push(
    await frames(page, 'step strip + painting', () =>
      inTurn(strokes.length, async (index) => {
        await holdStep(page, 'kit-0-0');
        await paint(page, strokes.slice(index, index + 1));
      }),
    ),
  );
  await holdStep(page, 'kit-0-0');
  await page.getByTestId('strip-chance').click();
  const chance = await centre(page.locator('.strip-drawer [data-testid^="knob-"]').first());
  held.push(await frames(page, 'step strip + chance knob', () => waggle(page, chance, 3)));
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.getByTestId('kit-row-2').click();
  held.push(
    await frames(page, 'expanded view, opening', async () => {
      await page.getByTestId('strip-expand').click();
      await page.getByTestId('strip-table').waitFor();
      await wait(1000);
    }),
  );
  held.push(
    await frames(page, 'expanded view + scrolling', () =>
      scroll(page, page.getByTestId('strip-table'), 4),
    ),
  );
  await page.getByTestId('strip-expand').click();
  await holdStep(page, 'kit-0-0');
  await page.getByTestId('effects').click();
  await page.getByTestId('step-marker').waitFor();
  const level = await centre(page.getByTestId('effects-screen').getByTestId('knob-0'));
  held.push(await frames(page, 'effects + locked knob', () => waggle(page, level, 4)));
  await page.locator('.effects [data-testid="knob-0"][data-locked="true"]').waitFor();
  await page.getByTestId('marker-done').click();
  await page.getByTestId('back').click();
  await page.getByTestId('kit-0-1').waitFor();
  return held;
}

async function offersHold(page: Page, opener: string, label: string): Promise<boolean> {
  await page.getByTestId(opener).click();
  await page.locator('[data-testid="shelf"] [data-testid="offer-0"]').click();
  await page.locator('[data-testid="offer-0"][data-state="trying"]').waitFor();
  const held = await frames(page, label, () => wait(4000));
  await page.getByTestId('shelf-close').click();
  return held;
}

async function gateA(page: Page): Promise<boolean> {
  const held: boolean[] = [];
  held.push(await frames(page, 'overview playing', () => wait(4000)));
  const overviewKnob = await centre(page.locator('[data-testid^="knob-"]').first());
  held.push(await frames(page, 'overview + knob', () => waggle(page, overviewKnob, 4)));
  await page.getByTestId('cell-0-0').click();
  await page.getByTestId('kit-0-1').waitFor();
  const strokes = await strokesAcross(page, 4);
  held.push(await frames(page, 'kit editor + painting', () => paint(page, strokes)));
  held.push(await offersHold(page, 'drum-ideas', 'breaks and fills + audition'));
  held.push(...(await stepsHold(page)));
  await page.getByTestId('overview').click();
  await page.getByTestId('track-2').click();
  await page.getByTestId('synth').click();
  const synthKnob = page.getByTestId('knob-6');
  await synthKnob.waitFor();
  held.push(await frames(page, 'synth page playing', () => wait(4000)));
  const synthAt = await centre(synthKnob);
  held.push(await frames(page, 'synth page + knob', () => waggle(page, synthAt, 4)));
  held.push(...(await slotsHold(page)));
  held.push(...(await effectsHold(page)));
  await page.getByTestId('back').click();
  await page.getByTestId('chord-0').click();
  await page.getByTestId('chord-board').waitFor();
  held.push(await frames(page, 'chord board', () => wait(4000)));
  await page.getByTestId('palette-1').click();
  held.push(await frames(page, 'chord board + pad heard', () => wait(4000)));
  await page.getByTestId('shelf-close').click();
  held.push(await offersHold(page, 'open-chords', 'chord ideas + audition'));
  await page.getByTestId('key').click();
  await page.locator('[data-testid="scale-offer-0"]').click();
  held.push(await frames(page, 'key menu + scale offer on trial', () => wait(4000)));
  await page.keyboard.press('Escape');
  await page.getByTestId('track-1').click();
  await page.getByTestId('edit-track').click();
  await page.locator('.step[data-tone="true"]').first().waitFor();
  held.push(await frames(page, 'pitch editor, highlights', () => wait(4000)));
  held.push(await offersHold(page, 'line-ideas', 'bass ideas + audition'));
  const free = page.locator('.step[data-cell][data-on="false"]');
  const from = await centre(free.nth(0));
  const to = await centre(free.nth(10));
  held.push(await frames(page, 'pitch editor + painting', () => paint(page, [{ from, to }])));
  await page.getByTestId('undo').click();
  await page.getByTestId('overview').click();
  await makeSong(page);
  await page.getByTestId('play-song').click();
  await page.locator('.section[data-sounding="true"]').waitFor();
  held.push(await frames(page, 'song playing, strip + shelf', () => wait(6000)));
  held.push(...(await samplerHold(page)));
  return held.every(Boolean);
}

function minuteOfStereo(): Buffer {
  const rate = 48_000;
  const length = 60 * rate;
  const data = length * 2 * 2;
  const file = Buffer.alloc(44 + data);
  file.write('RIFF', 0, 'ascii');
  file.writeUInt32LE(36 + data, 4);
  file.write('WAVEfmt ', 8, 'ascii');
  file.writeUInt32LE(16, 16);
  file.writeUInt16LE(1, 20);
  file.writeUInt16LE(2, 22);
  file.writeUInt32LE(rate, 24);
  file.writeUInt32LE(rate * 4, 28);
  file.writeUInt16LE(4, 32);
  file.writeUInt16LE(16, 34);
  file.write('data', 36, 'ascii');
  file.writeUInt32LE(data, 40);
  for (let frame = 0; frame < length; frame++) {
    const value = Math.round(8_000 * Math.sin((2 * Math.PI * 110 * frame) / rate) * Math.exp(-(frame % 12_000) / 3_000));
    file.writeInt16LE(value, 44 + frame * 4);
    file.writeInt16LE(-value, 46 + frame * 4);
  }
  return file;
}

async function loadWhile(page: Page, work: () => Promise<void>): Promise<string> {
  const seen: number[] = [];
  let watching = true;
  const watch = async (): Promise<void> => {
    if (!watching) return;
    seen.push(Number(await page.getByTestId('engine-status').getAttribute('data-load')));
    await wait(100);
    await watch();
  };
  const watched = watch();
  await work();
  watching = false;
  await watched;
  return spread(seen);
}

async function samplerHold(page: Page): Promise<boolean[]> {
  const held: boolean[] = [];
  await page.getByTestId('track-2').click();
  await page.getByTestId('synth').click();
  await page.getByTestId('engine').click();
  await page.getByTestId('engine-lp.sampler').click();
  await page.getByTestId('sample').click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByTestId('sample-import').click();
  const file = minuteOfStereo();
  const started = performance.now();
  let load = '';
  held.push(
    await frames(page, 'sampler: import 60 s stereo', async () => {
      load = await loadWhile(page, async () => {
        await (await chooser).setFiles({ name: 'minute.wav', mimeType: 'audio/wav', buffer: file });
        await page.getByTestId('sample-stage').waitFor({ timeout: 60_000 });
        await page.getByTestId('import-progress').waitFor({ state: 'hidden', timeout: 120_000 });
      });
    }),
  );
  say(`    sampler: import to playable  ${((performance.now() - started) / 1000).toFixed(1)} s, worklet load ${load}`);
  await page.getByTestId('sample').click();
  await page.getByTestId('sample-equal').click();
  const stage = await centre(page.getByTestId('sample-stage'));
  held.push(
    await frames(page, 'sampler: waveform + zoom', async () => {
      await page.mouse.move(stage.x, stage.y);
      await inTurn(40, async (index) => {
        await page.mouse.wheel(0, index < 20 ? -120 : 120);
        await wait(50);
      });
    }),
  );
  held.push(await frames(page, 'sampler: waveform + knob', () => waggle(page, stage, 3)));
  return held;
}

async function knobToFrame(page: Page): Promise<void> {
  const at = await centre(page.getByTestId('knob-6'));
  await page.evaluate(() => {
    window.probe.pointers = [];
  });
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await inTurn(180, async (index) => {
    await page.mouse.move(at.x, at.y - 40 - (index % 2) * 20);
    await wait(16);
  });
  await page.mouse.up();
  const moves = await page.evaluate(() => window.probe.pointers.filter((move) => move.toFrame > 0).slice(2));
  const changed = moves.filter((move) => move.changedInHandler).length;
  say(`    knob to frame              ${spread(moves.map((move) => move.toFrame))}; drawn inside the event ${changed}/${moves.length}`);
}

async function firstOnset(page: Page, quiet: boolean): Promise<Onset | null> {
  return page.evaluate((wasQuiet) => {
    const pointer = window.probe.pointers.at(-1);
    if (pointer === undefined) return null;
    const before = window.probe.levels.filter((entry) => entry.seconds < pointer.seconds).slice(-40);
    const base = before.map((entry) => entry.level);
    const high = wasQuiet ? 1e-4 : Math.max(...base) * 1.05;
    const low = wasQuiet ? -1 : Math.min(...base) * 0.95;
    const found = window.probe.levels.find(
      (entry) => entry.seconds >= pointer.seconds && (entry.level > high || entry.level < low),
    );
    return found === undefined
      ? null
      : { pointerSeconds: pointer.seconds, soundSeconds: found.seconds + 128 / 48_000 };
  }, quiet);
}

function latency(onset: Onset | null): number[] {
  return onset === null ? [] : [(onset.soundSeconds - onset.pointerSeconds) * 1000];
}

async function padToSound(page: Page): Promise<number[]> {
  const pad = await centre(page.getByTestId('key-57'));
  const found: number[] = [];
  await page.mouse.move(pad.x, pad.y);
  await inTurn(TRIALS, async () => {
    await page.mouse.down();
    await wait(150);
    found.push(...latency(await firstOnset(page, true)));
    await page.mouse.up();
    await page.waitForFunction(() => window.probe.levels.slice(-40).every((entry) => entry.level < 1e-5), null, { timeout: 15_000 });
  });
  return found;
}

function mainKnob(page: Page, name: string): Locator {
  return page.getByTestId('controls').getByRole('slider', { name, exact: true });
}

async function turnDown(page: Page, knob: Locator): Promise<void> {
  const at = await centre(knob);
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x, at.y + 400, { steps: 4 });
  await page.mouse.up();
}

async function knobToSound(page: Page): Promise<number[]> {
  const sub = mainKnob(page, 'Sub');
  const knob = await centre(sub);
  const found: number[] = [];
  await turnDown(page, mainKnob(page, 'Detune'));
  await turnDown(page, sub);
  await page.getByTestId('octave-up').click();
  await page.getByTestId('octave-up').click();
  await page.keyboard.down('KeyA');
  await wait(800);
  await inTurn(TRIALS, async (trial) => {
    await page.mouse.move(knob.x, knob.y);
    await page.mouse.down();
    await page.mouse.move(knob.x, knob.y + (trial % 2 === 0 ? -160 : 160));
    await wait(250);
    found.push(...latency(await firstOnset(page, false)));
    await page.mouse.up();
    await wait(500);
  });
  await page.keyboard.up('KeyA');
  await page.getByTestId('octave-down').click();
  await page.getByTestId('octave-down').click();
  return found;
}

async function feel(page: Page): Promise<void> {
  await page.getByTestId('stop').click();
  await wait(1500);
  await knobToFrame(page);
  await page.goto(APP);
  await page.getByTestId('new-song').click();
  await page.getByTestId('add-lead').click();
  await page.getByTestId('synth').click();
  await page.locator('[data-testid="engine-status"][data-running="true"]').waitFor();
  await page.getByTestId('knob-6').waitFor();
  await wait(1000);
  const output = await page.evaluate(
    () => ((window.probe.context?.baseLatency ?? 0) + (window.probe.context?.outputLatency ?? 0)) * 1000,
  );
  say(`    device output latency      ${output.toFixed(1)} ms, reported by the browser`);
  say(`    pad to sound, app share    ${spread(await padToSound(page))}`);
  say(`    knob to sound, app share   ${spread(await knobToSound(page))}`);
}

function launch(name: BrowserName): Promise<Browser> {
  return name === 'chromium'
    ? chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required'] })
    : firefox.launch({ firefoxUserPrefs: { 'media.autoplay.default': 0 } });
}

async function measure(name: BrowserName): Promise<boolean> {
  const browser = await launch(name);
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  await instrument(page);
  await startSong(page);
  const free = await spinMs(page);
  say(`${name} ${browser.version()}, unthrottled`);
  await frames(page, 'overview playing', () => wait(3000));

  await throttleFor(name).on(page);
  const slowdown = (await spinMs(page)) / free;
  say(`${name}, main thread throttled: a fixed loop runs ${slowdown.toFixed(1)}x slower`);
  const held = await gateA(page);
  say(`  gate (a) in ${name}: ${held ? 'PASS' : 'FAIL'}`);
  await browser.close();

  const fresh = await launch(name);
  const calm = await fresh.newPage({ viewport: { width: 1280, height: 800 } });
  await instrument(calm);
  await startSong(calm);
  await calm.getByTestId('track-2').click();
  await calm.getByTestId('synth').click();
  await calm.getByTestId('knob-6').waitFor();
  say(`${name}, feel, unthrottled`);
  await feel(calm);
  await throttleFor(name).on(calm);
  say(`${name}, feel, 4x throttled`);
  say(`    pad to sound, app share    ${spread(await padToSound(calm))}`);
  say(`    knob to sound, app share   ${spread(await knobToSound(calm))}`);
  await knobToFrame(calm);
  await fresh.close();
  return held;
}

function throttleFor(name: BrowserName): Throttle {
  return name === 'chromium' ? new DevToolsThrottle() : new CgroupThrottle();
}

const server = await serve();
const results: boolean[] = [];
try {
  results.push(await measure('chromium'));
  results.push(await measure('firefox'));
} finally {
  if (server.pid !== undefined) process.kill(-server.pid);
}
process.exitCode = results.every(Boolean) ? 0 : 1;
