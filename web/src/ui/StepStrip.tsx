import {
  For,
  Show,
  createEffect,
  createMemo,
  createSignal,
  flush,
  onSettled,
  untrack,
  useContext,
} from 'solid-js';
import type { StepView, TrackGrid } from '../generated/protocol.ts';
import { Icon } from './icons.tsx';
import { type Hue, hueAt } from './illustration/illustration.ts';
import { Glyph, LockGlyph, StepChips, useLockWords } from './StepChips.tsx';
import { focusIsLost } from './pointer.ts';
import { ScrollRow } from './ScrollRow.tsx';
import { StepDrawer } from './StepDrawer.tsx';
import { wordsOf } from './state/explanations.ts';
import { type SelectedStep, type StepSpan, isRange, sameSpan } from './state/selection.ts';
import { type Session, SessionContext } from './state/session.ts';
import { spanName, stepPlace } from './state/step-words.ts';
import { type Chip, chipId } from './state/strip.ts';

export interface StepFocus {
  readonly span: () => StepSpan | null;
  readonly anchor: () => SelectedStep | null;
  readonly view: () => StepView | undefined;
  readonly melodic: () => boolean;
  readonly row: () => number;
  readonly rowName: () => string;
  readonly hue: () => Hue;
}

export function stepFocus(session: Session): StepFocus {
  const track = createMemo(() => session.focusedTrack());
  const melodic = createMemo(() => track()?.kind.type === 'melodic');
  const span = createMemo(
    () => {
      const selected = session.selection.span();
      if (selected === null || !session.selection.stays()) return null;
      return selected.track === track()?.track ? selected : null;
    },
    { equals: sameSpan },
  );
  const anchor = createMemo(() => (span() === null ? null : session.selection.current()));
  const view = createMemo(() => {
    const at = anchor();
    return at === null ? undefined : session.mirror.step(at.track, at.row, at.step);
  });
  const row = createMemo(() => anchor()?.row ?? (melodic() ? 0 : session.row()));
  const rowName = createMemo(() => {
    const kind = track()?.kind;
    return (kind?.type === 'kit' ? kind.rows[row()]?.name : track()?.name) ?? '';
  });
  const hue = createMemo(() => hueAt(melodic() ? (track()?.track ?? 0) : row()));
  return { span, anchor, view, melodic, row, rowName, hue };
}

const ROWS_AT_ONCE = 1;
const ROWS_PER_FRAME = 2;

function activeChips(strip: HTMLElement): HTMLElement[] {
  return [...strip.querySelectorAll<HTMLElement>('.strip-chips[data-active="true"] [data-step-chip]')];
}

function chipNamed(chips: readonly HTMLElement[], id: string | null): HTMLElement | undefined {
  return chips.find((chip) => chip.getAttribute('data-step-chip') === id);
}

function sameSteps(a: readonly number[], b: readonly number[]): boolean {
  return a.length === b.length && a.every((step, index) => step === b[index]);
}

function StripRow(props: {
  track: number;
  row: number;
  step: number;
  grid: TrackGrid;
  melodic: boolean;
  onPick: (step: number, chip: Chip | null) => void;
}) {
  const session = useContext(SessionContext);
  const view = createMemo(() => session.mirror.step(props.track, props.row, props.step));
  const place = createMemo(() => stepPlace(props.grid, props.step));
  const at = (): SelectedStep => ({ track: props.track, row: props.row, step: props.step });
  const chosen = createMemo(() => session.selection.stays() && session.selection.includes(at()));
  const active = createMemo(() => chosen() && session.selection.current()?.step === props.step);
  return (
    <div
      class="strip-row"
      data-testid={`strip-row-${props.step}`}
      data-on={chosen() ? 'true' : 'false'}
    >
      <button
        type="button"
        class="strip-head strip-pick"
        data-testid={`strip-pick-${props.step}`}
        data-step={props.step}
        aria-pressed={chosen() ? 'true' : 'false'}
        aria-label={`Step ${props.step + 1}`}
        onClick={() => {
          props.onPick(props.step, null);
        }}
      >
        <Show when={place().bar}>{(bar) => <span class="quiet">Bar {bar()}</span>}</Show>
        <span class="strip-number">{String(place().inBar).padStart(2, '0')}</span>
      </button>
      <Show when={view()}>
        {(known) => (
          <StepChips
            view={known()}
            melodic={props.melodic}
            active={active()}
            ranged={false}
            onPick={(chip) => {
              props.onPick(props.step, chip);
            }}
          />
        )}
      </Show>
    </div>
  );
}

