import { describe, expect, it } from 'vitest';
import { GrainGraphic } from '../../../modules/grain/graphic.ts';
import { ResonatorGraphic } from '../../../modules/resonator/graphic.ts';
import { StringGraphic, ringSeconds } from '../../../modules/string/graphic.ts';
import { stringRings } from '../../src/generated/shapes.ts';
import type { ModuleGraphic } from '../../src/ui/illustration/illustration.ts';
import {
  INKS,
  PICTURE_HEIGHT,
  PICTURE_WIDTH,
  Recorder,
  type Stroke,
  drawn,
  moduleOf,
  paramOf,
  sameDrawing,
  silence,
  stepOf,
  valuesOf,
} from '../support/pictures.ts';

const string = moduleOf('lp.string');
const resonator = moduleOf('lp.resonator');
const grain = moduleOf('lp.grain');
const SHOWN_SECONDS = 6;

function at(graphic: ModuleGraphic, values: Float32Array, time: number, sounding: boolean): Stroke[] {
  const recorder = new Recorder();
  graphic.resize(PICTURE_WIDTH, PICTURE_HEIGHT);
  graphic.setPalette(INKS);
  graphic.draw(recorder, { values }, { ...silence(), track: sounding ? 0.3 : 0, key: sounding ? 0.3 : 0 }, time);
  return recorder.strokes;
}

function decayCurve(values: Float32Array): Stroke {
  const found = drawn(new StringGraphic(), values).find((stroke) => stroke.ink === 'terracotta' && stroke.width === 2);
  if (found === undefined) throw new Error('no decay drawn');
  return found;
}

function stringXs(values: Float32Array, graphic: ResonatorGraphic): number[] {
  const strokes = at(graphic, values, 1_000, false);
  const lines = strokes.filter((stroke) => stroke.width === 2 && stroke.points.length === 2);
  return lines.map((stroke) => Math.round(stroke.points[0]?.x ?? 0)).toSorted((a, b) => a - b);
}

describe('the string picture', () => {
  it('rings for as long as the voice really rings, measured from the engine, for both models', () => {
    for (const ring of stringRings) {
      expect(ringSeconds(Float32Array.from(ring.values)) / ring.seconds).toBeCloseTo(1, 3);
    }
  });

  it('places a Decay between two measured ones between their ring times', () => {
    const model = paramOf(string, 'Model');
    for (const label of model.labels) {
      const shorter = ringSeconds(valuesOf(string, { Model: stepOf(model, label), Decay: 0.5 }));
      const between = ringSeconds(valuesOf(string, { Model: stepOf(model, label), Decay: 0.56 }));
      const longer = ringSeconds(valuesOf(string, { Model: stepOf(model, label), Decay: 0.625 }));
      expect(between).toBeGreaterThan(shorter);
      expect(between).toBeLessThan(longer);
    }
  });

  it('draws the fall by 20 dB a third of the way through its ring', () => {
    const values = valuesOf(string, { Decay: 0.5, Bow: 0 });
    const points = decayCurve(values).points;
    const start = points[0];
    const base = PICTURE_HEIGHT * 0.9;
    const third = ringSeconds(values) / 3;
    const index = Math.round((third / SHOWN_SECONDS) * (points.length - 1));
    const there = points[index];
    if (start === undefined || there === undefined) throw new Error('no curve');
    expect((base - there.y) / (base - start.y)).toBeCloseTo(0.1, 1);
  });
});

describe('the resonator picture', () => {
  it('changes chord only past the same hysteresis the resonator has, both ways', () => {
    const model = paramOf(resonator, 'Model');
    const graphic = new ResonatorGraphic(resonator);
    const strings = (structure: number): number[] =>
      stringXs(valuesOf(resonator, { Model: stepOf(model, 'Strings'), Structure: structure }), graphic);
    const third = strings(0.3);
    const rising = strings(0.355);
    expect(rising).toEqual(third);
    const fourth = strings(0.365);
    expect(fourth).not.toEqual(third);
    expect(strings(0.345)).toEqual(fourth);
    expect(strings(0.335)).toEqual(third);
  });
});

describe('the grain picture', () => {
  it('holds its grains still while the sound plays, since no parameter moves them', () => {
    const graphic = new GrainGraphic(grain);
    const values = valuesOf(grain, {});
    const first = at(graphic, values, 1_000, true);
    const later = at(graphic, values, 4_000, true);
    expect(sameDrawing(first, later)).toBe(true);
  });
});
