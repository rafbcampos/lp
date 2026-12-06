import { For, Show, createEffect, createMemo, createSignal, flush, onSettled, untrack, useContext } from 'solid-js';
import type { KitRowView, TrackGrid } from '../generated/protocol.ts';
import { cssPixels } from './css-pixels.ts';
import { ChordLane } from './ChordLane.tsx';
import { Dock } from './Dock.tsx';
import { KitEditor } from './KitEditor.tsx';
import { KitMenu } from './KitMenu.tsx';
import { LoopMenu } from './LoopMenu.tsx';
import { OpenOffers } from './Offers.tsx';
import { Overview } from './Overview.tsx';
import { PitchEditor } from './PitchEditor.tsx';
import { ScaleLock } from './PlayTools.tsx';
import { FOLLOWING, type Follow, type FollowEvent, follow } from './state/follow.ts';
import { pagesOf } from './state/columns.ts';
import { type GridPage, pageOf } from './state/pages.ts';
import { playheadStep } from './playhead.ts';
import { Icon } from './icons.tsx';
import { Shelf } from './Shelf.tsx';
import { SongStrip } from './SongStrip.tsx';
import { ExpandButton, StepStrip, stepFocus } from './StepStrip.tsx';
import { focusIsLost } from './pointer.ts';
import { SessionContext } from './state/session.ts';
import { turnTabs } from './tabs.ts';
import { TrackMenu } from './TrackMenu.tsx';

const PAGED = '.grid-body .cells, .chord-track';

