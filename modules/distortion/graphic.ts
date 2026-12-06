import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { DASH, Reals, type Response, SOLID, gainOf, lowPass, softClip } from '../../web/src/ui/illustration/curves.ts';
import { distortionFold } from '../../web/src/generated/shapes.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const TYPE = 0;
const AMOUNT = 1;
const TONE = 2;
const OUTPUT = 3;

const OVERDRIVE = 0;
const FOLD = 1;
const RATE = 2;
const BITS = 3;
const LAST_TYPE = BITS;
const TRACK_TO_SOURCE_LEVEL = 6;
const TAU = Math.PI * 2;
const DRAWN_PEAK = 0.3;
const LEVEL_PROBES = 64;
const QUIETEST_POWER = 1e-12;
const FOLD_MEASURED_PEAK = Math.max(...distortionFold.x.map(Math.abs));
const PROBE_FRAMES_PER_CYCLE = 48;
const POINTS = 360;
const CYCLES = 2;
const RESPONSE_POINTS = 100;
const LOW_HZ = 20;
const OCTAVES = Math.log2(1_000);

export const distortionMark = 'M3 18h4V7h7v11h4V7h3';

function overdrive(x: number, amount: number): number {
  const drive = 0.45 + 0.35 * amount;
  const drive2 = drive * drive;
  const preA = drive * 0.5;
  const pre = preA + (drive2 * drive2 * drive * 24 - preA) * drive2;
  const post = 1 / softClip(0.33 + drive * (2 - drive) * (pre - 0.33));
  return (softClip(pre * x * TRACK_TO_SOURCE_LEVEL) * post) / TRACK_TO_SOURCE_LEVEL;
}

function folded(x: number, amount: number): number {
  const { amounts, x: inputs, y: rows } = distortionFold;
  const place = Math.min(1, Math.max(0, amount)) * (amounts.length - 1);
  const below = Math.floor(place);
  const above = Math.min(amounts.length - 1, below + 1);
  const along = place - below;
  const first = inputs[0] ?? -1;
  const last = inputs[inputs.length - 1] ?? 1;
  const at = ((Math.min(last, Math.max(first, x)) - first) / (last - first)) * (inputs.length - 1);
  const left = Math.floor(at);
  const right = Math.min(inputs.length - 1, left + 1);
  const across = at - left;
  const row = (index: number): number => {
    const values = rows[index] ?? [];
    const from = values[left] ?? 0;
    return from + ((values[right] ?? from) - from) * across;
  };
  return row(below) + (row(above) - row(below)) * along;
}

function bits(x: number, amount: number): number {
  if (x === 0) return 0;
  const steps = 2 ** (4.5 - 3.5 * amount);
  const octave = 2 ** Math.floor(Math.log2(Math.abs(x)));
  const mantissa = Math.abs(x) / octave - 1;
  return Math.sign(x) * octave * (1 + Math.floor(mantissa * steps) / steps);
}

type Curve = (x: number) => number;

function shapeOf(kind: number, amount: number): Curve {
  if (kind === RATE) return (x) => x;
  if (kind === BITS) return (x) => bits(x, amount);
  if (kind === FOLD) return (x) => folded(x, amount);
  return (x) => overdrive(x, amount);
}

function levelMatch(shape: Curve, peak: number): number {
  let dry = 0;
  let wet = 0;
  for (let point = 0; point < LEVEL_PROBES; point++) {
    const probe = peak * Math.sin((TAU * (point + 0.5)) / LEVEL_PROBES);
    dry += probe * probe;
    wet += shape(probe) ** 2;
  }
  return dry > QUIETEST_POWER && wet > QUIETEST_POWER ? Math.sqrt(dry / wet) : 1;
}

function madeUp(kind: number, shape: Curve, fedPeak: number): number {
  if (kind === OVERDRIVE) return levelMatch(shape, fedPeak);
  if (kind === FOLD) return levelMatch(shape, fedPeak) / levelMatch(shape, FOLD_MEASURED_PEAK);
  return 1;
}

const lastMatched = { kind: Number.NaN, amount: Number.NaN, peak: Number.NaN, curve: (x: number): number => x };

