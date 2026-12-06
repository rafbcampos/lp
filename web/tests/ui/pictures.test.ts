import { describe, expect, it } from 'vitest';
import { catalogModules } from '../../src/generated/catalog.ts';
import type { ModuleView } from '../../src/generated/protocol.ts';
import { moduleGraphic } from '../../src/ui/illustration/registry.ts';
import { defaults, drawn, sameDrawing } from '../support/pictures.ts';

const SHOWN_BESIDE_THE_MAIN_FOUR: Readonly<Record<string, readonly string[]>> = {
  'lp.va': ['Second shape', 'Width'],
  'lp.drum': [],
  'lp.fm': [],
  'lp.wavetable': [],
  'lp.acid': ['Wave'],
  'lp.string': ['Model'],
  'lp.pad': [],
  'lp.reverb': [],
  'lp.delay': ['Ping-pong'],
  'lp.chorus': [],
  'lp.drive': [],
  'lp.distortion': [],
  'lp.filter': ['Slope'],
  'lp.compressor': ['Knee', 'Make-up'],
  'lp.space': ['Lo-fi'],
  'lp.resonator': ['Model'],
  'lp.grain': ['Pitch', 'Freeze'],
  'lp.sampler': [],
};

function moves(module: ModuleView, name: string): boolean {
  const resting = drawn(moduleGraphic(module), defaults(module));
  const param = module.params.find((one) => one.name === name);
  if (param === undefined) return false;
  return [0, 1].some((value) => {
    const values = defaults(module);
    values[param.param] = value;
    return !sameDrawing(resting, drawn(moduleGraphic(module), values));
  });
}

describe('every module picture', () => {
  it('is listed here with what it shows', () => {
    expect(Object.keys(SHOWN_BESIDE_THE_MAIN_FOUR).toSorted()).toEqual(
      catalogModules.map((module) => module.id).toSorted(),
    );
  });

  for (const module of catalogModules) {
    const shown = new Set([
      ...module.params.filter((param) => param.main).map((param) => param.name),
      ...(SHOWN_BESIDE_THE_MAIN_FOUR[module.id] ?? []),
    ]);
    it(`${module.id} moves with every parameter it shows and with nothing else`, () => {
      const moving = module.params.filter((param) => moves(module, param.name)).map((param) => param.name);
      expect(moving.toSorted()).toEqual([...shown].toSorted());
    });
  }
});
