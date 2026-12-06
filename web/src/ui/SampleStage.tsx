import { For, Show, createEffect, createMemo, createSignal, onCleanup, untrack, useContext } from 'solid-js';

import type { InstrumentView, SampleView, SamplerWords } from '../generated/protocol.ts';
import { SampleHead } from './SampleHead.tsx';
import { Picture } from './Picture.tsx';
import type { ModuleParams } from './illustration/illustration.ts';
import { SampleWave, emptyWave } from './illustration/sample-wave.ts';
import { hueAt } from './illustration/illustration.ts';
import {
  PeakLevels,
  type Region,
  type Trim,
  type Window,
  around,
  trimNear,
  between,
  frameAt,
  markerNear,
  scrolled,
  sliceAt,
  whole,
  zoomed,
} from './sample-view.ts';
import { SessionContext } from './state/session.ts';

const TAP_SLOP_PX = 4;
const WHEEL_ZOOM = 0.0015;
const KEY_ZOOM = 1.5;
const FINE = 0.1;
const COARSE = 16;
const PREVIEW_VELOCITY = 100;
const LABEL_ROOM_PX = 20;
const HANDLE_BAND = 0.6;

type Held = { readonly kind: 'marker'; readonly marker: number } | { readonly kind: 'trim'; readonly end: Trim } | { readonly kind: 'none' };

interface Drag {
  readonly pointer: number;
  readonly held: Held;
  readonly x: number;
  readonly gesture: number;
  moved: boolean;
}

export interface SampleStageProps {
  instrument: InstrumentView;
  sample: SampleView;
  source: ModuleParams;
  track: number;
  row: number;
  label: string;
  help: string;
  words: SamplerWords;
}

