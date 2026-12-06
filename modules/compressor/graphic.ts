import type { ModuleView } from '../../web/src/generated/protocol.ts';
import {
  DASH,
  Reals,
  type Response,
  SOLID,
  decibels,
  highPass,
} from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { scopeAt } from '../../web/src/ui/illustration/ink.ts';

const AMOUNT = 0;
const RATIO = 1;
const ATTACK = 2;
const RELEASE = 3;
const KNEE = 4;
const LOW_CUT = 6;
const MAKEUP = 9;

const DEEPEST_THRESHOLD_DB = -40;
const MAKEUP_REFERENCE_DB = -10;
const MAKEUP_SHARE = 0.65;

const RANGE_DB = 60;
const CURVE_POINTS = 90;
const FAMILY = 9;
const COLUMNS = 240;
const SECONDS_SHOWN = 1.25;
const BURST_SECONDS = 0.45;
const BURST_AT = 0.1;
const QUIET_DB = -40;
const LOUD_DB = -3;
const CONTOURS = 11;

export const compressorMark = 'M3 20L12 10L21 8M3 4h18M7 4v3M12 4v3M17 4v3';

export const compressorResponse: Response = (param, values, reals, hz) =>
  param === LOW_CUT ? highPass(hz, reals.at(values, LOW_CUT)) : 1;

export function heldBack(telemetry: Levels): number {
  return telemetry.meter === null ? 0 : -Math.max(0, telemetry.meter);
}

function wanted(level: number, threshold: number, ratio: number, knee: number): number {
  const slope = 1 - 1 / ratio;
  const over = level - threshold;
  const half = knee / 2;
  if (over <= -half) return 0;
  if (over < half) return (-slope * (over + half) ** 2) / (2 * knee);
  return -slope * over;
}

export interface Curve {
  readonly threshold: number;
  readonly ratio: number;
  readonly knee: number;
  readonly makeup: number;
}

export function compressorCurve(values: Float32Array, reals: Reals): Curve {
  const threshold = (reals.at(values, AMOUNT) / 100) * DEEPEST_THRESHOLD_DB;
  const ratio = reals.at(values, RATIO);
  const knee = reals.at(values, KNEE);
  const makeup = -wanted(MAKEUP_REFERENCE_DB, threshold, ratio, knee) * MAKEUP_SHARE + reals.at(values, MAKEUP);
  return { threshold, ratio, knee, makeup };
}

export function compressorOutput(curve: Curve, input: number): number {
  return input + wanted(input, curve.threshold, curve.ratio, curve.knee) + curve.makeup;
}