function GridPanel(props: { grid: TrackGrid }) {
  const session = useContext(SessionContext);
  const [fit, setFit] = createSignal(16);
  const [followed, setFollowed] = createSignal<Follow>(FOLLOWING);
  const send = (event: FollowEvent): void => {
    setFollowed((now) => follow(now, event));
  };
  let panel: HTMLElement | null = null;

  const pages = createMemo(() => pagesOf(props.grid, fit()));
  const index = createMemo(() => pageOf(pages(), followed().first));
  const turnTo = (first: number): void => {
    send({ type: 'turned', first });
  };
  const keepFocusedPage = (event: FocusEvent): void => {
    if (event.target instanceof Element && event.target.closest(PAGED) !== null) send({ type: 'kept' });
  };
  const page = createMemo<GridPage>(() => pages()[index()] ?? { first: 0, count: 0 });
  const focused = createMemo(() => session.focusedTrack());
  const kitRows = createMemo<readonly KitRowView[] | null>(() => {
    const kind = focused()?.kind;
    return kind?.type === 'kit' ? kind.rows : null;
  });

  const tracked = createMemo(() => session.view() === 'track' && focused() !== undefined);
  const expanded = createMemo(() => tracked() && session.strip.expanded());
  const step = stepFocus(session);
  const stepShown = createMemo(() => tracked() && step.span() !== null);
  let leftStep: number | null = null;
  let leftCell: HTMLElement | null = null;

  const whereStepWas = (box: HTMLElement, rowsShown: boolean): HTMLElement | null | undefined => {
    if (!rowsShown) return leftCell;
    return [...box.querySelectorAll<HTMLElement>('.strip-pick')].find(
      (pick) => pick.getAttribute('data-step') === String(leftStep),
    );
  };

  createEffect(
    () => ({ at: step.anchor(), rowsShown: expanded() }),
    ({ at, rowsShown }) => {
      if (panel === null) return;
      if (at !== null) {
        send({ type: 'kept' });
        leftStep = at.step;
        leftCell = panel.querySelector<HTMLElement>('.grid-body .step[data-selected="true"]');
        return;
      }
      const next = whereStepWas(panel, rowsShown);
      if (session.isByKeyboard() && focusIsLost() && next?.isConnected === true) next.focus();
      leftStep = null;
      leftCell = null;
    },
  );

  const lane = createMemo(() => {
    const { shelf, mirror } = session;
    if (shelf.place()?.type === 'chord') return false;
    if (shelf.place()?.type === 'offers') return true;
    if (session.view() === 'overview') return true;
    if ((mirror.harmony()?.chords.length ?? 0) > 0) return true;
    return session.focusedTrack()?.kind.type === 'melodic';
  });

  const melodic = createMemo<{ readonly track: number } | null>(
    () => {
      const track = focused();
      return track?.kind.type === 'melodic' ? { track: track.track } : null;
    },
    { equals: (a, b) => a?.track === b?.track },
  );

  createEffect(
    () => session.mirror.meta()?.current_pattern,
    () => {
      send({ type: 'patterned' });
    },
    { defer: true },
  );

  const chosenChordTick = createMemo(() => {
    const place = session.shelf.place();
    if (place?.type !== 'chord') return null;
    const harmony = session.mirror.harmony();
    const known = [...(harmony?.chords ?? []), ...(harmony?.openings ?? [])];
    return known.find((chord) => chord.step === place.step)?.start_tick ?? null;
  });

  createEffect(
    () => page().first * props.grid.step_ticks,
    (tick) => {
      session.showPageFrom(tick);
    },
  );

  createEffect(chosenChordTick, (tick) => {
    if (tick !== null) turnTo(Math.floor(tick / untrack(() => props.grid.step_ticks)));
  });

  onSettled(() => {
    const box = panel;
    if (box === null) throw new Error('the grid settled before it was attached');
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const room = entry.contentRect.width - cssPixels(box, '--head');
        setFit(Math.floor(room / cssPixels(box, '--touch')));
        flush();
      }
    });
    observer.observe(box);
    const pressing = new Set<number>();
    const pressed = (event: PointerEvent): void => {
      if (!(event.target instanceof Element) || event.target.closest(PAGED) === null) return;
      pressing.add(event.pointerId);
      send({ type: 'pressed' });
    };
    const released = (event: PointerEvent): void => {
      if (!pressing.delete(event.pointerId) || pressing.size > 0) return;
      send({ type: 'released' });
    };
    box.addEventListener('pointerdown', pressed, true);
    box.addEventListener('focusin', keepFocusedPage);
    window.addEventListener('pointerup', released, true);
    window.addEventListener('pointercancel', released, true);
    const unwatch = session.loop.watch((_levels, time) => {
      const heard = playheadStep(session, props.grid, time);
      if (heard !== null) send({ type: 'played', step: Math.floor(heard), pages: untrack(pages) });
    });
    return () => {
      observer.disconnect();
      unwatch();
      box.removeEventListener('pointerdown', pressed, true);
      box.removeEventListener('focusin', keepFocusedPage);
      window.removeEventListener('pointerup', released, true);
      window.removeEventListener('pointercancel', released, true);
    };
  });

  return (
    <section
      class="panel stage grid-panel"
      data-testid="grid-stage"
      data-stage=""
      data-view={session.view()}
      data-kind={focused()?.kind.type ?? 'empty'}
      data-expanded={expanded() ? 'true' : 'false'}
      data-strip={!expanded() && stepShown() ? 'open' : 'closed'}
      ref={(element) => {
        panel = element;
      }}
    >
      <div class="panel-row grid-head">
        <button
          type="button"
          class="cell tab"
          data-testid="overview"
          data-on={session.view() === 'overview' ? 'true' : 'false'}
          onClick={() => {
            session.showView('overview');
          }}
        >
          All tracks
        </button>
        <Show when={focused()}>
          {(track) => (
            <button
              type="button"
              class="cell tab"
              data-testid="edit-track"
              data-on={session.view() === 'track' ? 'true' : 'false'}
              onClick={() => {
                session.showView('track');
              }}
            >
              {track().name}
            </button>
          )}
        </Show>
        <Show when={session.view() === 'track' && melodic()}>
          {(shown) => (
            <>
              <ScaleLock />
              <OpenOffers
                place={{ type: focused()?.role === 'lead' ? 'melody' : 'bass', track: shown().track }}
                testid="line-ideas"
              />
            </>
          )}
        </Show>
        <Show when={session.view() === 'track' && focused()?.kind.type === 'kit' && focused()}>
          {(track) => (
            <>
              <LoopMenu track={track().track} />
              <KitMenu track={track().track} place="grid" />
              <OpenOffers place={{ type: 'drums', track: track().track }} testid="drum-ideas" />
            </>
          )}
        </Show>
        <SongStrip />
        <Show when={pages().length > 1}>
          <div class="pages" role="tablist" aria-label="Part of the pattern" onKeyDown={turnTabs}>
            <For each={pages()} keyed={false}>
              {(shown, position) => (
                <PageTab
                  page={shown()}
                  grid={props.grid}
                  number={position + 1}
                  on={index() === position}
                  onShow={() => {
                    turnTo(shown().first);
                  }}
                />
              )}
            </For>
          </div>
          <FollowButton
            on={followed().following}
            onToggle={() => {
              send({ type: 'toggled' });
            }}
          />
        </Show>
        <Show when={session.view() === 'track' && focused()}>
          <ExpandButton />
        </Show>
        <Show when={session.view() === 'track'}>
          <TrackMenu shared={props.grid.shared} />
        </Show>
      </div>
      <ChordLane
        grid={props.grid}
        page={page()}
        shown={lane()}
        kept={session.shelf.place()?.type === 'chord'}
      />
      <Show when={session.shelfContent() !== null}>
        <Shelf />
      </Show>
      <div class="grid-body">
        <Show
          when={session.view() === 'track' && focused()}
          fallback={<Overview grid={props.grid} page={page()} />}
        >
          {(track) => (
            <Show
              when={kitRows()}
              fallback={
                <Show when={melodic()} keyed fallback={<ChordsTrackBody />}>
                  {(shown) => <PitchEditor track={shown.track} grid={props.grid} page={page()} />}
                </Show>
              }
            >
              {(rows) => (
                <KitEditor track={track().track} rows={rows()} grid={props.grid} page={page()} />
              )}
            </Show>
          )}
        </Show>
      </div>
      <Show when={expanded() || stepShown()}>
        <StepStrip grid={props.grid} />
      </Show>
    </section>
  );
}

