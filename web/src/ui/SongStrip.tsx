import { For, Show, createEffect, createMemo, onSettled, useContext } from 'solid-js';
import type { SongRowView } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { hueAt } from './illustration/illustration.ts';
import { Menu } from './Menu.tsx';
import { SessionContext } from './state/session.ts';

function SectionBlock(props: { row: SongRowView }) {
  const session = useContext(SessionContext);
  let head: HTMLSpanElement | null = null;
  let block: HTMLButtonElement | null = null;
  const selected = createMemo(() => session.mirror.selectedSection()?.row === props.row.row);
  const show = (): void => {
    const strip = block?.parentElement;
    if (block === null || strip === null || strip === undefined) return;
    const left = block.offsetLeft - strip.offsetLeft;
    const right = left + block.offsetWidth;
    if (left < strip.scrollLeft) strip.scrollLeft = left;
    else if (right > strip.scrollLeft + strip.clientWidth) strip.scrollLeft = right - strip.clientWidth;
  };
  createEffect(selected, (on) => {
    if (on) show();
  });
  onSettled(() => {
    let shown = -1;
    return session.loop.watch((_levels, time) => {
      const { clock } = session.loop;
      const here = clock.songRow() === props.row.row;
      const at = here
        ? clock.position(
            time,
            session.host.audio.outputLatencySeconds(),
            props.row.length_ticks,
          )
        : null;
      const share = at === null ? -1 : at / props.row.length_ticks;
      if (share === shown) return;
      if (shown < 0 !== share < 0) {
        block?.setAttribute('data-sounding', String(share >= 0));
        if (share >= 0) show();
      }
      if (share >= 0) head?.style.setProperty('transform', `translate3d(${(share * 100).toFixed(2)}%,0,0)`);
      shown = share;
    });
  });
  return (
    <button
      type="button"
      class="section"
      data-testid={`section-${props.row.row}`}
      data-selected={selected() ? 'true' : 'false'}
      data-editing={session.mirror.meta()?.current_pattern === props.row.pattern ? 'true' : 'false'}
      data-sounding="false"
      data-repeats={props.row.repeats}
      data-muted={props.row.muted.join(' ')}
      aria-label={`Section ${props.row.row + 1}: ${props.row.name}, ${props.row.repeats === 1 ? 'once' : `${props.row.repeats} times`}`}
      style={{ 'flex-grow': String(props.row.length_ticks) }}
      ref={(element) => {
        block = element;
      }}
      onClick={(event) => {
        session.selectSection(props.row.row, event.currentTarget);
      }}
    >
      <span class="section-words">
        <span class="section-name">{props.row.name}</span>
        <span class="section-repeats">{props.row.repeats > 1 ? `×${props.row.repeats}` : ''}</span>
      </span>
      <span class="section-parts" aria-hidden="true">
        <For each={session.mirror.usedTracks()} keyed={(track) => track.track}>
          {(track) => (
            <span
              class="section-part"
              data-hue={hueAt(track().track)}
              data-plays={props.row.muted.includes(track().track) ? 'false' : 'true'}
            />
          )}
        </For>
      </span>
      <span
        class="section-head"
        aria-hidden="true"
        ref={(element) => {
          head = element;
        }}
      />
    </button>
  );
}

export function SongStrip() {
  const session = useContext(SessionContext);
  const rows = createMemo(() => session.mirror.songRows());
  return (
    <div class="song-strip" data-testid="song-strip" role="group" aria-label="Song">
      <div class="sections">
        <Show when={rows().length === 0}>
          <span class="no-sections">No sections yet</span>
        </Show>
        <For each={rows()} keyed={(row) => row.row}>
          {(row) => <SectionBlock row={row()} />}
        </For>
      </div>
      <Menu testid="add-section" label="Add a section" class="cell icon-cell" face={<Icon name="plus" />}>
        {(close) => (
          <>
            <div class="menu-title">Add to the end</div>
            <div class="chip-grid">
              <For each={session.mirror.meta()?.patterns ?? []}>
                {(id) => (
                  <button
                    type="button"
                    class="chip"
                    data-hue="ochre"
                    disabled={!session.mirror.canAddSection()}
                    data-testid={`add-section-${id}`}
                    onClick={() => {
                      session.dispatch({ type: 'add_song_row', pattern: id, at: rows().length });
                      close();
                    }}
                  >
                    {session.mirror.patternById(id)?.name}
                  </button>
                )}
              </For>
            </div>
          </>
        )}
      </Menu>
    </div>
  );
}
