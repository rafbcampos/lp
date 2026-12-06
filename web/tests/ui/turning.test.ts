import { describe, expect, it } from 'vitest';
import {
  DETENT_WIDTH,
  FINE,
  type Shape,
  Turning,
  continuousKeys,
  keyMove,
  wheelPixels,
} from '../../src/ui/state/turning.ts';

const keys = continuousKeys();
const plain: Shape = { steps: null, detent: null, keys };
const bipolar: Shape = { steps: null, detent: 0.5, keys };
const modes: Shape = { steps: 3, detent: null, keys: { arrow: 0.5, finer: 0.5, page: 0.5 } };

function turned(shape: Shape, from: number): Turning {
  const turning = new Turning(() => shape);
  turning.place(from);
  return turning;
}

describe('turning a continuous value', () => {
  it('moves by exactly the share it is given, with nothing rounded', () => {
    const turning = turned(plain, 0.2);
    expect(turning.turn(0.0123, false)).toBeCloseTo(0.2123, 10);
    expect(turning.turn(0.00031, false)).toBeCloseTo(0.21261, 10);
  });

  it('adds up shares smaller than any step the text shows', () => {
    const turning = turned(plain, 0.5);
    for (let at = 0; at < 1000; at += 1) turning.turn(0.00001, false);
    expect(turning.value()).toBeCloseTo(0.51, 10);
  });

  it('moves a tenth as far when fine, and switching to fine never jumps', () => {
    const turning = turned(plain, 0.5);
    turning.turn(0.1, false);
    const before = turning.value();
    expect(turning.turn(0, true)).toBe(before);
    expect(turning.turn(0.1, true)).toBeCloseTo(before + 0.1 * FINE, 10);
    expect(turning.turn(0.1, false)).toBeCloseTo(before + 0.1 * FINE + 0.1, 10);
  });

  it('stops at the ends, and turning back moves at once', () => {
    const turning = turned(plain, 0.9);
    expect(turning.turn(0.5, false)).toBe(1);
    expect(turning.turn(-0.1, false)).toBeCloseTo(0.9, 10);
    expect(turning.turn(-5, false)).toBe(0);
  });
});

describe('the detent in the middle of a two-way control', () => {
  it('holds the value at the middle for a short travel, then lets go without a jump', () => {
    const turning = turned(bipolar, 0.45);
    expect(turning.turn(0.05 + DETENT_WIDTH / 2, false)).toBe(0.5);
    expect(turning.turn(DETENT_WIDTH / 2, false)).toBe(0.5);
    expect(turning.turn(0.01, false)).toBeCloseTo(0.51, 10);
  });

  it('takes the same travel to cross whether fine or not', () => {
    const turning = turned(bipolar, 0.5);
    expect(turning.turn(DETENT_WIDTH / 2 - 1e-6, true)).toBe(0.5);
    expect(turning.turn(0.01, true)).toBeCloseTo(0.5 + 0.01 * FINE, 5);
  });

  it('is caught from either side and left from the middle by half its travel', () => {
    const turning = turned(bipolar, 0.5);
    expect(turning.turn(-DETENT_WIDTH / 2 - 0.02, false)).toBeCloseTo(0.48, 10);
    turning.place(0.5);
    expect(turning.turn(DETENT_WIDTH / 2 + 0.02, false)).toBeCloseTo(0.52, 10);
  });

  it('still reaches both ends', () => {
    const turning = turned(bipolar, 0.5);
    expect(turning.turn(2, false)).toBe(1);
    expect(turning.turn(-3, false)).toBe(0);
  });
});

describe('turning a stepped value', () => {
  it('lands only on its positions while the travel underneath adds up', () => {
    const turning = turned(modes, 0);
    expect(turning.turn(0.2, false)).toBe(0);
    expect(turning.turn(0.1, false)).toBe(0.5);
    expect(turning.turn(0.45, false)).toBe(1);
  });

  it('is nudged one position at a time from where it shows', () => {
    const turning = turned(modes, 0.5);
    expect(turning.nudge(0.5)).toBe(1);
    expect(turning.nudge(0.5)).toBe(1);
    expect(turning.nudge(-0.5)).toBe(0.5);
  });
});

describe('nudging', () => {
  it('moves a continuous value by exactly the share and ignores the detent', () => {
    const turning = turned(bipolar, 0.5);
    expect(turning.nudge(0.01)).toBeCloseTo(0.51, 10);
    expect(turning.nudge(-0.02)).toBeCloseTo(0.49, 10);
  });
});

describe('keys', () => {
  it('step finely with arrows, finer with Shift, coarsely by page and to the limits', () => {
    expect(keyMove('ArrowUp', false, plain)).toEqual({ type: 'nudge', share: keys.arrow });
    expect(keyMove('ArrowLeft', true, plain)).toEqual({ type: 'nudge', share: -keys.finer });
    expect(keyMove('PageDown', false, plain)).toEqual({ type: 'nudge', share: -keys.page });
    expect(keyMove('Home', false, plain)).toEqual({ type: 'place', value: 0 });
    expect(keyMove('End', false, plain)).toEqual({ type: 'place', value: 1 });
    expect(keyMove('a', false, plain)).toBeNull();
  });

  it('make Shift finer than an arrow, and an arrow finer than a page', () => {
    expect(keys.finer).toBeLessThan(keys.arrow);
    expect(keys.arrow).toBeLessThan(keys.page);
  });
});

describe('the wheel', () => {
  const PIXELS = 0;
  const LINES = 1;
  const PAGES = 2;

  it('turns up when scrolled up, counting lines and pages as pixels', () => {
    const notch = wheelPixels({ deltaX: 0, deltaY: -100, deltaMode: PIXELS, shiftKey: false });
    expect(notch).toBe(100);
    const lines = wheelPixels({ deltaX: 0, deltaY: 3, deltaMode: LINES, shiftKey: false });
    expect(lines).toBeLessThan(-80);
    expect(lines).toBeGreaterThan(-160);
    expect(wheelPixels({ deltaX: 0, deltaY: 1, deltaMode: PAGES, shiftKey: false })).toBeLessThan(lines);
  });

  it('keeps the small deltas of a trackpad as they are', () => {
    expect(wheelPixels({ deltaX: 0.2, deltaY: -1.5, deltaMode: PIXELS, shiftKey: false })).toBe(1.5);
  });

  it('reads the sideways wheel a browser turns Shift and a wheel into, the same way round', () => {
    expect(wheelPixels({ deltaX: -100, deltaY: 0, deltaMode: PIXELS, shiftKey: true })).toBe(100);
  });

  it('leaves a sideways scroll without Shift alone', () => {
    expect(wheelPixels({ deltaX: 40, deltaY: 2, deltaMode: PIXELS, shiftKey: false })).toBe(0);
  });
});
