import { For, Show, createMemo, createSignal, flush, onSettled, untrack, useContext } from 'solid-js';
import type {
  Action,
  ChordFunction,
  ChordView,
  ChordWords,
  OfferChord,
  OfferView,
  PaletteChord,
  PalettePad,
} from '../generated/protocol.ts';
import { ShapeDots, chordWords, heardChords, watchSounding } from './ChordLane.tsx';
import { ChordShaper } from './ChordShaper.tsx';
import { MoreOffers, SpiceMeter, offerChip } from './Offers.tsx';
import { OfferPicture } from './OfferPicture.tsx';
import { PadSound } from './pad-sound.ts';
import { ShelfFrame } from './ShelfFrame.tsx';
import {
  type BoardShape,
  CHORD_STEP_TICKS,
  type Carried,
  type Placed,
  afterPlacing,
  boardOf,
  edgeTo,
  moveTo,
  nextFreeBar,
  percentOf,
  placedChords,
  placedGhosts,
  putAt,
  selectedStep,
  stepAt,
} from './state/chord-board.ts';
import { SessionContext } from './state/session.ts';
import { WriteNotes } from './WriteNotes.tsx';

const LONG_PRESS_MS = 300;
const HEAR_PAD = '[data-testid="hear-chord"]';
const FIRST_PAD = '.palette .pad';
const DRAG_SLOP_PX = 6;

const FUNCTION_HUES: Readonly<Record<ChordFunction, string>> = {
  home: 'sage',
  away: 'ochre',
  tense: 'terracotta',
};

interface Pointer {
  readonly x: number;
  readonly y: number;
  readonly at: number;
}

function placedStyle(shown: { left: number; width: number }): Record<string, string> {
  return { left: `${shown.left}%`, width: `${shown.width}%` };
}

function fractionAt(lane: Element | null, clientX: number): number | null {
  if (lane === null) return null;
  const box = lane.getBoundingClientRect();
  return box.width === 0 ? null : (clientX - box.left) / box.width;
}

function laneUnder(x: number, y: number): Element | null {
  return document.elementFromPoint(x, y)?.closest('.board-lane') ?? null;
}

function moved(from: Pointer, event: PointerEvent): boolean {
  return Math.hypot(event.clientX - from.x, event.clientY - from.y) > DRAG_SLOP_PX;
}

function padWords(words: ChordWords | undefined, pad: PalettePad, chord: PaletteChord, why: string | null): string {
  const kind = words === undefined ? '' : chord.colour === 'plain' ? words.functions[pad.function].about : colourAbout(words, chord);
  const lent = pad.borrowed && words !== undefined ? ` ${words.borrowed.about}` : '';
  const numeral = words === undefined ? chord.numeral : `${words.lane.numeral}: ${chord.numeral}.`;
  const offered = why === null ? '' : ` ${why}`;
  return `${chord.name}. ${numeral} ${kind}${lent}${offered}`;
}

function colourAbout(words: ChordWords, chord: PaletteChord): string {
  return chord.colour === 'plain' ? '' : words.colours[chord.colour].about;
}

function colourWord(words: ChordWords | undefined, chord: PaletteChord): string {
  return words === undefined || chord.colour === 'plain' ? '' : words.colours[chord.colour].word;
}

function offerWords(offer: OfferView): string {
  return `${offer.technique}. ${offer.plain} ${offer.reason}`;
}

function suggesting(offers: readonly OfferView[], index: number): OfferView | null {
  return (
    offers.find(
      (offer) => offer.writes.type === 'chords' && offer.writes.chords.some((chord) => chord.pad === index),
    ) ?? null
  );
}

