import { type Element as SolidElement, For, createMemo, onSettled, useContext } from 'solid-js';
import type { TrackGrid } from '../generated/protocol.ts';
import { playheadStep } from './playhead.ts';
import { columnsOf } from './state/columns.ts';
import type { GridPage } from './state/pages.ts';
import { SessionContext } from './state/session.ts';

export interface GridFrameProps {
  grid: TrackGrid;
  page: GridPage;
  children: SolidElement;
}

export function GridFrame(props: GridFrameProps) {
  const session = useContext(SessionContext);
  const columns = createMemo(() => columnsOf(props.grid, props.page));
  let lane: HTMLDivElement | null = null;
  let head: HTMLDivElement | null = null;
  let band: HTMLDivElement | null = null;

  onSettled(() => {
    let width = 0;
    let shown: number | null = null;
    let lit: number | null = null;
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) width = entry.contentRect.width;
    });
    if (lane !== null) observer.observe(lane);
    const unwatch = session.loop.watch((_levels, time) => {
      const playing = playheadStep(session, props.grid, time);
      const step = playing === null ? null : playing - props.page.first;
      const visible = step !== null && step >= 0 && step < props.page.count;
      const x = visible ? (step / props.page.count) * width : null;
      if (x === shown) return;
      if (x === null) head?.style.setProperty('visibility', 'hidden');
      else {
        if (shown === null) head?.style.setProperty('visibility', 'visible');
        head?.style.setProperty('transform', `translate3d(${x.toFixed(2)}px,0,0)`);
      }
      shown = x;
      const column = visible ? Math.floor(step) : null;
      if (column === lit) return;
      if (column === null) band?.style.setProperty('visibility', 'hidden');
      else {
        if (lit === null) band?.style.setProperty('visibility', 'visible');
        band?.style.setProperty('transform', `translate3d(${column * 100}%,0,0)`);
      }
      lit = column;
    });
    return () => {
      observer.disconnect();
      unwatch();
    };
  });

  return (
    <div class="grid-frame" style={{ '--columns': String(props.page.count) }}>
      <div class="ruler">
        <div class="row-head" />
        <div class="cells">
          <For each={columns()} keyed={false}>
            {(column) => (
              <span
                class="ruler-mark"
                data-group-start={String(column().groupStart)}
                data-bar-start={String(column().barStart)}
              >
                {String(
                  column().column - (props.grid.bar_starts.findLast((bar) => bar <= column().column) ?? 0) + 1,
                ).padStart(2, '0')}
              </span>
            )}
          </For>
        </div>
      </div>
      <div class="rows">{props.children}</div>
      <div class="playhead-lane" aria-hidden="true">
        <div class="row-head" />
        <div
          class="playhead-track"
          ref={(element) => {
            lane = element;
          }}
        >
          <div
            class="playhead-column"
            data-testid="playhead-column"
            ref={(element) => {
              band = element;
            }}
          />
          <div
            class="playhead"
            data-testid="playhead"
            ref={(element) => {
              head = element;
            }}
          />
        </div>
      </div>
    </div>
  );
}
