import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { DASH, Reals, type Response, SOLID } from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding } from '../../web/src/ui/illustration/ink.ts';
import { Pulse } from '../../web/src/ui/illustration/pulse.ts';

const TIME = 0;
const REPEATS = 1;
const PING_PONG = 2;
const TONE = 3;
const WOBBLE = 6;

const RATE = 48_000;
const GOLDEN_RATIO = (1 + Math.sqrt(5)) / 2;
const WORN_FREQUENCY = 0.25;
const NEW_FREQUENCY = 0.6;
const WORN_RESONANCE = 0.6;
const NEW_RESONANCE = 0.15;

const TAU = Math.PI * 2;
const DIVISION_BEATS = [1 / 8, 1 / 6, 1 / 4, 1 / 3, 3 / 8, 1 / 2, 2 / 3, 3 / 4, 1, 3 / 2, 2];
const BEATS_SHOWN = 4;
const MOST_FEEDBACK = 0.98;
const MOST_ECHOES = 32;
const FAINTEST = 0.04;
const FLATTEN = 0.3;
const FLIGHT_MS = 2_200;
const LAPS = 4;

export const delayMark = 'M4 19V5M10 19V9M16 19v-6M21 19v-3';

function bandPass(hz: number, centre: number, sharpness: number): number {
  const ratio = Math.tan((Math.PI * Math.min(hz, RATE * 0.499)) / RATE) / Math.tan(Math.PI * centre);
  const band = ratio / sharpness;
  return band / Math.hypot(1 - ratio * ratio, band);
}

export function firstEchoGain(hz: number, tone: number): number {
  const frequency = WORN_FREQUENCY + (NEW_FREQUENCY - WORN_FREQUENCY) * tone;
  const sharpness = (WORN_RESONANCE + (NEW_RESONANCE - WORN_RESONANCE) * tone) ** 2 + 0.01;
  const centre = frequency ** 3 * 0.4 + 0.0001;
  return bandPass(hz, centre, sharpness) * bandPass(hz, centre, sharpness * GOLDEN_RATIO);
}

export const delayResponse: Response = (param, values, _reals, hz) =>
  param === TONE ? firstEchoGain(hz, values[TONE] ?? 0) : 1;

export class DelayGraphic extends Drawing {
  private readonly reals: Reals;
  private readonly pulse = new Pulse();
  private heardHits = 0;
  private flight = FLIGHT_MS;
  private drift = 0;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const beats = DIVISION_BEATS[this.reals.position(values, TIME)] ?? 1;
    const feedback = (values[REPEATS] ?? 0) * MOST_FEEDBACK;
    const sway = (values[PING_PONG] ?? 0) * height * 0.1;
    const tone = values[TONE] ?? 1;
    this.pulse.hear(telemetry.track, this.step);
    this.flight = Math.min(FLIGHT_MS, this.flight + this.step);
    if (this.pulse.hits !== this.heardHits) {
      this.heardHits = this.pulse.hits;
      this.flight = 0;
    }
    const left = width * 0.09;
    const span = width * 0.85;
    const water = height * 0.7;
    const perEcho = (beats / BEATS_SHOWN) * span;
    const flown = this.flight / FLIGHT_MS;
    const stone = left + flown * span;

