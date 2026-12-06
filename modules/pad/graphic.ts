import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const STOPS = 0;
const BRIGHTNESS = 1;
const ENSEMBLE = 2;
const MOTION = 3;

const POINTS = 240;
const CYCLES = 2;
const COPIES = 3;
const SLOW_HZ = 0.75;
const FARTHEST_SHIFT = 0.06;
const SHALLOWEST_MOTION = 0.35;
const LAST_ROW = 9.999;

const REGISTRATIONS: readonly (readonly number[])[] = [
  [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
  [0.5, 0.0, 0.5, 0.0, 0.0, 0.0],
  [0.4, 0.0, 0.2, 0.0, 0.4, 0.0],
  [0.3, 0.0, 0.0, 0.3, 0.0, 0.4],
  [0.3, 0.0, 0.0, 0.0, 0.0, 0.7],
  [0.2, 0.0, 0.0, 0.2, 0.0, 0.6],
  [0.0, 0.2, 0.1, 0.0, 0.2, 0.5],
  [0.0, 0.3, 0.0, 0.3, 0.0, 0.4],
  [0.0, 0.4, 0.0, 0.3, 0.0, 0.3],
  [0.0, 0.5, 0.0, 0.5, 0.0, 0.0],
  [0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
];

function saw(phase: number): number {
  return 2 * (phase - Math.floor(phase)) - 1;
}

function square(phase: number): number {
  return phase - Math.floor(phase) < 0.5 ? 1 : -1;
}

export function stopsWave(stops: number, phase: number): number {
  const position = Math.min(1, Math.max(0, stops)) * LAST_ROW;
  const row = Math.min(REGISTRATIONS.length - 2, Math.floor(position));
  const fraction = position - row;
  const below = REGISTRATIONS[row] ?? [];
  const above = REGISTRATIONS[row + 1] ?? [];
  let sum = 0;
  for (let stop = 0; stop < 6; stop++) {
    const level = (below[stop] ?? 0) + ((above[stop] ?? 0) - (below[stop] ?? 0)) * fraction;
    const octave = 2 ** Math.floor(stop / 2);
    sum += level * (stop % 2 === 0 ? saw(phase * octave) : square(phase * octave));
  }
  return sum;
}

export class PadGraphic extends Drawing {
  private lfo = 0;

  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const left = width * 0.1;
    const right = width * 0.92;
    const span = right - left;
    const stops = values[STOPS] ?? 0;
    const brightness = values[BRIGHTNESS] ?? 0.5;
    const ensemble = values[ENSEMBLE] ?? 0;
    const depth = SHALLOWEST_MOTION + (1 - SHALLOWEST_MOTION) * (values[MOTION] ?? 0.5);
    this.lfo = (this.lfo + (this.step / 1000) * SLOW_HZ) % 1;

    const middle = height * 0.36;
    const reach = height * 0.2;
    const smooth = 0.25 + 0.75 * brightness;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, middle, right, middle);
    for (let copy = 0; copy < COPIES; copy++) {
      const shift = depth * FARTHEST_SHIFT * Math.sin((this.lfo + copy / COPIES) * Math.PI * 2);
      this.pen(ctx, 'terracotta', ensemble * 0.5, 1.5);
      this.wave(ctx, left, span, middle, reach, stops, smooth, shift);
    }
    this.pen(ctx, 'sage', 1, 2);
    this.wave(ctx, left, span, middle, reach, stops, smooth, 0);
    this.mark(ctx, 0, 'sage', left - 16, middle);
    this.mark(ctx, 2, 'terracotta', right + 10, middle - reach * ensemble);
    this.mark(ctx, 3, 'slate', left + span * 0.5, middle + reach + 14 + depth * 10);

    const floor = height * 0.92;
    const tall = height * 0.22;
    const cutoff = 2 ** (brightness * 5);
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, floor, right, floor);
    this.pen(ctx, 'ochre', 1, 2);
    ctx.beginPath();
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const harmonic = 2 ** (share * 6);
      const gain = 1 / Math.sqrt(1 + (harmonic / (2.2 * cutoff)) ** 4);
      const y = floor - gain * tall;
      if (point === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
    this.mark(ctx, 1, 'ochre', left + (Math.log2(2.2 * cutoff) / 6) * span, floor - tall - 12);

    if (!isSounding(telemetry)) return;
    this.pen(ctx, 'ink', 0.35, 1);
    ctx.beginPath();
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const y = middle - scopeAt(telemetry, share) * reach;
      if (point === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
  }

  private wave(
    ctx: Pen,
    left: number,
    span: number,
    middle: number,
    reach: number,
    stops: number,
    smooth: number,
    shift: number,
  ): void {
    ctx.beginPath();
    let held = 0;
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      held += (stopsWave(stops, share * CYCLES + shift) - held) * smooth;
      const y = middle - held * reach;
      if (point === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
  }
}
