import { describe, expect, it } from 'vitest';
import { SAMPLE_RATE } from '../../src/generated/records.ts';
import { BandResponse, type BandKind, bandKind } from '../../src/ui/illustration/eq.ts';

const Q = Math.SQRT1_2;

function drawn(kind: BandKind, hz: number, gain: number, at: number): number {
  const band = new BandResponse();
  band.set(kind, hz, gain, Q);
  const omega = (Math.PI * 2 * at) / SAMPLE_RATE;
  return band.decibels(Math.cos(omega), Math.sin(omega));
}

describe('the drawn EQ curve', () => {
  it('ends in a shelf on each side with bells between', () => {
    expect([0, 1, 2, 3].map((band) => bandKind(band, 4))).toEqual([
      'low_shelf',
      'peak',
      'peak',
      'high_shelf',
    ]);
  });

  it.each([-18, -6, 9, 18])('moves the lows by %d dB and leaves the highs', (gain) => {
    expect(drawn('low_shelf', 400, gain, 20)).toBeCloseTo(gain, 0);
    expect(drawn('low_shelf', 400, gain, 400)).toBeCloseTo(gain / 2, 1);
    expect(drawn('low_shelf', 400, gain, 12_000)).toBeCloseTo(0, 1);
  });

  it.each([-18, -6, 9, 18])('moves the highs by %d dB and leaves the lows', (gain) => {
    expect(drawn('high_shelf', 2_000, gain, 20_000)).toBeCloseTo(gain, 0);
    expect(drawn('high_shelf', 2_000, gain, 2_000)).toBeCloseTo(gain / 2, 1);
    expect(drawn('high_shelf', 2_000, gain, 50)).toBeCloseTo(0, 1);
  });

  it.each([-12, 12])('moves one frequency by %d dB with a bell', (gain) => {
    expect(drawn('peak', 1_000, gain, 1_000)).toBeCloseTo(gain, 3);
    expect(drawn('peak', 1_000, gain, 30)).toBeCloseTo(0, 0);
  });
});
