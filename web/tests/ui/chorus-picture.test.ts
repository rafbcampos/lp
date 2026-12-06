import { describe, expect, it } from 'vitest';
import { ChorusGraphic } from '../../../modules/chorus/graphic.ts';
import { type Stroke, drawn, moduleOf, paramOf, real, stepOf, valuesOf } from '../support/pictures.ts';

const chorus = moduleOf('lp.chorus');
const mode = paramOf(chorus, 'Mode');

function sweep(changes: Readonly<Record<string, number>>): Stroke {
  const values = valuesOf(chorus, { Mode: stepOf(mode, 'I'), ...changes });
  const found = drawn(new ChorusGraphic(chorus), values).find((stroke) => stroke.ink === 'sage' && stroke.width === 1.8);
  if (found === undefined) throw new Error('no sweep drawn');
  return found;
}

function height(stroke: Stroke): number {
  return Math.max(...stroke.points.map((point) => point.y)) - Math.min(...stroke.points.map((point) => point.y));
}

function turns(stroke: Stroke): number {
  const ys = stroke.points.map((point) => point.y);
  return ys.filter((y, index) => index > 0 && index < ys.length - 1 && y < (ys[index - 1] ?? y) && y <= (ys[index + 1] ?? y)).length;
}

function lanes(label: string): number {
  const strokes = drawn(new ChorusGraphic(chorus), valuesOf(chorus, { Mode: stepOf(mode, label) }));
  return strokes.filter((stroke) => stroke.points.length > 200).length;
}

describe('the chorus picture', () => {
  it('sweeps the delay as far as Amount really sets it', () => {
    const ratio =
      real(chorus, valuesOf(chorus, { Amount: 1 }), 'Amount') / real(chorus, valuesOf(chorus, { Amount: 0.2 }), 'Amount');
    expect(height(sweep({ Amount: 1 })) / height(sweep({ Amount: 0.2 }))).toBeCloseTo(ratio, 1);
  });

  it('sweeps as fast as Speed really sets it', () => {
    const ratio =
      real(chorus, valuesOf(chorus, { Speed: 1 }), 'Speed') / real(chorus, valuesOf(chorus, { Speed: 0 }), 'Speed');
    expect(turns(sweep({ Speed: 1 })) / turns(sweep({ Speed: 0 }))).toBeCloseTo(ratio, 0);
  });

  it('draws as many sweeping copies as each mode has', () => {
    expect(lanes('I+II')).toBeGreaterThan(lanes('I'));
  });
});
