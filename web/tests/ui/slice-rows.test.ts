import { describe, expect, it } from 'vitest';

import type { PitchView, SlicePart } from '../../src/generated/protocol.ts';
import { sliceRows } from '../../src/ui/state/slice-rows.ts';

const pitches: PitchView[] = Array.from({ length: 128 }, (_, pitch) => ({
  name: `N${pitch}`,
  class: 'c',
  in_scale: pitch % 2 === 0,
  tonic: pitch % 12 === 0,
  offered: pitch % 2 === 0,
}));

function part(slice: number): SlicePart {
  return { slice, number: slice + 1, pitch: 36 + slice, first: slice * 100, end: (slice + 1) * 100, reversed: false };
}

describe('a sliced sampler in the pitch editor', () => {
  it('is a row per slice from the first down, named by its number, whatever the scale offers', () => {
    const rows = sliceRows([part(0), part(1), part(2)], pitches, 'Slice {number}');
    expect(rows.map((row) => [row.pitch, row.view.name])).toEqual([
      [36, 'Slice 1'],
      [37, 'Slice 2'],
      [38, 'Slice 3'],
    ]);
    expect(rows.every((row) => row.view.in_scale && !row.view.tonic)).toBe(true);
  });
});
