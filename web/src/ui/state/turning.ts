export const FINE = 0.1;
export const DRAG_SPAN_PX = 200;
export const WHEEL_PER_DRAG = 20;
export const DETENT_WIDTH = 0.02;

const ARROW_SHARE = 0.01;
const FINER_SHARE = 0.001;
const PAGE_SHARE = 0.1;
const LINE_PX = 40;
const PAGE_PX = 800;
const LINES = 1;
const PAGES = 2;

export interface KeySteps {
  readonly arrow: number;
  readonly finer: number;
  readonly page: number;
}

export interface Shape {
  readonly steps: number | null;
  readonly detent: number | null;
  readonly keys: KeySteps;
}

export interface WheelLike {
  readonly deltaX: number;
  readonly deltaY: number;
  readonly deltaMode: number;
  readonly shiftKey: boolean;
}

export type KeyMove =
  | { readonly type: 'nudge'; readonly share: number }
  | { readonly type: 'place'; readonly value: number };

const KEY_WAYS: ReadonlyMap<string, { readonly way: number; readonly page: boolean }> = new Map([
  ['ArrowUp', { way: 1, page: false }],
  ['ArrowRight', { way: 1, page: false }],
  ['ArrowDown', { way: -1, page: false }],
  ['ArrowLeft', { way: -1, page: false }],
  ['PageUp', { way: 1, page: true }],
  ['PageDown', { way: -1, page: true }],
]);

function clamp(value: number, top = 1): number {
  return Math.min(top, Math.max(0, value));
}

export function continuousKeys(): KeySteps {
  return { arrow: ARROW_SHARE, finer: FINER_SHARE, page: PAGE_SHARE };
}

export function steppedKeys(steps: number): KeySteps {
  const one = 1 / (steps - 1);
  return { arrow: one, finer: one, page: Math.max(1, Math.round((steps - 1) * PAGE_SHARE)) * one };
}

export function keyMove(key: string, shift: boolean, shape: Shape): KeyMove | null {
  if (key === 'Home') return { type: 'place', value: 0 };
  if (key === 'End') return { type: 'place', value: 1 };
  const known = KEY_WAYS.get(key);
  if (known === undefined) return null;
  const { keys } = shape;
  const share = known.page ? keys.page : shift ? keys.finer : keys.arrow;
  return { type: 'nudge', share: known.way * share };
}

export function wheelPixels(wheel: WheelLike): number {
  const upright = Math.abs(wheel.deltaY) >= Math.abs(wheel.deltaX);
  const delta = upright ? wheel.deltaY : wheel.shiftKey ? wheel.deltaX : 0;
  if (delta === 0) return 0;
  const scale = wheel.deltaMode === LINES ? LINE_PX : wheel.deltaMode === PAGES ? PAGE_PX : 1;
  return -delta * scale;
}

interface Band {
  readonly low: number;
  readonly high: number;
}

export class Turning {
  private raw = 0;
  private readonly shape: () => Shape;

  constructor(shape: () => Shape) {
    this.shape = shape;
  }

  place(value: number): void {
    const band = this.band();
    const at = clamp(value);
    if (band === null || at < band.low) this.raw = at;
    else if (at === band.low) this.raw = band.low + DETENT_WIDTH / 2;
    else this.raw = at + DETENT_WIDTH;
  }

  value(): number {
    const band = this.band();
    const spread = band === null || this.raw <= band.low ? this.raw : Math.max(band.low, this.raw - DETENT_WIDTH);
    return this.snap(clamp(spread));
  }

  turn(share: number, fine: boolean): number {
    const band = this.band();
    const top = band === null ? 1 : 1 + DETENT_WIDTH;
    const scale = fine ? FINE : 1;
    let left = share;
    while (left !== 0) {
      const up = left > 0;
      const inBand =
        band !== null &&
        (up ? this.raw >= band.low && this.raw < band.high : this.raw > band.low && this.raw <= band.high);
      if (band !== null && inBand) {
        const room = (up ? band.high : band.low) - this.raw;
        if (Math.abs(left) <= Math.abs(room)) {
          this.raw += left;
          left = 0;
        } else {
          this.raw += room;
          left -= room;
        }
        continue;
      }
      const next = this.raw + left * scale;
      const edge = band === null ? null : up ? band.low : band.high;
      const crosses = edge !== null && (up ? this.raw < edge && next >= edge : this.raw > edge && next <= edge);
      if (edge !== null && crosses) {
        left -= (edge - this.raw) / scale;
        this.raw = edge;
      } else {
        this.raw = clamp(next, top);
        left = 0;
      }
    }
    return this.value();
  }

  nudge(share: number): number {
    const next = this.snap(clamp(this.value() + share));
    this.place(next);
    return next;
  }

  private band(): Band | null {
    const { detent, steps } = this.shape();
    if (detent === null || steps !== null) return null;
    return { low: detent, high: detent + DETENT_WIDTH };
  }

  private snap(value: number): number {
    const { steps } = this.shape();
    if (steps === null || steps < 2) return value;
    return Math.round(value * (steps - 1)) / (steps - 1);
  }
}