    const wobble = values[WOBBLE] ?? 0;
    this.lake(ctx, left, span, water, wobble, telemetry);
    let shown = 0;
    let strongest = 0;
    for (let echo = 0; echo < MOST_ECHOES; echo++) {
      const x = left + echo * perEcho;
      const force = echo < 2 ? 1 : feedback ** (echo - 1);
      if (x > left + span || force < FAINTEST || (feedback === 0 && echo > 1)) break;
      const side = echo === 0 ? 0 : echo % 2 === 1 ? -1 : 1;
      const y = water + side * sway;
      const reached = Math.max(0, 1 - Math.abs(stone - x) / 46) * (flown < 1 ? 1 : 0);
      this.rings(ctx, x, y, force, tone, perEcho, reached, side);
      this.echo(ctx, x, y, force, echo === 0);
      const next = x + perEcho;
      const nextForce = echo < 1 ? 1 : feedback ** echo;
      if (next <= left + span && nextForce >= FAINTEST) {
        const nextSide = echo % 2 === 0 ? -1 : 1;
        this.leap(ctx, x, y, next, water + nextSide * sway, nextForce, stone, flown);
      }
      shown = echo;
      if (echo === 1) strongest = x;
    }
    this.legend(ctx, left, perEcho, water, sway, strongest, shown);
  }

  private lake(
    ctx: Pen,
    left: number,
    span: number,
    water: number,
    wobble: number,
    telemetry: Levels,
  ): void {
    const { height } = this;
    const swell = isSounding(telemetry) ? Math.min(3, telemetry.track * 8) : 0;
    this.drift = (this.drift + this.step * 0.002 * (1 + swell)) % TAU;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, water, left + span, water);
    for (let beat = 0; beat <= BEATS_SHOWN; beat++) {
      const x = left + (beat / BEATS_SHOWN) * span;
      this.line(ctx, x, height * 0.93, x, height * 0.93 + 8);
    }
    this.line(ctx, left, height * 0.93, left + span, height * 0.93);
    for (let lap = 0; lap < LAPS; lap++) {
      this.pen(ctx, 'slate', 0.22, 1);
      ctx.beginPath();
      for (let point = 0; point <= 80; point++) {
        const share = point / 80;
        const x = left + share * span;
        const waver = wobble * wobble * height * 0.05 * Math.sin(share * 7 + lap + this.drift);
        const y =
          water + (lap - 1.5) * height * 0.07 + Math.sin(share * 26 + lap * 2) * (1 + swell) + waver;
        if (point === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    const tapeTop = water - height * 0.105 + wobble * wobble * height * 0.05 * Math.sin(this.drift);
    this.mark(ctx, 3, 'slate', left + span + 12, tapeTop);
  }

  private rings(
    ctx: Pen,
    x: number,
    y: number,
    force: number,
    tone: number,
    perEcho: number,
    reached: number,
    side: number,
  ): void {
    const count = 2 + Math.round(tone * 7);
    const reach = Math.min(Math.max(18, perEcho * 0.46), this.height * 0.2) * (0.35 + force * 0.65);
    for (let ring = 1; ring <= count; ring++) {
      const share = ring / count;
      const radius = reach * share * (1 + reached * 0.14);
      const hue = side === 0 ? 'ochre' : ring === count ? 'terracotta' : 'slate';
      this.pen(ctx, hue, (0.95 - share * 0.6) * (0.35 + force * 0.65) + reached * 0.2, ring === count || reached > 0.5 ? 1.5 : 1);
      ctx.beginPath();
      ctx.ellipse(x, y, radius, radius * FLATTEN, 0, 0, TAU);
      ctx.stroke();
    }
  }

  private echo(
    ctx: Pen,
    x: number,
    y: number,
    force: number,
    first: boolean,
  ): void {
    this.pen(ctx, first ? 'ochre' : 'sage', 1, 1.75);
    this.line(ctx, x, y, x, y - force * this.height * 0.16);
    const foot = this.height * 0.93;
    this.pen(ctx, first ? 'ochre' : 'sage', 1, 1.75);
    this.line(ctx, x, foot, x, foot - force * this.height * 0.045);
  }

  private leap(
    ctx: Pen,
    fromX: number,
    fromY: number,
    toX: number,
    toY: number,
    force: number,
    stone: number,
    flown: number,
  ): void {
    const tall = this.height * 0.44 * force ** 0.8;
    this.pen(ctx, 'ochre', 0.35 + force * 0.65, 1.5);
    ctx.beginPath();
    for (let point = 0; point <= 24; point++) {
      const share = point / 24;
      const x = fromX + (toX - fromX) * share;
      const y = fromY + (toY - fromY) * share - 4 * share * (1 - share) * tall;
      if (point === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
    if (flown >= 1 || stone < fromX || stone > toX) return;
    const share = (stone - fromX) / (toX - fromX);
    this.pen(ctx, 'ink', 1, 1.75);
    this.dot(ctx, stone, fromY + (toY - fromY) * share - 4 * share * (1 - share) * tall, 5);
  }

  private legend(
    ctx: Pen,
    left: number,
    perEcho: number,
    water: number,
    sway: number,
    first: number,
    shown: number,
  ): void {
    const { width, height } = this;
    const axis = height * 0.93;
    const lastX = left + shown * perEcho;
    this.mark(ctx, 0, 'sage', left + perEcho, axis - height * 0.045 - 14);
    this.mark(ctx, 1, 'ochre', left + perEcho / 2, water - height * 0.44 - sway / 2 - 12);
    this.pen(ctx, 'terracotta', 1, 1.5);
    const side = width * 0.055;
    ctx.setLineDash(DASH);
    this.line(ctx, side, water - sway, Math.max(side, first), water - sway);
    ctx.setLineDash(SOLID);
    this.line(ctx, side, water - sway, side, water + sway);
    this.mark(ctx, 2, 'terracotta', Math.min(width - 16, lastX + 30), water + height * 0.12);
  }
}
