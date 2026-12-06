import { flush } from 'solid-js';
import { expect, it } from 'vitest';
import type { StepView } from '../../src/generated/protocol.ts';
import { type Chip, Strip, chipId, chipOn } from '../../src/ui/state/strip.ts';

const chance: Chip = { type: 'param', param: 0 };
const glide: Chip = { type: 'command', kind: 'glide' };

it('keeps one chip open at a time and closes it when it is tapped again', () => {
  const strip = new Strip();
  strip.toggle(chance);
  strip.toggle(glide);
  flush();
  expect(strip.opened()).toEqual(glide);
  strip.toggle(glide);
  flush();
  expect(strip.opened()).toBeNull();
});

function stepWith(locks: StepView['locks'], commands: StepView['commands']): StepView {
  return {
    row: 0,
    step: 0,
    notes: [],
    instrument: null,
    probability: 100,
    condition: { type: 'always' },
    condition_text: '',
    params: [],
    locks,
    commands,
    strikes: 1,
  };
}

it('shows no drawer for a lock or a command the step no longer has, so Escape can go on to the step', () => {
  const tone: Chip = { type: 'lock', target: { type: 'source' }, param: 2 };
  const held = stepWith(
    [
      {
        lock: { target: { type: 'source' }, param: 2, value: 0.5, mode: 'absolute', ramp: false, random: 0 },
        shown: 0.5,
        name: 'Tone',
        owner: 'Drum',
        module: 'lp.drum',
      },
    ],
    [{ kind: 'glide', params: [] }],
  );
  const bare = stepWith([], []);
  expect(chipOn(tone, held, false)).toEqual(tone);
  expect(chipOn(tone, bare, false)).toBeNull();
  expect(chipOn(glide, held, false)).toEqual(glide);
  expect(chipOn(glide, bare, false)).toBeNull();
  expect(chipOn(chance, undefined, false)).toBeNull();
  expect(chipOn(null, held, false)).toBeNull();
});

it('shows the drawers of one step only while one step is selected', () => {
  const held = stepWith([], []);
  expect(chipOn({ type: 'velocity' }, held, true)).toBeNull();
  expect(chipOn({ type: 'gate' }, held, true)).toBeNull();
  expect(chipOn({ type: 'notes' }, held, true)).toBeNull();
  expect(chipOn({ type: 'velocity' }, held, false)).toEqual({ type: 'velocity' });
  expect(chipOn(chance, held, true)).toEqual(chance);
});

it('tells the locks of one parameter apart by what they lock', () => {
  const insert: Chip = { type: 'lock', target: { type: 'insert', slot: 1 }, param: 2 };
  const bus: Chip = { type: 'lock', target: { type: 'bus_insert', bus: 0, slot: 1 }, param: 2 };
  expect(chipId(insert)).not.toBe(chipId(bus));
  const strip = new Strip();
  strip.toggle(insert);
  strip.toggle(bus);
  flush();
  expect(strip.opened()).toEqual(bus);
});

it('starts a song with the strip closed, collapsed and changing every step alike', () => {
  const strip = new Strip();
  strip.open(chance);
  strip.expand(true);
  strip.setWay('ramp');
  strip.reset();
  flush();
  expect(strip.opened()).toBeNull();
  expect(strip.expanded()).toBe(false);
  expect(strip.way()).toBe('same');
});
