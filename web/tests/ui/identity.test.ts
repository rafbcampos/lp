import { describe, expect, it } from 'vitest';
import type { ParamView } from '../../src/generated/protocol.ts';
import { identities } from '../../src/ui/illustration/identity.ts';

function param(id: number, main: boolean): ParamView {
  return {
    param: id,
    name: String(id),
    unit: 'percent',
    min: 0,
    max: 100,
    curve: 'linear',
    default: 0,
    steps: null,
    labels: [],
    main,
    visual: 'level',
    help: { what: '', listen: '', when: '' },
  };
}

const all = [
  param(0, true),
  param(1, false),
  param(2, false),
  param(4, true),
  param(6, true),
  param(12, true),
  param(13, false),
];

describe('what ties a knob to its drawing', () => {
  it('is the same for a main knob on every page', () => {
    const first = identities(all, all.filter((known) => known.main));
    const deep = identities(all, [param(1, false), param(4, true)]);
    expect(deep[1]).toEqual(first[1]);
  });

  it('never repeats a shape on one page', () => {
    const shapes = identities(all, all).map((identity) => identity.marker);
    expect(new Set(shapes).size).toBe(all.length);
  });

  it('gives the others the hues the main knobs of the page leave free', () => {
    const page = identities(all, [param(0, true), param(1, false), param(2, false)]);
    expect(new Set(page.map((identity) => identity.hue)).size).toBe(3);
  });
});
