import type { TrackGrid } from '../../generated/protocol.ts';
import { type GridPage, gridPages } from './pages.ts';

export interface Column {
  readonly column: number;
  readonly step: number;
  readonly repeat: boolean;
  readonly group: number;
  readonly groupStart: boolean;
  readonly barStart: boolean;
}

function lastAtOrBefore(starts: readonly number[], column: number): number {
  let found = 0;
  for (let i = 0; i < starts.length; i++) {
    if ((starts[i] ?? Infinity) <= column) found = i;
  }
  return found;
}

export function pagesOf(grid: TrackGrid, fit: number): GridPage[] {
  return gridPages(
    { steps: grid.columns.length, bar_starts: grid.bar_starts, group_starts: grid.group_starts },
    fit,
  );
}

export function columnsOf(grid: TrackGrid, page: GridPage): Column[] {
  return Array.from({ length: page.count }, (_, index) => {
    const column = page.first + index;
    const step = grid.columns[column] ?? column;
    return {
      column,
      step,
      repeat: step !== column,
      group: lastAtOrBefore(grid.group_starts, column),
      groupStart: grid.group_starts.includes(column),
      barStart: grid.bar_starts.includes(column),
    };
  });
}
