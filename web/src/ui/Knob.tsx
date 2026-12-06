import { Show, createSignal, flush, onSettled, untrack } from 'solid-js';
import type { ParamView } from '../generated/protocol.ts';
import { createHeldValue } from './held-value.ts';
import { type Hue } from './illustration/illustration.ts';
import { markerPath } from './illustration/ink.ts';
import { wordsOf } from './state/explanations.ts';
import type { LiveParams } from './state/live-params.ts';
import type { MarkTurner, MarkTurners } from './state/mark-turners.ts';
import type { Session } from './state/session.ts';
import { TurnGesture } from './state/turn-gesture.ts';
import { DRAG_SPAN_PX } from './state/turning.ts';
import { formatValue, parseValue, shapeOf } from './state/values.ts';
import { bindTurning } from './turn-binding.ts';
import { type EntryClosedBy, ValueEntry } from './ValueEntry.tsx';

const ARC = 'M12.2 51.8A28 28 0 1 1 51.8 51.8';
const TICKS = 'M9.4 54.6A32 32 0 1 1 54.6 54.6';
const SWEEP_DEGREES = 270;
const LESS = 'M3 61h6';
const MORE = 'M55 61h6M58 58v6';
const BADGE_PAD = 8;
const BADGE_LETTER = 6.4;

export interface KnobProps<Place> {
  session: Session;
  param: ParamView;
  value: number;
  marker: number;
  hue: Hue;
  locked: boolean;
  step?: string | null | undefined;
  live: LiveParams;
  place: Place;
  samePlace: (a: Place, b: Place) => boolean;
  onChange: (value: number, gesture: number, place: Place) => void;
  onTap: (place: Place) => boolean;
  origin?: number | null | undefined;
  turners?: MarkTurners<MarkTurner> | undefined;
}

interface KnobLook {
  readonly param: ParamView;
  readonly origin: number | null;
}

function badgeWidth(words: string): number {
  return BADGE_PAD + words.length * BADGE_LETTER;
}