interface Board {
  readonly shape: () => BoardShape;
  readonly chords: () => readonly ChordView[];
  readonly armed: () => PaletteChord | null;
  readonly target: () => number;
  readonly selected: () => number | null;
  readonly select: (step: number | null) => void;
  readonly open: (chord: ChordView) => void;
  readonly move: (action: Action | null) => void;
  readonly enter: (chord: ChordView) => void;
  readonly aim: (step: number) => void;
  readonly arm: (chord: PaletteChord | null) => void;
  readonly place: (chord: PaletteChord, step?: number) => void;
  readonly drop: Readonly<{ at: () => number | null; set: (step: number | null) => void }>;
}

function PadButton(props: {
  chord: PaletteChord;
  pad: PalettePad;
  index: number;
  board: Board;
  sound: PadSound;
  testid: string;
  word: string;
  lit: OfferView | null;
  onLongPress?: () => void;
}) {
  const session = useContext(SessionContext);
  const track = () => session.mirror.harmony()?.palette.track ?? null;
  const armed = () => props.board.armed()?.name === props.chord.name;
  let down: Pointer | null = null;
  let dragging = false;
  let pressed = false;
  let timer: ReturnType<typeof setTimeout> | null = null;
  const hear = (): void => {
    const on = track();
    if (on !== null && props.chord.pitches.length > 0) props.sound.play(props.chord.pitches, on);
  };
  const tap = (): void => {
    if (armed()) props.board.place(props.chord);
    else props.board.arm(props.chord);
  };
  const clearTimer = (): void => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
  };
  return (
    <button
      type="button"
      class="pad"
      data-chip=""
      data-testid={props.testid}
      data-hue={FUNCTION_HUES[props.pad.function]}
      data-function={props.pad.function}
      data-borrowed={String(props.pad.borrowed)}
      data-state={armed() ? 'trying' : 'idle'}
      data-lit={String(props.lit !== null)}
      aria-pressed={armed() ? 'true' : 'false'}
      aria-describedby="rail-words"
      ref={(element) => {
        session.explanations.explain(element, () =>
          element.isConnected
            ? padWords(
                session.mirror.catalog()?.chord_words,
                props.pad,
                props.chord,
                props.lit === null ? null : offerWords(props.lit),
              )
            : null,
        );
      }}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        down = { x: event.clientX, y: event.clientY, at: performance.now() };
        dragging = false;
        pressed = false;
        hear();
        const longPress = props.onLongPress;
        if (longPress !== undefined) {
          timer = setTimeout(() => {
            pressed = true;
            longPress();
          }, LONG_PRESS_MS);
        }
      }}
      onPointerMove={(event) => {
        if (down === null) return;
        if (!dragging && moved(down, event)) {
          dragging = true;
          clearTimer();
        }
        if (!dragging) return;
        const lane = laneUnder(event.clientX, event.clientY);
        const fraction = fractionAt(lane, event.clientX);
        props.board.drop.set(fraction === null ? null : stepAt(props.board.shape(), fraction));
      }}
      onPointerUp={(event) => {
        clearTimer();
        props.sound.letGo();
        if (down === null) return;
        down = null;
        if (dragging) {
          const fraction = fractionAt(laneUnder(event.clientX, event.clientY), event.clientX);
          props.board.drop.set(null);
          if (fraction !== null) props.board.place(props.chord, stepAt(props.board.shape(), fraction));
          return;
        }
        if (!pressed) tap();
      }}
      onPointerCancel={() => {
        clearTimer();
        props.sound.letGo();
        props.board.drop.set(null);
        down = null;
      }}
      onKeyDown={(event) => {
        if (event.key !== 'Enter' && event.key !== ' ') return;
        event.preventDefault();
        if (event.repeat) return;
        hear();
        props.sound.letGo();
        tap();
      }}
    >
      <span class="pad-lamp" aria-hidden="true" />
      <span class="pad-name">{props.chord.name}</span>
      <span class="pad-word">{props.word}</span>
    </button>
  );
}

