import { type Element as SolidElement, For, Show, createMemo, useContext } from 'solid-js';
import type { GuideLevel, StepView } from '../generated/protocol.ts';
import type { Column } from './state/columns.ts';
import { markerPath } from './illustration/ink.ts';
import { SessionContext } from './state/session.ts';
import { type LockMarks, MARK_PLACES, lockMarks } from './state/step-locks.ts';
import { sometimesWords } from './state/step-words.ts';

export interface StepCellProps {
  testid: string;
  column: Column;
  label: string;
  on: boolean;
  level: number;
  step: StepView | undefined;
  track: number;
  row: number;
  first: boolean;
  onKeyDown: (event: KeyboardEvent) => void;
  guide?: GuideLevel | null;
  keyShortcuts?: string | undefined;
  words?: () => string | null;
  children?: SolidElement;
}

const NO_MARKS: LockMarks = { marks: [], more: 0 };

export function LockDots(props: { step: StepView | undefined }) {
  const session = useContext(SessionContext);
  const shown = createMemo(() => {
    const catalog = session.mirror.catalog();
    return catalog === null ? NO_MARKS : lockMarks(catalog, props.step);
  });
  return (
    <>
      <For each={shown().marks} keyed={(mark) => mark.id}>
        {(mark) => (
          <svg
            class="lock-dot"
            data-testid={`lock-mark-${mark().id}`}
            data-hue={mark().hue}
            data-place={mark().place}
            data-marker={mark().marker}
            viewBox="0 0 16 16"
            aria-hidden="true"
          >
            <path d={markerPath(mark().marker)} />
          </svg>
        )}
      </For>
      <Show when={shown().more > 0}>
        <span class="lock-more" data-testid="lock-more" data-place={MARK_PLACES - 1} aria-hidden="true">
          +{shown().more}
        </span>
      </Show>
    </>
  );
}

export function StepCell(props: StepCellProps) {
  const session = useContext(SessionContext);
  const on = createMemo(() => props.on);
  const level = createMemo(() => props.level);
  const selected = createMemo(() =>
    session.selection.includes({ track: props.track, row: props.row, step: props.column.step }),
  );
  const locks = createMemo(() => props.step?.locks.length ?? 0);
  const strikes = createMemo(() => (on() ? (props.step?.strikes ?? 1) : 1));
  const sometimes = createMemo(() => (on() ? sometimesWords(props.step) : null));
  const label = createMemo(() => {
    const words = sometimes();
    return words === null ? props.label : `${props.label}, ${words}`;
  });
  return (
    <button
      type="button"
      class="step"
      tabindex={props.first ? 0 : -1}
      data-cell=""
      data-tone={props.guide === 'root' || props.guide === 'tone' ? 'true' : 'false'}
      data-guide={props.guide ?? 'none'}
      ref={(element) => {
        const { words } = props;
        if (words !== undefined) session.explanations.explain(element, words);
      }}
      data-testid={props.testid}
      data-on={on() ? 'true' : 'false'}
      data-velocity={on() ? Math.round(level() * 100) : 0}
      data-locks={locks()}
      data-selected={selected() && on() ? 'true' : 'false'}
      data-shaded={props.column.group % 2 === 1 ? 'true' : 'false'}
      data-group-start={String(props.column.groupStart)}
      data-bar-start={String(props.column.barStart)}
      data-repeat={String(props.column.repeat)}
      data-sometimes={sometimes() === null ? 'false' : 'true'}
      aria-label={label()}
      aria-keyshortcuts={props.keyShortcuts}
      aria-pressed={on() ? 'true' : 'false'}
      onKeyDown={props.onKeyDown}
      style={{ '--level': level().toFixed(3) }}
    >
      <span class="step-tile">
        <Show when={strikes() > 1}>
          <span
            class="strikes"
            data-testid={`strikes-${props.testid}`}
            data-count={strikes()}
            style={{ '--strikes': String(strikes()) }}
            aria-hidden="true"
          />
        </Show>
        <Show when={locks() > 0}>
          <LockDots step={props.step} />
        </Show>
      </span>
      {props.children}
    </button>
  );
}
