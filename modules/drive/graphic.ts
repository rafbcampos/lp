import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { DASH, Reals, type Response, SOLID, gainOf, lowPass } from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const DRIVE = 0;
const TONE = 2;
const OUTPUT = 3;
const TYPE = 5;

const TUBE = 1;
const CONSOLE = 2;
const TAU = Math.PI * 2;
const TAPE_INPUT = [Math.SQRT1_2 / 2, 0.85];
const TUBE_INPUT: readonly [number, number] = [0.5, 1];
const FUZZ_CEILING = 0.52;
const FUZZ_MAKEUP = 1 / FUZZ_CEILING;
const TAPE_LIMIT = 2.305929007734908;
const CURVE_POINTS = 120;
const RESPONSE_POINTS = 100;
const LOW_HZ = 20;
const OCTAVES = Math.log2(1_000);

export const driveMark = 'M3 16c4 0 5-8 9-8s5 8 9 8';

function tapeSaturate(x: number): number {
  const at = Math.min(TAPE_LIMIT, Math.max(-TAPE_LIMIT, x));
  const two = at * at;
  return at - (at * two) / 6 + (at * two * two) / 69 - (at * two ** 3) / 2530.08 + (at * two ** 4) / 224985.6;
}

function tubeSaturate(x: number, drive: number): number {
  const power = Math.floor(9 * (1 - drive) + 1);
  const input = TUBE_INPUT[0] + (TUBE_INPUT[1] - TUBE_INPUT[0]) * drive;
  const lift = 1 + 1 / power;
  const scaling = 1 / (power + 1);
  let y = Math.min(1, Math.max(-1, x * Math.min(1, input))) / power;
  const sharpen = -y > 0 ? 1 + Math.sqrt(-y) : 1 - Math.sqrt(y);
  y = (y - y * Math.abs(y) * sharpen * 0.25) * power;
  const factor = Math.abs(y) ** (power + 1) * Math.sign(y) * scaling;
  y = (y - factor) * lift;
  y -= y * Math.abs(y) * scaling;
  const smallSignal = Math.min(1, input) * lift * FUZZ_MAKEUP;
  return (Math.min(FUZZ_CEILING, Math.max(-FUZZ_CEILING, y)) * FUZZ_MAKEUP) / smallSignal;
}

function consoleSaturate(x: number, drive: number): number {
  const trim = gainOf(-6 + 21 * drive);
  const clipped = Math.min(1, Math.max(-1, x * trim));
  return (clipped - clipped ** 5 * 0.1768) / trim;
}

export function saturate(kind: number, drive: number, x: number): number {
  switch (kind) {
    case TUBE:
      return tubeSaturate(x, drive);
    case CONSOLE:
      return consoleSaturate(x, drive);
    default: {
      const input = (TAPE_INPUT[0] ?? 0) + ((TAPE_INPUT[1] ?? 0) - (TAPE_INPUT[0] ?? 0)) * drive;
      const gain = (2 * input) ** 2;
      return tapeSaturate(x * gain) / gain;
    }
  }
}

export function driveWave(_param: number, values: Float32Array, phase: number): number {
  const kind = Math.round((values[TYPE] ?? 0) * 2);
  return saturate(kind, values[DRIVE] ?? 0, 2 * Math.sin(phase * TAU));
}

export const driveResponse: Response = (param, values, reals, hz) =>
  param === TONE ? lowPass(hz, reals.at(values, TONE)) : 1;

export class DriveGraphic extends Drawing {
  private readonly reals: Reals;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(ctx: Pen, values: Float32Array, telemetry: Levels): void {
    const kind = this.reals.position(values, TYPE);
    const drive = values[DRIVE] ?? 0;
    const level = gainOf(this.reals.at(values, OUTPUT));
    this.transfer(ctx, kind, drive, level, telemetry);
    this.response(ctx, this.reals.at(values, TONE));
  }

  private transfer(ctx: Pen, kind: number, drive: number, level: number, telemetry: Levels): void {
    const { width, height } = this;
    const x = width * 0.5;
    const y = height * 0.38;
    const reach = Math.min(height * 0.28, width * 0.3);
    const tall = (reach * Math.min(level, 4)) / 2;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, x - reach, y, x + reach, y);
    this.line(ctx, x, y - reach, x, y + reach);
    ctx.setLineDash(DASH);
    this.line(ctx, x - reach, y + reach / 2, x + reach, y - reach / 2);
    ctx.setLineDash(SOLID);
    this.pen(ctx, 'sage', 1, 2);
    ctx.beginPath();
    let kneeX = x;
    let kneeY = y;
    for (let point = 0; point <= CURVE_POINTS; point++) {
      const input = (point / CURVE_POINTS) * 4 - 2;
      const output = saturate(kind, drive, input);
      const px = x + (input / 2) * reach;
      const py = y - output * tall;
      if (input <= 1) {
        kneeX = px;
        kneeY = py;
      }
      if (point === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.stroke();
    this.mark(ctx, 0, 'sage', x - reach - 12, y);
    this.mark(ctx, 1, 'ochre', kneeX, kneeY - 14);
    this.mark(ctx, 3, 'slate', x + reach + 12, y - tall);
    const heard = isSounding(telemetry) ? 2 * scopeAt(telemetry, 0.2) : 0;
    this.pen(ctx, 'ink', 1, 1.5);
    this.dot(ctx, x + (heard / 2) * reach, y - saturate(kind, drive, heard) * tall, 3.5);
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