function BoardChord(props: { shown: Placed<ChordView>; index: number; board: Board }) {
  const session = useContext(SessionContext);
  const chord = () => props.shown.item;
  const last = () => props.index === props.board.chords().length - 1;
  let tile: HTMLButtonElement | null = null;
  let down: Pointer | null = null;
  let dragging: 'body' | 'edge' | null = null;
  onSettled(() => watchSounding(session, chord, () => tile));
  const stepUnder = (event: PointerEvent): number | null => {
    const fraction = fractionAt(laneUnder(event.clientX, event.clientY), event.clientX);
    return fraction === null ? null : stepAt(props.board.shape(), fraction);
  };
  const endStep = (event: PointerEvent): number | null => {
    const fraction = fractionAt(tile?.closest('.board-lane') ?? null, event.clientX);
    if (fraction === null) return null;
    const shape = props.board.shape();
    return Math.round((fraction * shape.shownBars * shape.barSteps) / shape.beatSteps) * shape.beatSteps;
  };
  const words = (): string => {
    const catalog = session.mirror.catalog();
    const label = catalog?.chord_words.lane.numeral ?? '';
    return `${chordWords(chord())} ${label}: ${chord().numeral}.`;
  };
  return (
    <button
      type="button"
      class="chord board-chord"
      data-hue="ochre"
      data-testid={`board-chord-${chord().step}`}
      data-selected={String(props.board.selected() === chord().step)}
      aria-pressed={props.board.selected() === chord().step ? 'true' : 'false'}
      aria-label={chord().name}
      aria-describedby="rail-words"
      style={placedStyle(props.shown)}
      ref={(element) => {
        tile = element;
        session.explanations.explain(element, words);
      }}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        down = { x: event.clientX, y: event.clientY, at: performance.now() };
        const edge = event.target instanceof Element && event.target.closest('.board-edge') !== null;
        dragging = edge ? 'edge' : null;
      }}
      onPointerMove={(event) => {
        if (down === null) return;
        if (dragging === null && moved(down, event)) dragging = 'body';
        if (dragging === 'body') props.board.drop.set(stepUnder(event));
        if (dragging === 'edge') props.board.drop.set(endStep(event));
      }}
      onPointerUp={(event) => {
        const was = dragging;
        dragging = null;
        props.board.drop.set(null);
        if (down === null) return;
        down = null;
        if (was === 'body') {
          const to = stepUnder(event);
          props.board.move(to === null ? null : moveTo(props.board.chords(), chord().step, to));
          return;
        }
        if (was === 'edge') {
          const to = endStep(event);
          props.board.move(to === null ? null : edgeTo(props.board.shape(), props.board.chords(), props.index, to));
          return;
        }
        if (props.board.selected() === chord().step) props.board.select(null);
        else props.board.open(chord());
      }}
      onPointerCancel={() => {
        dragging = null;
        down = null;
        props.board.drop.set(null);
      }}
      onKeyDown={(event) => {
        const shape = props.board.shape();
        const chords = props.board.chords();
        if (event.key === 'Delete' || event.key === 'Backspace') {
          event.preventDefault();
          session.dispatch({ type: 'remove_chord', step: chord().step });
          return;
        }
        if (event.shiftKey && (event.key === 'ArrowRight' || event.key === 'ArrowLeft')) {
          event.preventDefault();
          const end = chord().end_tick / CHORD_STEP_TICKS + (event.key === 'ArrowRight' ? shape.beatSteps : -shape.beatSteps);
          props.board.move(edgeTo(shape, chords, props.index, end));
          return;
        }
        if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
          event.preventDefault();
          const next = chords[props.index + (event.key === 'ArrowRight' ? 1 : -1)];
          if (next === undefined) return;
          props.board.select(next.step);
          tile?.parentElement?.querySelector<HTMLElement>(`[data-testid="board-chord-${next.step}"]`)?.focus();
          return;
        }
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          if (!event.repeat) props.board.enter(chord());
        }
      }}
    >
      <span class="chord-name">{chord().name}</span>
      <ShapeDots shape={chord().shape} />
      <Show when={!last()}>
        <span class="board-edge" data-testid={`edge-${chord().step}`} aria-hidden="true" />
      </Show>
    </button>
  );
}

