import { expect, it } from 'vitest';
import { columnsUnder, laneSpan } from '../../src/ui/state/lane.ts';

const page = { first: 16, count: 16 };

it('places a span on the columns of the page that is shown', () => {
  expect(laneSpan(16 * 240, 24 * 240, 240, page)).toEqual({ left: 0, width: 50, opens: true });
  expect(laneSpan(24 * 240, 32 * 240, 240, page)).toEqual({ left: 50, width: 50, opens: true });
});

it('cuts a span that begins before the page and says it began earlier', () => {
  expect(laneSpan(8 * 240, 20 * 240, 240, page)).toEqual({ left: 0, width: 25, opens: false });
});

it('cuts a span at the end of the page', () => {
  expect(laneSpan(28 * 240, 64 * 240, 240, page)).toEqual({ left: 75, width: 25, opens: true });
});

it('leaves out a span that only touches the page', () => {
  expect(laneSpan(0, 16 * 240, 240, page)).toBeNull();
  expect(laneSpan(32 * 240, 48 * 240, 240, page)).toBeNull();
});

it('follows a coarser grid', () => {
  expect(laneSpan(0, 960, 480, { first: 0, count: 4 })).toEqual({ left: 0, width: 50, opens: true });
});

it('spreads spans over the columns they cover on the page', () => {
  const spans = [
    { start_tick: 0, end_tick: 18 * 240, tones: ['c'] },
    { start_tick: 18 * 240, end_tick: 32 * 240, tones: ['g'] },
  ];
  const columns = columnsUnder(spans, 240, { first: 16, count: 4 });
  expect(columns.map((span) => span?.tones)).toEqual([['c'], ['c'], ['g'], ['g']]);
  expect(columnsUnder([], 240, { first: 0, count: 2 })).toEqual([null, null]);
});
