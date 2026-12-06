import { flush } from 'solid-js';
import { expect, it } from 'vitest';
import { Selection } from '../../src/ui/state/selection.ts';

const step = { track: 1, row: 2, step: 3 };
const other = { track: 1, row: 2, step: 4 };
const steps = (): number => 16;

it('holds a step only while it is pressed', () => {
  const selection = new Selection(steps);
  selection.hold(step);
  flush();
  expect(selection.includes(step)).toBe(true);
  selection.unhold(step);
  flush();
  expect(selection.current()).toBeNull();
});

it('keeps a sticky step after the press until it is cleared', () => {
  const selection = new Selection(steps);
  selection.hold(step);
  selection.stick(step);
  selection.unhold(step);
  flush();
  expect(selection.includes(step)).toBe(true);
  selection.turn(step);
  flush();
  expect(selection.includes(step)).toBe(true);
  selection.clear();
  flush();
  expect(selection.current()).toBeNull();
});

it('lets go of a long-pressed step when a knob was turned during the press', () => {
  const selection = new Selection(steps);
  selection.hold(step);
  selection.stick(step);
  selection.turn(step);
  selection.unhold(step);
  flush();
  expect(selection.current()).toBeNull();
});

it('ignores the release of a step that another press replaced', () => {
  const selection = new Selection(steps);
  selection.hold(step);
  selection.hold(other);
  selection.unhold(step);
  flush();
  expect(selection.includes(other)).toBe(true);
});

it('counts a turn only for the step that was turned', () => {
  const selection = new Selection(steps);
  selection.hold(other);
  selection.turn(step);
  expect(selection.wasTurned()).toBe(false);
  selection.turn(other);
  expect(selection.wasTurned()).toBe(true);
});

it('takes every step from the held one to where the drag reached, in either direction', () => {
  const selection = new Selection(steps);
  selection.select(step);
  selection.extend(step, 6);
  flush();
  expect(selection.span()).toEqual({ track: 1, row: 2, first: 3, last: 6 });
  expect(selection.includes({ track: 1, row: 2, step: 5 })).toBe(true);
  expect(selection.includes({ track: 1, row: 3, step: 5 })).toBe(false);
  selection.extend(step, 1);
  flush();
  expect(selection.span()).toEqual({ track: 1, row: 2, first: 1, last: 3 });
  expect(selection.current()).toEqual(step);
});

it('reaches only along the row of a step that stays selected', () => {
  const selection = new Selection(steps);
  selection.hold(step);
  expect(selection.reachTo(other)).toBe(false);
  selection.stick(step);
  expect(selection.reachTo({ track: 1, row: 0, step: 4 })).toBe(false);
  expect(selection.reachTo(other)).toBe(true);
  expect(selection.spanNow()).toEqual({ track: 1, row: 2, first: 3, last: 4 });
});

it('goes back to one step when another step is held', () => {
  const selection = new Selection(steps);
  selection.select(step);
  selection.extend(step, 9);
  selection.hold(other);
  flush();
  expect(selection.span()).toEqual({ track: 1, row: 2, first: 4, last: 4 });
  expect(selection.stays()).toBe(false);
});

it('tells its owner when nothing is selected any more, not when one step replaces another', () => {
  let emptied = 0;
  const selection = new Selection(steps, () => {
    emptied += 1;
  });
  selection.select(step);
  selection.hold(other);
  expect(emptied).toBe(0);
  selection.unhold(other);
  expect(emptied).toBe(1);
});

it('drops a step that is no longer there and keeps one that is', () => {
  const selection = new Selection(steps);
  selection.hold(step);
  selection.stick(step);
  selection.keepWithin(() => true);
  expect(selection.peek()).toEqual(step);
  selection.keepWithin(() => false);
  flush();
  expect(selection.current()).toBeNull();
  expect(selection.isSticky()).toBe(false);
});

it('reaches no further than the steps the pattern has', () => {
  const selection = new Selection(steps);
  selection.select({ track: 1, row: 2, step: 15 });
  selection.reachTo({ track: 1, row: 2, step: 16 });
  expect(selection.spanNow()).toEqual({ track: 1, row: 2, first: 15, last: 15 });
  selection.select({ track: 1, row: 2, step: 0 });
  selection.reachTo({ track: 1, row: 2, step: -1 });
  expect(selection.spanNow()).toEqual({ track: 1, row: 2, first: 0, last: 0 });
  selection.extend({ track: 1, row: 2, step: 0 }, 40);
  expect(selection.spanNow()).toEqual({ track: 1, row: 2, first: 0, last: 15 });
});

it('pulls a range back in when its pattern gets shorter', () => {
  let length = 16;
  const selection = new Selection(() => length);
  selection.select(step);
  selection.reachTo({ track: 1, row: 2, step: 12 });
  length = 8;
  selection.keepWithin(() => true);
  expect(selection.spanNow()).toEqual({ track: 1, row: 2, first: 3, last: 7 });
});
