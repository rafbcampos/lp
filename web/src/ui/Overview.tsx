import { For, Show, createMemo, onSettled, useContext } from 'solid-js';
import type { TrackMix } from '../generated/protocol.ts';
import { ShapeDots, chordWords } from './ChordLane.tsx';
import { GridFrame } from './GridFrame.tsx';
import { type Column, columnsOf } from './state/columns.ts';
import { laneSpan } from './state/lane.ts';
import { hueAt } from './illustration/illustration.ts';
import { Icon } from './icons.tsx';
import type { GridPage } from './state/pages.ts';
import { SessionContext } from './state/session.ts';
import type { TrackGrid } from '../generated/protocol.ts';

function rowsOf(track: TrackMix): number {
  return track.kind.type === 'kit' ? track.kind.rows.length : 1;
}

function OverviewCell(props: { track: TrackMix; column: Column; onOpen: () => void }) {
  const session = useContext(SessionContext);
  const plays = createMemo(() => session.mirror.grid(props.track.track)?.columns[props.column.column] ?? null);
  const level = createMemo(() => {
    let loudest = 0;
    for (let row = 0; row < rowsOf(props.track); row++) {
      const at = plays();
      const step = at === null ? undefined : session.mirror.step(props.track.track, row, at);
      for (const note of step?.notes ?? []) loudest = Math.max(loudest, note.level);
    }
    return loudest;
  });
  const locks = createMemo(() => {
    let count = 0;
    for (let row = 0; row < rowsOf(props.track); row++) {
      const at = plays();
      count += at === null ? 0 : (session.mirror.step(props.track.track, row, at)?.locks.length ?? 0);
    }
    return count;
  });
  return (
    <button
      type="button"
      class="step"
      tabindex={-1}
      data-testid={`cell-${props.track.track}-${props.column.column}`}
      data-on={level() > 0 ? 'true' : 'false'}
      data-velocity={Math.round(level() * 100)}
      data-locks={locks()}
      data-shaded={props.column.group % 2 === 1 ? 'true' : 'false'}
      data-group-start={String(props.column.groupStart)}
      data-bar-start={String(props.column.barStart)}
      data-repeat={String(plays() !== null && plays() !== props.column.column)}
      aria-label={`${props.track.name}, step ${(plays() ?? props.column.column) + 1}`}
      style={{ '--level': level().toFixed(3) }}
      onClick={() => {
        props.onOpen();
      }}
    >
      <span class="step-tile">
        <Show when={locks() > 0}>
          <span class="lock-corner" />
        </Show>
      </span>
    </button>
  );
}

export function TrackMeter(props: { track: number }) {
  const session = useContext(SessionContext);
  let fill: HTMLSpanElement | null = null;
  onSettled(() => {
    let shown = 0;
    return session.loop.watch((levels) => {
      const level = Math.min(1, Math.sqrt(levels.tracks[props.track] ?? 0));
      if (Math.abs(level - shown) < 0.01) return;
      shown = level;
      fill?.style.setProperty('transform', `scaleX(${level.toFixed(2)})`);
    });
  });
  return (
    <span class="meter track-meter">
      <span
        class="meter-fill"
        ref={(element) => {
          fill = element;
        }}
      />
    </span>
  );
}

export interface OverviewProps {
  grid: TrackGrid;
  page: GridPage;
}

function ChordsRow(props: { track: TrackMix; grid: TrackGrid; page: GridPage }) {
  const session = useContext(SessionContext);
  const shown = createMemo(() =>
    (session.mirror.harmony()?.chords ?? []).flatMap((chord) => {
      const span = laneSpan(chord.start_tick, chord.end_tick, props.grid.step_ticks, props.page);
      return span === null ? [] : [{ chord, span }];
    }),
  );
  return (
    <div class="cells chords-row" data-testid={`chords-row-${props.track.track}`}>
      <button
        type="button"
        class="chords-row-open"
        tabindex={-1}
        aria-label={props.track.name}
        onClick={(event) => {
          session.openShelf({ type: 'chord', step: null }, event.currentTarget);
        }}
      />
      <For each={shown()} keyed={(item) => item.chord.step}>
        {(item) => (
          <button
            type="button"
            class="chords-row-chord"
            tabindex={-1}
            data-testid={`chords-row-chord-${item().chord.step}`}
            data-opens={String(item().span.opens)}
            aria-label={item().chord.name}
            style={{ left: `${item().span.left}%`, width: `${item().span.width}%` }}
            ref={(element) => {
              session.explanations.explain(element, () => chordWords(item().chord));
            }}
            onClick={(event) => {
              session.openShelf({ type: 'chord', step: item().chord.step }, event.currentTarget);
            }}
          >
            <Show when={item().span.opens}>
              <span class="chord-name">{item().chord.name}</span>
              <ShapeDots shape={item().chord.shape} />
            </Show>
          </button>
        )}
      </For>
    </div>
  );
}

