import { For, Show, createMemo, useContext } from 'solid-js';
import type { ChordPart, ChordPartWords, ChordSpread } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { SessionContext } from './state/session.ts';

const HIGHEST_NOTE = 127;
const SPREADS: readonly ChordSpread[] = ['close', 'open'];

export function shiftedPart(part: ChordPart, by: number): ChordPart | null {
  const low = part.low + by;
  const high = part.high + by;
  return low < 0 || high > HIGHEST_NOTE ? null : { ...part, low, high };
}

function Register(props: { track: number; part: ChordPart; words: ChordPartWords }) {
  const session = useContext(SessionContext);
  const name = (pitch: number): string => session.mirror.pitches()[pitch]?.name ?? String(pitch);
  const shown = () => `${name(props.part.low)}–${name(props.part.high)}`;
  const move = (by: number): void => {
    const part = shiftedPart(props.part, by);
    if (part !== null) session.dispatch({ type: 'set_chord_part', track: props.track, part });
  };
  return (
    <div
      class="part-control"
      ref={(element) => {
        session.explanations.explain(element, () => props.words.register.about);
      }}
    >
      <span class="part-name">{props.words.register.word}</span>
      <div class="part-row">
        <button
          type="button"
          class="cell icon-cell"
          data-testid="register-lower"
          aria-label={props.words.lower}
          disabled={shiftedPart(props.part, -1) === null}
          onClick={() => {
            move(-1);
          }}
        >
          <Icon name="down" />
        </button>
        <span
          class="part-value"
          role="slider"
          tabindex={0}
          data-testid="register"
          aria-label={props.words.register.word}
          aria-valuemin={0}
          aria-valuemax={HIGHEST_NOTE}
          aria-valuenow={props.part.low}
          aria-valuetext={shown()}
          onKeyDown={(event) => {
            const by = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1, PageUp: 12, PageDown: -12 }[
              event.key
            ];
            if (by === undefined) return;
            event.preventDefault();
            move(by);
          }}
          onWheel={(event) => {
            event.preventDefault();
            move(event.deltaY < 0 ? 1 : -1);
          }}
        >
          {shown()}
        </span>
        <button
          type="button"
          class="cell icon-cell"
          data-testid="register-higher"
          aria-label={props.words.higher}
          disabled={shiftedPart(props.part, 1) === null}
          onClick={() => {
            move(1);
          }}
        >
          <Icon name="up" />
        </button>
      </div>
    </div>
  );
}

function Spread(props: { track: number; part: ChordPart; words: ChordPartWords }) {
  const session = useContext(SessionContext);
  return (
    <div
      class="part-control"
      ref={(element) => {
        session.explanations.explain(element, () => props.words.spread.about);
      }}
    >
      <span class="part-name">{props.words.spread.word}</span>
      <div class="part-row" role="radiogroup" aria-label={props.words.spread.word}>
        <For each={SPREADS}>
          {(spread) => (
          <button
            type="button"
            class="cell tab"
            role="radio"
            data-testid={`spread-${spread}`}
            data-on={props.part.spread === spread ? 'true' : 'false'}
            aria-checked={props.part.spread === spread ? 'true' : 'false'}
            onClick={() => {
              if (props.part.spread !== spread) {
                session.dispatch({ type: 'set_chord_part', track: props.track, part: { ...props.part, spread } });
              }
            }}
          >
            {props.words[spread]}
          </button>
          )}
        </For>
      </div>
    </div>
  );
}

export function ChordPartControls() {
  const session = useContext(SessionContext);
  const chords = createMemo(() => {
    const track = session.focusedTrack();
    return track?.kind.type === 'chords' ? { track: track.track, part: track.kind.part } : null;
  });
  const words = () => session.mirror.catalog()?.chord_words.part;
  return (
    <Show when={chords()}>
      {(shown) => (
        <Show when={words()}>
          {(part) => (
            <div class="part-controls" data-testid="chord-part">
              <Register track={shown().track} part={shown().part} words={part()} />
              <Spread track={shown().track} part={shown().part} words={part()} />
            </div>
          )}
        </Show>
      )}
    </Show>
  );
}
