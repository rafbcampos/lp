import { expect, it } from 'vitest';
import type { ParamAddress } from '../../src/generated/protocol.ts';
import { knobAction, samePlace } from '../../src/ui/state/knob-place.ts';
import type { LockPlace } from '../../src/ui/state/step-locks.ts';

const address: ParamAddress = { type: 'instrument_source', instrument: 3, param: 4 };
const anchor = { track: 0, row: 2, step: 7 };
const oneStep: LockPlace = {
  anchor,
  span: { track: 0, row: 2, first: 7, last: 7 },
  target: { type: 'source' },
  way: 'same',
};
const range: LockPlace = { ...oneStep, span: { track: 0, row: 2, first: 7, last: 10 } };
const turn = 0.5;

it('changes the sound itself when no step is selected', () => {
  expect(knobAction({ address, lock: null }, turn, 9)).toEqual({
    type: 'set_param',
    address,
    value: 0.5,
    gesture_id: 9,
  });
});

it('locks the one selected step to the turned value', () => {
  expect(knobAction({ address, lock: oneStep }, turn, 9)).toEqual({
    type: 'write_lock',
    track: 0,
    row: 2,
    step: 7,
    target: { type: 'source' },
    param: 4,
    value: 0.5,
    mode: 'absolute',
    gesture_id: 9,
  });
});

it('leaves it to the Editor to move every step of a range as far as the knob was turned', () => {
  expect(knobAction({ address, lock: range }, turn, 9)).toEqual({
    type: 'write_locks',
    track: 0,
    row: 2,
    step: 7,
    to: 10,
    target: { type: 'source' },
    param: 4,
    to_value: 0.5,
    mode: 'relative',
    gesture_id: 9,
  });
});

it('ramps a range to the turned value from wherever the Editor finds its first step', () => {
  expect(knobAction({ address, lock: { ...range, way: 'ramp' } }, turn, 9)).toEqual({
    type: 'write_locks',
    track: 0,
    row: 2,
    step: 7,
    to: 10,
    target: { type: 'source' },
    param: 4,
    to_value: 0.5,
    mode: 'absolute',
    gesture_id: 9,
  });
});

it('treats a knob as another place once the selection or the way of the range changes', () => {
  expect(samePlace({ address, lock: range }, { address, lock: { ...range } })).toBe(true);
  expect(samePlace({ address, lock: range }, { address, lock: oneStep })).toBe(false);
  expect(samePlace({ address, lock: range }, { address, lock: { ...range, way: 'ramp' } })).toBe(
    false,
  );
  expect(samePlace({ address, lock: null }, { address, lock: oneStep })).toBe(false);
});
