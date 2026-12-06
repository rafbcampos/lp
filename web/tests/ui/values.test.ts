import { describe, expect, it } from 'vitest';
import type { ParamView } from '../../src/generated/protocol.ts';
import { paramValues } from '../../src/generated/param-values.ts';
import { DRAG_SPAN_PX, FINE, Turning } from '../../src/ui/state/turning.ts';
import {
  formatValue,
  parseValue,
  realValue,
  shapeOf,
  snapValue,
  stillPoint,
} from '../../src/ui/state/values.ts';

const plain: ParamView = {
  param: 0,
  name: 'Level',
  unit: 'percent',
  min: 0,
  max: 100,
  curve: 'linear',
  default: 0.5,
  steps: null,
  labels: [],
  main: true,
  visual: 'level',
  help: { what: '', listen: '', when: '' },
};

describe('parameter values in real units', () => {
  it('shows each unit the way a person reads it', () => {
    expect(formatValue(plain, 0.684)).toBe('68.4%');
    const cutoff: ParamView = { ...plain, unit: 'hertz', min: 20, max: 20_000, curve: 'exponential' };
    expect(formatValue(cutoff, 0)).toBe('20.0 Hz');
    expect(formatValue(cutoff, 0.5)).toBe('632 Hz');
    expect(formatValue({ ...cutoff, min: 0.05, max: 8 }, 0.45)).toBe('0.491 Hz');
    expect(formatValue(cutoff, 1)).toBe('20.0 kHz');
    const decay: ParamView = { ...plain, unit: 'seconds', min: 0.005, max: 5, curve: 'exponential' };
    expect(formatValue(decay, 0)).toBe('5.00 ms');
    expect(formatValue(decay, 0.5)).toBe('158 ms');
    expect(formatValue(decay, 1)).toBe('5.00 s');
    const level: ParamView = { ...plain, unit: 'decibels', min: -48, max: 12 };
    expect(formatValue(level, 0.8)).toBe('0.0 dB');
    expect(formatValue(level, 0)).toBe('−48.0 dB');
    const tune: ParamView = { ...plain, unit: 'semitones', min: -24, max: 24 };
    expect(formatValue(tune, 0.75)).toBe('+12.00 st');
  });

  it('counts a stepped parameter without names in whole numbers', () => {
    const hits: ParamView = { ...plain, unit: 'none', min: 1, max: 16, steps: 16 };
    expect(formatValue(hits, 4 / 15)).toBe('5');
    expect(formatValue({ ...hits, max: 8.5 }, 0)).toBe('1.0');
    expect(formatValue({ ...plain, unit: 'none', min: 0, max: 4 }, 0.5)).toBe('2.000');
  });

  it('names the positions of a stepped parameter and lands on them', () => {
    const mode: ParamView = {
      ...plain,
      unit: 'none',
      min: 0,
      max: 2,
      steps: 3,
      labels: ['Low-pass', 'High-pass', 'Band-pass'],
    };
    expect(formatValue(mode, 0.4)).toBe('High-pass');
    expect(snapValue(mode, 0.4)).toBe(0.5);
    const turning = new Turning(() => shapeOf(mode));
    turning.place(0.5);
    expect(turning.nudge(shapeOf(mode).keys.arrow)).toBe(1);
    expect(turning.nudge(shapeOf(mode).keys.arrow)).toBe(1);
  });

  it('turns a two-way parameter with a detent at its still point and a stepped one without', () => {
    expect(shapeOf({ ...plain, min: -100, max: 100 }).detent).toBe(0.5);
    expect(shapeOf(plain).detent).toBeNull();
    expect(shapeOf({ ...plain, min: -2, max: 2, steps: 5 })).toMatchObject({ steps: 5, detent: null });
    expect(snapValue(plain, 1.4)).toBe(1);
  });
});

describe('the text of a value', () => {
  const finePixel = FINE / DRAG_SPAN_PX;
  const cutoff: ParamView = { ...plain, unit: 'hertz', min: 20, max: 20_000, curve: 'exponential' };
  const decay: ParamView = { ...plain, unit: 'seconds', min: 0.005, max: 5, curve: 'exponential' };
  const gain: ParamView = { ...plain, unit: 'decibels', min: -18, max: 18 };
  const tune: ParamView = { ...plain, unit: 'semitones', min: -24, max: 24 };

  it.each([plain, cutoff, decay, gain, tune])(
    'of a $unit parameter changes within five fine pixels anywhere on its travel',
    (param) => {
      for (let at = 0.05; at < 0.95; at += 0.05) {
        expect(formatValue(param, at + 5 * finePixel)).not.toBe(formatValue(param, at));
      }
    },
  );

  it('carries more digits low on an exponential travel than high on it', () => {
    expect(formatValue(cutoff, 0.05)).toBe('28.3 Hz');
    expect(formatValue(cutoff, 0.2)).toBe('80 Hz');
    expect(formatValue(cutoff, 0.8)).toBe('5.02 kHz');
  });
});

