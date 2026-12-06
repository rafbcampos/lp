import { describe, expect, it } from 'vitest';
import { DelayGraphic, firstEchoGain } from '../../../modules/delay/graphic.ts';
import { delayEchoes, delayResponses } from '../../src/generated/laws.ts';
import { decibels, drawn, fromList, moduleOf, paramOf, valuesOf } from '../support/pictures.ts';

const delay = moduleOf('lp.delay');
const tone = paramOf(delay, 'Tone');
const HEARD_DB = -30;
const CLOSE_DB = 1;

function echoXs(values: Float32Array): number[] {
  const strokes = drawn(new DelayGraphic(delay), values);
  const posts = strokes.filter(
    (stroke) =>
      stroke.width === 1.75 &&
      (stroke.ink === 'sage' || stroke.ink === 'ochre') &&
      stroke.points.length === 2 &&
      stroke.points[0]?.x === stroke.points[1]?.x,
  );
  return [...new Set(posts.map((stroke) => stroke.points[0]?.x ?? 0))].toSorted((a, b) => a - b);
}

function spacing(values: readonly number[]): number {
  const xs = echoXs(valuesOf(delay, { Time: values[paramOf(delay, 'Time').param] ?? 0, Repeats: 0.5 }));
  return (xs[1] ?? 0) - (xs[0] ?? 0);
}

describe('the delay picture', () => {
  it('colours each echo with the two band-passes the tape really has, at every Tone', () => {
    const wrong = delayResponses.filter((law) => {
      const at = fromList(law.values)[tone.param] ?? 0;
      return law.hz.some((hz, index) => {
        const measured = law.db[index] ?? 0;
        return measured > HEARD_DB && Math.abs(decibels(firstEchoGain(hz, at)) - measured) > CLOSE_DB;
      });
    });
    expect(wrong.map((law) => law.values)).toEqual([]);
  });

  it('spaces the echoes as far apart as the effect really delays them', () => {
    const [shortest, ...others] = delayEchoes;
    if (shortest === undefined) throw new Error('no echoes measured');
    for (const echo of others.filter((one) => one.frames <= 24_001)) {
      expect(spacing(echo.values) / spacing(shortest.values)).toBeCloseTo(echo.frames / shortest.frames, 1);
    }
  });

  it('draws more echoes as Repeats rises', () => {
    const few = echoXs(valuesOf(delay, { Repeats: 0.2 })).length;
    const many = echoXs(valuesOf(delay, { Repeats: 0.9 })).length;
    expect(many).toBeGreaterThan(few);
  });
});
