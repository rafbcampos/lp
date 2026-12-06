import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { Reals, type Response } from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import { type Levels, hueAt, type Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const SPEED = 0;
const AMOUNT = 1;
const TONE = 6;
const MODE = 7;

const ENSEMBLE = 3;
const BOTH = 2;
const TAU = Math.PI * 2;
const RATE = 48_000;
const JUNO_HZ = [0.513, 0.863];
const ENSEMBLE_HZ = [0.75, 6.57];
const SECONDS_SHOWN = 4;
const POINTS = 240;
const RESPONSE_POINTS = 100;
const LOW_HZ = 20;
const OCTAVES = Math.log2(1_000);

export const chorusMark = 'M3 9c3-5 6-5 9 0s6 5 9 0M3 15c3-5 6-5 9 0s6 5 9 0';

function cutoff(tone: number): number {
  return 6_000 + 17_500 * tone * tone;
}

function onePole(hz: number, corner: number): number {
  const k = Math.tan((Math.PI * Math.min(corner, RATE * 0.49)) / RATE);
  const w = (TAU * hz) / RATE;
  const re = 1 + Math.cos(w);
  const im = -Math.sin(w);
  const a = (k - 1) / (k + 1);
  const dRe = 1 + a * Math.cos(w);
  const dIm = -a * Math.sin(w);
  return ((k / (k + 1)) * Math.hypot(re, im)) / Math.hypot(dRe, dIm);
}

function triangle(turns: number): number {
  return Math.abs(2 * (turns - Math.floor(turns)) - 1);
}

export function chorusWave(_param: number, values: Float32Array, phase: number): number {
  const depth = 0.25 + 1.25 * (values[AMOUNT] ?? 0);
  return Math.sin((phase + 0.04 * depth * triangle(phase * 0.5)) * TAU);
}

export const chorusResponse: Response = (param, values, _reals, hz) =>
  param === TONE ? onePole(hz, cutoff(values[TONE] ?? 0)) : 1;

export class ChorusGraphic extends Drawing {
  private readonly reals: Reals;
  private time = 0;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(ctx: Pen, values: Float32Array, telemetry: Levels): void {
    const mode = this.reals.position(values, MODE);
    const depth = this.reals.at(values, AMOUNT) / 150;
    const speed = this.reals.at(values, SPEED) / 100;
    if (isSounding(telemetry)) this.time = (this.time + this.step / 1_000) % (SECONDS_SHOWN * 10);
    this.sweeps(ctx, mode, depth, speed, telemetry);
    this.response(ctx, values[TONE] ?? 0);
  }

  private delayAt(mode: number, lane: number, seconds: number, speed: number): number {
    if (mode === ENSEMBLE) {
      const third = lane / 3;
      const slow = Math.sin(TAU * ((ENSEMBLE_HZ[0] ?? 0) * seconds + third));
      const fast = Math.sin(TAU * ((ENSEMBLE_HZ[1] ?? 0) * seconds + third));
      return 0.5 + 0.45 * (slow * 0.9 + fast * 0.1);
    }
    const lfo = mode === BOTH ? Math.floor(lane / 2) : Math.min(mode, 1);
    const place = triangle((JUNO_HZ[lfo] ?? 0) * speed * seconds + 0.5);
    return lane % 2 === 0 ? place : 1 - place;
  }

  private sweeps(ctx: Pen, mode: number, depth: number, speed: number, telemetry: Levels): void {
    const { width, height } = this;
    const left = width * 0.08;
    const span = width * 0.84;
    const middle = height * 0.36;
    const reach = height * 0.26 * depth;
    const lanes = mode === ENSEMBLE ? 3 : mode === BOTH ? 4 : 2;
    let peakX = left;
    let peakY = middle;
    for (let lane = 0; lane < lanes; lane++) {
      this.pen(ctx, hueAt(lane), lane < 2 ? 1 : 0.55, lane < 2 ? 1.8 : 1.2);
      ctx.beginPath();
      for (let point = 0; point <= POINTS; point++) {
        const share = point / POINTS;
        const seconds = this.time + share * SECONDS_SHOWN;
        const life = scopeAt(telemetry, share * 0.5) * height * 0.02;
        const y = middle - (this.delayAt(mode, lane, seconds, speed) - 0.5) * 2 * reach + life;
        const x = left + share * span;
        if (lane === 0 && y < peakY) {
          peakY = y;
          peakX = x;
        }
        if (point === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    this.mark(ctx, 0, 'sage', left - 12, middle);
    this.mark(ctx, 1, 'ochre', peakX, peakY - 14);
    const period = mode === ENSEMBLE ? 1 / (ENSEMBLE_HZ[0] ?? 1) : 1 / ((JUNO_HZ[Math.min(mode, 1)] ?? 1) * speed);
    this.mark(ctx, 2, 'terracotta', left + Math.min(1, period / SECONDS_SHOWN) * span, middle + reach + 16);
  }

  private response(ctx: Pen, tone: number): void {
    const { width, height } = this;
    const left = width * 0.08;
    const span = width * 0.84;
    const base = height * 0.95;
    const tall = height * 0.16;
    const corner = cutoff(tone);
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, base, left + span, base);
    this.pen(ctx, 'slate', 1, 1.75);
    ctx.beginPath();
    for (let point = 0; point <= RESPONSE_POINTS; point++) {
      const share = point / RESPONSE_POINTS;
      const gain = onePole(LOW_HZ * 2 ** (share * OCTAVES), corner);
      const y = base - tall * Math.max(0, 1 + Math.log10(Math.max(gain, 1e-3)) / 2);
      if (point === 0) ctx.moveTo(left + share * span, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
    const share = Math.min(1, Math.log2(corner / LOW_HZ) / OCTAVES);
    this.mark(ctx, 3, 'slate', left + share * span, base - tall - 12);
  }
}
