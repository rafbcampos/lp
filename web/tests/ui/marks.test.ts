import { describe, expect, it } from 'vitest';
import { drawMarker } from '../../src/ui/illustration/ink.ts';
import {
  BlankPen,
  MIN_TRAVEL,
  MarkPath,
  MarkTrace,
  NO_MARK,
  PATH_SAMPLES,
  SLOWEST_SWEEP,
  nearestMark,
  traceMarks,
} from '../../src/ui/illustration/marks.ts';

function pathAlong(place: (value: number) => { x: number; y: number }): MarkPath {
  const path = new MarkPath();
  path.begin();
  for (let sample = 0; sample <= PATH_SAMPLES; sample++) {
    const { x, y } = place(sample / PATH_SAMPLES);
    path.put(sample, x, y);
  }
  path.settle();
  return path;
}

describe('where the marks were drawn', () => {
  it('a traced pen remembers every mark drawn through it, in drawing order', () => {
    const pen = new BlankPen();
    const trace = new MarkTrace();
    traceMarks(pen, trace);
    trace.begin(1, 0, 0);
    drawMarker(pen, 2, 30, 40);
    drawMarker(pen, 0, 10, 20);
    expect(trace.count).toBe(2);
    expect(trace.find(2, 0)).toBe(0);
    expect(trace.find(0, 0)).toBe(1);
    expect([trace.x[1], trace.y[1]]).toEqual([10, 20]);
  });

  it('a new frame forgets the marks of the one before', () => {
    const pen = new BlankPen();
    const trace = new MarkTrace();
    traceMarks(pen, trace);
    trace.begin(1, 0, 0);
    drawMarker(pen, 1, 5, 5);
    trace.begin(1, 0, 0);
    expect(trace.count).toBe(0);
    expect(trace.find(1, 0)).toBe(NO_MARK);
  });

  it('a mark drawn twice is found at each place it was drawn', () => {
    const trace = new MarkTrace();
    trace.begin(1, 0, 0);
    trace.put(0, 10, 10);
    trace.put(3, 50, 50);
    trace.put(0, 90, 10);
    expect(trace.find(0, 1)).toBe(2);
    expect(trace.occurrence(2)).toBe(1);
    expect(trace.occurrence(1)).toBe(0);
    expect(trace.find(0, 2)).toBe(NO_MARK);
  });

  it('a pen nobody traces draws marks as before', () => {
    expect(() => {
      drawMarker(new BlankPen(), 1, 5, 5);
    }).not.toThrow();
  });

  it('places a mark on the page through the fit of the picture', () => {
    const trace = new MarkTrace();
    trace.begin(2, 30, 10);
    trace.put(0, 100, 50);
    expect(trace.pageX(0)).toBe(230);
    expect(trace.pageY(0)).toBe(110);
  });
});

const all = (): boolean => true;

describe('which mark a press takes', () => {
  it('takes the nearest mark within reach', () => {
    const trace = new MarkTrace();
    trace.begin(1, 0, 0);
    trace.put(0, 100, 100);
    trace.put(1, 120, 100);
    expect(nearestMark(trace, 108, 100, 22, all)).toBe(0);
    expect(nearestMark(trace, 112, 100, 22, all)).toBe(1);
  });

  it('takes nothing when every mark is out of reach', () => {
    const trace = new MarkTrace();
    trace.begin(1, 0, 0);
    trace.put(0, 100, 100);
    expect(nearestMark(trace, 100, 123, 22, all)).toBe(NO_MARK);
    expect(nearestMark(trace, 100, 121, 22, all)).toBe(0);
  });

  it('measures reach on the page, however the picture is scaled', () => {
    const trace = new MarkTrace();
    trace.begin(2, 10, 10);
    trace.put(0, 100, 100);
    expect(nearestMark(trace, 210 + 21, 210, 22, all)).toBe(0);
    expect(nearestMark(trace, 210 + 23, 210, 22, all)).toBe(NO_MARK);
  });

  it('passes over a mark no control turns', () => {
    const trace = new MarkTrace();
    trace.begin(1, 0, 0);
    trace.put(0, 100, 100);
    trace.put(1, 110, 100);
    expect(nearestMark(trace, 101, 100, 22, (marker) => marker === 1)).toBe(1);
  });
});

