import { For, Show, createMemo, onSettled, useContext } from 'solid-js';
import type { ChordOpening, ChordView, OfferChord, ShapeTone, TrackGrid } from '../generated/protocol.ts';

const CHORD_STEP_TICKS = 240;
import { Icon } from './icons.tsx';
import { OutMark } from './OutMark.tsx';
import { type LaneSpan, laneSpan } from './state/lane.ts';
import type { GridPage } from './state/pages.ts';
import { type GuideSpan, type Idea, guideSpans } from './state/guide.ts';
import { SessionContext, type Session } from './state/session.ts';
import type { ShelfPlace } from './state/shelf.ts';

interface Shown<Item> {
  readonly item: Item;
  readonly span: LaneSpan;
}

interface ShownOpening extends Shown<ChordOpening> {
  readonly covered: boolean;
}

function placed(span: LaneSpan): Record<string, string> {
  return { left: `${span.left}%`, width: `${span.width}%` };
}

export function ShapeDots(props: { shape: readonly ShapeTone[] }) {
  return (
    <span class="shape-dots" aria-hidden="true">
      <For each={props.shape} keyed={false}>
        {(tone) => <span class="shape-dot" data-sounds={String(tone().sounds)} />}
      </For>
    </span>
  );
}

export function chordWords(chord: ChordView): string {
  const { motion, cadence } = chord;
  if (cadence !== null) {
    return motion === null
      ? `${cadence.name}. ${cadence.text}`
      : `${motion.name}, ${cadence.name}. ${cadence.text}`;
  }
  return motion === null ? chord.name : `${motion.name}. ${motion.text}`;
}

export function watchSounding(
  session: Session,
  chord: () => ChordView,
  element: () => Element | null,
): () => void {
  let lit = false;
  return session.loop.watch((_levels, time) => {
    const pattern = session.mirror.pattern();
    const at =
      pattern === undefined || session.loop.clock.pattern !== pattern.pattern
        ? null
        : session.loop.clock.position(
            time,
            session.host.audio.outputLatencySeconds(),
            pattern.length_ticks,
          );
    const { start_tick: start, end_tick: end } = chord();
    const now = at !== null && at >= start && at < end;
    if (now === lit) return;
    lit = now;
    element()?.setAttribute('data-sounding', String(now));
  });
}

function ChordTile(props: { shown: Shown<ChordView> }) {
  const session = useContext(SessionContext);
  let tile: HTMLButtonElement | null = null;
  const chord = () => props.shown.item;
  const place = (): ShelfPlace => ({ type: 'chord', step: chord().step });
  onSettled(() =>
    watchSounding(
      session,
      chord,
      () => tile,
    ),
  );
  return (
    <button
      type="button"
      class="chord"
      data-hue="ochre"
      data-testid={`chord-${chord().step}`}
      data-opens={String(props.shown.span.opens)}
      data-on={session.shelf.shows(place()) ? 'true' : 'false'}
      data-out={chord().out.length}
      aria-label={`${chord().name}${chord().out.length > 0 ? `, ${chord().out.length} notes outside` : ''}`}
      style={placed(props.shown.span)}
      ref={(element) => {
        tile = element;
        session.explanations.explain(element, () => chordWords(chord()));
      }}
      onClick={(event) => {
        session.openShelf(place(), event.currentTarget);
      }}
    >
      <span class="chord-name">{chord().name}</span>
      <ShapeDots shape={chord().shape} />
      <Show when={chord().out.length > 0}>
        <OutMark count={chord().out.length} />
      </Show>
    </button>
  );
}

function OpeningTile(props: { shown: ShownOpening }) {
  const session = useContext(SessionContext);
  const place = (): ShelfPlace => ({ type: 'chord', step: props.shown.item.step });
  return (
    <button
      type="button"
      class="chord opening"
      data-covered={String(props.shown.covered)}
      data-hue="ochre"
      data-testid={`opening-${props.shown.item.step}`}
      data-on={session.shelf.shows(place()) ? 'true' : 'false'}
      aria-label={`Add a chord at step ${props.shown.item.step + 1}`}
      style={placed(props.shown.span)}
      onClick={(event) => {
        session.openShelf(place(), event.currentTarget);
      }}
    >
      <Icon name="plus" />
    </button>
  );
}

