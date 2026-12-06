import { expect, it } from 'vitest';
import { gridPages, pageOf } from '../../src/ui/state/pages.ts';

const twoBars = { steps: 32, bar_starts: [0, 16], group_starts: [0, 4, 8, 12, 16, 20, 24, 28] };

it('shows everything on one page when it fits', () => {
  expect(gridPages(twoBars, 40)).toEqual([{ first: 0, count: 32 }]);
});

it('pages by whole bars while a bar fits', () => {
  expect(gridPages(twoBars, 19)).toEqual([
    { first: 0, count: 16 },
    { first: 16, count: 16 },
  ]);
});

it('pages by whole beat groups when a bar does not fit', () => {
  expect(gridPages(twoBars, 9).map((page) => page.first)).toEqual([0, 8, 16, 24]);
  const seven = { steps: 14, bar_starts: [0], group_starts: [0, 4, 8] };
  expect(gridPages(seven, 8)).toEqual([
    { first: 0, count: 8 },
    { first: 8, count: 6 },
  ]);
});

it('never makes an empty page, however narrow the screen', () => {
  expect(gridPages(twoBars, 2)).toHaveLength(8);
  expect(gridPages({ steps: 0, bar_starts: [], group_starts: [] }, 16)).toEqual([
    { first: 0, count: 0 },
  ]);
});

it('finds the page a step is on', () => {
  expect(pageOf(gridPages(twoBars, 16), 17)).toBe(1);
});

it('pages a bar of thirty-seconds or of twelve-eight triplets by whole beats', () => {
  const thirtySeconds = { steps: 64, bar_starts: [0, 32], group_starts: [0, 8, 16, 24, 32, 40, 48, 56] };
  expect(gridPages(thirtySeconds, 18).map((page) => page.first)).toEqual([0, 16, 32, 48]);
  const triplets = { steps: 36, bar_starts: [0], group_starts: [0, 9, 18, 27] };
  expect(gridPages(triplets, 26)).toEqual([
    { first: 0, count: 18 },
    { first: 18, count: 18 },
  ]);
});
