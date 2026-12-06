import {
  emptyPalette,
  type Illustration,
  type Levels,
  type Palette,
  type Pen,
} from './illustration.ts';
import { meterShare } from '../state/path-levels.ts';

const STEP_PX = 8;
const CORNER_PX = 14;
const CORNER_STEPS = 4;
const WAVE_PX = 46;
const MOST_WAVE = 3;
const WAVE_EASE = 24;
const SHORTEST_WAVY = 60;
const FAINTEST = 0.3;
const SWELL = 1.6;
const ARROW_REACH = 2;
const ARROW_SPREAD = 3.5;
const ARROW_LINE = 1.5;
const QUIET = 0.01;
const DRIFT_PER_MS = 0.006;
const DASHES: number[] = [2, 5];
const SOLID: number[] = [];

export interface FlowPoint {
  readonly x: number;
  readonly y: number;
}

export class FlowPath {
  readonly count: number;
  readonly x: Float32Array;
  readonly y: Float32Array;
  readonly normalX: Float32Array;
  readonly normalY: Float32Array;
  readonly along: Float32Array;
  readonly length: number;

  constructor(corners: readonly FlowPoint[]) {
    const xs: number[] = [];
    const ys: number[] = [];
    const put = (x: number, y: number): void => {
      xs.push(x);
      ys.push(y);
    };
    const straight = (from: FlowPoint, to: FlowPoint): void => {
      const steps = Math.max(1, Math.ceil(Math.hypot(to.x - from.x, to.y - from.y) / STEP_PX));
      for (let step = 1; step <= steps; step++) {
        const share = step / steps;
        put(from.x + (to.x - from.x) * share, from.y + (to.y - from.y) * share);
      }
    };
    let at = corners[0] ?? { x: 0, y: 0 };
    put(at.x, at.y);
    corners.slice(1).forEach((corner, index) => {
      const next = corners[index + 2];
      if (next === undefined) {
        straight(at, corner);
        return;
      }
      const before = toward(corner, at);
      const after = toward(corner, next);
      straight(at, before);
      for (let step = 1; step <= CORNER_STEPS; step++) {
        const t = step / CORNER_STEPS;
        put(
          (1 - t) ** 2 * before.x + 2 * t * (1 - t) * corner.x + t ** 2 * after.x,
          (1 - t) ** 2 * before.y + 2 * t * (1 - t) * corner.y + t ** 2 * after.y,
        );
      }
      at = after;
    });
    this.count = xs.length;
    this.x = Float32Array.from(xs);
    this.y = Float32Array.from(ys);
    this.normalX = new Float32Array(this.count);
    this.normalY = new Float32Array(this.count);
    this.along = new Float32Array(this.count);
    for (let index = 0; index < this.count; index++) {
      const before = Math.max(0, index - 1);
      const after = Math.min(this.count - 1, index + 1);
      const dx = (xs[after] ?? 0) - (xs[before] ?? 0);
      const dy = (ys[after] ?? 0) - (ys[before] ?? 0);
      const length = Math.max(1e-6, Math.hypot(dx, dy));
      this.normalX[index] = -dy / length;
      this.normalY[index] = dx / length;
      const step = Math.hypot((xs[index] ?? 0) - (xs[before] ?? 0), (ys[index] ?? 0) - (ys[before] ?? 0));
      this.along[index] = (this.along[before] ?? 0) + step;
    }
    this.length = this.along[this.count - 1] ?? 0;
  }
}

function toward(corner: FlowPoint, other: FlowPoint): FlowPoint {
  const length = Math.hypot(other.x - corner.x, other.y - corner.y);
  const share = length === 0 ? 0 : Math.min(CORNER_PX, length / 2) / length;
  return { x: corner.x + (other.x - corner.x) * share, y: corner.y + (other.y - corner.y) * share };
}

export interface Stream {
  readonly path: FlowPath;
  readonly ink: keyof Palette;
  readonly alpha: number;
  readonly width: number;
  readonly dashed: boolean;
  readonly phase: number;
  readonly carries: ((levels: Levels) => number) | null;
}

export interface FlowArrow {
  readonly x: number;
  readonly y: number;
  readonly alongX: number;
  readonly alongY: number;
}

export interface FlowStreams {
  streams: readonly Stream[];
  arrows: readonly FlowArrow[];
}

export class FlowGraphic implements Illustration<FlowStreams> {
  private readonly palette: Palette = emptyPalette();
  private width = 0;
  private height = 0;

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
  }

  setPalette(palette: Palette): void {
    Object.assign(this.palette, palette);
  }

  draw(
    ctx: Pen,
    params: FlowStreams,
    telemetry: Levels,
    time: number,
  ): void {
    ctx.clearRect(0, 0, this.width, this.height);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    for (let index = 0; index < params.streams.length; index++) {
      const stream = params.streams[index];
      if (stream === undefined) continue;
      const share = stream.carries === null ? 0 : meterShare(stream.carries(telemetry));
      if (stream.carries !== null && share <= 0) continue;
      ctx.strokeStyle = this.palette[stream.ink];
      if (stream.carries === null) {
        ctx.globalAlpha = stream.alpha;
        ctx.lineWidth = stream.width;
      } else {
        ctx.globalAlpha = stream.alpha * (FAINTEST + (1 - FAINTEST) * share);
        ctx.lineWidth = stream.width * (1 + share * SWELL);
      }
      if (stream.dashed) ctx.setLineDash(DASHES);
      this.trace(ctx, stream, share * MOST_WAVE, time * DRIFT_PER_MS);
      if (stream.dashed) ctx.setLineDash(SOLID);
    }
    ctx.globalAlpha = 1;
    ctx.strokeStyle = this.palette.inkSoft;
    ctx.lineWidth = ARROW_LINE;
    for (let index = 0; index < params.arrows.length; index++) {
      const arrow = params.arrows[index];
      if (arrow === undefined) continue;
      const tipX = arrow.x + arrow.alongX * ARROW_REACH;
      const tipY = arrow.y + arrow.alongY * ARROW_REACH;
      const backX = arrow.x - arrow.alongX * ARROW_REACH;
      const backY = arrow.y - arrow.alongY * ARROW_REACH;
      ctx.beginPath();
      ctx.moveTo(backX - arrow.alongY * ARROW_SPREAD, backY + arrow.alongX * ARROW_SPREAD);
      ctx.lineTo(tipX, tipY);
      ctx.lineTo(backX + arrow.alongY * ARROW_SPREAD, backY - arrow.alongX * ARROW_SPREAD);
      ctx.stroke();
    }
  }

  private trace(
    ctx: Pen,
    { path, phase }: Stream,
    reach: number,
    turn: number,
  ): void {
    ctx.beginPath();
    const moving = reach > QUIET * MOST_WAVE && path.length > SHORTEST_WAVY;
    for (let index = 0; index < path.count; index++) {
      const along = path.along[index] ?? 0;
      const settle = Math.min(1, along / WAVE_EASE, (path.length - along) / WAVE_EASE);
      const wave = moving
        ? Math.sin((along / WAVE_PX) * Math.PI * 2 - turn + phase) * reach * settle
        : 0;
      const x = (path.x[index] ?? 0) + (path.normalX[index] ?? 0) * wave;
      const y = (path.y[index] ?? 0) + (path.normalY[index] ?? 0) * wave;
      if (index === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }
}
