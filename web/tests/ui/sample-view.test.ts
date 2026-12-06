import { describe, expect, it } from 'vitest';

import {
  PeakLevels,
  between,
  frameAt,
  markerNear,
  playedRegions,
  scrolled,
  sliceAt,
  whole,
  xOf,
  zoomed,
} from '../../src/ui/sample-view.ts';

describe('the waveform window', () => {
  it('zooms about the place under the pointer, so that place stays where it was', () => {
    const view = whole(48_000);
    const anchor = frameAt(view, 300, 1_000);
    const closer = zoomed(view, 48_000, anchor, 4);
    expect(closer.frames).toBe(12_000);
    expect(xOf(closer, anchor, 1_000)).toBeCloseTo(300, 0);
  });

  it('never shows past either end, nor fewer frames than can be told apart', () => {
    const view = whole(48_000);
    expect(scrolled(view, 48_000, 9_999)).toEqual(view);
    const deep = zoomed(view, 48_000, 47_999, 1_000_000);
    expect(deep.frames).toBe(512);
    expect(deep.first + deep.frames).toBeLessThanOrEqual(48_000);
    const back = scrolled(deep, 48_000, -100_000);
    expect(back.first).toBe(0);
  });
});

describe('slices on the picture', () => {
  const slices = [0, 12_000, 24_000, 36_000];

  it('a frame belongs to the slice that starts at or before it', () => {
    expect(sliceAt(slices, 0)).toBe(0);
    expect(sliceAt(slices, 23_999)).toBe(1);
    expect(sliceAt(slices, 36_000)).toBe(3);
  });

  it('a marker is found only within reach of the pointer', () => {
    const view = whole(48_000);
    expect(markerNear(slices, view, 255, 1_000)).toBe(1);
    expect(markerNear(slices, view, 270, 1_000)).toBeNull();
  });

  it('a dragged marker stays between its neighbours', () => {
    expect(between(slices, 1, 30_000, 48_000)).toBe(23_999);
    expect(between(slices, 1, 0, 48_000)).toBe(1);
    expect(between(slices, 3, 60_000, 48_000)).toBe(47_999);
  });

  it('start and end trim the whole sample when pitched and each slice when sliced', () => {
    expect(playedRegions(slices, false, 48_000, 0.25, 0.5)).toEqual([{ from: 12_000, to: 24_000 }]);
    const sliced = playedRegions(slices, true, 48_000, 0, 0.5);
    expect(sliced).toEqual([
      { from: 0, to: 6_000 },
      { from: 12_000, to: 18_000 },
      { from: 24_000, to: 30_000 },
      { from: 36_000, to: 42_000 },
    ]);
  });
});

describe('peaks at every zoom', () => {
  it('a column holds the lowest and highest peak of the frames it covers, at any zoom', () => {
    const pairs = 1_024;
    const peaks: number[] = [];
    for (let pair = 0; pair < pairs; pair++) {
      const loud = pair === 700;
      peaks.push(loud ? -127 : -10, loud ? 127 : 10);
    }
    const levels = new PeakLevels(peaks, pairs * 256);
    const column = new Float32Array(2);
    const all = whole(pairs * 256);
    const hit = Math.floor((700 / pairs) * 100);
    levels.column(all, hit, 100, column);
    expect(Array.from(column)).toEqual([-1, 1]);
    levels.column(all, 10, 100, column);
    expect(column[1]).toBeCloseTo(10 / 127, 5);
    const close = { first: 700 * 256, frames: 256 };
    levels.column(close, 0, 50, column);
    expect(Array.from(column)).toEqual([-1, 1]);
  });
});
