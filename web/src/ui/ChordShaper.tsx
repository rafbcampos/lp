import { For, Show, createEffect, createSignal, onSettled, useContext } from 'solid-js';
import type { Chip, ChordBass, ChordKind, ChordView, ChordWords, ShapeTone } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import type { PadSound } from './pad-sound.ts';
import { WriteNotes } from './WriteNotes.tsx';
import { type BoardShape, splitAt } from './state/chord-board.ts';
import { kindMove, roved, sentence, toneHelp, toneMove, toneWord } from './state/chord-shaper.ts';
import { SessionContext } from './state/session.ts';

const MOST_CLICKS = 2;
const ROOT = 0;

function rove(row: HTMLElement, event: KeyboardEvent): void {
  const choices = [...row.querySelectorAll<HTMLElement>('button')];
  const from = choices.findIndex((choice) => choice === document.activeElement);
  const to = from < 0 ? null : roved(event.key, from, choices.length);
  if (to === null) return;
  event.preventDefault();
  choices[to]?.focus();
}

function holdsNoRepeat(event: KeyboardEvent): void {
  if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault();
}

function ToneKey(props: {
  tone: ShapeTone;
  index: number;
  tabbed: boolean;
  words: ChordWords;
  onHover: (over: boolean) => void;
  onFocus: (focused: boolean) => void;
  onTap: () => void;
}) {
  const session = useContext(SessionContext);
  const word = () => toneWord(props.words.shaper, props.tone);
  const label = (): string =>
    [props.tone.name, word(), props.tone.in_key ? '' : props.words.shaper.outside_key]
      .filter((part) => part !== '')
      .join(', ');
  return (
    <button
      type="button"
      class="tone"
      data-testid={`tone-${props.index}`}
      data-sounds={String(props.tone.sounds)}
      data-in-key={String(props.tone.in_key)}
      data-fixed={String(props.tone.makes === null)}
      data-added={String(props.tone.added)}
      aria-pressed={props.tone.sounds ? 'true' : 'false'}
      aria-label={label()}
      aria-describedby="rail-words"
      tabindex={props.tabbed ? 0 : -1}
      ref={(element) => {
        session.explanations.explain(element, () => toneHelp(props.words.shaper, props.tone));
      }}
      onPointerEnter={() => {
        props.onHover(true);
      }}
      onPointerLeave={() => {
        props.onHover(false);
      }}
      onFocus={() => {
        props.onFocus(true);
      }}
      onBlur={() => {
        props.onFocus(false);
      }}
      onKeyDown={holdsNoRepeat}
      onClick={() => {
        props.onTap();
      }}
    >
      <span class="tone-name">{props.tone.name}</span>
      <span class="tone-word">{word()}</span>
    </button>
  );
}

function LowestChoice(props: { choice: ChordBass; words: ChordWords; onTap: () => void }) {
  const session = useContext(SessionContext);
  return (
    <button
      type="button"
      role="radio"
      class="lowest"
      data-testid={`lowest-${props.choice.bass}`}
      data-current={String(props.choice.current)}
      aria-checked={props.choice.current ? 'true' : 'false'}
      aria-describedby="rail-words"
      tabindex={props.choice.current ? 0 : -1}
      ref={(element) => {
        session.explanations.explain(element, () => `${props.choice.name}. ${props.words.shaper.lowest.about}`);
      }}
      onKeyDown={holdsNoRepeat}
      onClick={() => {
        props.onTap();
      }}
    >
      <span class="lowest-note">{props.choice.note}</span>
      <span class="lowest-word">{props.choice.word}</span>
    </button>
  );
}

function KindChoice(props: {
  kind: ChordKind;
  words: ChordWords;
  onReach: (reached: boolean) => void;
  onTap: () => void;
}) {
  const session = useContext(SessionContext);
  return (
    <button
      type="button"
      role="radio"
      class="kind"
      data-testid={`kind-${props.kind.quality}`}
      data-current={String(props.kind.current)}
      aria-checked={props.kind.current ? 'true' : 'false'}
      aria-describedby="rail-words"
      tabindex={props.kind.current ? 0 : -1}
      ref={(element) => {
        session.explanations.explain(
          element,
          () => `${sentence(kindMove(props.words.shaper, props.kind))} ${props.kind.about}`,
        );
      }}
      onPointerEnter={() => {
        props.onReach(true);
      }}
      onPointerLeave={() => {
        props.onReach(false);
      }}
      onFocus={() => {
        props.onReach(true);
      }}
      onBlur={() => {
        props.onReach(false);
      }}
      onKeyDown={holdsNoRepeat}
      onClick={() => {
        props.onTap();
      }}
    >
      {props.kind.word}
    </button>
  );
}