export function Knob<Place>(props: KnobProps<Place>) {
  let root: HTMLDivElement | null = null;
  let arc: SVGPathElement | null = null;
  let needle: SVGLineElement | null = null;
  let text: HTMLSpanElement | null = null;
  const [typing, setTyping] = createSignal(false);

  const paintArc = (value: number, origin: number | null): void => {
    if (arc === null) return;
    if (origin === null) {
      arc.style.setProperty('stroke-dashoffset', String(100 * (1 - value)));
      return;
    }
    const length = Math.abs(value - origin) * 100;
    arc.style.setProperty('stroke-dasharray', `${length} 200`);
    arc.style.setProperty('stroke-dashoffset', String(-Math.min(origin, value) * 100));
    arc.style.setProperty('visibility', length < 0.05 ? 'hidden' : 'visible');
  };

  const paint = (value: number, look: KnobLook): void => {
    const words = formatValue(look.param, value);
    paintArc(value, look.origin);
    needle?.style.setProperty('transform', `rotate(${(value - 0.5) * SWEEP_DEGREES}deg)`);
    if (text !== null) text.textContent = words;
    root?.setAttribute('data-value', value.toFixed(4));
    root?.setAttribute('aria-valuenow', String(value));
    root?.setAttribute('aria-valuetext', words);
  };

  const held = createHeldValue({
    session: props.session,
    mirror: () => props.value,
    look: (): KnobLook => ({ param: props.param, origin: props.origin ?? null }),
    paint,
    target: () => props.place,
    sameTarget: (a, b) => props.samePlace(a, b),
    send: (value, gesture, place) => {
      props.onChange(value, gesture, place);
    },
    cancel: (gesture) => {
      props.session.dispatch({ type: 'cancel_gesture', gesture_id: gesture });
    },
    released: () => {
      props.live.release(props.param.param);
    },
  });

  const openEntry = (): void => {
    setTyping(true);
    flush();
  };

  const closeEntry = (by: EntryClosedBy): void => {
    setTyping(false);
    if (by === 'focus') return;
    flush();
    root?.focus({ preventScroll: true });
  };

  const gesture = new TurnGesture({
    turned: {
      begin: () => {
        held.begin();
      },
      set: (value) => {
        if (held.set(value)) props.live.hold(props.param.param, value);
      },
      end: () => {
        held.end();
      },
      cancel: () => {
        props.live.hold(props.param.param, held.before());
        held.cancel();
      },
      shown: () => held.shown(),
    },
    shape: () => shapeOf(props.param),
    dragSpanPx: () => DRAG_SPAN_PX,
    axis: 'vertical',
    reset: () => props.param.default,
    tapped: (onValue) => {
      if (props.onTap(held.begunOn() ?? props.place)) return true;
      if (onValue) openEntry();
      return onValue;
    },
    fineChanged: (fine) => {
      root?.setAttribute('data-fine', String(fine));
    },
  });

  const key = (event: KeyboardEvent): boolean => {
    if (gesture.gripped()) return false;
    if (event.key === 'Enter') {
      openEntry();
      return true;
    }
    if (event.key !== 'Delete') return false;
    if (!props.onTap(props.place)) gesture.place(props.param.default);
    return true;
  };

  const inPicture = untrack(() => ({ turners: props.turners, param: props.param.param }));
  onSettled(() => {
    if (root === null) throw new Error('the knob settled before it was attached');
    const unbind = bindTurning(root, gesture, { value: () => text, key });
    const leavePicture = inPicture.turners?.turn(inPicture.param, { gesture, key, shown: () => held.shown() });
    return () => {
      leavePicture?.();
      unbind();
    };
  });

  return (
    <div
      ref={(element) => {
        root = element;
        props.session.explanations.explain(
          element,
          () => wordsOf(props.param.help),
          () => props.session.mirror.catalog()?.control_hints.turn ?? null,
        );
      }}
      class="knob"
      role="slider"
      tabindex={0}
      data-testid={`knob-${props.param.param}`}
      data-hue={props.hue}
      data-locked={props.locked ? 'true' : 'false'}
      data-step={props.step ?? undefined}
      data-typing={typing() ? 'true' : 'false'}
      aria-label={props.param.name}
      aria-description={(props.step ?? null) === null ? undefined : `Locks step ${props.step}`}
      aria-valuemin="0"
      aria-valuemax="1"
    >
      <span class="knob-label">
        <svg class="marker" viewBox="0 0 16 16" aria-hidden="true">
          <path d={markerPath(props.marker)} />
        </svg>
        {props.param.name}
      </span>
      <svg class="knob-dial" viewBox="-2 -2 68 68" aria-hidden="true">
        <path class="knob-ticks" d={TICKS} pathLength="100" />
        <path class="knob-rail" d={ARC} />
        <path
          class="knob-arc"
          d={ARC}
          pathLength="100"
          ref={(element) => {
            arc = element;
          }}
        />
        <circle class="knob-cap" cx="32" cy="32" r="20" />
        <Show when={props.step}>
          {(step) => (
            <g class="knob-step">
              <rect
                x={32 - badgeWidth(step()) / 2}
                y="24.5"
                width={badgeWidth(step())}
                height="15"
                rx="3.5"
              />
              <text x="32" y="36" text-anchor="middle" data-testid="lock-step">
                {step()}
              </text>
            </g>
          )}
        </Show>
        <Show when={props.origin ?? null} keyed>
          {(origin) => (
            <>
              <line
                class="knob-origin"
                x1="32"
                y1="-1.5"
                x2="32"
                y2="7.5"
                style={{ transform: `rotate(${(origin - 0.5) * SWEEP_DEGREES}deg)` }}
              />
              <path class="knob-way" d={LESS} />
              <path class="knob-way" d={MORE} />
            </>
          )}
        </Show>
        <line
          class="knob-needle"
          x1="32"
          y1="15"
          x2="32"
          y2="25"
          ref={(element) => {
            needle = element;
          }}
        />
      </svg>
      <span
        class="knob-value"
        ref={(element) => {
          text = element;
        }}
      />
      <ValueEntry
        open={typing()}
        label={`Type a value for ${props.param.name}`}
        shown={() => formatValue(props.param, held.shown())}
        read={(typed) => parseValue(props.param, typed)}
        take={(value) => {
          gesture.place(value);
        }}
        close={closeEntry}
      />
    </div>
  );
}