export function SampleStage(props: SampleStageProps) {
  const session = useContext(SessionContext);
  const wave = new SampleWave();
  const state = emptyWave();
  const [view, setView] = createSignal<Window>(state.window);
  const look = (window: Window): void => {
    state.window = window;
    setView(window);
  };
  state.source = untrack(() => props.source);
  state.instrument = untrack(() => props.instrument.instrument);
  const [chosen, setChosen] = createSignal<number | null>(null);
  const used = () => props.instrument.sample;
  const melodicTrack = (): number | undefined => {
    const track = session.focusedTrack();
    return track?.kind.type === 'melodic' ? track.track : undefined;
  };
  const frames = () => props.sample.frames;
  const levels = createMemo(() => new PeakLevels(props.sample.peaks, props.sample.frames));
  createEffect(
    () => ({ levels: levels(), frames: frames() }),
    (now) => {
      if (state.levels?.frames !== now.frames) look(whole(now.frames));
      state.levels = now.levels;
    },
  );
  createEffect(
    () => used(),
    (now) => {
      state.slices = now?.slices ?? [];
      state.sliced = now?.mode.type === 'sliced';
      state.parts = now?.parts ?? [];
      if (state.chosen !== null && state.chosen >= state.slices.length) state.chosen = null;
    },
  );
  const lit = createMemo(() =>
    (used()?.parts ?? [])
      .filter((part) => session.isSounding({ track: props.track, row: props.row, pitch: part.pitch }))
      .map((part) => part.slice),
  );
  createEffect(lit, (sounding) => {
    state.lit = sounding;
  });

  const [wide, setWide] = createSignal(0);
  const measuring = new ResizeObserver(([entry]) => {
    setWide(entry?.contentRect.width ?? 0);
  });
  onCleanup(() => {
    measuring.disconnect();
  });
  const labelled = createMemo(() => {
    const shown = view();
    const pixelsPerFrame = wide() / shown.frames;
    return (used()?.parts ?? []).filter(
      (part) =>
        part.first >= shown.first &&
        part.first < shown.first + shown.frames &&
        (Math.min(part.end, shown.first + shown.frames) - part.first) * pixelsPerFrame >= LABEL_ROOM_PX,
    );
  });

  createEffect(
    () => ({ now: used(), arrivals: session.arrivals() }),
    ({ now }) => {
      if (now === null || !session.takeArrival()) return;
      const first = now.parts[0];
      if (first === undefined) session.greet(props.words.arrived_whole, null);
      else session.greet(props.words.arrived_sliced.replace('{count}', String(now.parts.length)), first.slice);
    },
  );

  let surface: HTMLDivElement | null = null;
  let drag: Drag | null = null;
  let pendingMove: { marker: number; frame: number; gesture: number; snap: boolean } | null = null;

  const designX = (clientX: number): number => clientX - (surface?.getBoundingClientRect().left ?? 0);
  const across = (): number => Math.max(1, surface?.getBoundingClientRect().width ?? 1);
  const instrument = (): number => props.instrument.instrument;
  const frameUnder = (clientX: number): number =>
    Math.min(Math.max(0, frameAt(state.window, designX(clientX), across())), frames() - 1);

  const sendMove = (): void => {
    const move = pendingMove;
    pendingMove = null;
    if (move === null) return;
    session.dispatch({
      type: 'move_slice',
      instrument: instrument(),
      slice: move.marker,
      frame: move.frame,
      snap: move.snap,
      gesture_id: move.gesture,
    });
  };
  const moveMarker = (marker: number, frame: number, gesture: number, snap: boolean): void => {
    const already = pendingMove !== null;
    pendingMove = { marker, frame: between(state.slices, marker, frame, frames()), gesture, snap };
    if (!already) requestAnimationFrame(sendMove);
  };
  const pitchAt = (frame: number): number | null => {
    const now = used();
    if (now === null) return null;
    if (now.mode.type === 'pitched') return now.mode.root;
    return now.parts[sliceAt(state.slices, frame)]?.pitch ?? null;
  };
  const hear = (frame: number): void => {
    const pitch = pitchAt(frame);
    if (pitch === null) return;
    const note = { track: props.track, row: props.row, pitch, velocity: PREVIEW_VELOCITY };
    session.press('sample-picture', note);
    setTimeout(() => {
      session.release('sample-picture');
    }, 400);
  };
  const choose = (marker: number | null): void => {
    state.chosen = marker;
    setChosen(marker);
  };
  const trimRegion = (): Region => {
    const now = used();
    const chosenPart = now?.mode.type === 'sliced' ? now.parts[chosen() ?? -1] : undefined;
    return chosenPart === undefined
      ? { from: 0, to: frames() }
      : { from: chosenPart.first, to: chosenPart.end };
  };
  const trimShown = (): boolean => used()?.mode.type !== 'sliced' || chosen() !== null;
  const trimShare = (end: Trim): number => state.trim?.[end] ?? props.source.values[end === 'start' ? 0 : 1] ?? 0;
  let pendingTrim: { end: Trim; value: number; gesture: number } | null = null;
  const flushTrim = (): void => {
    const trim = pendingTrim;
    pendingTrim = null;
    if (trim === null) return;
    session.dispatch({
      type: 'set_param',
      address: { type: 'instrument_source', instrument: instrument(), param: trim.end === 'start' ? 0 : 1 },
      value: trim.value,
      gesture_id: trim.gesture,
    });
  };
  const sendTrim = (end: Trim, share: number, gesture: number): void => {
    const value = Math.min(1, Math.max(0, share));
    state.trim = { start: trimShare('start'), end: trimShare('end'), [end]: value };
    const already = pendingTrim !== null;
    pendingTrim = { end, value, gesture };
    if (!already) requestAnimationFrame(flushTrim);
  };
  const zoomedIn = createMemo(() => {
    const shown = view();
    return shown.frames < frames();
  });

  const onKey = (event: KeyboardEvent): void => {
    const marker = state.chosen;
    const column = state.window.frames / across();
    const step = event.shiftKey ? column * FINE : event.key.startsWith('Page') ? column * COARSE : column;
    const centre = state.window.first + state.window.frames / 2;
    switch (event.key) {
      case ']':
        choose(Math.min((marker ?? -1) + 1, state.slices.length - 1));
        break;
      case '[':
        choose(Math.max((marker ?? state.slices.length) - 1, 0));
        break;
      case 'ArrowLeft':
      case 'ArrowRight':
      case 'PageDown':
      case 'PageUp': {
        if (marker === null) return;
        const sign = event.key === 'ArrowLeft' || event.key === 'PageDown' ? -1 : 1;
        const from = state.slices[marker] ?? 0;
        const frame = between(state.slices, marker, Math.round(from + sign * Math.max(1, step)), frames());
        session.dispatch({ type: 'move_slice', instrument: instrument(), slice: marker, frame, snap: false });
        break;
      }
      case 'Delete':
      case 'Backspace':
        if (marker === null) return;
        session.dispatch({ type: 'remove_slice', instrument: instrument(), slice: marker });
        choose(null);
        break;
      case 'Insert':
      case 'a':
        session.dispatch({ type: 'add_slice', instrument: instrument(), frame: Math.round(centre), snap: true });
        break;
      case '+':
      case '=':
        look(zoomed(state.window, frames(), centre, KEY_ZOOM));
        break;
      case '-':
        look(zoomed(state.window, frames(), centre, 1 / KEY_ZOOM));
        break;
      case 'Enter':
      case ' ':
        hear(marker === null ? centre : (state.slices[marker] ?? centre));
        break;
      default:
        return;
    }
    event.preventDefault();
  };

  return (
    <div class="sample-desk" data-testid="sample-desk">
      <Show when={used()}>
        {(shown) => <SampleHead instrument={instrument()} used={shown()} words={props.words} />}
      </Show>
      <div class="sample-window">
    <div
      class="sample-stage"
      data-testid="sample-stage"
      data-slices={(used()?.slices ?? []).join(' ')}
      data-lit={lit().join(' ')}
      data-chosen={chosen() ?? ''}
      tabindex={0}
      role="group"
      aria-label={props.label}
      aria-describedby="rail-words"
      ref={(element) => {
        surface = element;
        measuring.observe(element);
        session.explanations.explain(element, () => props.help);
      }}
      onKeyDown={onKey}
      onWheel={(event) => {
        event.preventDefault();
        if (event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)) {
          const by = ((event.shiftKey ? event.deltaY : event.deltaX) / across()) * state.window.frames;
          look(scrolled(state.window, frames(), by));
          return;
        }
        const anchor = frameUnder(event.clientX);
        look(zoomed(state.window, frames(), anchor, Math.exp(-event.deltaY * WHEEL_ZOOM)));
      }}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        const x = designX(event.clientX);
        const box = event.currentTarget.getBoundingClientRect();
        const low = event.clientY - box.top > box.height * HANDLE_BAND;
        const region = trimRegion();
        const end = low && trimShown() ? trimNear(region, trimShare('start'), trimShare('end'), state.window, x, across()) : null;
        const marker = end === null ? markerNear(state.slices, state.window, x, across()) : null;
        const held: Held =
          end !== null ? { kind: 'trim', end } : marker !== null ? { kind: 'marker', marker } : { kind: 'none' };
        drag = { pointer: event.pointerId, held, x: event.clientX, gesture: session.gestureId(), moved: false };
        if (marker !== null) choose(marker);
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={(event) => {
        const held = drag;
        if (held === null || held.pointer !== event.pointerId) return;
        if (Math.abs(event.clientX - held.x) >= TAP_SLOP_PX || event.pointerType === 'mouse') held.moved = true;
        if (!held.moved) return;
        if (held.held.kind === 'marker') {
          moveMarker(held.held.marker, frameUnder(event.clientX), held.gesture, !event.shiftKey);
        } else if (held.held.kind === 'trim') {
          const region = trimRegion();
          sendTrim(held.held.end, (frameUnder(event.clientX) - region.from) / Math.max(1, region.to - region.from), held.gesture);
        }
      }}
      onPointerUp={(event) => {
        const held = drag;
        drag = null;
        state.trim = null;
        if (held === null || held.pointer !== event.pointerId) return;
        const travelled = Math.abs(event.clientX - held.x);
        if (held.held.kind !== 'none' || travelled >= TAP_SLOP_PX) return;
        const frame = frameUnder(event.clientX);
        if (used()?.mode.type === 'sliced') choose(sliceAt(state.slices, frame));
        hear(frame);
      }}
      onPointerCancel={() => {
        drag = null;
        state.trim = null;
      }}
      onDblClick={(event) => {
        const x = designX(event.clientX);
        if (markerNear(state.slices, state.window, x, across()) !== null) return;
        session.dispatch({
          type: 'add_slice',
          instrument: instrument(),
          frame: frameUnder(event.clientX),
          snap: !event.shiftKey,
        });
      }}
    >
      <Picture loop={session.loop} illustration={wave} params={state} label={props.label} testid="sample-wave" />
      <div class="slice-numbers" aria-hidden="true">
        <For each={labelled()}>
          {(part) => (
            <span
              class="slice-number"
              data-testid={`slice-number-${part.slice}`}
              data-hue={hueAt(part.slice)}
              style={{ left: `${(100 * (part.first - view().first)) / view().frames}%` }}
            >
              {part.number}
            </span>
          )}
        </For>
      </div>
    </div>
      </div>
      <Show when={used()?.mode.type === 'sliced' ? used() : undefined}>
        {(sliced) => (
          <div class="panel-row sample-foot" data-testid="sample-foot">
            <span class="cell cell-grow quiet" data-testid="slice-count">
              {chosen() === null
                ? props.words.slice_count.replace('{count}', String(sliced().parts.length))
                : props.words.slice_name.replace('{number}', String((chosen() ?? 0) + 1))}
            </span>
            <Show when={chosen() !== null ? sliced().parts[chosen() ?? 0] : undefined}>
              {(part) => (
                <button
                  type="button"
                  class="cell toggle"
                  data-testid="slice-reverse"
                  data-hue={hueAt(part().slice)}
                  data-on={part().reversed ? 'true' : 'false'}
                  aria-pressed={part().reversed ? 'true' : 'false'}
                  ref={(element) => {
                    session.explanations.explain(element, () => props.words.reverse_help);
                  }}
                  onClick={() => {
                    session.dispatch({
                      type: 'reverse_slice',
                      instrument: instrument(),
                      slice: part().slice,
                      reversed: !part().reversed,
                    });
                  }}
                >
                  <span class="lamp" data-lit={part().reversed ? 'true' : 'false'} />
                  {props.words.reverse}
                </button>
              )}
            </Show>
            <button
              type="button"
              class="cell"
              data-testid="sample-zoom"
              data-on={zoomedIn() ? 'true' : 'false'}
              disabled={!zoomedIn() && chosen() === null}
              ref={(element) => {
                session.explanations.explain(element, () => props.words.zoom_help);
              }}
              onClick={() => {
                const part = sliced().parts[chosen() ?? -1];
                if (zoomedIn() || part === undefined) look(whole(frames()));
                else look(around(part.first, part.end, frames()));
              }}
            >
              {zoomedIn() ? props.words.zoom_whole : props.words.zoom_slice}
            </button>
            <Show when={melodicTrack()}>
              {(track) => (
                <button
                  type="button"
                  class="cell"
                  data-testid="sample-to-pattern"
                  ref={(element) => {
                    session.explanations.explain(element, () => props.words.to_pattern_note);
                  }}
                  onClick={() => {
                    session.dispatch({ type: 'slice_to_pattern', track: track() });
                  }}
                >
                  {props.words.to_pattern}
                </button>
              )}
            </Show>
          </div>
        )}
      </Show>
    </div>
  );
}
