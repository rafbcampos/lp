import { afterEach, describe, expect, it, vi } from 'vitest';

import { LoadMeter, workletClock } from '../src/host/load.ts';

const QUANTUM_MS = 128000 / 48000;
const QUANTA_PER_REPORT = 16;

interface Quantum {
  readonly beganMs: number;
  readonly spentMs: number;
}

function steady(count: number, firstMs: number, spentMs: number): Quantum[] {
  return Array.from({ length: count }, (_, index) => ({
    beganMs: firstMs + index * QUANTUM_MS,
    spentMs,
  }));
}

function delayed(quanta: readonly Quantum[], index: number, byMs: number): Quantum[] {
  return quanta.map((quantum, at) =>
    at === index ? { beganMs: quantum.beganMs + byMs, spentMs: quantum.spentMs } : quantum,
  );
}

function reportsInAWorklet(
  quanta: readonly Quantum[],
  dateNow: (trueMs: number) => number,
): number[] {
  let trueMs = 0;
  vi.stubGlobal('performance', undefined);
  vi.spyOn(Date, 'now').mockImplementation(() => dateNow(trueMs));
  const meter = new LoadMeter(workletClock());
  const reports: number[] = [];
  for (const quantum of quanta) {
    trueMs = quantum.beganMs;
    meter.begin();
    trueMs = quantum.beganMs + quantum.spentMs;
    const report = meter.end(QUANTUM_MS);
    if (report !== null) reports.push(report);
  }
  return reports;
}

const wholeMilliseconds = (trueMs: number): number => Math.floor(trueMs);
const SIXTIETH_MS = 1000 / 60;
const resistFingerprinting = (trueMs: number): number =>
  Math.floor(Math.floor(trueMs / SIXTIETH_MS) * SIXTIETH_MS);

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('the load meter on the clock an audio worklet really has (no performance, Date.now)', () => {
  it('is off by less than one clock step in every quantum, whichever way the steps fall', () => {
    const stepPerQuantum = 1 / QUANTUM_MS;
    const cases: readonly (readonly [number, number])[] = [
      [0.995, 2.01],
      [0.005, 2.32],
      [0.4, 0.5],
    ];
    for (const [firstMs, spentMs] of cases) {
      const reports = reportsInAWorklet(
        steady(QUANTA_PER_REPORT * 6, firstMs, spentMs),
        wholeMilliseconds,
      );
      expect(reports).toHaveLength(6);
      for (const report of reports) {
        expect(Math.abs(report - spentMs / QUANTUM_MS)).toBeLessThan(stepPerQuantum);
      }
    }
  });

  it('reports nothing when the clock steps are longer than a quantum, so nothing is culled on a guess', () => {
    const half = QUANTUM_MS / 2;
    const onTime = steady(QUANTA_PER_REPORT * 4, 16, half);
    const withOrdinaryJitter = delayed(delayed(onTime, 6, 0.5), 12, 1);
    expect(reportsInAWorklet(withOrdinaryJitter, resistFingerprinting)).toEqual([]);
  });
});

function fineReports(quantumMs: number, spentMs: number): number[] {
  let time = 0;
  const meter = new LoadMeter(() => time);
  const reports: number[] = [];
  for (let quantum = 0; quantum < QUANTA_PER_REPORT; quantum++) {
    meter.begin();
    time += spentMs;
    const report = meter.end(quantumMs);
    if (report !== null) reports.push(report);
    time += quantumMs - spentMs;
  }
  return reports;
}

describe('the load meter with a fine clock (examined, sound)', () => {
  it('measures against the quantum it is given: 256 frames at 44.1 kHz', () => {
    const quantumMs = 256000 / 44100;
    const [report] = fineReports(quantumMs, quantumMs / 2);
    expect(report).toBeCloseTo(0.5, 9);
  });

  it('reports a finite share on the very first report and for a quantum of no frames', () => {
    expect(fineReports(QUANTUM_MS, 0)).toEqual([0]);
    expect(fineReports(0, 0)).toEqual([0]);
  });
});
