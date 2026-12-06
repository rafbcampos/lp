import { expect, it } from 'vitest';

import type { ChainAddress, View } from '../../src/generated/protocol.ts';
import { Pointing, standOf } from '../../src/ui/state/pointing.ts';

const OVERVIEW: View = { type: 'overview' };
const BASS: View = { type: 'pitch_editor', track: 1 };

function rig() {
  const shown: View[] = [];
  const later: (() => void)[] = [];
  const pointing = new Pointing(
    (view) => shown.push(view),
    (run) => later.push(run),
  );
  const settle = (): void => {
    for (const run of later.splice(0)) run();
  };
  return { pointing, shown, settle };
}

it('shows a view at once while no control is held', () => {
  const { pointing, shown } = rig();
  pointing.show(BASS);
  expect(shown).toEqual([BASS]);
});

it('keeps a view until every held control is let go, and then shows the latest', () => {
  const { pointing, shown, settle } = rig();
  pointing.held();
  pointing.held();
  pointing.show(OVERVIEW);
  pointing.show(BASS);
  pointing.released();
  settle();
  expect(shown).toEqual([]);
  pointing.released();
  expect(shown).toEqual([]);
  settle();
  expect(shown).toEqual([BASS]);
  settle();
  expect(shown).toEqual([BASS]);
});

it('does not show a kept view if another control is held before it could', () => {
  const { pointing, shown, settle } = rig();
  pointing.held();
  pointing.show(BASS);
  pointing.released();
  pointing.held();
  settle();
  expect(shown).toEqual([]);
  pointing.released();
  settle();
  expect(shown).toEqual([BASS]);
});

it('counts a release it never saw begin as nothing', () => {
  const { pointing, shown } = rig();
  pointing.released();
  pointing.held();
  pointing.show(BASS);
  expect(shown).toEqual([]);
});

it('knows where each view stands in the app', () => {
  const master: ChainAddress = { type: 'master' };
  const stands = (
    [
      { type: 'home' },
      OVERVIEW,
      { type: 'kit_editor', track: 0 },
      BASS,
      { type: 'chord', step: 16 },
      { type: 'section', row: 2 },
      { type: 'synth', track: 0, row: 3, page: { type: 'named', name: 'Filter' } },
      { type: 'synth', track: 0, row: 3, page: { type: 'named', name: 'Filter', part: 1 } },
      { type: 'synth', track: 1, row: 0, page: { type: 'slot', slot: 1 } },
      { type: 'synth', track: 1, row: 0, page: { type: 'main' } },
      { type: 'effects', track: 1 },
      { type: 'effect', chain: master, slot: 2 },
      { type: 'eq', chain: { type: 'bus', bus: 1 } },
    ] satisfies View[]
  ).map(standOf);
  expect(stands).toEqual([
    null,
    { screen: 'sequencer', grid: 'overview' },
    { screen: 'sequencer', grid: 'track' },
    { screen: 'sequencer', grid: 'track' },
    { screen: 'sequencer', chord: 16 },
    { screen: 'sequencer' },
    { screen: 'synth', synth: { row: 3, place: { type: 'page', stage: 'Filter', part: 0 } } },
    { screen: 'synth', synth: { row: 3, place: { type: 'page', stage: 'Filter', part: 1 } } },
    { screen: 'synth', synth: { row: 0, place: { type: 'slot', slot: 1 } } },
    { screen: 'synth', synth: { row: 0, place: { type: 'main' } } },
    { screen: 'effects', effect: null },
    { screen: 'effects', effect: { type: 'slot', chain: master, slot: 2 } },
    { screen: 'effects', effect: { type: 'eq', chain: { type: 'bus', bus: 1 } } },
  ]);
});