describe('a typed value', () => {
  const cutoff: ParamView = { ...plain, unit: 'hertz', min: 20, max: 20_000, curve: 'exponential' };
  const decay: ParamView = { ...plain, unit: 'seconds', min: 0.005, max: 5, curve: 'exponential' };
  const gain: ParamView = { ...plain, unit: 'decibels', min: -48, max: 12 };
  const sync: ParamView = {
    ...plain,
    unit: 'none',
    min: 0,
    max: 2,
    steps: 3,
    labels: ['1/4', '1/8', '1/16'],
  };

  it('is read in real units, with k for thousands and m for thousandths', () => {
    expect(realValue(cutoff, parseValue(cutoff, '1.2k') ?? -1)).toBeCloseTo(1200, 2);
    expect(realValue(cutoff, parseValue(cutoff, '1.2 kHz') ?? -1)).toBeCloseTo(1200, 2);
    expect(realValue(cutoff, parseValue(cutoff, '440hz') ?? -1)).toBeCloseTo(440, 2);
    expect(realValue(decay, parseValue(decay, '250 ms') ?? -1)).toBeCloseTo(0.25, 5);
    expect(realValue(decay, parseValue(decay, '1.5') ?? -1)).toBeCloseTo(1.5, 5);
    expect(realValue(gain, parseValue(gain, '-6') ?? -1)).toBeCloseTo(-6, 5);
    expect(realValue(gain, parseValue(gain, '−6 dB') ?? -1)).toBeCloseTo(-6, 5);
    expect(realValue(plain, parseValue(plain, '33,5%') ?? -1)).toBeCloseTo(33.5, 5);
  });

  it('names a position of a stepped parameter', () => {
    expect(parseValue(sync, '1/8')).toBe(0.5);
    expect(parseValue(sync, ' 1/16 ')).toBe(1);
  });

  it('lands on the nearest position of a stepped parameter without names', () => {
    const hits: ParamView = { ...plain, unit: 'none', min: 1, max: 16, steps: 16 };
    expect(parseValue(hits, '5')).toBe(4 / 15);
    expect(parseValue(hits, '5.3')).toBe(4 / 15);
  });

  it('is refused when it is not a value of the parameter', () => {
    expect(parseValue(cutoff, '')).toBeNull();
    expect(parseValue(cutoff, 'loud')).toBeNull();
    expect(parseValue(cutoff, '1.2 dB')).toBeNull();
    expect(parseValue(cutoff, '25k')).toBeNull();
    expect(parseValue(cutoff, '-5')).toBeNull();
    expect(parseValue(decay, '250')).toBeNull();
    expect(parseValue(sync, '1/32')).toBeNull();
    expect(parseValue(gain, '6 6')).toBeNull();
  });

  it('reads back what the control shows', () => {
    for (const param of [plain, cutoff, decay, gain]) {
      for (const at of [0, 0.137, 0.5, 0.861, 1]) {
        const back = parseValue(param, formatValue(param, at));
        expect(back).not.toBeNull();
        expect(formatValue(param, back ?? -1)).toBe(formatValue(param, at));
      }
    }
  });
});

describe('the place where a two-way control does nothing', () => {
  it('is where its real value is zero', () => {
    expect(stillPoint({ ...plain, min: -100, max: 100 })).toBe(0.5);
    expect(stillPoint({ ...plain, min: -48, max: 12 })).toBe(0.8);
  });

  it('is missing for a control that only goes one way or moves in steps', () => {
    expect(stillPoint(plain)).toBeNull();
    expect(stillPoint({ ...plain, min: -2, max: 2, steps: 5 })).toBeNull();
    expect(stillPoint({ ...plain, min: 20, max: 20_000, curve: 'exponential' })).toBeNull();
  });
});

describe('real values', () => {
  it('cover every curve', () => {
    expect(new Set(paramValues.map((known) => known.curve))).toEqual(
      new Set(['linear', 'exponential']),
    );
  });

  it.each(paramValues)(
    'of a $curve parameter from $min to $max in $steps steps at $normalised are those of the core',
    ({ normalised, real, ...range }) => {
      const value = realValue({ ...plain, ...range }, normalised);
      expect(Math.abs(value - real)).toBeLessThanOrEqual(1e-5 * Math.max(1, Math.abs(real)));
    },
  );

  it.each(paramValues.filter((known) => known.steps === null))(
    'of a $curve parameter from $min to $max typed as the core reads $normalised give it back',
    ({ normalised, real, ...range }) => {
      const scale: ParamView = { ...plain, ...range, unit: 'none' };
      const typed = parseValue(scale, String(real));
      expect(typed).not.toBeNull();
      expect(Math.abs(realValue(scale, typed ?? -1) - real)).toBeLessThanOrEqual(1e-6 * Math.max(1, Math.abs(real)));
      expect(Math.abs((typed ?? -1) - normalised)).toBeLessThanOrEqual(1e-3);
    },
  );
});