function SwapChip(props: { chip: Chip; index: number; words: ChordWords }) {
  const session = useContext(SessionContext);
  const state = () => session.suggestions.state(props.chip);
  return (
    <button
      type="button"
      class="swap"
      data-chip=""
      data-testid={`instead-${props.index}`}
      data-state={state()}
      tabindex={props.index === 0 ? 0 : -1}
      aria-pressed={state() === 'trying' || state() === 'chosen' ? 'mixed' : state() === 'current' ? 'true' : 'false'}
      aria-describedby="rail-words"
      ref={(element) => {
        session.explanations.explain(
          element,
          () => `${props.chip.name}. ${props.words.lane.numeral}: ${props.chip.detail}. ${props.chip.why}`,
        );
      }}
      onKeyDown={holdsNoRepeat}
      onClick={(event) => {
        if (event.detail > MOST_CLICKS) return;
        session.suggestions.tap(props.chip);
      }}
    >
      {props.chip.name}
    </button>
  );
}

export interface ChordShaperProps {
  chord: ChordView;
  shape: BoardShape;
  sound: PadSound;
  onLeave: () => void;
}

export function ChordShaper(props: ChordShaperProps) {
  const session = useContext(SessionContext);
  const words = () => session.mirror.catalog()?.chord_words;
  const [hovered, setHovered] = createSignal<number | null>(null);
  const [focused, setFocused] = createSignal<number | null>(null);
  const [refused, setRefused] = createSignal(false);
  const [reached, setReached] = createSignal<ChordKind['quality'] | null>(null);
  const [tabbed, setTabbed] = createSignal(ROOT);
  let hearsNext = false;

  const ring = (pitches: readonly number[], track: number | null): void => {
    if (track !== null && pitches.length > 0) props.sound.ring(pitches, track);
  };
  const paletteTrack = (): number | null => session.mirror.harmony()?.palette.track ?? null;
  const ringNow = (): void => {
    ring(props.chord.pitches, paletteTrack());
  };
  createEffect(
    () => ({ pitches: props.chord.pitches, track: paletteTrack() }),
    (made) => {
      if (!hearsNext) return;
      hearsNext = false;
      queueMicrotask(() => {
        ring(made.pitches, made.track);
      });
    },
  );
  onSettled(() => {
    const spoken = session.sayInPlace('chord_keeps_its_root');
    const unheard = session.mirror.onRejected((rejected) => {
      hearsNext = false;
      if (rejected.reason.type === 'chord_keeps_its_root') setRefused(true);
    });
    return () => {
      spoken();
      unheard();
    };
  });

  const reach = (set: (next: (now: number | null) => number | null) => void, index: number, on: boolean): void => {
    set((now) => (on ? index : now === index ? null : now));
    if (on && index !== ROOT) setRefused(false);
  };
  const toggle = (tone: ShapeTone): void => {
    session.suggestions.stop();
    if (tone.makes === null) ringNow();
    else hearsNext = true;
    session.dispatch({ type: 'toggle_chord_tone', step: props.chord.step, pitch: tone.pitch });
  };
  const putBelow = (choice: ChordBass): void => {
    session.suggestions.stop();
    if (choice.current) {
      ringNow();
      return;
    }
    hearsNext = true;
    session.dispatch({ type: 'set_chord_bass', step: props.chord.step, bass: choice.bass });
  };
  const become = (kind: ChordKind): void => {
    session.suggestions.stop();
    if (kind.current) {
      ringNow();
      return;
    }
    hearsNext = true;
    session.dispatch({ type: 'set_chord_quality', step: props.chord.step, quality: kind.quality });
  };
  const move = (known: ChordWords): string => {
    const kind = props.chord.kinds.find((offered) => offered.quality === reached());
    if (kind !== undefined) return sentence(kindMove(known.shaper, kind));
    const at = hovered() ?? focused() ?? (refused() ? ROOT : null);
    const tone = at === null ? undefined : props.chord.shape[at];
    return tone === undefined ? '' : sentence(toneMove(known.shaper, tone));
  };

  return (
    <Show when={words()}>
      {(known) => (
        <div class="shaper" data-testid="shaper" data-hue="ochre">
          <div class="shaper-top">
            <button
              type="button"
              class="shaper-pad"
              data-testid="hear-chord"
              aria-label={`${known().shaper.hear}: ${props.chord.name}`}
              onPointerDown={(event) => {
                if (event.button !== 0) return;
                const track = paletteTrack();
                if (track !== null && props.chord.pitches.length > 0) props.sound.play(props.chord.pitches, track);
              }}
              onPointerUp={() => {
                props.sound.letGo();
              }}
              onPointerCancel={() => {
                props.sound.letGo();
              }}
              onPointerLeave={() => {
                props.sound.letGo();
              }}
              onKeyDown={(event) => {
                if (event.key !== 'Enter' && event.key !== ' ') return;
                event.preventDefault();
                if (!event.repeat) ringNow();
              }}
            >
              <span class="shaper-name" data-testid="shaper-name">
                {props.chord.name}
              </span>
              <span class="shaper-hear">
                <Icon name="play" />
                {known().shaper.hear}
              </span>
            </button>
            <div class="shaper-voice">
              <p class="shaper-move" data-testid="shaper-move" role="status">
                {move(known())}
              </p>
              <p class="shaper-said prose" data-testid="shaper-said">
                {props.chord.said}
              </p>
            </div>
            <button
              type="button"
              class="cell shaper-back"
              data-testid="shaper-back"
              aria-describedby="rail-words"
              ref={(element) => {
                session.explanations.explain(element, () => known().shaper.back.about);
              }}
              onClick={() => {
                props.onLeave();
              }}
            >
              <Icon name="left" />
              {known().shaper.back.word}
            </button>
          </div>
          <div class="shaper-row shaper-split">
            <span
              class="shaper-label"
              id="shaper-kind"
              ref={(element) => {
                session.explanations.explain(element, () => known().shaper.kind.about);
              }}
            >
              {known().shaper.kind.word}
            </span>
            <div
              class="shaper-kinds"
              data-testid="shaper-kinds"
              role="radiogroup"
              aria-labelledby="shaper-kind"
              onKeyDown={(event) => {
                rove(event.currentTarget, event);
              }}
            >
              <For each={props.chord.kinds} keyed={(kind) => kind.quality}>
                {(kind) => (
                  <KindChoice
                    kind={kind()}
                    words={known()}
                    onReach={(on) => {
                      setReached((now) => (on ? kind().quality : now === kind().quality ? null : now));
                    }}
                    onTap={() => {
                      become(kind());
                    }}
                  />
                )}
              </For>
            </div>
            <Show when={props.chord.alternatives.length > 0}>
              <span
                class="shaper-label shaper-label-beside"
                id="shaper-instead"
                ref={(element) => {
                  session.explanations.explain(element, () => known().shaper.instead.about);
                }}
              >
                {known().shaper.instead.word}
              </span>
              <div
                class="shaper-instead"
                data-testid="shaper-instead"
                role="toolbar"
                aria-labelledby="shaper-instead"
                onKeyDown={(event) => {
                  rove(event.currentTarget, event);
                }}
              >
                <For each={props.chord.alternatives} keyed={false}>
                  {(chip, index) => <SwapChip chip={chip()} index={index} words={known()} />}
                </For>
              </div>
            </Show>
          </div>
          <div
            class="shaper-row"
            ref={(element) => {
              session.explanations.explain(element, () => known().shaper.notes.about);
            }}
          >
            <span class="shaper-label" id="shaper-notes">
              {known().shaper.notes.word}
            </span>
            <div
              class="shaper-tones"
              role="toolbar"
              aria-labelledby="shaper-notes"
              onKeyDown={(event) => {
                rove(event.currentTarget, event);
              }}
            >
              <For each={props.chord.shape} keyed={false}>
                {(tone, index) => (
                  <ToneKey
                    tone={tone()}
                    index={index}
                    tabbed={tabbed() === index}
                    words={known()}
                    onHover={(over) => {
                      reach(setHovered, index, over);
                    }}
                    onFocus={(held) => {
                      reach(setFocused, index, held);
                      if (held) setTabbed(index);
                    }}
                    onTap={() => {
                      toggle(tone());
                    }}
                  />
                )}
              </For>
            </div>
          </div>
          <div class="shaper-row shaper-split">
            <span
              class="shaper-label"
              id="shaper-lowest"
              ref={(element) => {
                session.explanations.explain(element, () => known().shaper.lowest.about);
              }}
            >
              {known().shaper.lowest.word}
            </span>
            <div
              class="shaper-lowest"
              role="radiogroup"
              aria-labelledby="shaper-lowest"
              onKeyDown={(event) => {
                rove(event.currentTarget, event);
              }}
            >
              <For each={props.chord.inversions} keyed={(choice) => choice.bass}>
                {(choice) => (
                  <LowestChoice
                    choice={choice()}
                    words={known()}
                    onTap={() => {
                      putBelow(choice());
                    }}
                  />
                )}
              </For>
            </div>
            <div class="shaper-tools" data-testid="board-tools">
              <WriteNotes
                chords={{ type: 'one', step: props.chord.step }}
                testid="write-notes"
                label={known().board.write}
              />
              <button
                type="button"
                class="cell"
                data-testid="split-chord"
                disabled={splitAt(props.shape, props.chord) === null}
                onClick={() => {
                  const action = splitAt(props.shape, props.chord);
                  if (action !== null) session.dispatch(action);
                }}
              >
                {known().board.split}
              </button>
              <button
                type="button"
                class="cell"
                data-testid="remove-chord"
                onClick={() => {
                  session.dispatch({ type: 'remove_chord', step: props.chord.step });
                  props.onLeave();
                }}
              >
                <Icon name="remove" />
                {known().board.remove}
              </button>
            </div>
          </div>
        </div>
      )}
    </Show>
  );
}
