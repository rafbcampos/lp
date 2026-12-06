import { expect, it } from 'vitest';
import type { TrackGrid } from '../../src/generated/protocol.ts';
import { columnsOf, pagesOf } from '../../src/ui/state/columns.ts';

function grid(clipSteps: number, patternSteps: number): TrackGrid {
  const shown = Math.max(clipSteps, patternSteps);
  return {
    clip: 0,
    shared: false,
    step: 'sixteenth',
    step_ticks: 240,
    steps: clipSteps,
    steps_per_bar: 16,
    bar_starts: Array.from({ length: shown / 16 }, (_, bar) => bar * 16),
    group_starts: Array.from({ length: shown / 4 }, (_, beat) => beat * 4),
    columns: Array.from({ length: shown }, (_, column) => column % clipSteps),
    takes_any_meter: false,
  };
}

it('pages the whole pattern, however short the focused clip', () => {
  expect(pagesOf(grid(16, 64), 16).map((page) => page.first)).toEqual([0, 16, 32, 48]);
  expect(pagesOf(grid(64, 64), 16)).toHaveLength(4);
});

it('shows a short clip again on later pages as repeats of its own steps', () => {
  const short = grid(16, 32);
  const second = columnsOf(short, { first: 16, count: 16 });
  expect(second.map((column) => column.step)).toEqual(Array.from({ length: 16 }, (_, step) => step));
  expect(second.map((column) => column.column)).toEqual(Array.from({ length: 16 }, (_, at) => 16 + at));
  expect(second.every((column) => column.repeat)).toBe(true);
  expect(second[0]?.barStart).toBe(true);
  expect(columnsOf(short, { first: 0, count: 16 }).some((column) => column.repeat)).toBe(false);
});

it('a clip of half a bar repeats inside the first page too', () => {
  const half = columnsOf(grid(8, 16), { first: 0, count: 16 });
  expect(half.map((column) => column.step)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7]);
  expect(half.map((column) => column.repeat)).toEqual(Array.from({ length: 16 }, (_, at) => at >= 8));
});
