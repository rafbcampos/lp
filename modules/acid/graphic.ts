import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { DASH, Reals, SOLID, decibels, exponential } from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const CUTOFF = 0;
const RESONANCE = 1;
const SWEEP = 2;
const DECAY = 3;
const WAVE = 5;

const LOW_HZ = 40;
const OCTAVES = Math.log2(20_000 / LOW_HZ);
const LOWEST_NOMINAL = 313.8;
const HIGHEST_NOMINAL = 2_394.4;
const FLAT = Math.SQRT2;
const RESONANT = 0.1;
const FLOOR_DB = -48;
const COLUMNS = 200;
const LONGEST_DECAY_S = 2;

export const acidMark = 'M3 17c4 0 5-12 8-12s3 9 6 9h4';

function sweepReach(cutoff: number, sweep: number): number {
  const c = Math.log(cutoff / LOWEST_NOMINAL) / Math.log(HIGHEST_NOMINAL / LOWEST_NOMINAL);
  const scaler = (1 - c) * (3.774 * sweep + 0.737) + c * (4.195 * sweep + 0.864);
  const offset = 0.0483 * c + 0.2944;
  return cutoff * 2 ** (scaler * (1 - offset));
}

function gain(w: number, damping: number): number {
  const w2 = w * w;
  const resonant = 1 / Math.sqrt((1 - w2) * (1 - w2) + damping * damping * w2);
  const flat = 1 / Math.sqrt((1 - w2) * (1 - w2) + FLAT * FLAT * w2);
  return resonant * flat;
}

export function acidWave(_param: number, values: Float32Array, phase: number): number {
  const turn = phase - Math.floor(phase);
  const saw = 2 * turn - 1;
  const square = turn < 0.5 ? -0.5 : 0.5;
  const blend = values[WAVE] ?? 0;
  return (1 - blend) * saw + blend * square;
}

interface Frame {
  left: number;
  span: number;
  floor: number;
  tall: number;
}

export class AcidGraphic extends Drawing {
  private readonly reals: Reals;
  private readonly frame: Frame = { left: 0, span: 0, floor: 0, tall: 0 };

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(ctx: Pen, values: Float32Array, telemetry: Levels): void {
    const { width, height, frame } = this;
    frame.left = width * 0.06;
    frame.span = width * 0.88;
    frame.floor = height * 0.62;
    frame.tall = height * 0.36;
    const cutoff = this.reals.at(values, CUTOFF);
    const reach = Math.min(20_000, sweepReach(cutoff, values[SWEEP] ?? 0));
    const damping = exponential(FLAT, RESONANT, values[RESONANCE] ?? 0);

    this.pen(ctx, 'terracotta', 0.6, 1.25);
    ctx.setLineDash(DASH);
    this.response(ctx, reach, damping);
    ctx.setLineDash(SOLID);
    this.pen(ctx, 'sage', 1, 1.75);
    this.response(ctx, cutoff, damping);
    this.mark(ctx, 0, 'sage', this.xOf(cutoff), frame.floor + 16);
    this.mark(ctx, 1, 'ochre', this.xOf(cutoff), this.yOf(1, damping) - 16);
    this.mark(ctx, 2, 'terracotta', this.xOf(reach), this.yOf(1, damping) - 16);

    const decay = this.reals.at(values, DECAY);
    const top = height * 0.74;
    const low = height * 0.94;
    this.pen(ctx, 'slate', 1, 1.5);
    ctx.beginPath();
    for (let column = 0; column <= COLUMNS; column++) {
      const share = column / COLUMNS;
      const y = low - (low - top) * Math.exp(-(share * LONGEST_DECAY_S) / decay);
      const x = frame.left + share * frame.span * 0.5;
      if (column === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
    const knee = top + (low - top) * (1 - Math.exp(-1));
    this.mark(ctx, 3, 'slate', frame.left + (frame.span * 0.5 * decay) / LONGEST_DECAY_S, knee);

    this.scope(ctx, values, telemetry, (top + low) / 2, (low - top) / 2);
  }

  private xOf(hz: number): number {
    return this.frame.left + (this.frame.span * Math.log2(hz / LOW_HZ)) / OCTAVES;
  }

  private yOf(w: number, damping: number): number {
    const rise = 1 - Math.max(FLOOR_DB, decibels(gain(w, damping))) / FLOOR_DB;
    return this.frame.floor - rise * this.frame.tall * 0.7;
  }

  private response(ctx: Pen, edge: number, damping: number): void {
    ctx.beginPath();
    for (let column = 0; column <= COLUMNS; column++) {
      const share = column / COLUMNS;
      const y = this.yOf((LOW_HZ * 2 ** (share * OCTAVES)) / edge, damping);
      const x = this.frame.left + share * this.frame.span;
      if (column === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }

  private scope(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
    middle: number,
    reach: number,
  ): void {
    const sounding = isSounding(telemetry);
    const left = this.frame.left + this.frame.span * 0.56;
    const span = this.frame.span * 0.44;
    this.pen(ctx, sounding ? 'sage' : 'slate', sounding ? 1 : 0.5, 1.25);
    ctx.beginPath();
    for (let column = 0; column <= COLUMNS; column++) {
      const share = column / COLUMNS;
      const edge = Math.min(1, Math.sin(share * Math.PI) * 6);
      const value = sounding ? scopeAt(telemetry, share) : 0.8 * acidWave(WAVE, values, share * 3) * edge;
      const x = left + share * span;
      if (column === 0) ctx.moveTo(x, middle - reach * value);
      else ctx.lineTo(x, middle - reach * value);
    }
    ctx.stroke();
  }
}
