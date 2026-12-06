export interface Window {
  readonly first: number;
  readonly frames: number;
}

export const LEAST_FRAMES_SHOWN = 512;
export const MARKER_REACH_PX = 10;

export function whole(frames: number): Window {
  return { first: 0, frames: Math.max(1, frames) };
}

function kept(window: Window, total: number): Window {
  const frames = Math.min(Math.max(window.frames, Math.min(LEAST_FRAMES_SHOWN, total)), total);
  const first = Math.min(Math.max(0, window.first), total - frames);
  return { first, frames };
}

export function zoomed(window: Window, total: number, anchor: number, factor: number): Window {
  const frames = window.frames / factor;
  const share = (anchor - window.first) / window.frames;
  return kept({ first: anchor - share * frames, frames }, total);
}

export function scrolled(window: Window, total: number, by: number): Window {
  return kept({ first: window.first + by, frames: window.frames }, total);
}

export function frameAt(window: Window, x: number, width: number): number {
  return Math.round(window.first + (x / width) * window.frames);
}

export function xOf(window: Window, frame: number, width: number): number {
  return ((frame - window.first) / window.frames) * width;
}

export function sliceAt(slices: readonly number[], frame: number): number {
  let found = 0;
  slices.forEach((start, index) => {
    if (start <= frame) found = index;
  });
  return found;
}

export function markerNear(
  slices: readonly number[],
  window: Window,
  x: number,
  width: number,
): number | null {
  let nearest: number | null = null;
  let distance = MARKER_REACH_PX;
  slices.forEach((frame, index) => {
    const away = Math.abs(xOf(window, frame, width) - x);
    if (away <= distance) {
      nearest = index;
      distance = away;
    }
  });
  return nearest;
}

export function between(slices: readonly number[], index: number, frame: number, total: number): number {
  const before = index === 0 ? 0 : (slices[index - 1] ?? 0) + 1;
  const after = (slices[index + 1] ?? total) - 1;
  return Math.min(Math.max(frame, before), after);
}

export interface Region {
  readonly from: number;
  readonly to: number;
}

export function playedRegions(
  slices: readonly number[],
  sliced: boolean,
  total: number,
  start: number,
  end: number,
): Region[] {
  const bounds = sliced && slices.length > 0 ? slices : [0];
  return bounds.map((first, index) => {
    const last = bounds[index + 1] ?? total;
    const length = last - first;
    const from = first + Math.min(start, end) * length;
    const to = first + Math.max(start, end) * length;
    return { from, to };
  });
}

export class PeakLevels {
  private readonly levels: Int8Array[];
  readonly frames: number;

  constructor(peaks: readonly number[], frames: number) {
    this.frames = frames;
    const finest = Int8Array.from(peaks);
    this.levels = [finest];
    let current = finest;
    while (current.length > 4) {
      const pairs = current.length / 2;
      const next = new Int8Array(Math.ceil(pairs / 2) * 2);
      for (let pair = 0; pair < pairs; pair += 2) {
        const low = Math.min(current[pair * 2] ?? 0, current[pair * 2 + 2] ?? current[pair * 2] ?? 0);
        const high = Math.max(current[pair * 2 + 1] ?? 0, current[pair * 2 + 3] ?? current[pair * 2 + 1] ?? 0);
        next[pair] = low;
        next[pair + 1] = high;
      }
      this.levels.push(next);
      current = next;
    }
  }

  column(window: Window, x: number, width: number, into: Float32Array): void {
    const from = window.first + (x / width) * window.frames;
    const to = window.first + ((x + 1) / width) * window.frames;
    const finestPairs = (this.levels[0]?.length ?? 0) / 2;
    const framesPerPair = this.frames / Math.max(1, finestPairs);
    const pairsWide = (to - from) / framesPerPair;
    let level = 0;
    while (level + 1 < this.levels.length && 2 ** (level + 1) <= pairsWide) level += 1;
    const peaks = this.levels[level] ?? new Int8Array(0);
    const span = framesPerPair * 2 ** level;
    const first = Math.floor(from / span);
    const last = Math.max(first, Math.ceil(to / span) - 1);
    let low = 127;
    let high = -127;
    for (let pair = first; pair <= last; pair++) {
      const at = pair * 2;
      if (at + 1 >= peaks.length) break;
      low = Math.min(low, peaks[at] ?? 0);
      high = Math.max(high, peaks[at + 1] ?? 0);
    }
    into[0] = low > high ? 0 : low / 127;
    into[1] = low > high ? 0 : high / 127;
  }
}

export type Trim = 'start' | 'end';

export function around(first: number, end: number, total: number): Window {
  const margin = (end - first) / 8;
  const from = Math.max(0, first - margin);
  return { first: from, frames: Math.max(LEAST_FRAMES_SHOWN, Math.min(total - from, end - first + 2 * margin)) };
}

export function trimNear(
  region: Region,
  start: number,
  end: number,
  window: Window,
  x: number,
  width: number,
): Trim | null {
  const length = region.to - region.from;
  const away = (share: number): number => Math.abs(xOf(window, region.from + share * length, width) - x);
  const starts = away(start);
  const ends = away(end);
  if (Math.min(starts, ends) > MARKER_REACH_PX) return null;
  return starts <= ends ? 'start' : 'end';
}