export function ExpandButton() {
  const session = useContext(SessionContext);
  const expanded = (): boolean => session.strip.expanded();
  return (
    <button
      type="button"
      class="cell toggle expand-steps"
      data-testid="strip-expand"
      data-keeps-step=""
      data-hue="sage"
      data-on={expanded() ? 'true' : 'false'}
      aria-pressed={expanded() ? 'true' : 'false'}
      aria-label="Expand: every step of this row"
      onClick={() => {
        session.strip.expand(!expanded());
      }}
    >
      <Glyph name="rows" />
      <span class="strip-word">Expand</span>
    </button>
  );
}

export function StepStrip(props: { grid: TrackGrid }) {
  const session = useContext(SessionContext);
  const focus = stepFocus(session);
  let root: HTMLElement | null = null;
  const expanded = createMemo(() => session.strip.expanded());
  const ranged = createMemo(() => {
    const span = focus.span();
    return span !== null && isRange(span);
  });
  const chip = createMemo(() => session.openChip());
  const track = createMemo(() => session.mirror.transport().focus ?? 0);
  const steps = createMemo(
    () =>
      expanded()
        ? Array.from({ length: props.grid.steps }, (_, step) => step).filter(
            (step) => session.mirror.step(track(), focus.row(), step) !== undefined,
          )
        : [],
    { equals: sameSteps },
  );
  const [built, setBuilt] = createSignal(ROWS_AT_ONCE);
  const rows = createMemo(() => steps().slice(0, built()), { equals: sameSteps });

  createEffect(expanded, (open) => {
    if (!open) setBuilt(ROWS_AT_ONCE);
  });

  onSettled(() =>
    session.loop.watch(() => {
      const wanted = untrack(steps).length;
      const now = untrack(built);
      if (now >= wanted) return;
      setBuilt(Math.min(wanted, now + ROWS_PER_FRAME));
      flush();
    }),
  );

  const opened = createMemo(() => {
    const anchor = focus.anchor();
    const span = focus.span();
    const view = focus.view();
    const open = chip();
    if (anchor === null || span === null || view === undefined || open === null) return null;
    return { anchor, span, view, chip: open };
  });
  const drawer = createMemo<readonly string[]>(() => {
    const now = opened();
    return now === null ? [] : [`${now.anchor.row}/${now.anchor.step}/${chipId(now.chip)}`];
  });

  const openedChip = createMemo(() => {
    const now = opened();
    return now === null ? null : chipId(now.chip);
  });
  let drawerOf: string | null = null;

  createEffect(
    () => ({ at: focus.anchor(), open: opened() !== null }),
    ({ at }) => {
      if (at === null || root === null) return;
      root.parentElement
        ?.querySelector('.grid-body .step[data-selected="true"]')
        ?.scrollIntoView({ block: 'nearest' });
    },
  );

  createEffect(openedChip, (id) => {
    const before = drawerOf;
    drawerOf = id;
    if (root === null || id === before || !session.isByKeyboard()) return;
    const chips = activeChips(root);
    const onChip = chips.some((known) => known === document.activeElement);
    if (id !== null && (onChip || focusIsLost())) chipNamed(chips, id)?.focus();
    if (id === null && focusIsLost()) {
      (chipNamed(chips, before) ?? chipNamed(chips, 'add_command') ?? chips[0])?.focus();
    }
  });

  const pick = (step: number, picked: Chip | null): void => {
    const at = focus.anchor();
    if (at?.step === step && at.row === focus.row()) {
      if (picked !== null) session.strip.toggle(picked);
    } else {
      session.selection.select({ track: track(), row: focus.row(), step });
      if (picked !== null) session.strip.open(picked);
    }
    flush();
  };

  return (
    <section
      class="step-strip"
      ref={(element) => {
        root = element;
      }}
      data-testid="step-strip"
      data-keeps-step=""
      data-hue={focus.hue()}
      data-expanded={expanded() ? 'true' : 'false'}
      data-open={focus.span() === null ? 'false' : 'true'}
      aria-label="Step"
    >
      <Show when={focus.span()}>
        {(span) => (
          <div class="strip-bar">
            <div class="strip-head">
              <span class="strip-name">{focus.rowName()}</span>
              <span class="strip-step" data-testid="strip-step">
                {spanName(props.grid, span())}
              </span>
            </div>
            <Show when={expanded() ? undefined : focus.view()} fallback={<span class="strip-rest" />}>
              {(view) => (
                <ScrollRow class="strip-scroll">
                  <StepChips
                    view={view()}
                    melodic={focus.melodic()}
                    active={true}
                    ranged={ranged()}
                    onPick={(picked) => {
                      pick(focus.anchor()?.step ?? 0, picked);
                    }}
                  />
                </ScrollRow>
              )}
            </Show>
            <div class="strip-tools">
              <Show when={ranged()}>
                <div class="strip-way" role="radiogroup" aria-label="Turning a knob over these steps">
                  <button
                    type="button"
                    role="radio"
                    class="strip-tool"
                    data-testid="way-same"
                    data-on={session.strip.way() === 'same' ? 'true' : 'false'}
                    aria-checked={session.strip.way() === 'same' ? 'true' : 'false'}
                    onClick={() => {
                      session.strip.setWay('same');
                    }}
                  >
                    Same
                  </button>
                  <button
                    type="button"
                    role="radio"
                    class="strip-tool"
                    data-testid="way-ramp"
                    data-on={session.strip.way() === 'ramp' ? 'true' : 'false'}
                    aria-checked={session.strip.way() === 'ramp' ? 'true' : 'false'}
                    ref={(element) => {
                      session.explanations.explain(element, () =>
                        wordsOf(session.mirror.catalog()?.step_help.ramp),
                      );
                    }}
                    onClick={() => {
                      session.strip.setWay('ramp');
                    }}
                  >
                    Ramp
                  </button>
                </div>
              </Show>
              <button
                type="button"
                class="strip-tool icon-only"
                data-testid="strip-done"
                aria-label="Done with this step"
                onClick={() => {
                  session.selection.clear();
                }}
              >
                <Icon name="close" />
              </button>
            </div>
          </div>
        )}
      </Show>
      <Show when={expanded()}>
        <div class="strip-table" data-testid="strip-table" role="group" aria-label="Every step">
          <For each={rows()} fallback={<p class="strip-hint">No steps on this row yet</p>}>
            {(step) => (
              <StripRow
                track={track()}
                row={focus.row()}
                step={step}
                grid={props.grid}
                melodic={focus.melodic()}
                onPick={pick}
              />
            )}
          </For>
        </div>
      </Show>
      <For each={drawer()}>
        {() => (
          <Show when={opened()}>
            {(now) => (
              <StepDrawer
                anchor={now().anchor}
                span={now().span}
                view={now().view}
                chip={now().chip}
              />
            )}
          </Show>
        )}
      </For>
    </section>
  );
}

