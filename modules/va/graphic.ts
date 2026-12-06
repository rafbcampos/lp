import {
  emptyPalette,
  type Levels,
  type ModuleGraphic,
  type ModuleParams,
  type Palette,
  type Pen,
} from '../../web/src/ui/illustration/illustration.ts';
import { drawMarker, isSounding, pinned, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const SHAPE = 0;
const SECOND_SHAPE = 1;
const SECOND_PITCH = 3;
const DETUNE = 4;
const MIX = 5;
const SUB = 6;
const SUB_TONE = 7;
const WIDTH = 12;
const SYNC = 14;
const OSCILLATORS = 15;

const TAU = Math.PI * 2;
const RIDGES = 22;
const COLUMNS = 180;
const STRATA = 7;
const WINDS = 6;
const CREST_CYCLES = 4;
const SKY_CYCLES = 3;
const MAX_STEP_MS = 100;

const SUPERSAW_OFFSETS = [-0.11, -0.063, -0.0195, 0, 0.0199, 0.0622, 0.1075];

function turnOf(phase: number): number {
  return phase - Math.floor(phase);
}

function oscillator(phase: number, shape: number): number {
  const waveshape = Math.min(1, 1.5 * shape);
  const width = Math.min(0.995, Math.max(0.5, 0.5 + (shape - 0.66) * 1.46));
  const square = Math.max(waveshape - 0.5, 0) * 2;
  const triangle = Math.max(1 - waveshape * 2, 0);
  const turn = turnOf(phase);
  const ramp = turn < width ? turn / width : 1 - (turn - width) / (1 - width);
  let value = turn;
  value += ((turn < width ? 0 : 1) - value) * square;
  value += (ramp - value) * triangle;
  return 2 * value - 1;
}

function variableSaw(phase: number, knob: number): number {
  const morph = knob * 0.85;
  const width = Math.min(1, Math.max(0.005, (morph < 0.5 ? morph + 0.5 : 1 - (morph - 0.5) * 2) * 1.1));
  const triangle = Math.min(1, Math.max(0, 10 - 21 * morph));
  const turn = turnOf(phase);
  const notch = turn < width ? turn : 1.2;
  const ramp = turn < width ? turn / width : 1 - (turn - width) / (1 - width);
  return (2 * (notch * (1 - triangle) + ramp * triangle) - 1) / 1.2;
}

function synced(phase: number, shape: number, sync: number): number {
  return oscillator(turnOf(phase) * 2 ** ((48 * sync * sync) / 12), shape);
}

function supersaw(phase: number, detune: number): number {
  let sum = 0;
  for (const offset of SUPERSAW_OFFSETS) sum += oscillator(phase * (1 + offset * detune), 1 / 3);
  return sum / SUPERSAW_OFFSETS.length;
}

function subTone(phase: number, tone: number): number {
  const sine = Math.sin(phase * TAU);
  const square = Math.tanh(sine * 12);
  return sine + (square - sine) * tone;
}

export function vaWave(param: number, values: Float32Array, phase: number): number {
  const shape = values[SHAPE] ?? 1 / 3;
  switch (param) {
    case SUB_TONE:
      return subTone(phase, values[SUB_TONE] ?? 0);
    case SECOND_SHAPE:
      return variableSaw(phase, values[SECOND_SHAPE] ?? 0.5);
    case SECOND_PITCH:
      return variableSaw(phase * 2 ** ((values[SECOND_PITCH] ?? 0.5) * 4 - 2), values[SECOND_SHAPE] ?? 0.5);
    case SYNC:
      return synced(phase, shape, values[SYNC] ?? 0);
    case OSCILLATORS:
      return (values[OSCILLATORS] ?? 0) >= 0.5 ? supersaw(phase * 2, values[DETUNE] ?? 0.25) : oscillator(phase, shape);
    default:
      return oscillator(phase, shape);
  }
}


export class VaGraphic implements ModuleGraphic {
  private readonly palette: Palette = emptyPalette();
  private readonly horizon = new Float32Array(COLUMNS + 1);
  private width = 0;
  private height = 0;
  private beat = 0;
  private last = 0;
  private secondShape = 0.5;

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
  }

  setPalette(palette: Palette): void {
    Object.assign(this.palette, palette);
  }

  draw(
    ctx: Pen,
    params: ModuleParams,
    telemetry: Levels,
    time: number,
  ): void {
    const { values } = params;
    const shape = values[SHAPE] ?? 0;
    const detune = values[DETUNE] ?? 0;
    const sub = values[SUB] ?? 0;
    const spread = values[WIDTH] ?? 0;
    const mix = values[MIX] ?? 0.5;
    this.secondShape = values[SECOND_SHAPE] ?? 0.5;
    const sounding = isSounding(telemetry);
    const step = this.last === 0 ? 0 : Math.min(MAX_STEP_MS, time - this.last);
    this.last = time;
    if (sounding) this.beat = (this.beat + (step / 1_000) * detune * 0.5) % 1;

    ctx.clearRect(0, 0, this.width, this.height);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    this.drawWinds(ctx, spread, telemetry, sounding);
    this.drawStrata(ctx, sub, spread, telemetry, sounding);
    this.drawDunes(ctx, shape, mix, detune, spread, telemetry, sounding);
    this.drawCurve(ctx, shape, sub, telemetry, sounding);
  }

  private halfWidth(spread: number): number {
    return this.width * (0.26 + spread * 0.2);
  }

  private drawDunes(
    ctx: Pen,
    shape: number,
    mix: number,
    detune: number,
    spread: number,
    telemetry: Levels,
    sounding: boolean,
  ): void {
    const { width, height, horizon } = this;
    const centre = width / 2;
    const reach = this.halfWidth(spread);
    const front = height * 0.74;
    const back = height * 0.5;
    horizon.fill(height);
    ctx.lineWidth = 1;
    let firstCrest = front;
    let secondCrest = front;
    for (let ridge = 0; ridge < RIDGES; ridge++) {
      const depth = ridge / (RIDGES - 1);
      const base = front + (back - front) * depth;
      const span = reach * (1 - depth * 0.28);
      const tall = height * (0.06 + 0.24 * Math.sin(Math.PI * (0.18 + depth * 0.72)));
      const second = ridge % 2 === 1;
      const slide = second ? detune * 0.42 + this.beat : 0;
      const share = second ? 0.25 + 0.75 * mix : 1 - 0.75 * mix;
      ctx.strokeStyle = second ? this.palette.ochre : this.palette.sage;
      ctx.globalAlpha = 0.95 - depth * 0.35;
      ctx.beginPath();
      let drawing = false;
      for (let slot = 0; slot <= COLUMNS; slot++) {
        const x = centre + (slot / COLUMNS - 0.5) * 2 * reach;
        const across = (x - centre) / span;
        const inside = Math.abs(across) <= 1;
        const along = across / 2 + 0.5;
        const hump = inside ? (1 - across * across) ** 2 : 0;
        const crest = second
          ? variableSaw(along * CREST_CYCLES + slide + depth * 0.5, this.secondShape)
          : oscillator(along * CREST_CYCLES + depth * 0.5, shape);
        const shimmer = sounding ? scopeAt(telemetry, along * 0.9) * 0.16 * (1 - depth) : 0;
        const y = base - tall * hump * share * (0.62 + crest * 0.38 + shimmer);
        const visible = inside && y < (horizon[slot] ?? height);
        if (visible) {
          horizon[slot] = y;
          if (drawing) ctx.lineTo(x, y);
          else ctx.moveTo(x, y);
          if (second) secondCrest = Math.min(secondCrest, y);
          else firstCrest = Math.min(firstCrest, y);
        }
        drawing = visible;
      }
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = this.palette.sage;
    drawMarker(ctx, 0, centre - reach * 0.36, firstCrest - 10);
    ctx.strokeStyle = this.palette.ochre;
    drawMarker(ctx, 1, centre + reach * 0.36, secondCrest - 10);
    ctx.strokeStyle = this.palette.terracotta;
    drawMarker(ctx, 2, centre + (mix - 0.5) * reach * 0.72, Math.min(firstCrest, secondCrest) - 28);
  }

  private drawStrata(
    ctx: Pen,
    sub: number,
    spread: number,
    telemetry: Levels,
    sounding: boolean,
  ): void {
    const { width, height } = this;
    const reach = this.halfWidth(spread);
    const left = width / 2 - reach;
    const top = height * 0.8;
    const gap = (height * 0.15) / STRATA;
    const swell = sounding ? 1 + Math.min(0.5, telemetry.track) : 1;
    ctx.strokeStyle = this.palette.slate;
    for (let line = 0; line < STRATA; line++) {
      const depth = line / (STRATA - 1);
      ctx.globalAlpha = 0.95 - depth * 0.6;
      ctx.lineWidth = line === 0 ? 1.5 : 1;
      ctx.beginPath();
      for (let column = 0; column <= COLUMNS; column += 2) {
        const share = column / COLUMNS;
        const wave = Math.sin(share * (CREST_CYCLES / 2) * TAU + depth * 0.9);
        const y = top + line * gap - wave * sub * height * 0.055 * swell * pinned(share);
        const x = left + share * reach * 2;
        if (column === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1.5;
    drawMarker(ctx, 3, Math.max(12, left - 16), top);
  }

  private drawWinds(
    ctx: Pen,
    spread: number,
    telemetry: Levels,
    sounding: boolean,
  ): void {
    const { width, height } = this;
    const centre = width / 2;
    const reach = width * (0.06 + spread * 0.41);
    const drift = sounding ? (telemetry.peakRight - telemetry.peakLeft) * 12 : 0;
    ctx.strokeStyle = this.palette.inkSoft;
    for (let wind = 0; wind < WINDS; wind++) {
      const lift = wind / (WINDS - 1);
      const y = height * (0.3 + lift * 0.1);
      const span = reach * (0.72 + 0.28 * Math.sin(wind * 2.1));
      const bow = height * (0.015 + spread * 0.05) * (1 - lift);
      ctx.globalAlpha = 0.35 + lift * 0.45;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(centre - span, y + bow);
      ctx.bezierCurveTo(
        centre - span * 0.5 + drift,
        y - bow * 1.6,
        centre + span * 0.35 + drift,
        y + bow * 2,
        centre + span,
        y - bow,
      );
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
  }

  private drawCurve(
    ctx: Pen,
    shape: number,
    sub: number,
    telemetry: Levels,
    sounding: boolean,
  ): void {
    const { width, height } = this;
    const middle = height * 0.16;
    const reach = height * 0.1;
    const left = width * 0.06;
    const right = width * 0.94;
    const from = width * 0.24;
    const to = width * 0.76;
    ctx.strokeStyle = this.palette.hair;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(left, middle);
    ctx.lineTo(from, middle);
    ctx.moveTo(to, middle);
    ctx.lineTo(right, middle);
    ctx.stroke();
    ctx.strokeStyle = sounding ? this.palette.sage : this.palette.inkSoft;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    for (let column = 0; column <= COLUMNS * 2; column++) {
      const share = column / (COLUMNS * 2);
      const value = sounding
        ? scopeAt(telemetry, share)
        : (oscillator(share * SKY_CYCLES, shape) * (1 - sub * 0.35) +

            Math.sin((share * SKY_CYCLES * TAU) / 2) * sub * 0.5) *
          0.8;
      const x = from + share * (to - from);
      const edge = Math.min(1, Math.min(share, 1 - share) * 14);
      const y = middle - value * reach * edge;
      if (column === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }
}
