import { For, Show, createMemo, useContext } from 'solid-js';
import type { PitchWindowWords } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { capture } from './pointer.ts';
import {
  type HiddenNotes,
  type PitchWindow,
  type Way,
  canGo,
  clampTop,
  hiddenNotes,
  topAround,
  towards,
} from './state/pitch-window.ts';
import { SessionContext } from './state/session.ts';

export interface PitchWindowStripProps {
  shown: PitchWindow;
  noteRows: readonly number[];
  topName: string;
  bottomName: string;
  onShow: (top: number) => void;
}

const RANGE_KEYS: ReadonlyMap<string, (shown: PitchWindow) => number> = new Map([
  ['ArrowUp', (shown: PitchWindow) => shown.top - 1],
  ['ArrowDown', (shown: PitchWindow) => shown.top + 1],
  ['PageUp', (shown: PitchWindow) => shown.top - Math.max(1, shown.room - 1)],
  ['PageDown', (shown: PitchWindow) => shown.top + Math.max(1, shown.room - 1)],
  ['Home', () => 0],
  ['End', (shown: PitchWindow) => shown.rows],
]);

function counted(words: string, count: number): string {
  return words.replace('{count}', String(count));
}

function JumpButton(props: {
  way: Way;
  shown: PitchWindow;
  hidden: HiddenNotes;
  words: PitchWindowWords | undefined;
  onShow: (top: number) => void;
}) {
  const session = useContext(SessionContext);
  const notes = () => (props.way === 'higher' ? props.hidden.above : props.hidden.below);
  const about = (): string | null => {
    const words = props.words;
    if (words === undefined) return null;
    if (notes() > 0) return counted(props.way === 'higher' ? words.notes_above : words.notes_below, notes());
    return props.way === 'higher' ? words.higher_about : words.lower_about;
  };
  return (
    <button
      type="button"
      class="pitch-jump"
      data-testid={`pitch-${props.way}`}
      data-notes={notes()}
      aria-label={props.way === 'higher' ? props.words?.higher : props.words?.lower}
      disabled={!canGo(props.way, props.shown)}
      ref={(element) => {
        session.explanations.explain(element, about);
      }}
      onClick={() => {
        props.onShow(towards(props.way, props.shown, props.hidden));
      }}
    >
      <Icon name={props.way === 'higher' ? 'up' : 'down'} />
      <Show when={notes() > 0}>
        <span class="pitch-jump-count">{notes()}</span>
      </Show>
    </button>
  );
}

export function PitchWindowStrip(props: PitchWindowStripProps) {
  const session = useContext(SessionContext);
  const words = () => session.mirror.catalog()?.screen_words.pitch_window;
  const hidden = createMemo(() => hiddenNotes(props.noteRows, props.shown));
  const marks = createMemo(() => [...new Set(props.noteRows)]);
  const share = (row: number): string => `${((row / props.shown.rows) * 100).toFixed(2)}%`;
  const dragging = new Set<number>();

  const follow = (event: PointerEvent & { currentTarget: HTMLElement }): void => {
    const box = event.currentTarget.getBoundingClientRect();
    props.onShow(topAround((event.clientY - box.top) / Math.max(1, box.height), props.shown));
  };
  const release = (event: PointerEvent): void => {
    dragging.delete(event.pointerId);
  };

  return (
    <div class="pitch-window" data-testid="pitch-window">
      <JumpButton way="higher" shown={props.shown} hidden={hidden()} words={words()} onShow={props.onShow} />
      <div
        class="pitch-range"
        role="slider"
        tabindex={0}
        data-testid="pitch-range"
        aria-orientation="vertical"
        aria-label={words()?.range}
        aria-valuemin={0}
        aria-valuemax={props.shown.rows - props.shown.room}
        aria-valuenow={props.shown.top}
        aria-valuetext={(words()?.shown ?? '').replace('{top}', props.topName).replace('{bottom}', props.bottomName)}
        ref={(element) => {
          session.explanations.explain(element, () => words()?.range_about ?? null);
        }}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.preventDefault();
          event.currentTarget.focus();
          capture(event.currentTarget, event.pointerId);
          dragging.add(event.pointerId);
          follow(event);
        }}
        onPointerMove={(event) => {
          if (dragging.has(event.pointerId)) follow(event);
        }}
        onPointerUp={release}
        onPointerCancel={release}
        onLostPointerCapture={release}
        onKeyDown={(event) => {
          const next = RANGE_KEYS.get(event.key);
          if (next === undefined) return;
          event.preventDefault();
          props.onShow(clampTop(next(props.shown), props.shown));
        }}
      >
        <For each={marks()}>
          {(row) => <span class="pitch-mark" style={{ top: share(row + 0.5) }} />}
        </For>
        <span
          class="pitch-thumb"
          style={{ top: share(props.shown.top), height: share(props.shown.room) }}
        />
      </div>
      <JumpButton way="lower" shown={props.shown} hidden={hidden()} words={words()} onShow={props.onShow} />
    </div>
  );
}