function BoardLane(props: { board: Board; heard: readonly OfferChord[] }) {
  const shape = () => props.board.shape();
  const bars = createMemo(() => Array.from({ length: shape().shownBars }, (_, bar) => bar));
  const chords = createMemo(() => placedChords(shape(), props.board.chords()));
  const ghosts = createMemo(() => placedGhosts(shape(), props.heard));
  const marker = () => props.board.drop.at() ?? props.board.selected() ?? props.board.target();
  let lane: HTMLDivElement | null = null;
  return (
    <div
      class="board-lane"
      data-testid="board-lane"
      data-armed={String(props.board.armed() !== null)}
      ref={(element) => {
        lane = element;
      }}
    >
      <For each={bars()}>
        {(bar) => (
          <button
            type="button"
            class="board-bar"
            data-testid={`bar-${bar + 1}`}
            data-grows={String(bar >= shape().bars)}
            aria-label={`Bar ${bar + 1}`}
            style={placedStyle({
              left: percentOf(shape(), bar * shape().barSteps),
              width: percentOf(shape(), shape().barSteps),
            })}
            onClick={(event) => {
              const fraction = event.detail === 0 ? null : fractionAt(lane, event.clientX);
              const step = fraction === null ? bar * shape().barSteps : stepAt(shape(), fraction);
              const armed = props.board.armed();
              if (armed !== null) props.board.place(armed, step);
              else props.board.aim(step);
            }}
          >
            <span class="board-bar-number">{bar + 1}</span>
          </button>
        )}
      </For>
      <span
        class="board-target"
        data-testid="board-target"
        aria-hidden="true"
        style={{ left: `${percentOf(shape(), marker())}%` }}
      />
      <For each={chords()} keyed={(shown) => shown.item.step}>
        {(shown, index) => <BoardChord shown={shown()} index={index()} board={props.board} />}
      </For>
      <For each={ghosts()} keyed={false}>
        {(shown) => (
          <span class="chord ghost" data-hue="ochre" data-testid="ghost-chord" style={placedStyle(shown())}>
            <span class="chord-name">{shown().item.name}</span>
          </span>
        )}
      </For>
    </div>
  );
}

function fromItsFirstBar(offer: OfferView, barSteps: number): OfferView {
  const { writes } = offer;
  if (writes.type !== 'chords') return offer;
  const firstBar = Math.floor((writes.chords[0]?.step ?? 0) / barSteps);
  const shift = firstBar * barSteps;
  const chords = writes.chords.map((chord) => ({ ...chord, step: chord.step - shift }));
  return { ...offer, writes: { ...writes, chords, bars: Math.max(1, writes.bars - firstBar) } };
}

function IdeaChip(props: { offer: OfferView; index: number }) {
  const session = useContext(SessionContext);
  const barSteps = () => (session.mirror.pattern()?.bar_ticks ?? 3_840) / CHORD_STEP_TICKS;
  const pictured = createMemo(() => fromItsFirstBar(props.offer, barSteps()));
  const chip = createMemo(() => ({ ...offerChip(props.offer), name: props.offer.summary }));
  const state = () => session.suggestions.state(chip());
  const taken = () => session.suggestions.wasTaken(chip());
  const words = () => session.mirror.catalog()?.offer_words;
  return (
    <button
      type="button"
      class="cell idea"
      data-chip=""
      data-testid={`offer-${props.index}`}
      data-offer={props.offer.offer}
      data-state={state()}
      data-taken={taken() ? 'true' : 'false'}
      aria-label={props.offer.summary}
      aria-pressed={state() === 'trying' || state() === 'chosen' ? 'mixed' : 'false'}
      aria-describedby="rail-words"
      ref={(element) => {
        session.explanations.explain(element, () => offerWords(props.offer));
      }}
      onClick={(event) => {
        if (event.detail > 2) return;
        session.suggestions.tap(chip());
      }}
    >
      <OfferPicture offer={pictured()} />
      <Show when={words()}>{(shown) => <SpiceMeter spice={props.offer.spice} words={shown()} />}</Show>
    </button>
  );
}

