import { describe, expect, it } from 'vitest';
import {
  EnvelopeTrace,
  LfoTrace,
  RANDOM,
  SAW,
  SINE,
  SQUARE,
  TRIANGLE,
  envelopeLevel,
  envelopeTravel,
  phaseOf,
  waveAt,
} from '../../src/ui/illustration/motion.ts';

const FRAME_MS = 16;
const SETTLED_FRAMES = 40;

function settle(follow: () => void): void {
  for (let frame = 0; frame < SETTLED_FRAMES; frame++) follow();
}

function play(trace: LfoTrace, shape: number, cycles: number, span: number): void {
  const reports = 24;
  for (let report = 0; report <= cycles * reports; report++) {
    const value = waveAt(shape, report / reports);
    trace.follow(shape, value, true, span, FRAME_MS);
    trace.follow(shape, value, true, span, FRAME_MS);
  }
}

describe('the wave of an LFO', () => {
  it('starts where the engine starts it', () => {
    expect(waveAt(SINE, 0)).toBeCloseTo(0);
    expect(waveAt(SINE, 0.25)).toBeCloseTo(1);
    expect(waveAt(TRIANGLE, 0)).toBeCloseTo(0);
    expect(waveAt(TRIANGLE, 0.25)).toBeCloseTo(1);
    expect(waveAt(TRIANGLE, 0.75)).toBeCloseTo(-1);
    expect(waveAt(SAW, 0)).toBe(1);
    expect(waveAt(SAW, 0.5)).toBeCloseTo(0);
    expect(waveAt(SQUARE, 0)).toBe(1);
    expect(waveAt(SQUARE, 0.5)).toBe(-1);
  });

  it('repeats every cycle', () => {
    for (const shape of [SINE, TRIANGLE, SAW, SQUARE]) {
      expect(waveAt(shape, 3.3)).toBeCloseTo(waveAt(shape, 0.3));
    }
  });

  it('is found again from a heard value and the way it is heading', () => {
    for (const shape of [SINE, TRIANGLE, SAW]) {
      for (const phase of [0.05, 0.2, 0.3, 0.45, 0.55, 0.7, 0.8, 0.95]) {
        const value = waveAt(shape, phase);
        const rising = waveAt(shape, phase + 0.01) > value;
        expect(phaseOf(shape, value, rising)).toBeCloseTo(phase);
      }
    }
  });

  it('puts a square on the middle of the half it is in', () => {
    expect(phaseOf(SQUARE, 1, true)).toBe(0.25);
    expect(phaseOf(SQUARE, -1, false)).toBe(0.75);
  });
});

describe('the contour of an envelope', () => {
  const sustain = 0.4;

  it('rests at its start in silence', () => {
    expect(envelopeTravel(0, false, sustain)).toBe(0);
  });

  it('places a heard level on the stage that produces it', () => {
    const rising = envelopeTravel(0.5, true, sustain);
    const falling = envelopeTravel(0.7, false, sustain);
    const held = envelopeTravel(sustain, false, sustain);
    const leaving = envelopeTravel(0.1, false, sustain);
    expect(rising).toBeCloseTo(0.5);
    expect(falling).toBeGreaterThan(1);
    expect(falling).toBeLessThan(2);
    expect(held).toBe(2);
    expect(leaving).toBeGreaterThan(3);
    expect(leaving).toBeLessThan(4);
  });

  it('draws the level it was placed by', () => {
    const heard: readonly (readonly [number, boolean])[] = [
      [0.25, true],
      [0.9, true],
      [0.9, false],
      [0.45, false],
      [0.3, false],
      [0.02, false],
    ];
    for (const [level, rising] of heard) {
      expect(envelopeLevel(envelopeTravel(level, rising, sustain), sustain)).toBeCloseTo(level, 2);
    }
  });

  it('leaves through the release from a full sustain and through the decay from none', () => {
    expect(envelopeTravel(0.5, false, 1)).toBeGreaterThan(3);
    expect(envelopeTravel(0.5, false, 0)).toBeLessThan(2);
  });
});

describe('a point tracing an envelope', () => {
  it('follows a note forward and jumps back when the next one starts', () => {
    const trace = new EnvelopeTrace();
    settle(() => {
      trace.follow(0.8, 0.4, FRAME_MS);
    });
    expect(trace.at).toBeCloseTo(0.8, 2);
    settle(() => {
      trace.follow(0.1, 0.4, FRAME_MS);
    });
    expect(trace.at).toBeGreaterThan(3);
    trace.follow(0.2, 0.4, FRAME_MS);
    expect(trace.at).toBeCloseTo(0.2);
  });

  it('eases toward a level instead of jumping', () => {
    const trace = new EnvelopeTrace();
    trace.follow(1, 0.4, FRAME_MS);
    expect(trace.at).toBeGreaterThan(0);
    expect(trace.at).toBeLessThan(1);
  });
});

describe('a point tracing an LFO', () => {
  it('rests at the start until something sounds', () => {
    const trace = new LfoTrace();
    trace.follow(SINE, 0, false, 4, FRAME_MS);
    expect(trace.resting).toBe(true);
    expect(trace.at).toBe(0);
  });

  it('walks through the cycles on show and starts over after the last', () => {
    const trace = new LfoTrace();
    play(trace, SINE, 1.5, 4);
    expect(trace.at).toBeGreaterThan(1.3);
    expect(trace.at).toBeLessThan(1.6);
    play(trace, SINE, 2.25, 4);
    expect(trace.at).toBeLessThan(1);
  });

  it('comes back to rest when the sound has gone', () => {
    const trace = new LfoTrace();
    play(trace, TRIANGLE, 1.25, 2);
    trace.follow(TRIANGLE, 0, false, 2, FRAME_MS);
    expect(trace.resting).toBe(true);
    expect(trace.at).toBe(0);
  });

  it('keeps the random places it heard, one for each cycle', () => {
    const trace = new LfoTrace();
    trace.follow(RANDOM, 0.6, true, 4, FRAME_MS);
    trace.follow(RANDOM, 0.6, true, 4, FRAME_MS);
    trace.follow(RANDOM, -0.2, true, 4, FRAME_MS);
    expect(trace.levels[0]).toBeCloseTo(0.6);
    expect(trace.levels[1]).toBeCloseTo(-0.2);
  });
});