export function Overview(props: OverviewProps) {
  const session = useContext(SessionContext);
  const columns = createMemo(() => columnsOf(props.grid, props.page));
  const focused = createMemo(() => session.mirror.transport().focus);
  const removeWord = () => session.mirror.catalog()?.screen_words.track_menu.remove ?? '';
  const open = (track: number): void => {
    session.focus(track);
    session.showView('track');
  };
  return (
    <>
      <Show when={session.mirror.usedTracks().length === 0}>
        <p class="empty-grid">Add a track to begin</p>
      </Show>
      <GridFrame grid={props.grid} page={props.page}>
        <For each={session.mirror.usedTracks()} keyed={(track) => track.track}>
          {(track) => (
            <div
              class="row"
              data-hue={hueAt(track().track)}
              data-focus={focused() === track().track ? 'true' : 'false'}
              data-mute={track().mute ? 'true' : 'false'}
            >
              <div class="row-head">
                <button
                  type="button"
                  class="row-name"
                  data-testid={`track-${track().track}`}
                  data-on={focused() === track().track ? 'true' : 'false'}
                  onClick={() => {
                    if (focused() === track().track) session.showView('track');
                    else session.focus(track().track);
                  }}
                >
                  <span class="row-title">{track().name}</span>
                  <TrackMeter track={track().track} />
                </button>
                <button
                  type="button"
                  class="switch"
                  data-testid={`mute-${track().track}`}
                  data-on={track().mute ? 'true' : 'false'}
                  aria-pressed={track().mute ? 'true' : 'false'}
                  aria-label={`Mute ${track().name}`}
                  onClick={() => {
                    session.dispatch({
                      type: 'set_track_mute',
                      track: track().track,
                      mute: !track().mute,
                    });
                  }}
                >
                  <span>M</span>
                </button>
                <button
                  type="button"
                  class="switch"
                  data-testid={`solo-${track().track}`}
                  data-on={track().solo ? 'true' : 'false'}
                  aria-pressed={track().solo ? 'true' : 'false'}
                  aria-label={`Solo ${track().name}`}
                  onClick={() => {
                    session.dispatch({
                      type: 'set_track_solo',
                      track: track().track,
                      solo: !track().solo,
                    });
                  }}
                >
                  <span>S</span>
                </button>
                <button
                  type="button"
                  class="switch row-remove"
                  data-testid={`remove-${track().track}`}
                  aria-label={`${removeWord()} ${track().name}`}
                  title={removeWord()}
                  onClick={() => {
                    session.dispatch({ type: 'remove_track', track: track().track });
                  }}
                >
                  <Icon name="remove" />
                </button>
              </div>
              <Show
                when={track().kind.type === 'chords'}
                fallback={
                  <div class="cells">
                    <For each={columns()} keyed={false}>
                      {(column) => (
                        <OverviewCell
                          track={track()}
                          column={column()}
                          onOpen={() => {
                            open(track().track);
                          }}
                        />
                      )}
                    </For>
                  </div>
                }
              >
                <ChordsRow track={track()} grid={props.grid} page={props.page} />
              </Show>
            </div>
          )}
        </For>
      </GridFrame>
      <div class="panel-row add-row">
        <For each={session.mirror.catalog()?.roles ?? []}>
          {(role) => (
            <button
              type="button"
              class="cell"
              data-testid={`add-${role.role}`}
              ref={(element) => {
                session.explanations.explain(element, () => role.about);
              }}
              onClick={() => {
                session.dispatch({ type: 'add_track', role: role.role });
              }}
            >
              <Icon name="plus" />
              {role.name}
            </button>
          )}
        </For>
        <span class="cell cell-grow" />
      </div>
    </>
  );
}
