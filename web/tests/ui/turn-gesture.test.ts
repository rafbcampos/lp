import { beforeEach, describe, expect, it } from 'vitest';
import { DETENT_WIDTH, DRAG_SPAN_PX, FINE, WHEEL_PER_DRAG, type Shape, type WheelLike, continuousKeys } from '../../src/ui/state/turning.ts';
import { type Press, TurnGesture, type Turned } from '../../src/ui/state/turn-gesture.ts';

const PIXELS = 0;

class Control implements Turned {
  value = 0.5;
  log: string[] = [];
  begin(): void {
    this.log.push('begin');
  }
  set(value: number): void {
    this.value = value;
  }
  end(): void {
    this.log.push('end');
  }
  cancel(): void {
    this.log.push('cancel');
  }
  shown(): number {
    return this.value;
  }
}

let control: Control;
let shape: Shape;
let fine: boolean[];
let taps: boolean[];
let timers: (() => void)[];
let handlesTaps: boolean;
let gesture: TurnGesture;

function press(pointer: number, x: number, y: number, more: Partial<Press> = {}): Press {
  return {
    pointerId: pointer,
    pointerType: 'mouse',
    clientX: x,
    clientY: y,
    shiftKey: false,
    timeStamp: 0,
    button: 0,
    ...more,
  };
}

beforeEach(() => {
  control = new Control();
  shape = { steps: null, detent: null, keys: continuousKeys() };
  fine = [];
  taps = [];
  timers = [];
  handlesTaps = false;
  gesture = new TurnGesture({
    turned: control,
    shape: () => shape,
    dragSpanPx: () => DRAG_SPAN_PX,
    axis: 'vertical',
    reset: () => 0.25,
    tapped: (onValue) => {
      taps.push(onValue);
      return handlesTaps;
    },
    fineChanged: (on) => fine.push(on),
    wait: (run) => {
      timers.push(run);
      return () => {
        timers = timers.filter((known) => known !== run);
      };
    },
  });
});

function wheel(deltaY: number, shiftKey = false): WheelLike {
  return { deltaX: 0, deltaY, deltaMode: PIXELS, shiftKey };
}

const idle = (): void => {
  for (const run of timers.splice(0)) run();
};

describe('a drag', () => {
  it('moves from the first pixel, in proportion and without rounding', () => {
    gesture.down(press(1, 10, 100), false);
    gesture.move(press(1, 10, 99.5));
    expect(control.value).toBeCloseTo(0.5 + 0.5 / DRAG_SPAN_PX, 12);
    gesture.move(press(1, 10, 63.25));
    expect(control.value).toBeCloseTo(0.5 + 36.75 / DRAG_SPAN_PX, 12);
    gesture.up(press(1, 10, 63.25));
    expect(control.log).toEqual(['begin', 'end']);
  });

  it('goes fine with Shift held from the middle of the drag, without a jump', () => {
    gesture.down(press(1, 0, 100), false);
    gesture.move(press(1, 0, 80));
    const before = control.value;
    gesture.move(press(1, 0, 80, { shiftKey: true }));
    expect(control.value).toBe(before);
    gesture.move(press(1, 0, 60, { shiftKey: true }));
    expect(control.value).toBeCloseTo(before + (20 * FINE) / DRAG_SPAN_PX, 12);
    gesture.move(press(1, 0, 40));
    expect(control.value).toBeCloseTo(before + (20 * FINE + 20) / DRAG_SPAN_PX, 12);
    expect(fine).toEqual([true, false]);
  });

  it('goes fine while a second finger rests on the control', () => {
    gesture.down(press(1, 0, 100), false);
    gesture.down(press(2, 50, 50), false);
    gesture.move(press(1, 0, 90));
    expect(control.value).toBeCloseTo(0.5 + (10 * FINE) / DRAG_SPAN_PX, 12);
    gesture.up(press(2, 50, 50));
    gesture.move(press(1, 0, 80));
    expect(control.value).toBeCloseTo(0.5 + (10 * FINE + 10) / DRAG_SPAN_PX, 12);
    expect(control.log).toEqual(['begin']);
  });

  it('follows the way it was given at the press, from where the value stands at each move', () => {
    const asked: number[] = [];
    const sideways = {
      share: (across: number, down: number, at: number): number => {
        asked.push(at);
        return (across - down) / 100;
      },
    };
    gesture.down(press(1, 0, 0), false, sideways);
    gesture.move(press(1, 10, 0));
    expect(control.value).toBeCloseTo(0.6, 12);
    gesture.move(press(1, 10, 20));
    expect(control.value).toBeCloseTo(0.4, 12);
    expect(asked[0]).toBe(0.5);
    expect(asked[1]).toBeCloseTo(0.6, 12);
    gesture.move(press(1, 20, 20, { shiftKey: true }));
    expect(control.value).toBeCloseTo(0.4 + 0.1 * FINE, 12);
    gesture.up(press(1, 20, 20));
    expect(control.log).toEqual(['begin', 'end']);
  });

  it('forgets the way with the press that gave it', () => {
    gesture.down(press(1, 0, 0), false, { share: () => 0.2 });
    gesture.move(press(1, 0, 5));
    gesture.up(press(1, 0, 5));
    gesture.down(press(2, 0, 100), false);
    gesture.move(press(2, 0, 90));
    expect(control.value).toBeCloseTo(0.7 + 10 / DRAG_SPAN_PX, 12);
  });

  it('follows sideways as well as upright when the control lies flat', () => {
    const flat = new TurnGesture({
      turned: control,
      shape: () => shape,
      dragSpanPx: () => DRAG_SPAN_PX,
      axis: 'both',
      reset: () => null,
      tapped: () => false,
      fineChanged: () => undefined,
    });
    flat.down(press(1, 0, 0), false);
    flat.move(press(1, 20, 0));
    expect(control.value).toBeCloseTo(0.5 + 20 / DRAG_SPAN_PX, 12);
  });
});