export function distortionTransfer(kind: number, amount: number, fedPeak: number): Curve {
  if (lastMatched.kind === kind && lastMatched.amount === amount && lastMatched.peak === fedPeak) {
    return lastMatched.curve;
  }
  const shape = shapeOf(kind, amount);
  const gain = madeUp(kind, shape, fedPeak);
  const curve = gain === 1 ? shape : (x: number): number => shape(x) * gain;
  Object.assign(lastMatched, { kind, amount, peak: fedPeak, curve });
  return curve;
}

export function heldFrames(amount: number): number {
  return 2 ** (1.5 + 2.5 * Math.min(1, Math.max(0, amount)));
}

function held(phase: number, kind: number, amount: number): number {
  if (kind !== RATE) return phase;
  const steps = (PROBE_FRAMES_PER_CYCLE * CYCLES) / heldFrames(amount);
  return Math.floor(phase * steps) / steps;
}

export function distortionWave(_param: number, values: Float32Array, phase: number): number {
  const kind = Math.round((values[TYPE] ?? 0) * LAST_TYPE);
  const amount = values[AMOUNT] ?? 0;
  const curve = distortionTransfer(kind, amount, DRAWN_PEAK);
  return curve(DRAWN_PEAK * Math.sin(held(phase, kind, amount) * TAU)) / DRAWN_PEAK;
}

export const distortionResponse: Response = (param, values, reals, hz) =>
  param === TONE ? lowPass(hz, reals.at(values, TONE)) : 1;

export class DistortionGraphic extends Drawing {
  private readonly reals: Reals;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(ctx: Pen, values: Float32Array, telemetry: Levels): void {
    const kind = this.reals.position(values, TYPE);
    const amount = values[AMOUNT] ?? 0;
    const level = gainOf(this.reals.at(values, OUTPUT));
    this.wave(ctx, kind, amount, level, telemetry);
    this.response(ctx, this.reals.at(values, TONE));
  }

  private wave(ctx: Pen, kind: number, amount: number, level: number, telemetry: Levels): void {
    const { width, height } = this;
    const left = width * 0.08;
    const span = width * 0.84;
    const middle = height * 0.38;
    const tall = height * 0.09 * Math.min(level, 4);
    const swell = isSounding(telemetry) ? 1 + 0.4 * Math.abs(scopeAt(telemetry, 0.2)) : 1;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, middle, left + span, middle);
    ctx.setLineDash(DASH);
    this.line(ctx, left + span, middle - tall, left + span + 10, middle - tall);
    ctx.setLineDash(SOLID);
    this.pen(ctx, 'sage', 1, 1.9);
    const fedPeak = DRAWN_PEAK * swell;
    const curve = distortionTransfer(kind, amount, fedPeak);
    ctx.beginPath();
    let peakX = left;
    let peakY = middle;
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const input = fedPeak * Math.sin(held(share * CYCLES, kind, amount) * TAU);
      const y = middle - (curve(input) / DRAWN_PEAK) * tall;
      const x = left + share * span;
      if (y < peakY) {
        peakY = y;
        peakX = x;
      }
      if (point === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
    this.mark(ctx, 0, 'sage', left - 12, middle);
    this.mark(ctx, 1, 'ochre', peakX, peakY - 14);
    this.mark(ctx, 3, 'slate', left + span + 12, middle - tall - 12);
  }

  private response(ctx: Pen, cutoff: number): void {
    const { width, height } = this;
    const left = width * 0.08;
    const span = width * 0.84;
    const base = height * 0.95;
    const tall = height * 0.16;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, base, left + span, base);
    this.pen(ctx, 'terracotta', 1, 1.75);
    ctx.beginPath();
    for (let point = 0; point <= RESPONSE_POINTS; point++) {
      const share = point / RESPONSE_POINTS;
      const gain = lowPass(LOW_HZ * 2 ** (share * OCTAVES), cutoff);
      const y = base - tall * Math.max(0, 1 + Math.log10(Math.max(gain, 1e-3)) / 2);
      if (point === 0) ctx.moveTo(left + share * span, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
    this.mark(ctx, 2, 'terracotta', left + Math.min(1, Math.log2(cutoff / LOW_HZ) / OCTAVES) * span, base - tall - 12);
  }
}