function focusBeside(lock: HTMLElement): void {
  const row = lock.closest('.step-marker');
  const locks = [...(row?.querySelectorAll<HTMLElement>('.marker-lock') ?? [])];
  const at = locks.indexOf(lock);
  const next = locks[at + 1] ?? locks[at - 1] ?? row?.querySelector<HTMLElement>('.marker-done');
  next?.focus();
}

function focusUnder(done: HTMLElement): void {
  done.closest('.stage')?.querySelector<HTMLElement>('.stage-bar button')?.focus();
}

export function StepMarker() {
  const session = useContext(SessionContext);
  const focus = stepFocus(session);
  const wordsOfLock = useLockWords();
  const grid = createMemo(() => {
    const span = focus.span();
    return span === null ? undefined : session.mirror.grid(span.track);
  });
  return (
    <Show when={focus.span()}>
      {(span) => (
        <div class="panel-row step-marker" data-testid="step-marker" data-hue={focus.hue()}>
          <div class="cell marker-name">
            <span class="marker-tile" aria-hidden="true" />
            <span data-testid="marker-step">
              {focus.rowName()}, <Show when={grid()}>{(known) => spanName(known(), span())}</Show>
            </span>
          </div>
          <ScrollRow class="cell cell-grow marker-locks">
            <span class="quiet marker-hint">Knobs lock this step</span>
            <For
              each={focus.view()?.locks ?? []}
              keyed={(view) =>
                chipId({ type: 'lock', target: view.lock.target, param: view.lock.param })
              }
            >
              {(view) => (
                <button
                  type="button"
                  class="step-chip marker-lock"
                  data-testid={`marker-${chipId({
                    type: 'lock',
                    target: view().lock.target,
                    param: view().lock.param,
                  })}`}
                  aria-label={`Remove lock: ${view().owner} ${view().name}, ${wordsOfLock(view())}`}
                  onClick={(event) => {
                    if (session.isByKeyboard()) focusBeside(event.currentTarget);
                    session.clearLocks(span(), view().lock.target, view().lock.param);
                  }}
                >
                  <span class="chip-face">
                    <LockGlyph view={view()} />
                    <span class="chip-words">
                      <span class="chip-name">
                        {view().owner} {view().name}
                      </span>
                      <span class="chip-value">{wordsOfLock(view())}</span>
                    </span>
                    <Icon name="close" />
                  </span>
                </button>
              )}
            </For>
          </ScrollRow>
          <button
            type="button"
            class="cell marker-done"
            data-testid="marker-done"
            onClick={(event) => {
              if (session.isByKeyboard()) focusUnder(event.currentTarget);
              session.selection.clear();
            }}
          >
            Done
          </button>
        </div>
      )}
    </Show>
  );
}