export class CompressorGraphic extends Drawing {
  private readonly reals: Reals;
  private readonly inputs = new Float32Array(COLUMNS + 1);
  private readonly held = new Float32Array(COLUMNS + 1);
  private reduction = 0;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const { threshold, ratio, knee, makeup } = compressorCurve(values, this.reals);
    const attack = this.reals.at(values, ATTACK);
    const release = this.reals.at(values, RELEASE);
    this.reduction = heldBack(telemetry);
    this.press(threshold, ratio, knee, attack, release);
    this.gainCurve(ctx, threshold, ratio, knee, makeup, values[RATIO] ?? 0, telemetry);
    this.hill(ctx, threshold, values[RATIO] ?? 0, telemetry);
  }

  private follow(
    now: number,
    target: number,
    attack: number,
    release: number,
    seconds: number,
  ): number {
    const pole = target < now ? attack : release;
    return now + (1 - Math.exp(-seconds / pole)) * (target - now);
  }

  private press(
    threshold: number,
    ratio: number,
    knee: number,
    attack: number,
    release: number,
  ): void {
    const step = SECONDS_SHOWN / COLUMNS;
    let held = 0;
    for (let column = 0; column <= COLUMNS; column++) {
      const at = column * step;
      const inside = at >= BURST_AT && at < BURST_AT + BURST_SECONDS;
      const input = inside ? LOUD_DB - ((at - BURST_AT) / BURST_SECONDS) * 4 : QUIET_DB;
      held = this.follow(held, wanted(input, threshold, ratio, knee), attack, release, step);
      this.inputs[column] = input;
      this.held[column] = held;
    }
  }

  private place(db: number, reach: number): number {
    return ((Math.min(0, Math.max(-RANGE_DB, db)) + RANGE_DB) / RANGE_DB) * reach;
  }

  private gainCurve(
    ctx: Pen,
    threshold: number,
    ratio: number,
    knee: number,
    makeup: number,
    strength: number,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const size = Math.min(width * 0.3, height * 0.62);
    const left = width * 0.05;
    const bottom = height * 0.5 + size / 2;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, bottom, left + size, bottom);
    this.line(ctx, left, bottom, left, bottom - size);
    ctx.setLineDash(DASH);
    this.line(ctx, left, bottom, left + size, bottom - size);
    ctx.setLineDash(SOLID);
    for (let member = 0; member < FAMILY; member++) {
      const share = member / (FAMILY - 1);
      const front = member === FAMILY - 1;
      this.pen(ctx, 'slate', front ? 1 : 0.18 + share * 0.4, front ? 1.9 : 1);
      ctx.beginPath();
      for (let point = 0; point <= CURVE_POINTS; point++) {
        const input = (point / CURVE_POINTS - 1) * RANGE_DB;
        const output = input + wanted(input, threshold, ratio ** share, knee) + makeup;
        const x = left + this.place(input, size);
        const y = bottom - this.place(output, size);
        if (point === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    const at = left + this.place(threshold, size);
    this.pen(ctx, 'sage', 1, 1.5);
    ctx.setLineDash(DASH);
    this.line(ctx, at, bottom, at, bottom - size);
    ctx.setLineDash(SOLID);
    this.mark(ctx, 0, 'sage', at, bottom + 14);
    const end = wanted(0, threshold, ratio, knee) + makeup;
    this.mark(ctx, 3, 'slate', left + size + 12, bottom - this.place(end, size));
    this.pen(ctx, 'slate', 0.4 + strength * 0.5, 1.25);
    this.line(ctx, left + size + 12, bottom - this.place(end, size) - 9, left + size + 12, bottom - size);
    const heard = decibels(telemetry.key);
    this.pen(ctx, 'ink', 1, 1.5);
    this.dot(ctx, left + this.place(heard, size), bottom - this.place(heard + this.reduction + makeup, size), 4);
  }

  private hill(
    ctx: Pen,
    threshold: number,
    strength: number,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const left = width * 0.45;
    const span = width * 0.5;
    const bottom = height * 0.86;
    const tall = height * 0.5;
    const ceiling = height * 0.08;
    const perDb = height * 0.0085;

    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, bottom, left + span, bottom);
    ctx.setLineDash(DASH);
    ctx.beginPath();
    for (let column = 0; column <= COLUMNS; column++) {
      const x = left + (column / COLUMNS) * span;
      const y = bottom - this.place(this.inputs[column] ?? 0, tall);
      if (column === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
    this.pen(ctx, 'sage', 1, 1.25);
    const thresholdY = bottom - this.place(threshold, tall);
    this.line(ctx, left, thresholdY, left + span, thresholdY);
    ctx.setLineDash(SOLID);
    this.mark(ctx, 0, 'sage', left - 12, thresholdY);

    for (let contour = 0; contour < CONTOURS; contour++) {
      const share = 1 - contour / CONTOURS;
      const face = contour === 0;
      this.pen(ctx, contour % 3 === 2 ? 'slate' : 'sage', face ? 1 : 0.15 + share * 0.45, face ? 1.75 : 1);
      ctx.beginPath();
      for (let column = 0; column <= COLUMNS; column++) {
        const at = column / COLUMNS;
        const shown = this.place((this.inputs[column] ?? 0) + (this.held[column] ?? 0), tall);
        const shimmer = scopeAt(telemetry, at * 0.9) * Math.min(1, telemetry.track * 3) * 5 * share;
        const x = left + at * span;
        const y = bottom - shown * share - shimmer;
        if (column === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    const sheets = 2 + Math.round(strength * 8);
    const released = Math.round(((BURST_AT + BURST_SECONDS) / SECONDS_SHOWN) * COLUMNS);
    const live = -this.reduction * perDb * 0.25;
    for (let sheet = 0; sheet < sheets; sheet++) {
      const lift = sheet * 4.5;
      const alpha = sheet === 0 ? 1 : 0.75 - (sheet / sheets) * 0.5;
      this.sheet(ctx, 0, released, left, span, ceiling + live - lift + sheets * 4.5, perDb);
      this.pen(ctx, 'ochre', alpha, sheet === 0 ? 1.9 : 1);
      ctx.stroke();
      this.sheet(ctx, released, COLUMNS, left, span, ceiling + live - lift + sheets * 4.5, perDb);
      this.pen(ctx, 'terracotta', alpha, sheet === 0 ? 1.9 : 1);
      ctx.stroke();
    }
    const sag = ceiling + live + sheets * 4.5;
    const falls = Math.round(((BURST_AT + 0.02) / SECONDS_SHOWN) * COLUMNS);
    const rises = Math.min(COLUMNS, released + 14);
    this.mark(ctx, 1, 'ochre', left + (falls / COLUMNS) * span - 18, sag - (this.held[falls] ?? 0) * perDb + 16);
    this.mark(ctx, 2, 'terracotta', left + (rises / COLUMNS) * span + 16, sag - (this.held[rises] ?? 0) * perDb + 14);
  }

  private sheet(
    ctx: Pen,
    from: number,
    to: number,
    left: number,
    span: number,
    top: number,
    perDb: number,
  ): void {
    ctx.beginPath();
    for (let column = from; column <= to; column++) {
      const x = left + (column / COLUMNS) * span;
      const y = top - (this.held[column] ?? 0) * perDb;
      if (column === from) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
  }
}
