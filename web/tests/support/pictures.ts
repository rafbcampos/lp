import { catalogModules, catalogShell } from '../../src/generated/catalog.ts';
import type { ModuleView, ParamView } from '../../src/generated/protocol.ts';
import { MOD_SLOTS, NO_PLAYHEAD, PLAYHEADS, SCOPE_FRAMES, TRACKS } from '../../src/generated/records.ts';
import {
  type Levels,
  type ModuleGraphic,
  NO_VOICE,
  type Palette,
  type Pen,
} from '../../src/ui/illustration/illustration.ts';
import { realValue } from '../../src/ui/state/values.ts';

export const PICTURE_WIDTH = 640;
export const PICTURE_HEIGHT = 320;

export function moduleOf(id: string): ModuleView {
  const module = id === catalogShell.id ? catalogShell : catalogModules.find((one) => one.id === id);
  if (module === undefined) throw new Error(`${id} is not in the catalog`);
  return module;
}

export function paramOf(module: ModuleView, name: string): ParamView {
  const param = module.params.find((one) => one.name === name);
  if (param === undefined) throw new Error(`${module.id} has no ${name}`);
  return param;
}

export function defaults(module: ModuleView): Float32Array {
  const values = new Float32Array(Math.max(0, ...module.params.map((param) => param.param + 1)));
  for (const param of module.params) values[param.param] = param.default;
  return values;
}

export function valuesOf(module: ModuleView, changes: Readonly<Record<string, number>>): Float32Array {
  const values = defaults(module);
  for (const [name, value] of Object.entries(changes)) values[paramOf(module, name).param] = value;
  return values;
}

export function fromList(list: readonly number[]): Float32Array {
  return Float32Array.from(list);
}

export function real(module: ModuleView, values: Float32Array, name: string): number {
  const param = paramOf(module, name);
  return realValue(param, values[param.param] ?? param.default);
}

export function normalisedFor(param: ParamView, wanted: number): number {
  const share =
    param.curve === 'exponential'
      ? Math.log(wanted / param.min) / Math.log(param.max / param.min)
      : (wanted - param.min) / (param.max - param.min);
  return Math.min(1, Math.max(0, share));
}

export function stepOf(param: ParamView, label: string): number {
  const index = param.labels.indexOf(label);
  if (index < 0 || param.steps === null) throw new Error(`${param.name} has no ${label}`);
  return index / (param.steps - 1);
}

export function silence(): Levels {
  return {
    peakLeft: 0,
    peakRight: 0,
    peak: 0,
    voices: 0,
    track: 0,
    key: 0,
    tracks: new Float32Array(TRACKS),
    slots: new Float32Array(MOD_SLOTS),
    slotsOf: NO_VOICE,
    scope: new Float32Array(SCOPE_FRAMES),
    scopeStart: 0,
    meter: null,
    playheads: new Uint32Array(PLAYHEADS).fill(NO_PLAYHEAD),
    playheadsOf: NO_VOICE,
    stages: new Float32Array(25),
  };
}

export const INKS: Palette = {
  hair: 'hair',
  inkSoft: 'inkSoft',
  ink: 'ink',
  sage: 'sage',
  terracotta: 'terracotta',
  ochre: 'ochre',
  slate: 'slate',
};

export interface Point {
  readonly x: number;
  readonly y: number;
}

export interface Stroke {
  readonly ink: string;
  readonly width: number;
  readonly alpha: number;
  readonly dashed: boolean;
  readonly points: readonly Point[];
  readonly curves: number;
}

export class Recorder implements Pen {
  globalAlpha = 1;
  lineCap: CanvasLineCap = 'butt';
  lineJoin: CanvasLineJoin = 'miter';
  lineWidth = 1;
  strokeStyle: string | CanvasGradient | CanvasPattern = '';
  readonly strokes: Stroke[] = [];
  private points: Point[] = [];
  private curves = 0;
  private dash: number[] = [];

  arc(x: number, y: number, radius: number, start: number, end: number): void {
    this.points.push({ x: x + radius * Math.cos(start), y: y + radius * Math.sin(start) });
    this.points.push({ x: x + radius * Math.cos(end), y: y + radius * Math.sin(end) });
    this.curves += 1;
  }

  beginPath(): void {
    this.points = [];
    this.curves = 0;
  }

  bezierCurveTo(_ax: number, _ay: number, _bx: number, _by: number, x: number, y: number): void {
    this.points.push({ x, y });
    this.curves += 1;
  }

  clearRect(): void {
    this.strokes.length = 0;
  }

  closePath(): void {
    const first = this.points[0];
    if (first !== undefined) this.points.push(first);
  }

  ellipse(x: number, y: number, radiusX: number, radiusY: number): void {
    this.points.push({ x: x - radiusX, y }, { x: x + radiusX, y }, { x, y: y - radiusY }, { x, y: y + radiusY });
    this.curves += 1;
  }

  lineTo(x: number, y: number): void {
    this.points.push({ x, y });
  }

  moveTo(x: number, y: number): void {
    this.points.push({ x, y });
  }

  quadraticCurveTo(_cx: number, _cy: number, x: number, y: number): void {
    this.points.push({ x, y });
    this.curves += 1;
  }

  rect(x: number, y: number, width: number, height: number): void {
    this.points.push({ x, y }, { x: x + width, y: y + height });
  }

  setLineDash(segments: number[]): void {
    this.dash = segments;
  }

  stroke(): void {
    const ink = typeof this.strokeStyle === 'string' ? this.strokeStyle : '';
    this.strokes.push({
      ink,
      width: this.lineWidth,
      alpha: this.globalAlpha,
      dashed: this.dash.length > 0,
      points: [...this.points],
      curves: this.curves,
    });
  }
}

export function drawn(graphic: ModuleGraphic, values: Float32Array, telemetry: Levels = silence()): Stroke[] {
  const recorder = new Recorder();
  graphic.resize(PICTURE_WIDTH, PICTURE_HEIGHT);
  graphic.setPalette(INKS);
  graphic.draw(recorder, { values }, telemetry, 1_000);
  return recorder.strokes;
}

export function sameDrawing(one: readonly Stroke[], other: readonly Stroke[]): boolean {
  return JSON.stringify(one) === JSON.stringify(other);
}

export function decibels(gain: number): number {
  return 20 * Math.log10(Math.max(gain, 1e-9));
}

export interface Fit {
  readonly scale: number;
  readonly offset: number;
  readonly worst: number;
}

export function affineFit(expected: readonly number[], drawnValues: readonly number[]): Fit {
  const count = Math.min(expected.length, drawnValues.length);
  let sx = 0;
  let sy = 0;
  let sxx = 0;
  let sxy = 0;
  for (let index = 0; index < count; index++) {
    const x = expected[index] ?? 0;
    const y = drawnValues[index] ?? 0;
    sx += x;
    sy += y;
    sxx += x * x;
    sxy += x * y;
  }
  const scale = (count * sxy - sx * sy) / Math.max(1e-12, count * sxx - sx * sx);
  const offset = (sy - scale * sx) / count;
  let worst = 0;
  for (let index = 0; index < count; index++) {
    const predicted = offset + scale * (expected[index] ?? 0);
    worst = Math.max(worst, Math.abs(predicted - (drawnValues[index] ?? 0)));
  }
  return { scale, offset, worst };
}
