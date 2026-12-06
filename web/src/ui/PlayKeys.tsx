import { For, Show, createMemo, onSettled, useContext } from 'solid-js';
import type { GuideRow, PitchClass } from '../generated/protocol.ts';
import { guideOf } from './ChordLane.tsx';
import { guideAt, levelOf } from './state/guide.ts';
import { hueAt } from './illustration/illustration.ts';
import { capture } from './pointer.ts';
import { KEY_CODES } from './state/key-codes.ts';
import { type PlayedNote, playedNotes } from './state/played-notes.ts';
import { type Session, SessionContext } from './state/session.ts';

const ONE_ROW = 8;

export interface PlayKeysProps {
  layout: 'strip' | 'pads';
}

function levelFor(guide: readonly GuideRow[] | null, pitch: PitchClass | undefined): string | null {
  return pitch === undefined ? null : levelOf(guide, pitch);
}

function guideTick(session: Session, time: number): number {
  const pattern = session.mirror.pattern();
  const playing =
    pattern !== undefined && session.mirror.transport().playing && session.loop.clock.pattern === pattern.pattern;
  const at = playing
    ? session.loop.clock.position(time, session.host.audio.outputLatencySeconds(), pattern.length_ticks)
    : null;
  return at ?? session.pageTick();
}

export function PlayKeys(props: PlayKeysProps) {
  const session = useContext(SessionContext);
  let surface: HTMLDivElement | null = null;
  onSettled(() => {
    return session.loop.watch((_levels, time) => {
      if (surface === null) return;
      const guide = guideAt(guideOf(session), guideTick(session, time));
      for (const key of surface.querySelectorAll<HTMLElement>('.key[data-pitch]')) {
        const pitch = session.mirror.pitches()[Number(key.dataset.pitch)];
        const level = levelFor(guide, pitch?.class) ?? 'none';
        if (key.dataset.guide !== level) key.setAttribute('data-guide', level);
      }
    });
  });
  const notes = createMemo(() => playedNotes(session.mirror.playSurface()));
  const kind = createMemo(() => session.mirror.playSurface().kind);
  const isKit = createMemo(() => kind() === 'kit_pads');
  const testidOf = (key: PlayedNote): string => {
    if (key.slice !== null) return `slice-pad-${key.slice}`;
    return isKit() ? `pad-${key.row}` : `key-${key.pitch}`;
  };
  const hueOf = (key: PlayedNote, index: number): string => {
    if (key.slice !== null) return hueAt(key.slice);
    return isKit() ? hueAt(index) : hueAt(key.track);
  };
  const pulse = createMemo(() => session.pulsedPad());
  const reversedSlice = (slice: number | null): boolean =>
    slice !== null && session.trackInstrument()?.sample?.parts[slice]?.reversed === true;
  const release = (event: PointerEvent): void => {
    session.release(`pointer:${event.pointerId}`);
  };
  return (
    <div
      ref={(element) => {
        surface = element;
      }}
      class="play-keys"
      data-layout={props.layout}
      data-kind={kind()}
      data-count={notes().length > ONE_ROW ? 'many' : 'few'}
      style={{ '--keys': String(Math.max(1, notes().length)) }}
    >
      <For each={notes()} keyed={false}>
        {(key, index) => (
          <button
            type="button"
            class="tile key"
            tabindex={-1}
            data-testid={testidOf(key())}
            data-on={session.isSounding(key()) ? 'true' : 'false'}
            data-hue={hueOf(key(), index)}
            data-pulse={pulse() !== null && pulse() === key().slice ? 'true' : 'false'}
            data-reversed={reversedSlice(key().slice) ? 'true' : 'false'}
            data-tonic={key().tonic ? 'true' : 'false'}
            data-pitch={isKit() ? undefined : key().pitch}
            data-guide="none"
            data-outside={key().in_scale ? 'false' : 'true'}
            aria-label={key().name}
            onPointerDown={(event) => {
              if (event.button !== 0) return;
              event.preventDefault();
              const note = key();
              session.press(`pointer:${event.pointerId}`, note);
              if (isKit()) session.setRow(note.row);
              capture(event.currentTarget, event.pointerId);
            }}
            onPointerUp={release}
            onPointerCancel={release}
            onLostPointerCapture={release}
            onContextMenu={(event) => {
              event.preventDefault();
            }}
          >
            <span class="key-lamp" />
            <Show when={KEY_CODES[index]}>
              {(code) => (
                <span class="key-code" aria-hidden="true">
                  {code().replace('Key', '')}
                </span>
              )}
            </Show>
            <span class="key-name">{key().name}</span>
          </button>
        )}
      </For>
    </div>
  );
}