function GuideRowTools(props: { board: Board }) {
  const session = useContext(SessionContext);
  const words = () => session.mirror.catalog()?.chord_words.board;
  const trying = createMemo(() => {
    const action = session.mirror.transport().audition;
    return action?.type === 'take_offer' && action.place.type === 'chords' ? action.offer : null;
  });
  return (
    <Show when={words()}>
      {(said) => (
        <div class="board-tools board-guide" data-testid="board-guide">
          <p class="board-guide-words" data-testid="board-guide-words">
            {said().guide}
          </p>
          <Show
            when={trying()}
            fallback={
              <Show when={props.board.chords().length > 0}>
                <WriteNotes chords={{ type: 'all' }} testid="write-all-notes" label={said().write_all} />
              </Show>
            }
          >
            {(offer) => (
              <WriteNotes chords={{ type: 'offer', offer: offer() }} testid="write-idea-notes" label={said().write} />
            )}
          </Show>
        </div>
      )}
    </Show>
  );
}

export function ChordBoard(props: { step: number | null }) {
  const session = useContext(SessionContext);
  const harmony = createMemo(() => session.mirror.harmony());
  const chords = createMemo<readonly ChordView[]>(() => harmony()?.chords ?? []);
  const heard = createMemo(() => heardChords(session));
  const shape = createMemo<BoardShape | null>(() => {
    const meta = session.mirror.pattern();
    return meta === undefined ? null : boardOf(meta, heard());
  });
  const offers = createMemo(() => session.mirror.offersAt({ type: 'chords' }) ?? []);
  const words = () => session.mirror.catalog()?.chord_words;
  const offerWordsOf = () => session.mirror.catalog()?.offer_words;
  const opened = untrack(() => props.step);
  const [picked, setPicked] = createSignal<number | null>(
    untrack(() => (opened !== null && chords().some((chord) => chord.step === opened) ? opened : null)),
  );
  const [carried, setCarried] = createSignal<Carried | null>(null);
  const selected = createMemo(() => selectedStep(picked(), carried(), chords()));
  const setSelected = (step: number | null): void => {
    setCarried(null);
    setPicked(step);
  };
  const [aimed, setAimed] = createSignal<number | null>(opened);
  const [armed, setArmed] = createSignal<PaletteChord | null>(null);
  const [colours, setColours] = createSignal<number | null>(null);
  const [drop, setDrop] = createSignal<number | null>(null);
  const colourPad = createMemo(() => {
    const index = colours();
    return index === null ? undefined : harmony()?.palette.pads[index];
  });
  const shaped = createMemo(() => chords().find((chord) => chord.step === selected()));
  const sound = new PadSound(session);
  onSettled(() => () => {
    sound.stopNow();
  });
  let boardElement: HTMLDivElement | null = null;
  const focusOn = (selector: string): void => {
    flush();
    boardElement?.querySelector<HTMLElement>(selector)?.focus();
  };
  const backToPalette = (focused: string): void => {
    setSelected(null);
    focusOn(focused);
  };

  const target = (): number => {
    const known = shape();
    if (known === null) return 0;
    return aimed() ?? nextFreeBar(known, chords());
  };
  const board: Board = {
    shape: () => shape() ?? { barSteps: 16, beatSteps: 4, bars: 1, shownBars: 1 },
    chords,
    armed,
    target,
    selected,
    select: (step) => {
      setSelected(step);
      if (step === null) return;
      setAimed(step);
      setArmed(null);
      setColours(null);
    },
    open: (chord) => {
      board.select(chord.step);
      const track = harmony()?.palette.track ?? null;
      if (track !== null && chord.pitches.length > 0) sound.ring(chord.pitches, track);
    },
    move: (action) => {
      if (action === null) return;
      const from = selected();
      session.dispatch(action);
      if (action.type !== 'move_chord' || action.step !== from) return;
      setPicked(from);
      setCarried({ from, to: action.to });
      setAimed(action.to);
    },
    enter: (chord) => {
      board.open(chord);
      focusOn(HEAR_PAD);
    },
    aim: (step) => {
      setSelected(null);
      setAimed(step);
    },
    arm: (chord) => {
      setArmed(chord);
    },
    place: (chord, step) => {
      const at = step ?? selected() ?? target();
      session.suggestions.stop();
      session.dispatch(putAt(chord, at));
      setArmed(null);
      setSelected(null);
      setColours(null);
      const known = shape();
      if (known !== null) setAimed(afterPlacing(known, at));
    },
    drop: { at: drop, set: setDrop },
  };

  return (
    <ShelfFrame
      name="Chords"
      head={
        <>
          <span class="cell board-title">Chords</span>
          <div class="ideas" data-testid="chord-offers">
            <For each={offers()} keyed={(offer) => offer.offer}>
              {(offer, index) => <IdeaChip offer={offer()} index={index()} />}
            </For>
          </div>
          <Show when={offerWordsOf()}>
            {(shown) => <MoreOffers place={{ type: 'chords' }} words={shown()} testid="more-offers" />}
          </Show>
        </>
      }
    >
      <div
        class="chord-board"
        data-testid="chord-board"
        ref={(element) => {
          boardElement = element;
        }}
        onKeyDown={(event) => {
          if (event.key !== 'Escape') return;
          if (colours() !== null || armed() !== null) {
            event.stopPropagation();
            setColours(null);
            setArmed(null);
            return;
          }
          const step = selected();
          if (step === null) return;
          event.stopPropagation();
          if (!session.suggestions.stop()) backToPalette(`[data-testid="board-chord-${step}"]`);
        }}
      >
        <Show when={shape()}>
          <BoardLane board={board} heard={heard()} />
        </Show>
        <Show
          when={shaped()}
          fallback={
            <>
              <GuideRowTools board={board} />
              <div class="palette" data-testid="palette" role="group" aria-label="Chords of the key">
                <For each={harmony()?.palette.pads ?? []} keyed={false}>
                  {(pad, index) => (
                    <PadButton
                      chord={pad().chord}
                      pad={pad()}
                      index={index}
                      board={board}
                      sound={sound}
                      testid={`palette-${index}`}
                      word={words()?.functions[pad().function].word ?? ''}
                      lit={suggesting(offers(), index)}
                      onLongPress={() => {
                        setColours(index);
                      }}
                    />
                  )}
                </For>
              </div>
              <Show when={colourPad()} keyed>
                {(pad) => (
                  <div
                    class="colours"
                    data-testid="colours"
                    role="group"
                    aria-label={`Other kinds of ${pad.chord.name}`}
                  >
                    <For each={pad.colours} keyed={false}>
                      {(colour, index) => (
                        <PadButton
                          chord={colour()}
                          pad={pad}
                          index={index}
                          board={board}
                          sound={sound}
                          testid={`colour-${colour().colour}`}
                          word={colourWord(words(), colour())}
                          lit={null}
                        />
                      )}
                    </For>
                  </div>
                )}
              </Show>
            </>
          }
        >
          {(chord) => (
            <ChordShaper
              chord={chord()}
              shape={board.shape()}
              sound={sound}
              onLeave={() => {
                backToPalette(FIRST_PAD);
              }}
            />
          )}
        </Show>
      </div>
    </ShelfFrame>
  );
}
