import { beforeEach, expect, it } from 'vitest';
import type { Action } from '../../src/generated/protocol.ts';
import { Mirror, OFF } from '../../src/ui/state/mirror.ts';
import { Selection } from '../../src/ui/state/selection.ts';
import { StepWriter } from '../../src/ui/step-writer.ts';

const cell = { row: 0, step: 3 };
let mirror: Mirror;
let sent: Action[];
let frames: (() => void)[];
let topPitch: number;
let writer: StepWriter;

beforeEach(() => {
  mirror = new Mirror();
  sent = [];
  frames = [];
  topPitch = 60;
  writer = new StepWriter(
    {
      mirror,
      selection: new Selection(() => 16),
      gestureId: () => 1,
      dispatch: (action) => sent.push(action),
    },
    {
      keyOf: (at) => ({ track: 0, row: 0, step: at.step, pitch: topPitch - at.row }),
      put: () => undefined,
      clear: () => undefined,
      touched: () => undefined,
    },
    (run) => frames.push(run),
  );
});

it('keeps a velocity drag on the note it began on while the rows scroll', () => {
  writer.hold(cell, 5);
  topPitch = 62;
  writer.setLevel(cell, 0.8, 5);
  writer.setLevel(cell, 0.9, 5);
  writer.finish(5);
  expect(sent.map((action) => (action.type === 'set_step_velocity' ? action.pitch : -1))).toEqual([
    60, 60,
  ]);
});

it('keeps a tap on the note it began on while the rows scroll', () => {
  writer.hold(cell, 5);
  topPitch = 62;
  writer.clear(cell, 5);
  expect(mirror.ahead.peek({ track: 0, row: 0, step: 3, pitch: 60 })).toBe(OFF);
  expect(mirror.ahead.peek({ track: 0, row: 0, step: 3, pitch: 62 })).toBeUndefined();
});

it('stops a velocity drag that was rejected from drawing or sending more', () => {
  writer.setLevel(cell, 0.8, 5);
  writer.setLevel(cell, 0.85, 5);
  mirror.receive({ type: 'rejected', reason: { type: 'unknown_note' }, gesture_id: 5, turn: null });
  writer.setLevel(cell, 0.9, 5);
  for (const run of frames.splice(0)) run();
  writer.finish(5);
  expect(mirror.isOnNow({ track: 0, row: 0, step: 3, pitch: 60 })).toBe(false);
  expect(sent).toHaveLength(1);
});

it('cancels a drag without sending the value that was still waiting', () => {
  writer.setLevel(cell, 0.8, 5);
  writer.setLevel(cell, 0.9, 5);
  writer.cancel(5);
  for (const run of frames.splice(0)) run();
  writer.finish(5);
  expect(sent.map((action) => action.type)).toEqual(['set_step_velocity', 'cancel_gesture']);
  expect(mirror.ahead.peek({ track: 0, row: 0, step: 3, pitch: 60 })).toBeUndefined();
});

it('selects a step from the keyboard only when it holds something, then reaches along its row', () => {
  const selection = new Selection(() => 16);
  const picker = new StepWriter(
    { mirror, selection, gestureId: () => 1, dispatch: () => undefined },
    {
      keyOf: (at) => ({ track: 0, row: 0, step: at.step }),
      put: () => undefined,
      clear: () => undefined,
      touched: () => undefined,
    },
  );
  picker.select(cell);
  expect(selection.peek()).toBeNull();
  picker.put(cell, 2);
  picker.select(cell);
  expect(selection.isSticky()).toBe(true);
  expect(picker.reach({ row: 0, step: 6 })).toBe(true);
  expect(selection.spanNow()).toEqual({ track: 0, row: 0, first: 3, last: 6 });
});
