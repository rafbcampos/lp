
import { describe, expect, it } from 'vitest';

import { goldenCases, loadEngine, replay } from './support/golden.ts';

const TOLERANCE = 1e-5;

function peakDifference(rendered: Float32Array, reference: Float32Array): number {
  let peak = 0;
  for (let frame = 0; frame < reference.length; frame++) {
    const difference = Math.abs((rendered[frame] ?? Number.NaN) - (reference[frame] ?? Number.NaN));
    if (Number.isNaN(difference)) return Number.POSITIVE_INFINITY;
    peak = Math.max(peak, difference);
  }
  return peak;
}

describe('the WASM engine against the native goldens', () => {
  const cases = goldenCases();

  it('has golden cases to check', () => {
    expect(cases.length).toBeGreaterThan(0);
  });

  for (const golden of cases) {
    it(`renders ${golden.name} like the native engine`, () => {
      const rendered = replay(loadEngine(), golden.log);

      expect(Array.from(rendered.replies)).toEqual(Array.from(golden.reference.replies));
      expect(rendered.left.length).toBe(golden.reference.left.length);
      expect(peakDifference(rendered.left, golden.reference.left)).toBeLessThanOrEqual(TOLERANCE);
      expect(peakDifference(rendered.right, golden.reference.right)).toBeLessThanOrEqual(TOLERANCE);
      const loudest = golden.reference.left.reduce((peak, s) => Math.max(peak, Math.abs(s)), 0);
      expect(loudest).toBeGreaterThan(0.01);
    });
  }
});
