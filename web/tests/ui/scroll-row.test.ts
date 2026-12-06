import { expect, it } from 'vitest';
import { reachOf, wheelTravel } from '../../src/ui/state/scroll-row.ts';

const PIXELS = 0;
const LINES = 1;

it('offers each way only when chips lie beyond that edge', () => {
  expect(reachOf(0, 400, 400)).toEqual({ before: false, after: false });
  expect(reachOf(0, 400, 900)).toEqual({ before: false, after: true });
  expect(reachOf(250, 400, 900)).toEqual({ before: true, after: true });
  expect(reachOf(500, 400, 900)).toEqual({ before: true, after: false });
  expect(reachOf(499.6, 400, 900)).toEqual({ before: true, after: false });
});

it('turns a vertical wheel into travel along the row, in pixels whatever the wheel counts in', () => {
  const both = { before: true, after: true };
  expect(wheelTravel({ deltaX: 0, deltaY: 120, deltaMode: PIXELS }, both)).toBe(120);
  expect(wheelTravel({ deltaX: 0, deltaY: -3, deltaMode: LINES }, both)).toBe(-48);
});

it('leaves a sideways wheel to the browser and a wheel at the end of the row to the page', () => {
  const atStart = { before: false, after: true };
  expect(wheelTravel({ deltaX: 90, deltaY: 10, deltaMode: PIXELS }, atStart)).toBe(0);
  expect(wheelTravel({ deltaX: 0, deltaY: -120, deltaMode: PIXELS }, atStart)).toBe(0);
  expect(wheelTravel({ deltaX: 0, deltaY: 120, deltaMode: PIXELS }, atStart)).toBe(120);
  expect(wheelTravel({ deltaX: 0, deltaY: 120, deltaMode: PIXELS }, { before: true, after: false })).toBe(0);
});
