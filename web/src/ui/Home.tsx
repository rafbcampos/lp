import { For, Show, createMemo, createSignal, flush, useContext } from 'solid-js';
import type { SongEntry } from '../generated/protocol.ts';
import { Acknowledgements } from './Acknowledgements.tsx';
import { AgentMenu } from './AgentMenu.tsx';
import { Contour } from './Contour.tsx';
import { ExportCell } from './ExportCell.tsx';
import { Icon } from './icons.tsx';
import { Level } from './Level.tsx';
import { Menu } from './Menu.tsx';
import { SessionContext } from './state/session.ts';
import { ThemeButton } from './ThemeButton.tsx';

const STATUS_WORDS: Record<SongEntry['status'], string> = {
  ready: '',
  damaged: 'Cannot be read',
  newer: 'Needs a newer version',
  newer_module: 'Needs a newer version',
  unavailable: 'Cannot be read right now',
};

function clockTime(seconds: number): string {
  const whole = Math.round(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
}

function SongCard(props: { song: SongEntry }) {
  const session = useContext(SessionContext);
  const [renaming, setRenaming] = createSignal(false);
  const [deleting, setDeleting] = createSignal(false);
  const playing = createMemo(() => {
    const preview = session.mirror.transport().preview;
    return preview?.type === 'song' && preview.song === props.song.song;
  });
  const ready = (): boolean => props.song.status === 'ready';

  const toggle = (): void => {
    if (!ready()) return;
    session.ensureSound();
    session.dispatch(
      playing() ? { type: 'stop_preview' } : { type: 'preview_song', song: props.song.song },
    );
  };

  const rename = (name: string): void => {
    setRenaming(false);
    if (name.trim() !== '' && name !== props.song.name) {
      session.dispatch({ type: 'rename_song', song: props.song.song, name });
    }
  };

  return (
    <article class="card" data-status={props.song.status} data-playing={String(playing())}>
      <button
        type="button"
        class="card-picture"
        data-testid={`song-card-${props.song.song}`}
        data-playing={String(playing())}
        aria-pressed={playing() ? 'true' : 'false'}
        aria-label={`${playing() ? 'Stop' : 'Play'} ${props.song.name}`}
        disabled={!ready()}
        onClick={toggle}
      >
        <Contour seed={props.song.song} playing={playing()} />
        <span class="card-glyph">
          <Icon name={playing() ? 'stop' : 'play'} />
        </span>
      </button>
      <div class="card-foot">
        <Show
          when={renaming()}
          fallback={
            <div class="cell cell-grow card-title">
              <span class="card-name">{props.song.name || 'Unnamed song'}</span>
              <span class="quiet">
                {ready() ? clockTime(props.song.length_seconds) : STATUS_WORDS[props.song.status]}
              </span>
            </div>
          }
        >
          <input
            class="cell cell-grow card-input"
            data-testid={`rename-${props.song.song}`}
            aria-label="Song name"
            maxlength="80"
            value={props.song.name}
            ref={(element) => {
              queueMicrotask(() => {
                element.select();
              });
            }}
            onKeyDown={(event) => {
              if (event.key === 'Enter') {
                rename(event.currentTarget.value);
                flush();
              }
              if (event.key === 'Escape') setRenaming(false);
            }}
            onBlur={(event) => {
              if (renaming()) rename(event.currentTarget.value);
            }}
          />
        </Show>
        <Show when={ready()}>
          <button
            type="button"
            class="cell card-open"
            data-testid={`open-${props.song.song}`}
            onClick={() => {
              session.ensureSound();
              session.dispatch({ type: 'open_song', song: props.song.song });
            }}
          >
            Open
          </button>
        </Show>
        <Menu
          testid={`song-menu-${props.song.song}`}
          label="More"
          class="cell icon-cell"
          face={<Icon name="more" />}
          onClose={() => {
            setDeleting(false);
            flush();
          }}
        >
          {(close) => (
            <>
              <Show when={ready()}>
                <button
                  type="button"
                  class="menu-item"
                  onClick={() => {
                    close();
                    setRenaming(true);
                    flush();
                  }}
                >
                  Rename
                </button>
                <button
                  type="button"
                  class="menu-item"
                  onClick={() => {
                    close();
                    session.dispatch({ type: 'export_song', song: props.song.song });
                  }}
                >
                  Export
                </button>
                <button
                  type="button"
                  class="menu-item"
                  data-testid={`export-wav-${props.song.song}`}
                  disabled={session.mirror.exporting().type !== 'idle'}
                  onClick={() => {
                    close();
                    session.dispatch({ type: 'export_audio', song: props.song.song });
                  }}
                >
                  Export WAV
                </button>
              </Show>
              <button
                type="button"
                class="menu-item"
                data-hue="terracotta"
                onClick={() => {
                  if (!deleting()) {
                    setDeleting(true);
                    return;
                  }
                  close();
                  session.dispatch({ type: 'delete_song', song: props.song.song });
                }}
              >
                {deleting() ? 'Delete for good' : 'Delete'}
              </button>
            </>
          )}
        </Menu>
      </div>
    </article>
  );
}

export function Home() {
  const session = useContext(SessionContext);
  const songs = (): readonly SongEntry[] => session.mirror.songs() ?? [];

  const [crediting, setCrediting] = createSignal(false);
  let creditsOpener: HTMLButtonElement | null = null;

  const openCredits = (): void => {
    if (session.mirror.transport().preview !== null) session.dispatch({ type: 'stop_preview' });
    setCrediting(true);
    flush();
  };

  const closeCredits = (): void => {
    setCrediting(false);
    flush();
    requestAnimationFrame(() => creditsOpener?.focus());
  };

  return (
    <Show
      when={!crediting()}
      fallback={<Acknowledgements onBack={closeCredits} />}
    >
      <div class="home" data-testid="home-screen">
        <header class="panel">
          <div class="panel-row bar">
            <div class="cell cell-grow bar-name">Learn &amp; Play</div>
            <button
              type="button"
              class="cell"
              data-testid="import-song"
              onClick={() => {
                session.dispatch({ type: 'import_song' });
              }}
            >
              Import
            </button>
            <button
              type="button"
              class="cell"
              data-testid="acknowledgements"
              ref={(element) => {
                creditsOpener = element;
              }}
              onClick={openCredits}
            >
              Acknowledgements
            </button>
            <AgentMenu />
            <ExportCell />
            <Level />
            <ThemeButton />
          </div>
        </header>
        <section class="panel home-list">
          <div class="panel-row">
            <div class="cell cell-grow">Songs</div>
            <button
              type="button"
              class="cell"
              data-testid="new-song"
              onClick={() => {
                session.newSong();
              }}
            >
              <Icon name="plus" />
              New song
            </button>
          </div>
          <div class="panel-body cards">
            <For each={songs()} keyed={(song) => song.song}>
              {(song) => <SongCard song={song()} />}
            </For>
            <button
              type="button"
              class="card new-card"
              data-testid="new-song-card"
              onClick={() => {
                session.newSong();
              }}
            >
              <Icon name="plus" />
              New song
            </button>
          </div>
        </section>
      </div>
    </Show>
  );
}
