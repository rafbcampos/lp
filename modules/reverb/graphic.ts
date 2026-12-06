import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { Reals, type Response } from '../../web/src/ui/illustration/curves.ts';
import { reverbRings } from '../../web/src/generated/shapes.ts';
import { measuredSeconds } from '../../web/src/ui/illustration/measured.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { scopeAt } from '../../web/src/ui/illustration/ink.ts';
import { Pulse } from '../../web/src/ui/illustration/pulse.ts';

const PREDELAY = 0;
const SIZE = 3;
const DECAY = 4;
const TONE = 9;

const RATE = 48_000;
const SQRT_OVERALL_SCALE = 1.0432810619146022;
const DARKEST_MULCH = 1;
const BRIGHTEST_MULCH = 0.15;

const TAU = Math.PI * 2;
const MOST_ARCHES = 24;
const ARCH_POINTS = 44;
const STONES = 17;
const SECONDS_SHOWN = 4;
const SIXTY_DB = 6.908;
const TAIL_POINTS = 170;
const WAVE_MS = 1_300;

export const reverbMark = 'M4 20v-8a8 8 0 0 1 16 0v8M8.5 20v-7a3.5 3.5 0 0 1 7 0v7';

function onePole(hz: number, keep: number): number {
  const w = (TAU * hz) / RATE;
  return Math.hypot(1 - keep * Math.cos(w), keep * Math.sin(w));
}

function toneGain(hz: number, tone: number): number {
  const mulch = DARKEST_MULCH + (BRIGHTEST_MULCH - DARKEST_MULCH) * tone;
  const lowpass = (1 - mulch * 0.75) / SQRT_OVERALL_SCALE;
  const highpass = (0.007 + mulch * 0.022) / SQRT_OVERALL_SCALE;
  const keep = 1 - highpass;
  const lowRemoved = (keep * 2 * Math.abs(Math.sin((Math.PI * hz) / RATE))) / onePole(hz, keep);
  return (lowpass / onePole(hz, 1 - lowpass)) * lowRemoved;
}

export function decaySeconds(values: Float32Array): number {
  return measuredSeconds(reverbRings, values, SIZE, DECAY);
}

export const reverbResponse: Response = (param, values, _reals, hz) =>
  param === TONE ? toneGain(hz, values[TONE] ?? 0) : 1;

