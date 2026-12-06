import {
  emptyPalette,
  type Levels,
  type ModuleGraphic,
  type ModuleParams,
  type Palette,
  type Pen,
} from '../../web/src/ui/illustration/illustration.ts';
import { drawMarker, isSounding, scopeAt } from '../../web/src/ui/illustration/ink.ts';

const TUNE = 1;
const DECAY = 2;
const TONE = 3;
const SNAP = 4;
const NOISE = 6;
const DRIVE = 7;

const TAU = Math.PI * 2;
const POINTS = 96;
const MAX_RINGS = 26;
const SPLASH_LINES = 8;
const CURVE_POINTS = 260;
const FLATTEN = 0.34;
const TEETH = 30;
const HIT_RISE = 0.015;
const RIPPLE_MS = 900;
const MAX_STEP_MS = 100;

function strike(share: number, tune: number, decay: number, tone: number, snap: number): number {
  const cycles = 8 + tune * 34;
  const fall = 9 - decay * 7.4;
  const body = Math.sin(share * cycles * TAU) + tone * 0.45 * Math.sin(share * cycles * 2.7 * TAU);
  const click = snap * Math.exp(-share * 90) * Math.sin(share * 190);
  return (body * 0.6 * Math.exp(-share * fall) + click) * Math.min(1, share * 60);
}

export function drumWave(param: number, values: Float32Array, phase: number): number {
  const value = values[param] ?? 0;
  const sine = Math.sin(phase * TAU);
  switch (param) {
    case NOISE:
      return sine * (1 - value) + Math.sin(phase * 711.7 + Math.sin(phase * 313.1) * 4) * value;
    case DRIVE:
      return Math.tanh(sine * (1 + value * 8)) / Math.tanh(1 + value * 8);
    case TUNE:
      return Math.sin(phase * TAU * 2 ** (value * 3 - 1.5));
    default:
      return strike(
        phase / 3,
        values[TUNE] ?? 0.5,
        values[DECAY] ?? 0.5,
        values[TONE] ?? 0.5,
        values[SNAP] ?? 0.5,
      );
  }
}

export class DrumGraphic implements ModuleGraphic {
  private readonly palette: Palette = emptyPalette();
  private readonly cos = new Float32Array(POINTS + 1);
  private readonly sin = new Float32Array(POINTS + 1);
  private readonly teeth = new Float32Array(POINTS + 1);
  private width = 0;
  private height = 0;
  private previousLevel = 0;
  private sinceHit = RIPPLE_MS;
  private last = 0;

  constructor() {
    for (let point = 0; point <= POINTS; point++) {
      const turn = (point / POINTS) * TAU;
      this.cos[point] = Math.cos(turn);
      this.sin[point] = Math.sin(turn);
      this.teeth[point] = point % 2 === 0 ? Math.abs(Math.sin(turn * TEETH * 0.5)) : -0.6;
    }
  }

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
    const tune = values[TUNE] ?? 0.5;
    const decay = values[DECAY] ?? 0.5;
    const tone = values[TONE] ?? 0.5;
    const snap = values[SNAP] ?? 0.5;
    const step = this.last === 0 ? 0 : Math.min(MAX_STEP_MS, time - this.last);
    this.last = time;
    this.sinceHit = Math.min(RIPPLE_MS, this.sinceHit + step);
    if (telemetry.track > this.previousLevel + HIT_RISE) this.sinceHit = 0;
    this.previousLevel = telemetry.track;
    const travel = this.sinceHit / RIPPLE_MS;

