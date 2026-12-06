import { describe, expect, it } from 'vitest';
import type { SlotView, TargetView } from '../../src/generated/protocol.ts';
import {
  MAIN,
  byOwner,
  placeShown,
  sameTarget,
  targetId,
} from '../../src/ui/state/synth-place.ts';

const cutoff: TargetView = { target: { type: 'shell', param: 1 }, name: 'Cutoff', owner: 'Shape' };
const resonance: TargetView = {
  target: { type: 'shell', param: 2 },
  name: 'Resonance',
  owner: 'Shape',
};
const detune: TargetView = {
  target: { type: 'source', param: 1 },
  name: 'Detune',
  owner: 'Subtractive',
};
const rate: TargetView = {
  target: { type: 'slot', slot: 1, param: 1 },
  name: 'Rate',
  owner: 'LFO 2',
};

const envelope: SlotView = {
  kind: 'envelope',
  name: 'Envelope 1',
  target: cutoff,
  params: [],
  targets: [detune, cutoff, resonance, rate],
};

const pages = [{ name: 'Filter' }, { name: 'Voice' }];

describe('the place shown on the synth', () => {
  it('keeps a page or a filled slot that is still there', () => {
    expect(placeShown({ type: 'page', name: 'Voice' }, pages, [])).toEqual({
      type: 'page',
      name: 'Voice',
    });
    expect(placeShown({ type: 'slot', slot: 1 }, pages, [null, envelope])).toEqual({
      type: 'slot',
      slot: 1,
    });
  });

  it('goes back to the main page when the slot was emptied or the engine has no such page', () => {
    expect(placeShown({ type: 'slot', slot: 0 }, pages, [null, envelope])).toBe(MAIN);
    expect(placeShown({ type: 'slot', slot: 7 }, pages, [null, envelope])).toBe(MAIN);
    expect(placeShown({ type: 'page', name: 'Mixer' }, pages, [])).toBe(MAIN);
  });
});

describe('the targets a slot may aim at', () => {
  it('are listed under their owners in the order the Editor gave', () => {
    expect(byOwner(envelope.targets)).toEqual([
      { owner: 'Subtractive', targets: [detune] },
      { owner: 'Shape', targets: [cutoff, resonance] },
      { owner: 'LFO 2', targets: [rate] },
    ]);
  });

  it('are the same only when they are the same parameter of the same owner', () => {
    expect(sameTarget(cutoff.target, { type: 'shell', param: 1 })).toBe(true);
    expect(sameTarget(cutoff.target, resonance.target)).toBe(false);
    expect(sameTarget(cutoff.target, { type: 'source', param: 1 })).toBe(false);
    expect(sameTarget(rate.target, { type: 'slot', slot: 2, param: 1 })).toBe(false);
    expect(sameTarget(rate.target, { type: 'slot', slot: 1, param: 1 })).toBe(true);
  });

  it('have one name each for a control to be found by', () => {
    const names = envelope.targets.map((known) => targetId(known.target));
    expect(names).toEqual(['source-1', 'shell-1', 'shell-2', 'slot-1-1']);
  });
});