export class ReverbGraphic extends Drawing {
  private readonly reals: Reals;
  private readonly pulse = new Pulse();
  private heardHits = 0;
  private front = WAVE_MS;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const predelay = values[PREDELAY] ?? 0;
    const size = values[SIZE] ?? 0;
    const decay = values[DECAY] ?? 0;
    const damping = 1 - (values[TONE] ?? 0);
    this.pulse.hear(telemetry.track, this.step);
    this.front = Math.min(WAVE_MS, this.front + this.step);
    if (this.pulse.hits !== this.heardHits) {
      this.heardHits = this.pulse.hits;
      this.front = 0;
    }
    this.vault(ctx, predelay, size, decay, damping, telemetry);
    this.tail(ctx, values, damping, telemetry);
  }

  private vault(
    ctx: Pen,
    predelay: number,
    size: number,
    decay: number,
    damping: number,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const centre = width / 2;
    const eye = height * 0.52;
    const floor = height * 0.77;
    const half = Math.min(width * 0.45, height * 1.1) * (0.42 + size * 0.58);
    const crown = height * (0.4 + size * 0.34);
    const arches = Math.round(5 + decay * (MOST_ARCHES - 5));
    const gap = 0.05 + predelay * 2.4;
    const bright = 1 - damping;
    const wave = (this.front / WAVE_MS) * (arches + 3);

    const last = 1 / (1 + (gap + (arches - 1) * 0.36));
    this.pen(ctx, 'hair', 1, 1);
    const backFloor = eye + (floor - eye) * last;
    this.line(ctx, centre - half, floor, centre - half * last, backFloor);
    this.line(ctx, centre + half, floor, centre + half * last, backFloor);

    for (let arch = arches - 1; arch >= 0; arch--) {
      const deep = 1 / (1 + gap + arch * 0.36);
      const share = arch / Math.max(1, arches - 1);
      const near = this.front < WAVE_MS ? Math.max(0, 1 - Math.abs(arch - wave) / 1.6) : 0;
      const swell = 1 + near * 0.025;
      const ink = arch === 0 ? 'ochre' : arch % 3 === 1 ? 'terracotta' : arch % 3 === 2 ? 'ochre' : 'sage';
      this.pen(ctx, ink, Math.min(1, 0.95 - share * 0.5 + near * 0.4), arch === 0 || near > 0.4 ? 1.75 : 1.1);
      this.arch(ctx, centre, eye, floor, half * deep * swell, crown * swell, deep);
      const detail = Math.min(1, Math.max(0, (bright * 1.15 - share) * 4));
      if (detail > 0) this.stones(ctx, centre, eye, floor, half * deep * swell, crown * swell, deep, detail);
    }

    const ring = scopeAt(telemetry, 0.25) * Math.min(1, telemetry.track * 4) * 8;
    this.pen(ctx, 'sage', 1, 1.5);
    this.line(ctx, centre, floor, centre, floor - 18 + ring * 0.4);
    for (let circle = 1; circle <= 3; circle++) {
      this.pen(ctx, 'sage', 1 - circle * 0.22, 1.25);
      ctx.beginPath();
      ctx.ellipse(centre, floor, circle * 11 + Math.abs(ring), (circle * 11 + Math.abs(ring)) * 0.26, 0, 0, TAU);
      ctx.stroke();
    }
    const first = 1 / (1 + gap);
    const firstFloor = eye + (floor - eye) * first;
    this.pen(ctx, 'sage', 1, 1.5);
    this.line(ctx, centre + 46, floor, centre + 46 * first, firstFloor);
    this.mark(ctx, 0, 'ochre', centre, eye - crown * first + (floor - eye) * first - 12);
    this.mark(ctx, 1, 'terracotta', centre, backFloor + 2);
    this.mark(ctx, 2, 'slate', centre - half * first - 18, eye + (floor - eye) * first - crown * first * 0.35);
    this.mark(ctx, 3, 'sage', centre + 60, (floor + firstFloor) / 2);
  }

  private arch(
    ctx: Pen,
    centre: number,
    eye: number,
    floor: number,
    half: number,
    crown: number,
    deep: number,
  ): void {
    const base = eye + (floor - eye) * deep;
    const tall = crown * deep;
    ctx.beginPath();
    ctx.moveTo(centre - half, base);
    for (let point = 0; point <= ARCH_POINTS; point++) {
      const turn = Math.PI * (1 - point / ARCH_POINTS);
      ctx.lineTo(centre + Math.cos(turn) * half, base - tall * 0.42 - Math.sin(turn) * tall * 0.58);
    }
    ctx.lineTo(centre + half, base);
    ctx.stroke();
  }

  private stones(
    ctx: Pen,
    centre: number,
    eye: number,
    floor: number,
    half: number,
    crown: number,
    deep: number,
    detail: number,
  ): void {
    const base = eye + (floor - eye) * deep;
    const tall = crown * deep;
    const out = 1 + 0.06 * detail;
    this.pen(ctx, 'slate', 0.75 * detail, 1);
    ctx.beginPath();
    for (let stone = 0; stone <= STONES; stone++) {
      const turn = (Math.PI * stone) / STONES;
      const x = Math.cos(turn) * half;
      const y = Math.sin(turn) * tall * 0.58;
      ctx.moveTo(centre + x, base - tall * 0.42 - y);
      ctx.lineTo(centre + x * out, base - tall * 0.42 - y * out);
    }
    ctx.stroke();
  }

  private tail(
    ctx: Pen,
    values: Float32Array,
    damping: number,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const left = width * 0.08;
    const span = width * 0.84;
    const base = height * 0.96;
    const tall = height * 0.11;
    const wait = this.reals.at(values, PREDELAY);
    const seconds = decaySeconds(values);
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, base, left + span, base);
    for (let second = 0; second <= SECONDS_SHOWN; second++) {
      const x = left + (second / SECONDS_SHOWN) * span;
      this.line(ctx, x, base, x, base + 5);
    }
    this.pen(ctx, 'sage', 1, 1.75);
    this.line(ctx, left, base, left + (wait / SECONDS_SHOWN) * span, base);
    this.line(ctx, left, base, left, base - tall);
    const shake = Math.min(1, telemetry.track * 3);
    this.pen(ctx, 'slate', 0.75, 1);
    ctx.beginPath();
    for (let point = 0; point <= TAIL_POINTS; point++) {
      const at = (point / TAIL_POINTS) * SECONDS_SHOWN;
      if (at < wait) continue;
      const loud = Math.exp((-SIXTY_DB * (at - wait)) / seconds);
      const grain = 0.25 + 0.75 * Math.abs(Math.sin(point * 12.9898));
      const dull = 1 - damping * Math.min(1, (at - wait) / seconds) * 0.8;
      const x = left + (at / SECONDS_SHOWN) * span;
      const reach = tall * loud * grain * dull * (0.85 + shake * 0.15 * scopeAt(telemetry, point / TAIL_POINTS));
      ctx.moveTo(x, base);
      ctx.lineTo(x, base - reach);
    }
    ctx.stroke();
    this.pen(ctx, 'terracotta', 1, 1.75);
    ctx.beginPath();
    let drawing = false;
    for (let point = 0; point <= TAIL_POINTS; point++) {
      const at = (point / TAIL_POINTS) * SECONDS_SHOWN;
      if (at < wait) continue;
      const x = left + (at / SECONDS_SHOWN) * span;
      const y = base - tall * Math.exp((-SIXTY_DB * (at - wait)) / seconds);
      if (drawing) ctx.lineTo(x, y);
      else ctx.moveTo(x, y);
      drawing = true;
    }
    ctx.stroke();
  }
}
