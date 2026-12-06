import { For, createMemo, useContext } from 'solid-js';
import type { SongRowView } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { hueAt } from './illustration/illustration.ts';
import { ShelfFrame } from './ShelfFrame.tsx';
import { SessionContext } from './state/session.ts';

function barsText({ total_bars: bars }: SongRowView): string {
  return bars === 1 ? '1 bar' : `${bars} bars`;
}

export function SectionShelf(props: { row: SongRowView }) {
  const session = useContext(SessionContext);
  let removedFrom: readonly SongRowView[] | null = null;
  const repeat = (by: number): void => {
    session.dispatch({ type: 'shift_song_repeats', row: props.row.row, by });
  };
  return (
    <ShelfFrame
      name={`Section ${props.row.name}`}
      head={
        <>
          <span class="cell chord-title">
            <span class="chord-name">{props.row.name}</span>
            <span class="quiet">{barsText(props.row)}</span>
          </span>
          <button
            type="button"
            class="cell"
            data-testid="play-from-here"
            onClick={() => {
              session.playSong(props.row.row);
            }}
          >
            <Icon name="song" />
            Play from here
          </button>
          <button
            type="button"
            class="cell"
            data-testid="export-wav"
            disabled={session.mirror.exporting().type !== 'idle'}
            onClick={() => {
              const song = session.mirror.song();
              if (song !== null) session.dispatch({ type: 'export_audio', song });
            }}
          >
            <Icon name="wave" />
            Export WAV
          </button>
          <span class="cell cell-grow" />
          <button
            type="button"
            class="cell"
            data-testid="duplicate-section"
            disabled={!session.mirror.canAddSection()}
            onClick={() => {
              session.dispatch({ type: 'duplicate_song_row', row: props.row.row });
            }}
          >
            <Icon name="copy" />
            Duplicate
          </button>
          <button
            type="button"
            class="cell"
            data-testid="remove-section"
            disabled={!props.row.can_remove}
            onClick={(event) => {
              const rows = session.mirror.songRows();
              if (event.detail > 1 || removedFrom === rows) return;
              removedFrom = rows;
              session.dispatch({ type: 'remove_song_row', row: props.row.row });
            }}
          >
            <Icon name="remove" />
            Remove
          </button>
        </>
      }
    >
      <div class="section-body">
        <div class="repeats" role="group" aria-label="Times it plays">
          <button
            type="button"
            class="tile"
            data-hue="ochre"
            data-testid="repeats-down"
            aria-label="Play it once less"
            disabled={!props.row.can_repeat_less}
            onClick={() => {
              repeat(-1);
            }}
          >
            <Icon name="minus" />
          </button>
          <span class="repeats-value" data-testid="repeats">
            ×{props.row.repeats}
          </span>
          <button
            type="button"
            class="tile"
            data-hue="ochre"
            data-testid="repeats-up"
            aria-label="Play it once more"
            disabled={!props.row.can_repeat_more}
            onClick={() => {
              repeat(1);
            }}
          >
            <Icon name="plus" />
          </button>
        </div>
        <div class="section-tracks" role="group" aria-label="Tracks that play in this section">
          <For each={session.mirror.usedTracks()} keyed={(track) => track.track}>
            {(track) => {
              const plays = createMemo(() => !props.row.muted.includes(track().track));
              return (
                <button
                  type="button"
                  class="tile section-track"
                  data-hue={hueAt(track().track)}
                  data-testid={`section-track-${track().track}`}
                  data-on={plays() ? 'true' : 'false'}
                  aria-pressed={plays() ? 'true' : 'false'}
                  onClick={() => {
                    session.dispatch({
                      type: 'toggle_song_mute',
                      row: props.row.row,
                      track: track().track,
                    });
                  }}
                >
                  <span>{track().name}</span>
                  <span class="section-track-state">{plays() ? 'Plays' : 'Silent'}</span>
                </button>
              );
            }}
          </For>
        </div>
      </div>
    </ShelfFrame>
  );
}
