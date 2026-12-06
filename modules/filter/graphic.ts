import type { ModuleView } from '../../web/src/generated/protocol.ts';
import {
  DASH,
  LADDER_FEEDBACK,
  Reals,
  type Response,
  SOLID,
  LADDER_RATE,
  type StateVariableOutput,
  cutoffTan,
  dampingOf,
  ladderAt,
  probeTan,
  softClip,
  stateVariableAt,
} from '../../web/src/ui/illustration/curves.ts';
import { SAMPLE_RATE } from '../../web/src/generated/records.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const TYPE = 0;
const CUTOFF = 1;
const RESONANCE = 2;
const DRIVE = 3;
const SLOPE = 4;

const HIGH_PASS = 1;
const BAND_PASS = 2;
const NOTCH = 3;
const LADDER = 4;
const LADDER_RESONANCE_REACH = 0.9;
const DRIVE_OCTAVES = 4;

const TAU = Math.PI * 2;
const LOW_HZ = 20;
const OCTAVES = Math.log2(1_000);
const RIDGES = 20;
const COLUMNS = 220;
const STRATA = 6;
const FLOOR_DB = -54;
const FACES = 9;
const PEAK_OCTAVES = 0.55;

export const filterMark = 'M3 9h8c3 0 3-4 5-4s2 14 5 14';

const FLAT_DAMPING = Math.SQRT2;
const OUTPUTS: readonly StateVariableOutput[] = ['low', 'high', 'band', 'notch'];

function driveGain(drive: number): number {
  return 0.5 * 2 ** (DRIVE_OCTAVES * drive);
}

export interface FilterShape {
  readonly kind: number;
  readonly cutoff: number;
  readonly resonance: number;
  readonly steep: boolean;
}

export function filterShape(values: Float32Array, reals: Reals): FilterShape {
  return {
    kind: reals.position(values, TYPE),
    cutoff: reals.at(values, CUTOFF),
    resonance: Math.min(1, Math.max(0, values[RESONANCE] ?? 0)),
    steep: reals.position(values, SLOPE) === 1,
  };
}

function gainAt(kind: number, steep: boolean, resonance: number, damping: number, w: number, wLadder: number): number {
  if (kind === LADDER) return ladderAt(wLadder, LADDER_FEEDBACK * LADDER_RESONANCE_REACH * resonance);
  const output = OUTPUTS[kind] ?? 'low';
  const once = stateVariableAt(w, damping, output);
  return steep ? once * stateVariableAt(w, FLAT_DAMPING, output) : once;
}

export function filterGain(shape: FilterShape, hz: number): number {
  return gainAt(
    shape.kind,
    shape.steep,
    shape.resonance,
    dampingOf(shape.resonance),
    probeTan(hz, SAMPLE_RATE) / cutoffTan(shape.cutoff, SAMPLE_RATE),
    probeTan(hz, LADDER_RATE) / cutoffTan(shape.cutoff, LADDER_RATE),
  );
}

export function filterWave(param: number, values: Float32Array, phase: number): number {
  const sine = Math.sin(phase * TAU);
  const gain = driveGain(param === DRIVE ? (values[DRIVE] ?? 0) : 0);
  return softClip(sine * gain) / softClip(gain);
}

export const filterResponse: Response = (param, values, reals, hz) =>
  param === TYPE || param === SLOPE ? filterGain(filterShape(values, reals), hz) : 1;