export function heardIdea(session: Session): Idea | null {
  const action = session.mirror.transport().audition;
  if (action?.type !== 'take_offer' || action.place.type !== 'chords') return null;
  const offer = session.mirror.offersAt(action.place)?.find((known) => known.offer === action.offer);
  return offer?.writes.type === 'chords' ? { chords: offer.writes.chords, bars: offer.writes.bars } : null;
}

export function heardChords(session: Session): readonly OfferChord[] {
  return heardIdea(session)?.chords ?? [];
}

export function guideOf(session: Session): readonly GuideSpan[] {
  const bar = session.mirror.pattern()?.bar_ticks ?? 0;
  return guideSpans(session.mirror.harmony()?.chords ?? [], heardIdea(session), bar);
}

function GhostTile(props: { name: string; span: LaneSpan }) {
  return (
    <span class="chord ghost" data-hue="ochre" data-testid="ghost-chord" style={placed(props.span)}>
      <span class="chord-name">{props.name}</span>
    </span>
  );
}

function OpenBoard() {
  const session = useContext(SessionContext);
  return (
    <button
      type="button"
      class="cell"
      data-testid="open-chords"
      data-on={session.shelf.isOpenOn('chord') ? 'true' : 'false'}
      onClick={(event) => {
        session.openShelf({ type: 'chord', step: null }, event.currentTarget);
      }}
    >
      {session.mirror.catalog()?.chord_words.lane.open ?? ''}
    </button>
  );
}

export interface ChordLaneProps {
  grid: TrackGrid;
  page: GridPage;
  shown: boolean;
  kept: boolean;
}

export function ChordLane(props: ChordLaneProps) {
  const session = useContext(SessionContext);
  const harmony = createMemo(() => session.mirror.harmony());
  const chords = createMemo<readonly Shown<ChordView>[]>(() =>
    (harmony()?.chords ?? []).flatMap((item) => {
      const span = laneSpan(item.start_tick, item.end_tick, props.grid.step_ticks, props.page);
      return span === null ? [] : [{ item, span }];
    }),
  );
  const openings = createMemo<readonly ShownOpening[]>(() => {
    const now = harmony();
    if (now === null) return [];
    return now.openings.flatMap((item) => {
      const { start_tick: at, end_tick: end } = item;
      const span = laneSpan(at, end, props.grid.step_ticks, props.page);
      const covered = now.chords.some((chord) => at >= chord.start_tick && at < chord.end_tick);
      return span === null ? [] : [{ item, span, covered }];
    });
  });
  const ghosts = createMemo<readonly Shown<OfferChord>[]>(() => {
    const heard = heardChords(session);
    const bar = session.mirror.pattern()?.bar_ticks ?? 0;
    return heard.flatMap((item, index) => {
      const start = item.step * CHORD_STEP_TICKS;
      const next = heard[index + 1];
      const end = next === undefined ? start + bar : next.step * CHORD_STEP_TICKS;
      const span = laneSpan(start, end, props.grid.step_ticks, props.page);
      return span === null ? [] : [{ item, span }];
    });
  });
  return (
    <div class="chord-lane" data-testid="chord-lane" data-shown={String(props.shown)}>
      <div class="chord-lane-inner">
        <div class="row-head">
          <span class="lane-head">
            <span class="lane-title">Chords</span>
            <OpenBoard />
          </span>
        </div>
        <div class="chord-track">
          <Show when={props.shown || props.kept}>
            <For each={chords()} keyed={(shown) => shown.item.step}>
              {(shown) => <ChordTile shown={shown()} />}
            </For>
            <For each={openings()} keyed={(shown) => shown.item.step}>
              {(shown) => <OpeningTile shown={shown()} />}
            </For>
          </Show>
          <Show when={props.shown}>
            <For each={ghosts()} keyed={(shown) => shown.item.step}>
              {(shown) => <GhostTile name={shown().item.name} span={shown().span} />}
            </For>
          </Show>
        </div>
      </div>
    </div>
  );
}
