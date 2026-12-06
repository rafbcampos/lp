import type { RingLaw } from '../../generated/shapes.ts';

interface Bracket {
  readonly low: number;
  readonly high: number;
  readonly along: number;
}

function bracket(grid: readonly number[], at: number): Bracket {
  const first = grid[0] ?? 0;
  const last = grid[grid.length - 1] ?? first;
  const clamped = Math.min(last, Math.max(first, at));
  const above = Math.max(1, grid.findIndex((value) => value >= clamped));
  const low = grid[Math.min(above - 1, grid.length - 1)] ?? first;
  const high = grid[Math.min(above, grid.length - 1)] ?? low;
  return { low, high, along: high === low ? 0 : (clamped - low) / (high - low) };
}

function gridOf(rows: readonly RingLaw[], id: number): number[] {
  return [...new Set(rows.map((row) => row.values[id] ?? 0))].toSorted((a, b) => a - b);
}

function secondsAlong(rows: readonly RingLaw[], id: number, at: number): number {
  const { low, high, along } = bracket(gridOf(rows, id), at);
  const from = rows.find((row) => row.values[id] === low)?.seconds ?? 1;
  const to = rows.find((row) => row.values[id] === high)?.seconds ?? from;
  return from * (to / from) ** along;
}

export function measuredSeconds(
  rows: readonly RingLaw[],
  values: Float32Array,
  outer: number,
  inner: number,
): number {
  const { low, high, along } = bracket(gridOf(rows, outer), values[outer] ?? 0);
  const at = values[inner] ?? 0;
  const from = secondsAlong(rows.filter((row) => row.values[outer] === low), inner, at);
  const to = secondsAlong(rows.filter((row) => row.values[outer] === high), inner, at);
  return from * (to / from) ** along;
}
