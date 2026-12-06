import { describe, expect, it } from 'vitest';
import { FilterGraphic, filterGain, filterShape } from '../../../modules/filter/graphic.ts';
import { filterResponses, shellResponses } from '../../src/generated/laws.ts';
import { Reals, shellFilterGain } from '../../src/ui/illustration/curves.ts';
import {
  decibels,
  drawn,
  fromList,
  moduleOf,
  paramOf,
  real,
  valuesOf,
} from '../support/pictures.ts';

const HEARD_DB = -40;
const CLOSE_DB = 0.5;

const filter = moduleOf('lp.filter');
const shell = moduleOf('lp.shell');
const reals = new Reals(filter.params);

function worstMiss(hz: readonly number[], db: readonly number[], drawnDb: (hz: number) => number): number {
  let worst = 0;
  hz.forEach((at, index) => {
    const measured = db[index] ?? 0;
    if (measured > HEARD_DB) worst = Math.max(worst, Math.abs(drawnDb(at) - measured));
  });
  return worst;
}

describe('the filter picture', () => {
  it('draws the response the effect really has at every type, slope, cutoff and resonance', () => {
    expect(filterResponses.length).toBeGreaterThan(50);
    const wrong = filterResponses.filter((law) => {
      const shape = filterShape(fromList(law.values), reals);
      return worstMiss(law.hz, law.db, (hz) => decibels(filterGain(shape, hz))) >= CLOSE_DB;
    });
    expect(wrong).toEqual([]);
  });

  it('draws the shell filter of every instrument as it really sounds', () => {
    const mode = paramOf(shell, 'Filter');
    const resonance = paramOf(shell, 'Resonance');
    expect(shellResponses.length).toBeGreaterThan(20);
    const wrong = shellResponses.filter((law) => {
      const values = fromList(law.values);
      const kind = Math.round((values[mode.param] ?? 0) * ((mode.steps ?? 2) - 1));
      const hz = real(shell, values, 'Cutoff');
      const amount = real(shell, values, 'Resonance') / resonance.max;
      return worstMiss(law.hz, law.db, (at) => decibels(shellFilterGain(kind, at, hz, amount))) >= CLOSE_DB;
    });
    expect(wrong).toEqual([]);
  });

  it('puts the resonant peak where the real response peaks, and moves it with the cutoff', () => {
    const peakX = (cutoff: number): number => {
      const strokes = drawn(new FilterGraphic(filter), valuesOf(filter, { Cutoff: cutoff, Resonance: 0.8 }));
      const front = strokes.filter((stroke) => stroke.width === 1.75 && stroke.alpha === 1);
      const points = front.flatMap((stroke) => stroke.points);
      return points.reduce((top, point) => (point.y < top.y ? point : top)).x;
    };
    const low = peakX(0.4);
    const high = peakX(0.7);
    const octaves = Math.log2(
      real(filter, valuesOf(filter, { Cutoff: 0.7 }), 'Cutoff') /
        real(filter, valuesOf(filter, { Cutoff: 0.4 }), 'Cutoff'),
    );
    const pxPerOctave = (high - low) / octaves;
    expect(pxPerOctave).toBeGreaterThan(0);
    const span = 640 * 0.88;
    expect(pxPerOctave).toBeCloseTo(span / Math.log2(1_000), 0);
  });
});