export class FilterGraphic extends Drawing {
  private readonly reals: Reals;
  private readonly horizon = new Float32Array(COLUMNS + 1);
  private readonly columnTan = new Float64Array(COLUMNS + 1);
  private readonly ladderColumnTan = new Float64Array(COLUMNS + 1);
  private damping = FLAT_DAMPING;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
    for (let column = 0; column <= COLUMNS; column++) {
      const hz = LOW_HZ * 2 ** ((column / COLUMNS) * OCTAVES);
      this.columnTan[column] = probeTan(hz, SAMPLE_RATE);
      this.ladderColumnTan[column] = probeTan(hz, LADDER_RATE);
    }
  }

  private columnGain(shape: FilterShape, resonance: number, column: number, tuned: number, ladderTuned: number): number {
    return gainAt(
      shape.kind,
      shape.steep,
      resonance,
      this.damping,
      (this.columnTan[column] ?? 0) / tuned,
      (this.ladderColumnTan[column] ?? 0) / ladderTuned,
    );
  }

  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const shape = filterShape(values, this.reals);
    const tuned = cutoffTan(shape.cutoff, SAMPLE_RATE);
    const ladderTuned = cutoffTan(shape.cutoff, LADDER_RATE);
    const cutoff = Math.log2(shape.cutoff / LOW_HZ);
    const drive = values[DRIVE] ?? 0;
    const sounding = isSounding(telemetry);
    const left = width * 0.06;
    const span = width * 0.88;
    const floor = height * 0.75;
    const tall = height * 0.38;
    const cutoffX = left + span * (cutoff / OCTAVES);

    this.strata(ctx, drive, telemetry, sounding);
    this.horizon.fill(height);
    let summit = floor;
    for (let ridge = 0; ridge < RIDGES; ridge++) {
      const depth = ridge / (RIDGES - 1);
      const base = floor - depth * height * 0.24;
      const behind = shape.resonance * (1 - depth * 0.75);
      this.damping = dampingOf(behind);
      let zone = -1;
      let drawing = false;
      ctx.beginPath();
      for (let column = 0; column <= COLUMNS; column++) {
        const share = column / COLUMNS;
        const away = share * OCTAVES - cutoff;
        const gain = this.columnGain(shape, behind, column, tuned, ladderTuned);
        const db = Math.max(FLOOR_DB, 20 * Math.log10(Math.max(gain, 1e-6)));
        const rise = 1 - db / FLOOR_DB;
        const ripple = Math.sin(share * 19 + ridge * 0.9) * 2.2 * depth;
        const shimmer = sounding
          ? scopeAt(telemetry, share * 0.9) * Math.min(1, rise) * height * 0.035 * (1 - depth)
          : 0;
        const x = left + share * span;
        const y = base - (rise * tall + ripple) * (1 - depth * 0.3) - shimmer;
        const here = Math.abs(away) < PEAK_OCTAVES ? 1 : 0;
        if (here !== zone) {
          if (zone >= 0) {
            if (drawing && y < (this.horizon[column] ?? height)) ctx.lineTo(x, y);
            this.ridgeInk(ctx, zone, ridge, depth);
            ctx.stroke();
            ctx.beginPath();
            if (drawing) ctx.moveTo(x, y);
          }
          zone = here;
        }
        const visible = y < (this.horizon[column] ?? height);
        if (visible) {
          this.horizon[column] = y;
          if (drawing) ctx.lineTo(x, y);
          else ctx.moveTo(x, y);
          if (ridge === 0 && here === 1) summit = Math.min(summit, y);
        }
        drawing = visible;
      }
      this.ridgeInk(ctx, zone, ridge, depth);
      ctx.stroke();
    }

    this.damping = dampingOf(shape.resonance);
    this.faces(ctx, shape, floor, tall, tuned, ladderTuned);
    this.pen(ctx, 'ochre', 1, 1.5);
    ctx.setLineDash(DASH);
    this.line(ctx, cutoffX, summit, cutoffX, floor + 14);
    ctx.setLineDash(SOLID);
    this.mark(ctx, 1, 'ochre', cutoffX, floor + 20);
    this.mark(ctx, 2, 'terracotta', cutoffX, summit - height * 0.16 - 12);
    this.mark(ctx, 0, 'sage', left + 4, height * 0.1);
    this.passing(ctx, shape.kind, left + 20, height * 0.1);
  }

  private faces(
    ctx: Pen,
    shape: FilterShape,
    floor: number,
    tall: number,
    tuned: number,
    ladderTuned: number,
  ): void {
    for (let face = 1; face < FACES; face++) {
      const share = 1 - face / FACES;
      this.pen(ctx, face % 3 === 0 ? 'ochre' : 'sage', 0.12 + share * 0.4, 1);
      ctx.beginPath();
      for (let column = 0; column <= COLUMNS; column += 2) {
        const at = column / COLUMNS;
        const gain = this.columnGain(shape, shape.resonance, column, tuned, ladderTuned);
        const rise = 1 - Math.max(FLOOR_DB, 20 * Math.log10(Math.max(gain, 1e-6))) / FLOOR_DB;
        const ripple = Math.sin(at * 23 + face * 1.3) * 1.6 * rise;
        const x = this.width * (0.06 + at * 0.88);
        const y = floor - rise * tall * share - ripple;
        if (column === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
  }

  private ridgeInk(ctx: Pen, zone: number, ridge: number, depth: number): void {
    const front = ridge === 0;
    const ink = zone === 1 ? 'terracotta' : ridge % 3 === 2 ? 'ochre' : 'sage';
    this.pen(ctx, ink, front ? 1 : 0.85 - depth * 0.5, front ? 1.75 : 1);
  }

  private passing(ctx: Pen, kind: number, x: number, y: number): void {
    this.pen(ctx, 'sage', 1, 1.5);
    for (let bar = 0; bar < 9; bar++) {
      const share = bar / 8;
      const passes =
        kind === HIGH_PASS
          ? share > 0.45
          : kind === BAND_PASS
            ? Math.abs(share - 0.5) < 0.2
            : kind === NOTCH
              ? Math.abs(share - 0.5) > 0.2
              : share < 0.55;
      const tall = passes ? 6 : 1;
      this.line(ctx, x + bar * 6, y - tall, x + bar * 6, y + tall);
    }
  }

  private strata(
    ctx: Pen,
    drive: number,
    telemetry: Levels,
    sounding: boolean,
  ): void {
    const { width, height } = this;
    const left = width * 0.06;
    const span = width * 0.88;
    const swell = sounding ? 1 + Math.min(0.4, telemetry.track) : 1;
    const gain = driveGain(drive);

    for (let layer = 0; layer < STRATA; layer++) {
      const depth = layer / (STRATA - 1);
      this.pen(ctx, 'slate', 0.95 - depth * 0.6, layer === 0 ? 1.5 : 1);
      ctx.beginPath();
      for (let column = 0; column <= COLUMNS; column += 2) {
        const share = column / COLUMNS;
        const wave = softClip(Math.sin(share * TAU * 9 + depth) * gain) / softClip(gain);
        const x = left + share * span;
        const y =
          height * (0.83 + depth * 0.12) - wave * height * (0.004 + drive * 0.022) * swell;
        if (column === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    this.mark(ctx, 3, 'slate', left - 14, height * 0.83);
  }
}
