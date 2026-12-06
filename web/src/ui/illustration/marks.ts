import type { Pen } from './illustration.ts';

const CAPACITY = 16;

export const NO_MARK = -1;
export const PATH_SAMPLES = 24;
export const MIN_TRAVEL = 20;
export const SLOWEST_SWEEP = 90;

const STILL = 0.5;
const ONE_WAY = 1.6;

export class MarkTrace {
  readonly marker = new Uint8Array(CAPACITY);
  readonly x = new Float32Array(CAPACITY);
  readonly y = new Float32Array(CAPACITY);
  count = 0;
  scale = 1;
  private left = 0;
  private top = 0;

  begin(scale: number, left: number, top: number): void {
    this.count = 0;
    this.scale = scale;
    this.left = left;
    this.top = top;
  }

  put(marker: number, x: number, y: number): void {
    if (this.count >= CAPACITY) return;
    this.marker[this.count] = marker;
    this.x[this.count] = x;
    this.y[this.count] = y;
    this.count += 1;
  }

  find(marker: number, occurrence: number): number {
    let seen = 0;
    for (let at = 0; at < this.count; at++) {
      if (this.marker[at] !== marker) continue;
      if (seen === occurrence) return at;
      seen += 1;
    }
    return NO_MARK;
  }

  occurrence(at: number): number {
    let before = 0;
    for (let earlier = 0; earlier < at; earlier++) {
      if (this.marker[earlier] === this.marker[at]) before += 1;
    }
    return before;
  }

  pageX(at: number): number {
    return this.left + (this.x[at] ?? 0) * this.scale;
  }

  pageY(at: number): number {
    return this.top + (this.y[at] ?? 0) * this.scale;
  }
}

const TRACES = new WeakMap<Pen, MarkTrace>();

export function traceMarks(pen: Pen, trace: MarkTrace): void {
  TRACES.set(pen, trace);
}

export function markDrawn(pen: Pen, marker: number, x: number, y: number): void {
  TRACES.get(pen)?.put(marker, x, y);
}

export function nearestMark(
  trace: MarkTrace,
  pageX: number,
  pageY: number,
  reach: number,
  turns: (marker: number) => boolean,
): number {
  let nearest = NO_MARK;
  let closest = reach;
  for (let at = 0; at < trace.count; at++) {
    if (!turns(trace.marker[at] ?? 0)) continue;
    const away = Math.hypot(trace.pageX(at) - pageX, trace.pageY(at) - pageY);
    if (away > closest) continue;
    closest = away;
    nearest = at;
  }
  return nearest;
}

export class MarkPath {
  private readonly x = new Float32Array(PATH_SAMPLES + 1);
  private readonly y = new Float32Array(PATH_SAMPLES + 1);
  private readonly seen = new Uint8Array(PATH_SAMPLES + 1);
  private travel = 0;
  private extent = 0;

  begin(): void {
    this.seen.fill(0);
    this.travel = 0;
    this.extent = 0;
  }

  put(sample: number, x: number, y: number): void {
    this.x[sample] = x;
    this.y[sample] = y;
    this.seen[sample] = 1;
  }

  settle(): void {
    this.fillGaps();
    let travel = 0;
    let left = Number.POSITIVE_INFINITY;
    let right = Number.NEGATIVE_INFINITY;
    let top = Number.POSITIVE_INFINITY;
    let bottom = Number.NEGATIVE_INFINITY;
    for (let sample = 0; sample <= PATH_SAMPLES; sample++) {
      const x = this.x[sample] ?? 0;
      const y = this.y[sample] ?? 0;
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
      if (sample > 0) travel += Math.hypot(x - (this.x[sample - 1] ?? 0), y - (this.y[sample - 1] ?? 0));
    }
    this.travel = travel;
    this.extent = Math.hypot(right - left, bottom - top);
  }

  moves(): boolean {
    return this.extent >= MIN_TRAVEL && this.travel <= this.extent * ONE_WAY;
  }

  share(across: number, down: number, at: number): number {
    let reach = 1 / PATH_SAMPLES;
    for (;;) {
      const low = Math.max(0, at - reach);
      const high = Math.min(1, at + reach);
      const alongX = this.at(this.x, high) - this.at(this.x, low);
      const alongY = this.at(this.y, high) - this.at(this.y, low);
      const length = Math.hypot(alongX, alongY);
      if (length >= STILL) {
        const sweep = Math.max(length / (high - low), SLOWEST_SWEEP);
        return (across * alongX + down * alongY) / length / sweep;
      }
      if (low === 0 && high === 1) return 0;
      reach *= 2;
    }
  }

  private at(places: Float32Array, value: number): number {
    const along = value * PATH_SAMPLES;
    const before = Math.min(PATH_SAMPLES - 1, Math.floor(along));
    const here = places[before] ?? 0;
    return here + ((places[before + 1] ?? here) - here) * (along - before);
  }

  private fillGaps(): void {
    let known = NO_MARK;
    for (let sample = 0; sample <= PATH_SAMPLES; sample++) {
      if (this.seen[sample] === 1) {
        if (known === NO_MARK) this.copy(sample, 0, sample);
        known = sample;
      } else if (known !== NO_MARK) {
        this.copy(known, sample, sample + 1);
      }
    }
    if (known === NO_MARK) {
      this.x.fill(0);
      this.y.fill(0);
    }
  }

  private copy(from: number, first: number, end: number): void {
    this.x.fill(this.x[from] ?? 0, first, end);
    this.y.fill(this.y[from] ?? 0, first, end);
  }
}

export class BlankPen implements Pen {
  globalAlpha = 1;
  lineCap: CanvasLineCap = 'butt';
  lineJoin: CanvasLineJoin = 'miter';
  lineWidth = 1;
  strokeStyle: string | CanvasGradient | CanvasPattern = '';
  arc(): void {}
  beginPath(): void {}
  bezierCurveTo(): void {}
  clearRect(): void {}
  closePath(): void {}
  ellipse(): void {}
  lineTo(): void {}
  moveTo(): void {}
  quadraticCurveTo(): void {}
  rect(): void {}
  setLineDash(): void {}
  stroke(): void {}
}
