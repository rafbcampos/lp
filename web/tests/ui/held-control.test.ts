import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { HeldControl } from '../../src/ui/state/held-control.ts';

let mirrored: number;
let place: string;
let sent: string[];
let painted: number[];
let released: number;
let frames: (() => void)[];
let control: HeldControl<string>;

const frame = (): void => {
  for (const run of frames.splice(0)) run();
};

beforeEach(() => {
  mirrored = 0.5;
  place = 'step 4';
  sent = [];
  painted = [];
  released = 0;
  frames = [];
  let gesture = 0;
  control = new HeldControl<string>({
    gestureId: () => (gesture += 1),
    target: () => place,
    sameTarget: (a, b) => a === b,
    mirror: () => mirrored,
    paint: (value) => painted.push(value),
    send: (value, id, target) => sent.push(`${target} ${value} g${id}`),
    cancel: (id) => sent.push(`cancel g${id}`),
    released: () => {
      released += 1;
    },
    schedule: (run) => frames.push(run),
  });
  control.mirrorChanged();
});

afterEach(() => {
  control.dispose();
});

describe('the target of a gesture', () => {
  it('is the one it began on, for every send', () => {
    control.begin();
    control.set(0.6);
    place = 'base';
    frame();
    control.set(0.7);
    control.set(0.8);
    control.end();
    expect(sent).toEqual(['step 4 0.6 g1', 'step 4 0.7 g1', 'step 4 0.8 g1']);
  });

  it('covers a trailing value that a later frame or an unmount sends', () => {
    control.begin();
    control.set(0.6);
    control.set(0.7);
    place = 'another step';
    frame();
    control.set(0.8);
    control.dispose();
    expect(sent).toEqual(['step 4 0.6 g1', 'step 4 0.7 g1', 'step 4 0.8 g1']);
  });

  it('is taken afresh by the next gesture', () => {
    control.begin();
    control.set(0.6);
    control.end();
    frame();
    place = 'base';
    control.begin();
    control.set(0.7);
    expect(sent.at(-1)).toBe('base 0.7 g2');
    expect(control.begunOn()).toBe('base');
  });

  it('gives way to the mirror at the end when the control now shows another', () => {
    control.begin();
    control.set(0.6);
    place = 'base';
    control.end();
    expect(control.shown()).toBe(0.5);
    expect(released).toBe(1);
  });

  it('gives way while settling when the control comes to show another', () => {
    control.begin();
    control.set(0.6);
    control.end();
    expect(control.shown()).toBe(0.6);
    place = 'base';
    control.mirrorChanged();
    expect(control.shown()).toBe(0.5);
  });
});

describe('a rejected gesture', () => {
  it('snaps back and accepts nothing more until the next one', () => {
    control.begin();
    expect(control.set(0.6)).toBe(true);
    control.set(0.7);
    control.rejected(1);
    expect(control.shown()).toBe(0.5);
    expect(painted.at(-1)).toBe(0.5);
    expect(released).toBe(1);
    expect(control.set(0.8)).toBe(false);
    frame();
    control.end();
    expect(sent).toEqual(['step 4 0.6 g1']);
    control.begin();
    expect(control.set(0.9)).toBe(true);
  });

  it('is only the one named', () => {
    control.begin();
    control.rejected(99);
    expect(control.set(0.6)).toBe(true);
  });
});

it('ignores the mirror during a gesture and hands over once it agrees', () => {
  control.begin();
  control.set(0.6);
  mirrored = 0.55;
  control.mirrorChanged();
  expect(control.shown()).toBe(0.6);
  control.end();
  mirrored = 0.6;
  control.mirrorChanged();
  expect(released).toBe(1);
  mirrored = 0.2;
  control.mirrorChanged();
  expect(control.shown()).toBe(0.2);
});

describe('a cancelled gesture', () => {
  it('asks for the value before it and drops the one still waiting', () => {
    control.begin();
    control.set(0.6);
    control.set(0.7);
    control.cancel();
    frame();
    control.end();
    expect(sent).toEqual(['step 4 0.6 g1', 'cancel g1']);
    expect(control.shown()).toBe(0.5);
    expect(released).toBe(1);
  });

  it('asks for nothing when nothing was changed', () => {
    control.begin();
    control.cancel();
    expect(sent).toEqual([]);
  });

  it('shows the value before it until the editor has restored it', () => {
    control.begin();
    control.set(0.6);
    mirrored = 0.6;
    control.mirrorChanged();
    control.cancel();
    expect(control.shown()).toBe(0.5);
    control.mirrorChanged();
    expect(control.shown()).toBe(0.5);
    mirrored = 0.5;
    control.mirrorChanged();
    mirrored = 0.3;
    control.mirrorChanged();
    expect(control.shown()).toBe(0.3);
  });
});
