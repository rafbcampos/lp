import { stringRings } from '../../web/src/generated/shapes.ts';
import { measuredSeconds } from '../../web/src/ui/illustration/measured.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const MODEL = 0;
const MATERIAL = 1;
const BRIGHTNESS = 2;
const DECAY = 3;
const BOW = 4;

const PARTIALS = 10;
const POINTS = 220;
const SHOWN_SECONDS = 6;
const HELD_SHARE = 0.4;
const BAR_HARMONIC_MATERIAL = 0.3;

export function partialRatio(values: Float32Array, partial: number): number {
  const material = values[MATERIAL] ?? 0;
  if ((values[MODEL] ?? 0) < 0.5) return partial * (1 - 0.045 * material * (partial - 1));
  const stiffness = (material - BAR_HARMONIC_MATERIAL) * 0.25;
  return partial * Math.max(0.2, 1 + stiffness * (partial - 1));
}

export function partialLevel(values: Float32Array, partial: number): number {
  const brightness = values[BRIGHTNESS] ?? 0.5;
  return (0.15 + 0.85 * brightness) ** (partial - 1);
}

export function ringSeconds(values: Float32Array): number {
  return measuredSeconds(stringRings, values, MODEL, DECAY);
}

export function loudnessAt(values: Float32Array, seconds: number): number {
  const bow = values[BOW] ?? 0;
  const held = HELD_SHARE * SHOWN_SECONDS;
  const fall = Math.log(1000) / ringSeconds(values);
  const plucked = Math.exp(-fall * seconds);
  if (seconds <= held) return Math.max(plucked, bow * 0.7);
  return Math.max(plucked, bow * 0.7 * Math.exp(-fall * (seconds - held)));
}

export class StringGraphic extends Drawing {
  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const left = width * 0.1;
    const right = width * 0.92;
    const span = right - left;

    const floor = height * 0.4;
    const tallest = height * 0.28;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, floor, right, floor);
    const widest = partialRatio(values, PARTIALS) * 1.05;
    for (let partial = 1; partial <= PARTIALS; partial++) {
      const x = left + (partialRatio(values, partial) / widest) * span;
      const tall = tallest * partialLevel(values, partial);
      this.pen(ctx, partial === 1 ? 'sage' : 'ochre', 0.4 + 0.6 * partialLevel(values, partial), 2);
      this.line(ctx, x, floor, x, floor - tall);
    }
    this.mark(ctx, 0, 'sage', left + (partialRatio(values, 3) / widest) * span, floor + 14);
    this.mark(ctx, 1, 'ochre', left + (partialRatio(values, 2) / widest) * span + 14, floor - tallest);

    const base = height * 0.9;
    const reach = height * 0.36;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, base, right, base);
    this.pen(ctx, 'terracotta', 1, 2);
    ctx.beginPath();
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const y = base - loudnessAt(values, share * SHOWN_SECONDS) * reach;
      if (point === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
    const tail = Math.min(0.95, ringSeconds(values) / SHOWN_SECONDS / 3);
    this.mark(ctx, 2, 'terracotta', left + tail * span, base - loudnessAt(values, tail * SHOWN_SECONDS) * reach - 12);
    const bow = values[BOW] ?? 0;
    this.pen(ctx, 'slate', 0.3 + 0.7 * bow, 1.5);
    this.line(ctx, left, base - bow * 0.7 * reach, left + HELD_SHARE * span, base - bow * 0.7 * reach);
    this.mark(ctx, 3, 'slate', left + HELD_SHARE * span * 0.5, base - bow * 0.7 * reach - 12);

    if (!isSounding(telemetry)) return;
    this.pen(ctx, 'ink', 0.35, 1);
    ctx.beginPath();
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const y = base - reach * 0.5 - scopeAt(telemetry, share) * reach * 0.4;
      if (point === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
  }
}
