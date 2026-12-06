import { For, Match, Switch, createMemo, useContext } from 'solid-js';
import type { LoopView, OfferView } from '../generated/protocol.ts';
import { type Session, SessionContext } from './state/session.ts';
import {
  type ChordBox,
  type ContourPoint,
  type MiniGrid,
  type OwnHit,
  type StepWindow,
  changedWindow,
  chordBars,
  contourPoints,
  hitsGrid,
  loopGrid,
} from './state/offer-picture.ts';

const CELL = 10;
const GAP = 2;
const TICKS_PER_SIXTEENTH = 240;

export function GridPicture(props: { grid: MiniGrid }) {
  return (
    <svg
      class="offer-picture grid-picture"
      data-testid="offer-picture"
      data-kind="grid"
      viewBox={`0 0 ${props.grid.steps * CELL} ${Math.max(1, props.grid.rows) * CELL}`}
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <For each={Array.from({ length: props.grid.steps }, (_, step) => step)}>
        {(step) => (
          <rect
            class="grid-picture-slot"
            x={step * CELL + GAP / 2}
            y={0}
            width={CELL - GAP}
            height={Math.max(1, props.grid.rows) * CELL}
          />
        )}
      </For>
      <For each={props.grid.cells} keyed={false}>
        {(cell) => (
          <rect
            class="grid-picture-hit"
            data-mark={cell().mark}
            x={cell().step * CELL + GAP / 2}
            y={cell().row * CELL + GAP / 2}
            width={CELL - GAP}
            height={CELL - GAP}
            style={{ '--level': (0.35 + cell().level * 0.65).toFixed(3) }}
          />
        )}
      </For>
    </svg>
  );
}

export function LoopPicture(props: { loop: LoopView }) {
  return <GridPicture grid={loopGrid(props.loop)} />;
}

function ChordPicture(props: { boxes: readonly ChordBox[]; bars: number }) {
  return (
    <span class="offer-picture chord-picture" data-testid="offer-picture" data-kind="chords" aria-hidden="true">
      <For each={Array.from({ length: props.bars }, (_, bar) => bar)}>
        {(bar) => <span class="chord-picture-bar" style={{ left: `${(bar / props.bars) * 100}%` }} />}
      </For>
      <For each={props.boxes} keyed={false}>
        {(box) => (
          <span
            class="chord-picture-box"
            style={{ left: `${box().from * 100}%`, width: `${(box().to - box().from) * 100}%` }}
          >
            {box().name}
          </span>
        )}
      </For>
    </span>
  );
}

function ContourPicture(props: { points: readonly ContourPoint[] }) {
  const line = (): string =>
    props.points.map((point) => `${(point.x * 100).toFixed(2)},${(4 + point.y * 22).toFixed(2)}`).join(' ');
  return (
    <svg
      class="offer-picture contour-picture"
      data-testid="offer-picture"
      data-kind="contour"
      viewBox="0 0 100 30"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <polyline class="contour-picture-line" points={line()} />
      <For each={props.points} keyed={false}>
        {(point) => (
          <line
            class="contour-picture-note"
            x1={point().x * 100}
            x2={point().x * 100 + 1.5}
            y1={4 + point().y * 22}
            y2={4 + point().y * 22}
          />
        )}
      </For>
    </svg>
  );
}

function ownHits(session: Session, track: number, rows: number, window: StepWindow): OwnHit[] {
  const { first, count } = window;
  const hits: OwnHit[] = [];
  for (let row = 0; row < rows; row += 1) {
    for (let step = first; step < first + count; step += 1) {
      const level = session.mirror.step(track, row, step)?.notes[0]?.level;
      if (level !== undefined) hits.push({ row, step, level });
    }
  }
  return hits;
}

export function OfferPicture(props: { offer: OfferView }) {
  const session = useContext(SessionContext);
  const sixteenthsPerBar = createMemo(() => (session.mirror.pattern()?.bar_ticks ?? 3840) / TICKS_PER_SIXTEENTH);
  return (
    <Switch>
      <Match when={props.offer.writes.type === 'hits' && props.offer.writes}>
        {(writes) => {
          const grid = createMemo(() => {
            const { track, hits } = writes();
            const perBar = session.mirror.grid(track)?.steps_per_bar ?? 16;
            const window = changedWindow(hits, perBar);
            const kind = session.mirror.track(track)?.kind;
            const rows = kind?.type === 'kit' ? kind.rows.length : 0;
            return hitsGrid(ownHits(session, track, rows, window), hits, window);
          });
          return <GridPicture grid={grid()} />;
        }}
      </Match>
      <Match when={props.offer.writes.type === 'chords' && props.offer.writes}>
        {(writes) => (
          <ChordPicture
            boxes={chordBars(writes().chords, writes().bars, sixteenthsPerBar())}
            bars={writes().bars}
          />
        )}
      </Match>
      <Match when={props.offer.writes.type === 'notes' && props.offer.writes}>
        {(writes) => (
          <ContourPicture
            points={contourPoints(
              writes().notes,
              (session.mirror.pattern()?.length_ticks ?? 3840) / TICKS_PER_SIXTEENTH,
            )}
          />
        )}
      </Match>
    </Switch>
  );
}
