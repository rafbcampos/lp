import type { GridPage } from './pages.ts';

export interface LaneSpan {
  readonly left: number;
  readonly width: number;
  readonly opens: boolean;
}

export function laneSpan(
  startTick: number,
  endTick: number,
  stepTicks: number,
  page: GridPage,
): LaneSpan | null {
  const start = startTick / stepTicks - page.first;
  const end = endTick / stepTicks - page.first;
  const from = Math.max(0, start);
  const to = Math.min(page.count, end);
  if (to <= from) return null;
  const percent = 100 / page.count;
  return { left: from * percent, width: (to - from) * percent, opens: start >= 0 };
}

export interface Timed {
  readonly start_tick: number;
  readonly end_tick: number;
}

export function columnsUnder<Span extends Timed>(
  spans: readonly Span[],
  stepTicks: number,
  page: GridPage,
): (Span | null)[] {
  return Array.from({ length: page.count }, (_, column) => {
    const tick = (page.first + column) * stepTicks;
    return spans.find((span) => tick >= span.start_tick && tick < span.end_tick) ?? null;
  });
}
