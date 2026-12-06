import { createSignal, flush, onSettled, useContext } from 'solid-js';
import { createHeldValue } from './held-value.ts';
import { SessionContext } from './state/session.ts';
import { TurnGesture } from './state/turn-gesture.ts';
import type { Shape } from './state/turning.ts';
import { type Scale, formatValue, parseValue } from './state/values.ts';
import { bindTurning } from './turn-binding.ts';
import { type EntryClosedBy, ValueEntry } from './ValueEntry.tsx';

const CBPM_PER_PX = 25;
const CBPM_PER_BPM = 100;
const ARROW_CBPM = 100;
const FINER_CBPM = 10;
const PAGE_CBPM = 1_000;

interface Span {
  readonly low: number;
  readonly high: number;
}

function bpm(cbpm: number | undefined): string | undefined {
  return cbpm === undefined ? undefined : (cbpm / CBPM_PER_BPM).toFixed(2);
}

function widthOf(span: Span): number {
  return span.high - span.low;
}

function scaleOf(span: Span): Scale {
  return {
    unit: 'none',
    min: span.low / CBPM_PER_BPM,
    max: span.high / CBPM_PER_BPM,
    curve: 'linear',
    steps: widthOf(span) + 1,
    labels: [],
  };
}

function cbpmIn(span: Span, value: number): number {
  return span.low + Math.round(value * widthOf(span));
}

export function Tempo() {
  const session = useContext(SessionContext);
  let root: HTMLDivElement | null = null;
  let text: HTMLSpanElement | null = null;
  const [typing, setTyping] = createSignal(false);

  const span = (): Span => {
    const catalog = session.mirror.catalog();
    const low = catalog?.tempo_min_cbpm ?? 0;
    return { low, high: Math.max(low + 1, catalog?.tempo_max_cbpm ?? low + 1) };
  };
  const width = (): number => widthOf(span());
  const scale = (): Scale => scaleOf(span());
  const shape = (): Shape => ({
    steps: width() + 1,
    detent: null,
    keys: { arrow: ARROW_CBPM / width(), finer: FINER_CBPM / width(), page: PAGE_CBPM / width() },
  });
  const cbpmOf = (value: number): number => cbpmIn(span(), value);
  const valueOf = (cbpm: number): number => Math.min(1, Math.max(0, (cbpm - span().low) / width()));

  const held = createHeldValue({
    session,
    mirror: () => valueOf(session.mirror.meta()?.tempo_cbpm ?? span().low),
    look: span,
    paint: (value, shown) => {
      if (text !== null) text.textContent = formatValue(scaleOf(shown), value);
      root?.setAttribute('aria-valuenow', bpm(cbpmIn(shown, value)) ?? '');
    },
    target: () => session.mirror.song(),
    sameTarget: (a, b) => a === b,
    send: (value, gesture) => {
      session.dispatch({ type: 'set_tempo', cbpm: cbpmOf(value), gesture_id: gesture });
    },
    cancel: (gesture) => {
      session.dispatch({ type: 'cancel_gesture', gesture_id: gesture });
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
    shape,
    dragSpanPx: () => width() / CBPM_PER_PX,
    axis: 'vertical',
    reset: () => null,
    tapped: (_onValue, time) => {
      session.dispatch({ type: 'tap_tempo', at_ms: time });
      return true;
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
    if (root === null) throw new Error('the tempo settled before it was attached');
    return bindTurning(root, gesture, { value: () => null, key });
  });

  return (
    <div
      ref={(element) => {
        root = element;
        session.explanations.explain(
          element,
          () => null,
          () => session.mirror.catalog()?.control_hints.tempo ?? null,
        );
      }}
      class="cell tempo"
      role="slider"
      tabindex={0}
      data-testid="tempo"
      data-hue="ochre"
      data-typing={typing() ? 'true' : 'false'}
      aria-label="Tempo. Drag to change, tap to tap the tempo"
      aria-valuemin={bpm(session.mirror.catalog()?.tempo_min_cbpm)}
      aria-valuemax={bpm(session.mirror.catalog()?.tempo_max_cbpm)}
    >
      <span class="tempo-dot" />
      <span
        class="value tempo-value"
        ref={(element) => {
          text = element;
        }}
      />
      <ValueEntry
        open={typing()}
        label="Type a tempo"
        shown={() => formatValue(scale(), held.shown())}
        read={(typed) => parseValue(scale(), typed)}
        take={(value) => {
          gesture.place(value);
        }}
        close={closeEntry}
      />
      <span class="quiet">BPM</span>
    </div>
  );
}