    ctx.clearRect(0, 0, this.width, this.height);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    this.drawRings(ctx, tune, decay, tone, travel);
    this.drawSplash(ctx, snap, travel);
    this.drawCurve(ctx, tune, decay, tone, snap, telemetry);
  }

  private drawRings(
    ctx: Pen,
    tune: number,
    decay: number,
    tone: number,
    travel: number,
  ): void {
    const { width, height } = this;
    const centreX = width / 2;
    const centreY = height * 0.66;
    const room = Math.min(width * 0.46, (height * 0.28) / FLATTEN);
    const reach = room * (0.3 + decay * 0.7);
    const rings = Math.round(MAX_RINGS * (0.28 + tune * 0.72) * (0.3 + decay * 0.7));
    const crest = travel * 1.3 * reach;
    for (let ring = rings; ring >= 1; ring--) {
      const share = ring / rings;
      const radius = reach * share;
      const outermost = ring === rings;
      const toothed = ring % 3 === 0;
      const near = Math.max(0, 1 - Math.abs(radius - crest) / (reach * 0.16));
      const lift = near * (1 - travel) * height * 0.07;
      const ragged = tone * (toothed ? 8 : 2) * (0.4 + share * 0.6);
      ctx.strokeStyle = outermost
        ? this.palette.ochre
        : toothed
          ? this.palette.terracotta
          : this.palette.sage;
      ctx.globalAlpha = outermost ? 1 : 0.9 - share * 0.5 + near * 0.3;
      ctx.lineWidth = outermost || near > 0.5 ? 1.5 : 1;
      ctx.beginPath();
      for (let point = 0; point <= POINTS; point++) {
        const edge = outermost ? 0 : (this.teeth[point] ?? 0) * ragged;
        const x = centreX + (this.cos[point] ?? 0) * (radius + edge);
        const y = centreY + (this.sin[point] ?? 0) * (radius + edge) * FLATTEN - lift;
        if (point === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = this.palette.sage;
    drawMarker(ctx, 0, centreX - reach * 0.5, centreY + reach * FLATTEN + 14);
    ctx.strokeStyle = this.palette.ochre;
    drawMarker(ctx, 1, centreX - reach - 14, centreY);
    ctx.strokeStyle = this.palette.terracotta;
    drawMarker(ctx, 2, centreX + reach * 0.5, centreY + reach * FLATTEN + 14);
  }

  private drawSplash(ctx: Pen, snap: number, travel: number): void {
    const { width, height } = this;
    const centreX = width / 2;
    const base = height * 0.66;
    const tall = height * (0.04 + snap * 0.3) * (1 + (1 - travel) * 0.2);
    ctx.strokeStyle = this.palette.slate;
    for (let line = 0; line < SPLASH_LINES; line++) {
      const share = 1 - line / SPLASH_LINES;
      const half = 8 + (1 - share) * 46;
      ctx.globalAlpha = 0.3 + share * 0.65;
      ctx.lineWidth = line === 0 ? 1.5 : 1;
      ctx.beginPath();
      ctx.moveTo(centreX - half, base);
      ctx.bezierCurveTo(
        centreX - half * 0.25,
        base,
        centreX - half * 0.3,
        base - tall * share,
        centreX,
        base - tall * share,
      );
      ctx.bezierCurveTo(
        centreX + half * 0.3,
        base - tall * share,
        centreX + half * 0.25,
        base,
        centreX + half,
        base,
      );
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1.5;
    drawMarker(ctx, 3, centreX + 24, base - tall);
  }

  private drawCurve(
    ctx: Pen,
    tune: number,
    decay: number,
    tone: number,
    snap: number,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const sounding = isSounding(telemetry);
    const left = width * 0.08;
    const right = width * 0.92;
    const middle = height * 0.18;
    const reach = height * 0.12;
    ctx.strokeStyle = this.palette.inkSoft;
    ctx.globalAlpha = sounding ? 0.45 : 1;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let point = 0; point <= CURVE_POINTS; point++) {
      const share = point / CURVE_POINTS;
      const value = strike(share, tune, decay, tone, snap);
      const x = left + share * (right - left);
      if (point === 0) ctx.moveTo(x, middle - value * reach);
      else ctx.lineTo(x, middle - value * reach);
    }
    ctx.stroke();
    ctx.globalAlpha = 1;
    if (!sounding) return;
    ctx.strokeStyle = this.palette.ochre;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    for (let point = 0; point <= CURVE_POINTS; point++) {
      const share = point / CURVE_POINTS;
      const edge = Math.min(1, Math.min(share, 1 - share) * 20);
      const x = left + share * (right - left);
      const y = middle - scopeAt(telemetry, share) * edge * reach;
      if (point === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }
}
