import { createSignal, flush, onSettled } from 'solid-js';
import type { HelpText } from '../generated/protocol.ts';
import { createHeldValue } from './held-value.ts';
import type { Hue } from './illustration/illustration.ts';
import { wordsOf } from './state/explanations.ts';
import type { Session } from './state/session.ts';
import { TurnGesture } from './state/turn-gesture.ts';
import { DRAG_SPAN_PX } from './state/turning.ts';
import { type Scale, formatValue, parseValue, realValue, shapeOf } from './state/values.ts';
import { bindTurning } from './turn-binding.ts';
import { type EntryClosedBy, ValueEntry } from './ValueEntry.tsx';

const WHOLE_PERCENTS = 101;

export interface FaderProps<Target> {
  session: Session;
  label: string;
  testid: string;
  hue: Hue;
  percent: number;
  whole?: boolean | undefined;
  reset?: number | undefined;
  help?: HelpText | undefined;
  target: Target;
  sameTarget: (a: Target, b: Target) => boolean;
  onChange: (percent: number, gesture: number, target: Target) => void;
  onCancel: (gesture: number, before: number) => void;
}

interface FaderLook {
  readonly scale: Scale;
  readonly whole: boolean;
}

function percentIn(look: FaderLook, value: number): number {
  const real = realValue(look.scale, value);
  return look.whole ? Math.round(real) : real;
}

export function Fader<Target>(props: FaderProps<Target>) {
  let root: HTMLDivElement | null = null;
  let fill: HTMLSpanElement | null = null;
  let text: HTMLSpanElement | null = null;
  const [typing, setTyping] = createSignal(false);

  const scale = (): Scale => ({
    unit: 'percent',
    min: 0,
    max: 100,
    curve: 'linear',
    steps: props.whole === true ? WHOLE_PERCENTS : null,
    labels: [],
  });

  const look = (): FaderLook => ({ scale: scale(), whole: props.whole === true });
  const percentOf = (value: number): number => percentIn(look(), value);

  const held = createHeldValue({
    session: props.session,
    mirror: () => props.percent / 100,
    look,
    paint: (value, shown) => {
      const words = formatValue(shown.scale, value);
      fill?.style.setProperty('transform', `scaleX(${value})`);
      if (text !== null) text.textContent = words;
      root?.setAttribute('aria-valuenow', String(Number(percentIn(shown, value).toFixed(4))));
      root?.setAttribute('aria-valuetext', words);
    },
    target: () => props.target,
    sameTarget: (a, b) => props.sameTarget(a, b),
    send: (value, gesture, target) => {
      props.onChange(percentOf(value), gesture, target);
    },
    cancel: (gesture, before) => {
      props.onCancel(gesture, percentOf(before));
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
    turned: held,
    shape: () => shapeOf(scale()),
    dragSpanPx: () => DRAG_SPAN_PX,
    axis: 'both',
    reset: () => (props.reset === undefined ? null : props.reset / 100),
    tapped: (onValue) => {
      if (onValue) openEntry();
      return onValue;
    },
    fineChanged: (fine) => {
      root?.setAttribute('data-fine', String(fine));
    },
  });

  const key = (event: KeyboardEvent): boolean => {
    if (gesture.gripped() || event.key !== 'Enter') return false;
    openEntry();
    return true;
  };

  onSettled(() => {
    if (root === null) throw new Error('the fader settled before it was attached');
    return bindTurning(root, gesture, { value: () => text, key });
  });

  return (
    <div
      ref={(element) => {
        root = element;
        props.session.explanations.explain(
          element,
          () => wordsOf(props.help),
          () => props.session.mirror.catalog()?.control_hints.turn ?? null,
        );
      }}
      class="fader"
      role="slider"
      tabindex={0}
      data-testid={props.testid}
      data-hue={props.hue}
      data-typing={typing() ? 'true' : 'false'}
      aria-label={props.label}
      aria-valuemin="0"
      aria-valuemax="100"
    >
      <span class="fader-label">{props.label}</span>
      <span class="fader-rail">
        <span
          class="fader-fill"
          ref={(element) => {
            fill = element;
          }}
        />
      </span>
      <span
        class="fader-value"
        ref={(element) => {
          text = element;
        }}
      />
      <ValueEntry
        open={typing()}
        label={`Type a value for ${props.label}`}
        shown={() => formatValue(scale(), held.shown())}
        read={(typed) => parseValue(scale(), typed)}
        take={(value) => {
          gesture.place(value);
        }}
        close={closeEntry}
      />
    </div>
  );
}
