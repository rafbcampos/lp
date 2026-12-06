import { flush } from 'solid-js';
import { beforeEach, describe, expect, it } from 'vitest';
import type { FxView, TrackMix } from '../../src/generated/protocol.ts';
import {
  EffectsPlace,
  type ChainPlace,
  eqAddress,
  insertAddress,
  insertsOf,
  sameAddress,
  sameChain,
} from '../../src/ui/state/chain.ts';
import { Mirror } from '../../src/ui/state/mirror.ts';

function fx(module: string): FxView {
  return {
    module,
    available: true,
    bypass: false,
    wet: 1,
    sidechain: null,
    preset: null,
    params: [],
  };
}

const bass: TrackMix = {
  track: 2,
  name: 'Bass',
  kind: { type: 'melodic', instrument: 0, line: 'bass' },
  role: 'bass',
  range: { low: 28, high: 52 },
  mix: [],
  eq: [],
  inserts: [fx('lp.drive')],
  mute: false,
  solo: false,
};

describe('the addresses of a chain', () => {
  it('name the same place in a track, a bus and the master', () => {
    expect(insertAddress({ type: 'track', track: 3 }, 1, 4)).toEqual({
      type: 'track_insert',
      track: 3,
      slot: 1,
      param: 4,
    });
    expect(insertAddress({ type: 'bus', bus: 1 }, 2, 0)).toEqual({
      type: 'bus_insert',
      bus: 1,
      slot: 2,
      param: 0,
    });
    expect(insertAddress({ type: 'master' }, 0, 5)).toEqual({
      type: 'master_insert',
      slot: 0,
      param: 5,
    });
    expect(eqAddress({ type: 'track', track: 3 }, 1)).toEqual({
      type: 'track_eq',
      track: 3,
      param: 1,
    });
    expect(eqAddress({ type: 'bus', bus: 0 }, 1)).toEqual({ type: 'bus_eq', bus: 0, param: 1 });
    expect(eqAddress({ type: 'master' }, 1)).toEqual({ type: 'master_eq', param: 1 });
  });

  it('are the same only when every part is', () => {
    const one = insertAddress({ type: 'track', track: 3 }, 1, 4);
    expect(sameAddress(one, insertAddress({ type: 'track', track: 3 }, 1, 4))).toBe(true);
    expect(sameAddress(one, insertAddress({ type: 'track', track: 4 }, 1, 4))).toBe(false);
    expect(sameAddress(one, insertAddress({ type: 'track', track: 3 }, 2, 4))).toBe(false);
    expect(sameAddress(one, insertAddress({ type: 'master' }, 1, 4))).toBe(false);
    expect(sameChain({ type: 'bus', bus: 0 }, { type: 'bus', bus: 1 })).toBe(false);
    expect(sameChain({ type: 'bus', bus: 1 }, { type: 'bus', bus: 1 })).toBe(true);
    expect(sameChain({ type: 'master' }, { type: 'bus', bus: 1 })).toBe(false);
  });
});

describe('the open effect', () => {
  let mirror: Mirror;
  let place: EffectsPlace;
  const slot: ChainPlace = { type: 'slot', chain: { type: 'track', track: 2 }, slot: 0 };

  beforeEach(() => {
    mirror = new Mirror();
    mirror.receive({ type: 'track_mix', ...bass });
    mirror.receive({ type: 'bus', bus: 0, inserts: [fx('lp.reverb')], eq: [] });
    mirror.receive({ type: 'master', inserts: [fx('lp.compressor')], eq: [] });
    flush();
    place = new EffectsPlace(mirror);
  });

  it('is found in each kind of chain', () => {
    expect(insertsOf(mirror, { type: 'track', track: 2 })[0]?.module).toBe('lp.drive');
    expect(insertsOf(mirror, { type: 'bus', bus: 0 })[0]?.module).toBe('lp.reverb');
    expect(insertsOf(mirror, { type: 'master' })[0]?.module).toBe('lp.compressor');
  });

  it('gives way to the picture once it is removed', () => {
    place.open(slot);
    flush();
    expect(place.current()).toEqual(slot);
    mirror.receive({ type: 'track_mix', ...bass, inserts: [] });
    flush();
    expect(place.current()).toBeNull();
  });

  it('stays closed when another effect later takes the removed one’s slot', () => {
    place.open(slot);
    mirror.receive({ type: 'track_mix', ...bass, inserts: [] });
    flush();
    place.settle();
    mirror.receive({ type: 'track_mix', ...bass, inserts: [fx('lp.delay')] });
    flush();
    expect(place.current()).toBeNull();
  });

  it('keeps an EQ open, which no chain can lose', () => {
    place.open({ type: 'eq', chain: { type: 'bus', bus: 0 } });
    mirror.receive({ type: 'bus', bus: 0, inserts: [], eq: [] });
    flush();
    place.settle();
    expect(place.current()).toEqual({ type: 'eq', chain: { type: 'bus', bus: 0 } });
  });

  it('closes an EQ when its track is gone', () => {
    place.open({ type: 'eq', chain: { type: 'track', track: 2 } });
    mirror.receive({ type: 'track_mix', ...bass, kind: { type: 'empty' } });
    flush();
    expect(place.current()).toBeNull();
  });
});