describe('the path a mark travels', () => {
  it('a drag along the path moves the value by the share of the path covered', () => {
    const path = pathAlong((value) => ({ x: 100 + value * 200, y: 50 }));
    expect(path.moves()).toBe(true);
    expect(path.share(50, 0, 0.5)).toBeCloseTo(0.25, 5);
    expect(path.share(-20, 0, 0.5)).toBeCloseTo(-0.1, 5);
  });

  it('a drag across the path moves nothing', () => {
    const path = pathAlong((value) => ({ x: 100 + value * 200, y: 50 }));
    expect(path.share(0, 40, 0.5)).toBeCloseTo(0, 5);
  });

  it('a mark that climbs as its value grows is raised by dragging up', () => {
    const path = pathAlong((value) => ({ x: 80, y: 300 - value * 240 }));
    expect(path.share(0, -24, 0.2)).toBeCloseTo(0.1, 5);
    expect(path.share(0, 24, 0.2)).toBeCloseTo(-0.1, 5);
  });

  it('follows a path that bends, by the direction it has where the mark stands', () => {
    const path = pathAlong((value) =>
      value < 0.5 ? { x: 100 + value * 200, y: 100 } : { x: 200, y: 100 - (value - 0.5) * 200 },
    );
    expect(path.share(10, 0, 0.2)).toBeGreaterThan(0);
    expect(path.share(10, 0, 0.8)).toBeCloseTo(0, 5);
    expect(path.share(0, -10, 0.8)).toBeGreaterThan(0);
  });

  it('a mark that jumps between a few places still answers from between two of them', () => {
    const path = pathAlong((value) => ({ x: 100 + Math.round(value * 3) * 60, y: 40 }));
    expect(path.moves()).toBe(true);
    expect(path.share(30, 0, 1 / 3)).toBeGreaterThan(0);
    expect(path.share(-30, 0, 1 / 3)).toBeLessThan(0);
  });

  it('a mark held at one end of its path still answers by the way it leaves', () => {
    const path = pathAlong((value) => ({ x: Math.min(300, 100 + value * 400), y: 50 }));
    expect(path.share(-10, 0, 0.9)).toBeLessThan(0);
  });

  it('a mark that stays put has no path to drag along', () => {
    const still = pathAlong(() => ({ x: 100, y: 100 }));
    expect(still.moves()).toBe(false);
    const barely = pathAlong((value) => ({ x: 100 + value * (MIN_TRAVEL - 1), y: 100 }));
    expect(barely.moves()).toBe(false);
  });

  it('a mark that goes out and comes back, or only trembles, has no one way to be dragged', () => {
    const thereAndBack = pathAlong((value) => ({ x: 100 + Math.abs(value - 0.5) * 300, y: 100 }));
    expect(thereAndBack.moves()).toBe(false);
    const trembling = pathAlong((value) => ({ x: 100 + value * 22, y: 100 + Math.sin(value * 40) * 6 }));
    expect(trembling.moves()).toBe(false);
    const bent = pathAlong((value) => ({ x: 100 + Math.cos(value * Math.PI) * 80, y: 100 + Math.sin(value * Math.PI) * 80 }));
    expect(bent.moves()).toBe(true);
  });

  it('a short path never sweeps the whole range faster than the slowest sweep allows', () => {
    const path = pathAlong((value) => ({ x: 100 + value * 30, y: 100 }));
    expect(path.moves()).toBe(true);
    expect(path.share(30, 0, 0.5)).toBeCloseTo(30 / SLOWEST_SWEEP, 5);
  });

  it('a mark missing from some of the samples takes the nearest place it was seen', () => {
    const path = new MarkPath();
    path.begin();
    for (let sample = 4; sample <= PATH_SAMPLES - 4; sample++) {
      path.put(sample, 100 + (sample / PATH_SAMPLES) * 240, 50);
    }
    path.settle();
    expect(path.moves()).toBe(true);
    expect(path.share(24, 0, 0.5)).toBeCloseTo(0.1, 5);
    expect(path.share(24, 0, 0)).toBeGreaterThan(0);
  });
});
