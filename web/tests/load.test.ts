import { describe, expect, it } from 'vitest';

import { LoadMeter } from '../src/host/load.ts';

const QUANTUM_MS = 128000 / 48000;

function reports(spentMs: readonly number[]): (number | null)[] {
  let time = 0;
  const meter = new LoadMeter(() => time);
  return spentMs.map((spent) => {
    time += 5;
    meter.begin();
    time += spent;
    return meter.end(QUANTUM_MS);
  });
}

describe('the load meter', () => {
  it('reports the share of real time spent rendering once every sixteen quanta', () => {
    const found = reports(Array.from({ length: 32 }, () => QUANTUM_MS / 4));
    expect(found.filter((report) => report !== null)).toHaveLength(2);
    expect(found[15]).toBeCloseTo(0.25, 6);
    expect(found[31]).toBeCloseTo(0.25, 6);
    expect(found.slice(0, 15).every((report) => report === null)).toBe(true);
  });

  it('counts time only between begin and end, and starts each report afresh', () => {
    const heavy = Array.from({ length: 16 }, () => QUANTUM_MS * 1.5);
    const idle = Array.from({ length: 16 }, () => 0);
    const found = reports([...heavy, ...idle]);
    expect(found[15]).toBeCloseTo(1.5, 6);
    expect(found[31]).toBe(0);
  });

  it('averages a coarse clock over the report', () => {
    const coarse = Array.from({ length: 16 }, (_, quantum) => (quantum % 4 === 0 ? 1 : 0));
    expect(reports(coarse)[15]).toBeCloseTo(4 / (16 * QUANTUM_MS), 6);
  });

  it('never reports a negative load when the clock steps back', () => {
    expect(reports(Array.from({ length: 16 }, () => -1))[15]).toBe(0);
  });
});
