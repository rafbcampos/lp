import { describe, expect, it } from 'vitest';
import {
  DistortionGraphic,
  distortionTransfer,
  heldFrames,
} from '../../../modules/distortion/graphic.ts';
import { distortionCurves, distortionHolds } from '../../src/generated/laws.ts';
import { gainOf } from '../../src/ui/illustration/curves.ts';
import {
  type Stroke,
  affineFit,
  drawn,
  fromList,
  moduleOf,
  paramOf,
  real,
  stepOf,
  valuesOf,
} from '../support/pictures.ts';

const distortion = moduleOf('lp.distortion');
const kind = paramOf(distortion, 'Type');
const amount = paramOf(distortion, 'Amount');
const DRAWN_REACH = 0.45;
const DRAWN_PEAK = 0.3;
const VISIBLE_STEP = 1e-6;
const COARSE_RATE = 0.9;
const CLOSE = 0.02;
const MEASURED_SPREAD = 0.004;

function within(curve: (x: number) => number, x: number, measured: number): boolean {
  const near = [curve(x - MEASURED_SPREAD), curve(x), curve(x + MEASURED_SPREAD)];
  return measured >= Math.min(...near) - CLOSE && measured <= Math.max(...near) + CLOSE;
}

function kindOf(values: Float32Array): number {
  return Math.round((values[kind.param] ?? 0) * ((kind.steps ?? 2) - 1));
}

function wave(strokes: readonly Stroke[]): Stroke {
  const found = strokes.find((stroke) => stroke.ink === 'sage' && stroke.width === 1.9);
  if (found === undefined) throw new Error('no wave drawn');
  return found;
}

function height(stroke: Stroke): number {
  const ys = stroke.points.map((point) => point.y);
  return Math.max(...ys) - Math.min(...ys);
}

function rateSteps(turned: number): number {
  const values = valuesOf(distortion, { Type: stepOf(kind, 'Rate'), Amount: turned });
  const points = wave(drawn(new DistortionGraphic(distortion), values)).points;
  return points.filter((point, index) => {
    const before = points[index - 1];
    return before !== undefined && Math.abs(point.y - before.y) > VISIBLE_STEP;
  }).length;
}

describe('the distortion picture', () => {
  it('draws the transfer curve each type really has, measured through the effect', () => {
    expect(distortionCurves.length).toBeGreaterThan(12);
    const wrong = distortionCurves.filter((law) => {
      const values = fromList(law.values);
      const at = values[amount.param] ?? 0;
      const fedPeak = Math.max(...law.x.map(Math.abs));
      const curve = distortionTransfer(kindOf(values), at, fedPeak);
      return law.x.some((x, index) => {
        if (Math.abs(x) > DRAWN_REACH) return false;
        return !within(curve, x, law.y[index] ?? 0);
      });
    });
    expect(wrong.map((law) => law.values)).toEqual([]);
  });

  it('holds each sample of Rate for as long as the effect really does', () => {
    for (const law of distortionHolds) {
      const values = fromList(law.values);
      expect(heldFrames(values[amount.param] ?? 0) / law.frames).toBeCloseTo(1, 1);
    }
  });

  it('bends the drawn wave by the real curve, not one of its own', () => {
    for (const type of kind.labels) {
      for (const turned of [0.1, 0.6, 1]) {
        const values = valuesOf(distortion, { Type: stepOf(kind, type), Amount: turned });
        const points = wave(drawn(new DistortionGraphic(distortion), values)).points;
        if (type === 'Rate') continue;
        const curve = distortionTransfer(kindOf(values), turned, DRAWN_PEAK);
        const expected = points.map((_point, index) => {
          const share = index / (points.length - 1);
          return curve(DRAWN_PEAK * Math.sin(share * 2 * Math.PI * 2));
        });
        const fit = affineFit(expected, points.map((point) => point.y));
        expect(fit.scale).toBeLessThan(0);
        expect(fit.worst).toBeLessThan(0.5);
      }
    }
  });

  it('draws Rate as held steps that grow longer with Amount', () => {
    const fine = rateSteps(0);
    const coarse = rateSteps(COARSE_RATE);
    expect(fine / coarse).toBeCloseTo(heldFrames(COARSE_RATE) / heldFrames(0), 0);
  });

  it('scales the wave by the real output gain', () => {
    const at = (output: number): number =>
      height(wave(drawn(new DistortionGraphic(distortion), valuesOf(distortion, { Output: output }))));
    const quiet = valuesOf(distortion, { Output: 0.2 });
    const loud = valuesOf(distortion, { Output: 0.9 });
    const ratio = gainOf(real(distortion, loud, 'Output')) / gainOf(real(distortion, quiet, 'Output'));
    expect(at(0.9) / at(0.2)).toBeCloseTo(ratio, 1);
  });
});
