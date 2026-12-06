export interface Levels {
  peakLeft: number;
  peakRight: number;
  peak: number;
  voices: number;
  track: number;
  key: number;
  readonly tracks: Float32Array;
  readonly slots: Float32Array;
  slotsOf: number;
  readonly scope: Float32Array;
  scopeStart: number;
  meter: number | null;
  readonly playheads: Uint32Array;
  playheadsOf: number;
  readonly stages: Float32Array;
}

export const NO_VOICE = -1;

export type Hue = 'sage' | 'terracotta' | 'ochre' | 'slate';

export const HUES: readonly Hue[] = ['sage', 'ochre', 'terracotta', 'slate'];

export function hueAt(index: number): Hue {
  return HUES[index % HUES.length] ?? 'sage';
}

export interface Palette {
  hair: string;
  inkSoft: string;
  ink: string;
  sage: string;
  terracotta: string;
  ochre: string;
  slate: string;
}

export function emptyPalette(): Palette {
  return { hair: '', inkSoft: '', ink: '', sage: '', terracotta: '', ochre: '', slate: '' };
}

export function readPalette(element: Element, into: Palette): void {
  const style = getComputedStyle(element);
  into.hair = style.getPropertyValue('--hair').trim();
  into.inkSoft = style.getPropertyValue('--ink-soft').trim();
  into.ink = style.getPropertyValue('--ink').trim();
  into.sage = style.getPropertyValue('--sage').trim();
  into.terracotta = style.getPropertyValue('--terracotta').trim();
  into.ochre = style.getPropertyValue('--ochre').trim();
  into.slate = style.getPropertyValue('--slate').trim();
}

export type Pen = Pick<
  CanvasRenderingContext2D,
  | 'arc'
  | 'beginPath'
  | 'bezierCurveTo'
  | 'clearRect'
  | 'closePath'
  | 'ellipse'
  | 'globalAlpha'
  | 'lineCap'
  | 'lineJoin'
  | 'lineTo'
  | 'lineWidth'
  | 'moveTo'
  | 'quadraticCurveTo'
  | 'rect'
  | 'setLineDash'
  | 'stroke'
  | 'strokeStyle'
>;

export interface ModuleParams {
  readonly values: Float32Array;
}

export interface Illustration<Params> {
  resize(width: number, height: number): void;
  setPalette(palette: Palette): void;
  draw(ctx: Pen, params: Params, telemetry: Levels, time: number): void;
}

export type ModuleGraphic = Illustration<ModuleParams>;