function ChordsTrackBody() {
  const session = useContext(SessionContext);
  return (
    <Show when={session.focusedTrack()?.kind.type === 'chords'}>
      <div class="chords-track-body">
        <button
          type="button"
          class="cell"
          data-testid="open-chords-track"
          onClick={(event) => {
            session.openShelf({ type: 'chord', step: null }, event.currentTarget);
          }}
        >
          {session.mirror.catalog()?.chord_words.lane.open ?? ''}
        </button>
      </div>
    </Show>
  );
}

function PageTab(props: {
  page: GridPage;
  grid: TrackGrid;
  number: number;
  on: boolean;
  onShow: () => void;
}) {
  const session = useContext(SessionContext);
  let lamp: HTMLSpanElement | null = null;
  onSettled(() => {
    let lit = false;
    return session.loop.watch((_levels, time) => {
      const step = playheadStep(session, props.grid, time) ?? -1;
      const inside = step >= props.page.first && step < props.page.first + props.page.count;
      if (inside === lit) return;
      lit = inside;
      lamp?.setAttribute('data-lit', String(inside));
    });
  });
  return (
    <button
      type="button"
      role="tab"
      class="cell tab page-tab"
      data-testid={`grid-page-${props.number}`}
      data-on={props.on ? 'true' : 'false'}
      aria-selected={props.on ? 'true' : 'false'}
      onClick={() => {
        props.onShow();
      }}
    >
      <span
        class="lamp"
        data-hue="sage"
        data-lit="false"
        ref={(element) => {
          lamp = element;
        }}
      />
      {props.number}
    </button>
  );
}

function FollowButton(props: { on: boolean; onToggle: () => void }) {
  const session = useContext(SessionContext);
  return (
    <button
      type="button"
      class="cell toggle follow-pages"
      data-testid="follow-playhead"
      data-hue="sage"
      data-on={props.on ? 'true' : 'false'}
      aria-pressed={props.on ? 'true' : 'false'}
      aria-label="Follow the playhead"
      ref={(element) => {
        session.explanations.explain(element, () => session.mirror.catalog()?.control_hints.follow ?? null);
      }}
      onClick={() => {
        props.onToggle();
      }}
    >
      <Icon name="follow" />
      <span class="follow-word">Follow</span>
    </button>
  );
}

export function Sequencer() {
  const session = useContext(SessionContext);
  const grid = createMemo(() => {
    const focus = session.mirror.transport().focus;
    const used = session.mirror.usedTracks()[0]?.track;
    const track = focus ?? used;
    return track === undefined ? session.mirror.pattern()?.grids[0] : session.mirror.grid(track);
  });
  return (
    <div class="screen" data-screen="sequencer">
      <Show
        when={grid()}
        fallback={<section class="panel stage grid-panel" data-testid="grid-stage" data-stage="" />}
      >
        {(shown) => <GridPanel grid={shown()} />}
      </Show>
      <Dock />
    </div>
  );
}
