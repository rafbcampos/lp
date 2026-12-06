import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { Reals } from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const RATIO = 0;
const AMOUNT = 1;
const FEEDBACK = 2;
const SUB = 3;

const TAU = Math.PI * 2;
const POINTS = 240;
const CYCLES = 2;
const MOST_INDEX = 2;
const ROUGHNESS = 0.25;

const MODULATOR_LINE = 0;
const OUTPUT_LINE = 1;
const SCOPE_LINE = 2;
const SUB_LINE = 3;

function modulatorAt(phase: number, ratio: number, feedback: number): number {
  const turn = phase * ratio * TAU;
  return Math.sin(turn + feedback * feedback * ROUGHNESS * TAU * Math.sin(turn));
}

export function fmWave(values: Float32Array, ratio: number, phase: number): number {
  const amount = values[AMOUNT] ?? 0;
  const index = MOST_INDEX * amount * amount;
  const modulator = modulatorAt(phase, ratio, values[FEEDBACK] ?? 0);
  return Math.sin(phase * TAU + index * TAU * modulator);
}

export class FmGraphic extends Drawing {
  private readonly ratios: readonly number[];
  private readonly reals: Reals;
  private values: Float32Array = new Float32Array(0);
  private telemetry: Levels | undefined;
  private ratio = 1;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
    const labels = module.params.find((param) => param.param === RATIO)?.labels ?? [];
    this.ratios = labels.map((label) => Number.parseFloat(label));
  }

  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const ratio = this.ratios[this.reals.position(values, RATIO)] ?? 1;
    this.values = values;
    this.telemetry = telemetry;
    this.ratio = ratio;
    const left = width * 0.1;
    const right = width * 0.94;
    const span = right - left;
    const sounding = isSounding(telemetry);

    const top = height * 0.17;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, top, right, top);
    this.pen(ctx, 'sage', 1, 1.5);
    this.trace(ctx, left, span, top, height * 0.07, MODULATOR_LINE);
    this.mark(ctx, 0, 'sage', left - 16, top);
    this.mark(ctx, 2, 'terracotta', right + 10, top - height * 0.07);

    const middle = height * 0.5;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, middle, right, middle);
    this.pen(ctx, 'ochre', 1, 2);
    this.trace(ctx, left, span, middle, height * 0.2, OUTPUT_LINE);
    if (sounding) {
      this.pen(ctx, 'ink', 0.35, 1);
      this.trace(ctx, left, span, middle, height * 0.2, SCOPE_LINE);
    }
    this.mark(ctx, 1, 'ochre', left - 16, middle);

    const sub = values[SUB] ?? 0;
    const bottom = height * 0.84;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, bottom, right, bottom);
    this.pen(ctx, 'slate', 0.3 + sub * 0.7, 1.5);
    this.trace(ctx, left, span, bottom, height * 0.08 * sub, SUB_LINE);
    this.mark(ctx, 3, 'slate', left - 16, bottom);
  }

  private trace(
    ctx: Pen,
    left: number,
    span: number,
    middle: number,
    reach: number,
    line: number,
  ): void {
    ctx.beginPath();
    for (let point = 0; point <= POINTS; point++) {
      const share = point / POINTS;
      const x = left + share * span;
      const y = middle - this.at(line, share) * reach;
      if (point === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }

  private at(line: number, share: number): number {
    switch (line) {
      case MODULATOR_LINE:
        return modulatorAt(share * CYCLES, this.ratio, this.values[FEEDBACK] ?? 0);
      case OUTPUT_LINE:
        return fmWave(this.values, this.ratio, share * CYCLES);
      case SCOPE_LINE:
        return this.telemetry === undefined ? 0 : scopeAt(this.telemetry, share);
      default:
        return Math.sin(share * CYCLES * Math.PI);
    }
  }
}
