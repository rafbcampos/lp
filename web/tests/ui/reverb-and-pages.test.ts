import { describe, expect, it } from 'vitest';
import { ReverbGraphic, decaySeconds } from '../../../modules/reverb/graphic.ts';
import { catalogShell } from '../../src/generated/catalog.ts';
import { reverbRings } from '../../src/generated/shapes.ts';
import type { ModuleView, ParamView } from '../../src/generated/protocol.ts';
import {
  SHELL_CUTOFF,
  SHELL_FILTER,
  SHELL_KEY_TRACK,
  SHELL_RESONANCE,
  shellFilterGain,
} from '../../src/ui/illustration/curves.ts';
import { pageGraphic } from '../../src/ui/illustration/registry.ts';
import {
  type Stroke,
  affineFit,
  drawn,
  moduleOf,
  paramOf,
  real,
  valuesOf,
} from '../support/pictures.ts';

const reverb = moduleOf('lp.reverb');
const TAIL_SECONDS_SHOWN = 4;

function frontLine(strokes: readonly Stroke[], ink: string): Stroke {
  const found = strokes.find((stroke) => stroke.ink === ink && stroke.width === 1.75 && stroke.alpha === 1);
  if (found === undefined) throw new Error(`nothing drawn in ${ink}`);
  return found;
}

function pageOf(module: ModuleView, owner: ModuleView, name: string): ParamView[] {
  const page = module.pages.find((one) => one.params.some((id) => owner.params.find((param) => param.param === id)?.name === name));
  if (page === undefined) throw new Error(`no page holds ${name}`);
  return page.params.flatMap((id) => owner.params.filter((param) => param.param === id));
}

function xs(stroke: Stroke): number[] {
  return stroke.points.map((point) => point.x);
}

function peak(stroke: Stroke): number {
  return Math.min(...stroke.points.map((point) => point.y));
}

describe('the reverb picture', () => {
  it('draws the tail for as long as the reverb really rings, at every measured Size and Decay', () => {
    for (const ring of reverbRings) {
      expect(decaySeconds(Float32Array.from(ring.values)) / ring.seconds).toBeCloseTo(1, 3);
    }
    const shorter = decaySeconds(valuesOf(reverb, { Size: 0.5, Decay: 0.4 }));
    const between = decaySeconds(valuesOf(reverb, { Size: 0.6, Decay: 0.5 }));
    const longer = decaySeconds(valuesOf(reverb, { Size: 0.75, Decay: 0.6 }));
    expect(between).toBeGreaterThan(shorter);
    expect(between).toBeLessThan(longer);
  });

  it('draws the tail 20 dB down a third of the way through its ring', () => {
    const values = valuesOf(reverb, { 'Pre-delay': 0, Size: 0.5, Decay: 0.4 });
    const tail = frontLine(drawn(new ReverbGraphic(reverb), values), 'terracotta').points;
    const start = tail[0];
    const end = tail[tail.length - 1];
    if (start === undefined || end === undefined) throw new Error('no tail');
    const base = 320 * 0.96;
    const third = decaySeconds(values) / 3;
    const x = start.x + ((end.x - start.x) * third) / TAIL_SECONDS_SHOWN;
    const there = tail.reduce((near, point) => (Math.abs(point.x - x) < Math.abs(near.x - x) ? point : near));
    expect((base - there.y) / (base - start.y)).toBeCloseTo(0.1, 1);
  });
});

describe('the shell filter page', () => {
  it('reads the filter by the shell parameters it really has', () => {
    expect(paramOf(catalogShell, 'Filter').param).toBe(SHELL_FILTER);
    expect(paramOf(catalogShell, 'Cutoff').param).toBe(SHELL_CUTOFF);
    expect(paramOf(catalogShell, 'Resonance').param).toBe(SHELL_RESONANCE);
    expect(paramOf(catalogShell, 'Key track').param).toBe(SHELL_KEY_TRACK);
  });

  it('draws the response the instrument filter really has on the page that holds Key track', () => {
    const va = moduleOf('lp.va');
    const page = pageOf(va, catalogShell, 'Key track');
    const response = (cutoff: number): Stroke => {
      const values = valuesOf(catalogShell, { Cutoff: cutoff, Resonance: 0.5, 'Key track': 0 });
      const strokes = drawn(pageGraphic(catalogShell, page), values);
      const found = strokes.find((stroke) => stroke.width === 1.75 && stroke.points.length > 50);
      if (found === undefined) throw new Error('no response drawn');
      return found;
    };
    for (const cutoff of [0.4, 0.8]) {
      const values = valuesOf(catalogShell, { Cutoff: cutoff, Resonance: 0.5 });
      const points = response(cutoff).points;
      const left = points[0]?.x ?? 0;
      const right = points[points.length - 1]?.x ?? 1;
      const expected = points.map((point) => {
        const hz = 20 * 1000 ** ((point.x - left) / (right - left));
        return Math.max(-1.6, Math.log10(shellFilterGain(0, hz, real(catalogShell, values, 'Cutoff'), 0.5)));
      });
      const fit = affineFit(expected, points.map((point) => point.y));
      expect(fit.scale).toBeLessThan(0);
      expect(fit.worst).toBeLessThan(1);
    }
  });
});

describe('an envelope pane of fewer than four', () => {
  it('draws each control as the depth it sets, never as a time', () => {
    const acid = moduleOf('lp.acid');
    const page = pageOf(acid, acid, 'Accent');
    const accent = (value: number): Stroke =>
      frontLine(drawn(pageGraphic(acid, page), valuesOf(acid, { Accent: value })), 'sage');
    const base = Math.max(...accent(0.2).points.map((point) => point.y));
    expect(xs(accent(0.2))).toEqual(xs(accent(0.9)));
    expect((base - peak(accent(0.9))) / (base - peak(accent(0.3)))).toBeCloseTo(3, 1);
  });

});
