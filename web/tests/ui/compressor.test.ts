import { describe, expect, it } from 'vitest';
import { compressorCurve, compressorOutput, heldBack } from '../../../modules/compressor/graphic.ts';
import { compressorCurves } from '../../src/generated/laws.ts';
import { MOD_SLOTS, NO_PLAYHEAD, PLAYHEADS, SCOPE_FRAMES, TRACKS } from '../../src/generated/records.ts';
import { Reals } from '../../src/ui/illustration/curves.ts';
import { type Levels, NO_VOICE } from '../../src/ui/illustration/illustration.ts';
import { fromList, moduleOf } from '../support/pictures.ts';

function heard(key: number, meter: number | null): Levels {
  return {
    peakLeft: key,
    peakRight: key,
    peak: key,
    voices: 1,
    track: key,
    key,
    tracks: new Float32Array(TRACKS),
    slots: new Float32Array(MOD_SLOTS),
    slotsOf: NO_VOICE,
    scope: new Float32Array(SCOPE_FRAMES),
    scopeStart: 0,
    meter,
    playheads: new Uint32Array(PLAYHEADS).fill(NO_PLAYHEAD),
    playheadsOf: NO_VOICE,
    stages: new Float32Array(25),
  };
}

describe('the compressor picture', () => {
  it('holds the sound back by the reduction the engine reports, whatever it hears', () => {
    expect(heldBack(heard(0.9, 7.5))).toBe(-7.5);
    expect(heldBack(heard(0.01, 7.5))).toBe(-7.5);
    expect(heldBack(heard(0.9, 0))).toBeCloseTo(0);
  });

  it('holds nothing back while the engine reports no reduction for it', () => {
    expect(heldBack(heard(0.9, null))).toBe(0);
  });
});

const compressor = moduleOf('lp.compressor');
const compressorReals = new Reals(compressor.params);
const CLOSE_DB = 1;

describe('the compressor gain curve', () => {
  it('lies where the compressor really puts each level, measured through the effect', () => {
    const wrong = compressorCurves.filter((law) => {
      const curve = compressorCurve(fromList(law.values), compressorReals);
      return law.x.some((input, index) => Math.abs(compressorOutput(curve, input) - (law.y[index] ?? 0)) > CLOSE_DB);
    });
    expect(wrong.map((law) => law.values)).toEqual([]);
  });
});