describe('a tap', () => {
  it('takes back the little a shaky finger moved and counts as a tap', () => {
    const finger = { pointerType: 'touch' };
    gesture.down(press(1, 0, 100, finger), false);
    gesture.move(press(1, 0, 97, finger));
    gesture.up(press(1, 0, 97, { ...finger, timeStamp: 10 }));
    expect(control.log).toEqual(['begin', 'cancel']);
    expect(taps).toEqual([false]);
  });

  it('is never a mouse that moved, however little', () => {
    gesture.down(press(1, 0, 100), false);
    gesture.move(press(1, 0, 99));
    gesture.up(press(1, 0, 99, { timeStamp: 10 }));
    expect(control.log).toEqual(['begin', 'end']);
    expect(control.value).toBeCloseTo(0.5 + 1 / DRAG_SPAN_PX, 12);
    expect(taps).toEqual([]);
  });

  it('twice in quick succession resets to the default as one gesture', () => {
    gesture.down(press(1, 0, 0, { timeStamp: 0 }), false);
    gesture.up(press(1, 0, 0, { timeStamp: 50 }));
    gesture.down(press(1, 0, 0, { timeStamp: 200 }), false);
    gesture.up(press(1, 0, 0, { timeStamp: 250 }));
    expect(control.value).toBe(0.25);
    expect(control.log).toEqual(['begin', 'cancel', 'begin', 'cancel', 'begin', 'end']);
  });

  it('that the owner takes, or two far apart, resets nothing', () => {
    handlesTaps = true;
    gesture.down(press(1, 0, 0, { timeStamp: 0 }), false);
    gesture.up(press(1, 0, 0, { timeStamp: 50 }));
    gesture.down(press(1, 0, 0, { timeStamp: 100 }), true);
    gesture.up(press(1, 0, 0, { timeStamp: 150 }));
    expect(taps).toEqual([false, true]);
    handlesTaps = false;
    gesture.down(press(1, 0, 0, { timeStamp: 1000 }), false);
    gesture.up(press(1, 0, 0, { timeStamp: 1050 }));
    gesture.down(press(1, 0, 0, { timeStamp: 2000 }), false);
    gesture.up(press(1, 0, 0, { timeStamp: 2050 }));
    expect(control.value).toBe(0.5);
  });
});

describe('the wheel', () => {

  it('turns by its travel, and a burst of it is one gesture', () => {
    expect(gesture.wheel(wheel(-100))).toBe(true);
    expect(gesture.wheel(wheel(-1.5))).toBe(true);
    expect(gesture.wheel(wheel(-0.5))).toBe(true);
    expect(control.value).toBeCloseTo(0.5 + 102 / (DRAG_SPAN_PX * WHEEL_PER_DRAG), 12);
    expect(control.log).toEqual(['begin']);
    idle();
    expect(control.log).toEqual(['begin', 'end']);
    gesture.wheel(wheel(100));
    expect(control.log).toEqual(['begin', 'end', 'begin']);
  });

  it('turns finely with Shift', () => {
    gesture.wheel(wheel(-100, true));
    expect(control.value).toBeCloseTo(0.5 + (100 * FINE) / (DRAG_SPAN_PX * WHEEL_PER_DRAG), 12);
  });

  it('is left to the page when it carries no upright travel', () => {
    expect(gesture.wheel({ deltaX: 30, deltaY: 0, deltaMode: PIXELS, shiftKey: false })).toBe(false);
    expect(control.log).toEqual([]);
  });

  it('ends its burst when a drag begins', () => {
    gesture.wheel(wheel(-10));
    gesture.down(press(1, 0, 0), false);
    expect(control.log).toEqual(['begin', 'end', 'begin']);
  });

  it('is caught by the detent like a drag', () => {
    shape = { ...shape, detent: 0.5 };
    control.value = 0.49;
    gesture.wheel(wheel(-(0.01 + DETENT_WIDTH / 2) * DRAG_SPAN_PX * WHEEL_PER_DRAG));
    expect(control.value).toBe(0.5);
  });
});

describe('keys', () => {
  it('step from the shown value, in one gesture however long they repeat', () => {
    expect(gesture.key({ key: 'ArrowUp', shiftKey: false })).toBe(true);
    expect(gesture.key({ key: 'ArrowUp', shiftKey: true })).toBe(true);
    expect(control.value).toBeCloseTo(0.511, 12);
    gesture.keyUp('ArrowUp');
    expect(control.log).toEqual(['begin', 'end']);
  });

  it('reach the limits with Home and End', () => {
    gesture.key({ key: 'End', shiftKey: false });
    expect(control.value).toBe(1);
    gesture.key({ key: 'Home', shiftKey: false });
    expect(control.value).toBe(0);
  });

  it('leave other keys alone', () => {
    expect(gesture.key({ key: 'x', shiftKey: false })).toBe(false);
    expect(control.log).toEqual([]);
  });
});

describe('a hardware encoder', () => {
  it('feeds the same accumulator as a drag, as one gesture per burst', () => {
    gesture.turnBy(0.0004, false);
    gesture.turnBy(0.0006, true);
    expect(control.value).toBeCloseTo(0.5 + 0.0004 + 0.0006 * FINE, 12);
    idle();
    expect(control.log).toEqual(['begin', 'end']);
  });
});

describe('a typed value', () => {
  it('is set as one gesture of its own', () => {
    gesture.place(0.8);
    expect(control.value).toBe(0.8);
    expect(control.log).toEqual(['begin', 'end']);
  });
});
