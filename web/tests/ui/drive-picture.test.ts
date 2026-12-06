import { describe, expect, it } from 'vitest';
import { DriveGraphic, saturate } from '../../../modules/drive/graphic.ts';
import { driveCurves } from '../../src/generated/laws.ts';
import { gainOf } from '../../src/ui/illustration/curves.ts';
import { type Stroke, affineFit, drawn, fromList, moduleOf, paramOf, real, valuesOf } from '../support/pictures.ts';

const drive = moduleOf('lp.drive');
const kind = paramOf(drive, 'Type');
const amount = paramOf(drive, 'Drive');
const CLOSE: Readonly<Record<string, number>> = { Tape: 0.14, Tube: 0.02, Console: 0.04 };

function kindOf(values: Float32Array): number {
  return Math.round((values[kind.param] ?? 0) * ((kind.steps ?? 2) - 1));
}

function curve(values: Float32Array): Stroke {
  const found = drawn(new DriveGraphic(drive), values).find((stroke) => stroke.ink === 'sage' && stroke.width === 2);
  if (found === undefined) throw new Error('no curve drawn');
  return found;
}

function height(stroke: Stroke): number {
  return Math.max(...stroke.points.map((point) => point.y)) - Math.min(...stroke.points.map((point) => point.y));
}

describe('the drive picture', () => {
  it('draws the curve each type really bends a slow wave by, measured through the effect', () => {
    const wrong = driveCurves.filter((law) => {
      const values = fromList(law.values);
      const type = kindOf(values);
      const close = CLOSE[kind.labels[type] ?? ''] ?? 0;
      return law.x.some(
        (x, index) => Math.abs(saturate(type, values[amount.param] ?? 0, x) - (law.y[index] ?? 0)) > close,
      );
    });
    expect(wrong.map((law) => law.values)).toEqual([]);
  });

  it('draws that curve and scales it by the real output gain', () => {
    const quiet = valuesOf(drive, { Output: 0.3, Drive: 0.6 });
    const loud = valuesOf(drive, { Output: 0.8, Drive: 0.6 });
    const points = curve(quiet).points;
    const left = points[0]?.x ?? 0;
    const right = points[points.length - 1]?.x ?? 1;
    const expected = points.map((point) => saturate(kindOf(quiet), 0.6, ((point.x - left) / (right - left)) * 4 - 2));
    expect(affineFit(expected, points.map((point) => point.y)).worst).toBeLessThan(0.5);
    const ratio = gainOf(real(drive, loud, 'Output')) / gainOf(real(drive, quiet, 'Output'));
    expect(height(curve(loud)) / height(curve(quiet))).toBeCloseTo(ratio, 1);
  });
});
