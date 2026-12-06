import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const START = 0;
const END = 1;
const PITCH = 2;
const DIRECTION = 3;

const POINTS = 240;
const HITS = 4;
const RING = 7;
const CYCLES_PER_HIT = 9;
const PITCH_SPAN_SEMITONES = 48;
const ARROW = 10;

function recorded(share: number): number {
  const along = share * HITS;
  const sinceHit = along - Math.floor(along);
  return Math.exp(-sinceHit * RING) * Math.sin(along * CYCLES_PER_HIT * Math.PI * 2);
}

export class SamplerGraphic extends Drawing {
  protected override paint(ctx: Pen, values: Float32Array, telemetry: Levels): void {
    const { width, height } = this;
    const left = width * 0.08;
    const right = width * 0.92;
    const span = right - left;
    const start = Math.min(1, Math.max(0, values[START] ?? 0));
    const end = Math.max(start, Math.min(1, values[END] ?? 1));
    const semitones = ((values[PITCH] ?? 0.5) - 0.5) * PITCH_SPAN_SEMITONES;
    const rate = 2 ** (semitones / 12);
    const reversed = (values[DIRECTION] ?? 0) >= 0.5;

    const top = height * 0.3;
    const reach = height * 0.18;
    this.pen(ctx, 'hair', 1, 1);
    this.trace(ctx, left, span, top, reach, 0, 1);
    this.pen(ctx, 'sage', 1, 2);
    this.trace(ctx, left + start * span, (end - start) * span, top, reach, start, end);
    const from = left + start * span;
    const to = left + end * span;
    this.pen(ctx, 'ink', 1, 2);
    this.line(ctx, from, top - reach - 6, from, top + reach + 6);
    this.line(ctx, to, top - reach - 6, to, top + reach + 6);
    this.mark(ctx, START, 'slate', from, top - reach - 16);
    this.mark(ctx, END, 'slate', to, top - reach - 16);

    const arrowY = top + reach + 22;
    const [tail, head] = reversed ? [to, from] : [from, to];
    const back = reversed ? ARROW : -ARROW;
    this.pen(ctx, 'terracotta', 1, 2);
    this.line(ctx, tail, arrowY, head, arrowY);
    this.line(ctx, head, arrowY, head + back, arrowY - ARROW / 2);
    this.line(ctx, head, arrowY, head + back, arrowY + ARROW / 2);
    this.mark(ctx, DIRECTION, 'terracotta', (from + to) / 2, arrowY + 14);

    const played = height * 0.78;
    const heard = Math.min(span, (span * 0.5) / rate);
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, played, right, played);
    this.pen(ctx, 'ochre', 1, 2);
    const [first, last] = reversed ? [end, start] : [start, end];
    this.trace(ctx, left, heard, played, reach * 0.8, first, last);
    this.mark(ctx, PITCH, 'ochre', left + heard, played - reach - 8);

    if (!isSounding(telemetry)) return;
    this.pen(ctx, 'ink', 0.35, 1);
    ctx.beginPath();
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const y = played - scopeAt(telemetry, share) * reach;
      if (point === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
  }

  private trace(
    ctx: Pen,
    left: number,
    span: number,
    middle: number,
    reach: number,
    from: number,
    to: number,
  ): void {
    ctx.beginPath();
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const y = middle - recorded(from + (to - from) * share) * reach;
      if (point === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();
  }
}

export const samplerMark = 'M3 16c2-8 3-8 4 0s2 4 3 0s1-2 2 0M14 6v12M20 6v12';
