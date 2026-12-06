import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { Reals, type Response, lowPass } from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const SIZE = 0;
const SUSTAIN = 1;
const DRIFT = 2;
const TONE = 3;
const LOFI = 4;

const TAU = Math.PI * 2;
const RATE = 48_000;
const SQRT_OVERALL_SCALE = 1.0432810619146022;
const DARKEST_BRIGHTNESS = 0.25;
const RINGS = 18;
const RING_POINTS = 64;
const RESPONSE_POINTS = 120;
const LOW_HZ = 20;
const OCTAVES = Math.log2(1_000);

export const spaceMark = 'M4 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M10 7a7 7 0 0 1 0 10M14 4a11 11 0 0 1 0 16';

function smoothing(tone: number): number {
  const brightness = DARKEST_BRIGHTNESS + (1 - DARKEST_BRIGHTNESS) * tone;
  return (brightness + 0.00001) ** 2 / SQRT_OVERALL_SCALE;
}

function onePole(hz: number, a: number): number {
  const w = (TAU * hz) / RATE;
  const keep = 1 - a;
  return a / Math.sqrt(1 - 2 * keep * Math.cos(w) + keep * keep);
}

function toneGain(hz: number, tone: number): number {
  const once = onePole(hz, smoothing(tone));
  return once * once;
}

export const spaceResponse: Response = (param, values, reals, hz) => {
  switch (param) {
    case TONE:
      return toneGain(hz, values[TONE] ?? 0);
    case LOFI:
      return lowPass(hz, RATE / (2 * (reals.position(values, LOFI) + 2)));
    default:
      return 1;
  }
};

export class SpaceGraphic extends Drawing {
  private readonly reals: Reals;
  private travel = 0;
  private sway = 0;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(ctx: Pen, values: Float32Array, telemetry: Levels): void {
    const size = values[SIZE] ?? 0;
    const sustain = values[SUSTAIN] ?? 0;
    const drift = values[DRIFT] ?? 0;
    const tone = values[TONE] ?? 0;
    const stretch = this.reals.position(values, LOFI) + 2;
    const sounding = isSounding(telemetry);
    const speed = drift * drift * drift;
    this.sway = (this.sway + speed * this.step * 0.004) % TAU;
    if (sounding) this.travel = (this.travel + this.step / (400 + size * 1_600)) % 1;
    this.rings(ctx, size, sustain, speed, stretch, telemetry);
    this.response(ctx, tone);
  }

  private rings(
    ctx: Pen,
    size: number,
    sustain: number,
    speed: number,
    stretch: number,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const x = width * 0.12;
    const y = height * 0.42;
    const gap = (width * (0.025 + size * 0.05) * stretch) / 2;
    const fade = 1.2 + sustain * sustain * 14;
    const swell = 1 + Math.min(1, telemetry.track * 3) * 0.08;
    this.pen(ctx, 'sage', 1, 2);
    this.dot(ctx, x, y, 5 * swell);
    let lastSeen = gap;
    for (let ring = 0; ring < RINGS; ring++) {
      const radius = gap * (ring + 1 + this.travel);
      if (radius > width * 0.86) break;
      const alpha = Math.exp(-(ring + this.travel) / fade);
      if (alpha < 0.05) break;
      lastSeen = radius;
      this.pen(ctx, ring === 0 ? 'sage' : 'ochre', alpha, ring === 0 ? 2 : 1.4);
      ctx.beginPath();
      for (let point = 0; point <= RING_POINTS; point++) {
        const angle = -0.9 + (1.8 * point) / RING_POINTS;
        const wobble = speed * gap * 0.45 * Math.sin(angle * 5 + this.sway + ring * 1.7);
        const life = scopeAt(telemetry, (point / RING_POINTS) * 0.5) * 2 * alpha;
        const reach = radius * swell + wobble + life;
        const px = x + Math.cos(angle) * reach;
        const py = y + Math.sin(angle) * reach * 0.8;
        if (point === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.stroke();
    }
    this.mark(ctx, 0, 'sage', x + gap, y - gap * 0.8 - 12);
    this.mark(ctx, 1, 'ochre', x + lastSeen * 0.75, y + lastSeen * 0.62 + 10);
    this.mark(ctx, 2, 'terracotta', x + lastSeen * 0.6, y - lastSeen * 0.66 - speed * gap * 0.45 - 10);
  }

  private response(ctx: Pen, tone: number): void {
    const { width, height } = this;
    const left = width * 0.08;
    const span = width * 0.84;
    const base = height * 0.95;
    const tall = height * 0.13;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, base, left + span, base);
    this.pen(ctx, 'slate', 1, 1.75);
    ctx.beginPath();
    let markX = left;
    let markY = base - tall;
    for (let point = 0; point <= RESPONSE_POINTS; point++) {
      const share = point / RESPONSE_POINTS;
      const hz = LOW_HZ * 2 ** (share * OCTAVES);
      const gain = toneGain(hz, tone);
      const px = left + share * span;
      const py = base - tall * Math.max(0, 1 + Math.log10(Math.max(gain, 1e-3)) / 3);
      if (gain > Math.SQRT1_2) {
        markX = px;
        markY = py;
      }
      if (point === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.stroke();
    this.mark(ctx, 3, 'slate', markX, markY - 12);
  }
}
