import {
  For,
  Show,
  createEffect,
  createMemo,
  createSignal,
  flush,
  onCleanup,
  onSettled,
  untrack,
  useContext,
} from 'solid-js';
import type { NoteRoleView, PitchView, SlicePart, TrackGrid } from '../generated/protocol.ts';
import { PeakLevels } from './sample-view.ts';
import { sliceRows } from './state/slice-rows.ts';
import { GridFrame } from './GridFrame.tsx';
import { type Column, columnsOf } from './state/columns.ts';
import { cssPixels } from './css-pixels.ts';
import { GridPointers, entersStrip, moveFocus, picksStep, togglesStep } from './grid-pointer.ts';
import { hueAt } from './illustration/illustration.ts';
import { capture } from './pointer.ts';
import { guideAt, rowOf } from './state/guide.ts';
import { guideOf } from './ChordLane.tsx';
import type { GridPage } from './state/pages.ts';
import { SessionContext, type Session } from './state/session.ts';
import { PitchWindowStrip } from './PitchWindow.tsx';
import { RoleMark } from './RoleMark.tsx';
import { StepCell } from './StepCell.tsx';
import { StepWriter } from './step-writer.ts';
import { FrameThrottle } from './state/throttle.ts';
import { LengthDrag, lengthKey, steppedLength } from './state/note-length.ts';
import { clampTop } from './state/pitch-window.ts';
import { lengthWords } from './state/step-words.ts';

const LENGTH_SHORTCUTS = 'BracketRight BracketLeft Shift+BracketRight Shift+BracketLeft';

function lengthLabel(steps: number): string {
  return `${lengthWords(steps)} long`;
}

const ROW_PX = 32;
const FEWEST_ROWS = 3;
const START_PITCH = 60;
const WHEEL_ROW_PX = 40;

interface PitchRow {
  readonly pitch: number;
  readonly view: PitchView;
  readonly part: SlicePart | null;
}

function sliceTopOf(rows: readonly PitchRow[], wanted: number | undefined, room: number): number {
  const index = wanted === undefined ? 0 : rows.findIndex((row) => row.pitch === wanted);
  return Math.max(0, Math.min(rows.length - room, Math.max(0, index)));
}

function topIndexOf(rows: readonly PitchRow[], wanted: number, room: number): number {
  const index = rows.findIndex((row) => row.pitch <= wanted);
  return Math.max(0, Math.min(rows.length - room, index < 0 ? 0 : index));
}

const SHAPE_COLUMNS = 24;
const SHAPE_HEIGHT = 14;

function SliceShape(props: { part: SlicePart; levels: PeakLevels | null }) {
  const path = createMemo(() => {
    const levels = props.levels;
    if (levels === null) return '';
    const window = { first: props.part.first, frames: Math.max(1, props.part.end - props.part.first) };
    const column = new Float32Array(2);
    const middle = SHAPE_HEIGHT / 2;
    let drawn = '';
    for (let x = 0; x < SHAPE_COLUMNS; x++) {
      levels.column(window, x, SHAPE_COLUMNS, column);
      const top = middle - (column[1] ?? 0) * middle;
      const bottom = Math.max(top + 0.5, middle - (column[0] ?? 0) * middle);
      drawn += `M${x + 0.5} ${top.toFixed(1)}V${bottom.toFixed(1)}`;
    }
    return drawn;
  });
  return (
    <svg class="slice-shape" viewBox={`0 0 ${SHAPE_COLUMNS} ${SHAPE_HEIGHT}`} aria-hidden="true">
      <path d={path()} />
    </svg>
  );
}

function Note(props: {
  session: Session;
  track: number;
  pitch: number;
  step: number;
  column: number;
  left: number;
  stepTicks: number;
  role: NoteRoleView | undefined;
}) {
  let lastX = 0;
  let stepWidth = 1;
  let gesture = 0;
  let pointer = -1;
  let moved = false;
  let drag: LengthDrag | null = null;
  let throttle: FrameThrottle<number> | null = null;
  let grabbed = { track: 0, pitch: 0, step: 0 };
  const fingers = new Set<number>();
  const length = createMemo(() =>
    props.session.mirror.length(props.track, props.step, props.pitch),
  );

  const shift = createMemo(() => {
    const step = props.session.mirror.step(props.track, 0, props.step);
    const note = step?.notes.find((known) => known.pitch === props.pitch);
    return (note?.offset_ticks ?? 0) / props.stepTicks;
  });

  const secondFinger = (event: PointerEvent): void => {
    if (event.pointerId === pointer) return;
    event.stopPropagation();
    event.preventDefault();
    fingers.add(event.pointerId);
  };
  const fingerLifted = (event: PointerEvent): void => {
    fingers.delete(event.pointerId);
  };
  const listenForFingers = (listening: boolean): void => {
    if (listening) {
      window.addEventListener('pointerdown', secondFinger, { capture: true });
      window.addEventListener('pointerup', fingerLifted, { capture: true });
      window.addEventListener('pointercancel', fingerLifted, { capture: true });
      return;
    }
    window.removeEventListener('pointerdown', secondFinger, { capture: true });
    window.removeEventListener('pointerup', fingerLifted, { capture: true });
    window.removeEventListener('pointercancel', fingerLifted, { capture: true });
  };

  const letGo = (): void => {
    pointer = -1;
    drag = null;
    throttle = null;
    fingers.clear();
    listenForFingers(false);
  };

  const end = (event: PointerEvent): void => {
    if (event.pointerId !== pointer) return;
    throttle?.finish();
    letGo();
    props.session.mirror.lengthsAhead.release(gesture);
  };

  const cancel = (event: PointerEvent): void => {
    if (event.pointerId !== pointer) return;
    throttle?.cancel();
    letGo();
    if (moved) props.session.dispatch({ type: 'cancel_gesture', gesture_id: gesture });
    props.session.mirror.lengthsAhead.reject(gesture);
    flush();
  };

  onCleanup(() => {
    listenForFingers(false);
  });

  return (
    <span
      class="note"
      style={{
        left: `calc(${shift() * 100}% + 3px)`,
        width: `calc(${Math.min(length(), props.left) * 100}% - 6px)`,
      }}
      data-testid={`note-${props.pitch}-${props.column}`}
      data-length={length().toFixed(2)}
      data-role={props.role?.kind}
    >
      <Show when={props.role}>{(role) => <RoleMark kind={role().kind} />}</Show>
      <span
        class="note-handle"
        data-testid={`length-${props.pitch}-${props.column}`}
        onPointerDown={(event) => {
          if (event.button !== 0 || pointer !== -1) return;
          event.stopPropagation();
          event.preventDefault();
          pointer = event.pointerId;
          moved = false;
          capture(event.currentTarget, pointer);
          listenForFingers(true);
          drag = new LengthDrag(untrack(length));
          lastX = event.clientX;
          stepWidth = event.currentTarget.closest('.step')?.getBoundingClientRect().width ?? 1;
          gesture = props.session.gestureId();
          const { track, pitch, step } = props;
          const dragged = gesture;
          grabbed = { track, pitch, step };
          throttle = new FrameThrottle<number>((lengthSteps) => {
            if (props.session.mirror.wasRejected(dragged)) return;
            props.session.dispatch({
              type: 'resize_note',
              track,
              row: 0,
              step,
              pitch,
              length_steps: lengthSteps,
              gesture_id: dragged,
            });
          });
        }}
        onPointerMove={(event) => {
          if (event.pointerId !== pointer || drag === null) return;
          if (props.session.mirror.wasRejected(gesture)) return;
          const travelled = (event.clientX - lastX) / stepWidth;
          lastX = event.clientX;
          const steps = drag.move(travelled, event.shiftKey || fingers.size > 0);
          if (steps === untrack(length)) return;
          props.session.mirror.lengthsAhead.set({ ...grabbed, row: 0 }, steps, gesture);
          moved = true;
          throttle?.push(steps);
          flush();
        }}
        onPointerUp={end}
        onPointerCancel={cancel}
        onLostPointerCapture={end}
      />
    </span>
  );
}

function VelocityLane(props: { track: number; columns: readonly Column[] }) {
  const session = useContext(SessionContext);
  interface Drag {
    readonly gesture: number;
    readonly track: number;
    readonly columns: readonly Column[];
    readonly left: number;
    readonly width: number;
    readonly top: number;
    readonly height: number;
    readonly throttle: FrameThrottle<{ readonly step: number; readonly level: number }>;
    step: number;
  }
  const drags = new Map<number, Drag>();

  const follow = (event: PointerEvent, drag: Drag): void => {
    if (session.mirror.wasRejected(drag.gesture)) return;
    const share = (event.clientX - drag.left) / drag.width;
    const count = drag.columns.length;
    const at = Math.min(count - 1, Math.max(0, Math.floor(share * count)));
    const step = drag.columns[at]?.step ?? at;
    const key = { track: drag.track, row: 0, step };
    if (!session.mirror.isOnNow(key)) return;
    if (step !== drag.step) drag.throttle.finish();
    drag.step = step;
    const raised = 1 - (event.clientY - drag.top) / drag.height;
    const level = Math.min(1, Math.max(0, raised));
    session.mirror.ahead.set(key, { on: true, level }, drag.gesture);
    drag.throttle.push({ step, level });
    flush();
  };
  const end = (event: PointerEvent): void => {
    const drag = drags.get(event.pointerId);
    if (drag === undefined) return;
    drags.delete(event.pointerId);
    drag.throttle.finish();
    session.mirror.ahead.release(drag.gesture);
  };

  const cancel = (event: PointerEvent): void => {
    const drag = drags.get(event.pointerId);
    if (drag === undefined) return;
    drags.delete(event.pointerId);
    drag.throttle.cancel();
    if (drag.step >= 0) session.dispatch({ type: 'cancel_gesture', gesture_id: drag.gesture });
    session.mirror.ahead.reject(drag.gesture);
    flush();
  };

  return (
    <div class="velocity-lane">
      <div class="row-head">
        <span class="row-title">Velocity</span>
      </div>
      <div
        class="cells"
        data-testid="velocity-lane"
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          const box = event.currentTarget.getBoundingClientRect();
          const gesture = session.gestureId();
          const { track } = props;
          const drag: Drag = {
            gesture,
            track,
            columns: props.columns,
            left: box.left,
            width: box.width,
            top: box.top,
            height: box.height,
            step: -1,
            throttle: new FrameThrottle<{ readonly step: number; readonly level: number }>(
              ({ step, level }) => {
                if (session.mirror.wasRejected(gesture)) return;
                session.dispatch({
                  type: 'set_step_velocity',
                  track,
                  row: 0,
                  step,
                  pitch: null,
                  velocity: level,
                  gesture_id: gesture,
                });
              },
            ),
          };
          capture(event.currentTarget, event.pointerId);
          drags.set(event.pointerId, drag);
          follow(event, drag);
        }}
        onPointerMove={(event) => {
          const drag = drags.get(event.pointerId);
          if (drag !== undefined) follow(event, drag);
        }}
        onPointerUp={end}
        onPointerCancel={cancel}
        onLostPointerCapture={end}
      >
        <For each={props.columns} keyed={false}>
          {(column) => {
            const key = () => ({ track: props.track, row: 0, step: column().step });
            const on = createMemo(() => session.mirror.isOn(key()));
            const level = createMemo(() => session.mirror.level(key()));
            return (
              <span
                class="velocity-slot"
                data-testid={`velocity-${column().column}`}
                data-repeat={String(column().repeat)}
                data-velocity={on() ? Math.round(level() * 100) : 0}
                data-shaded={column().group % 2 === 1 ? 'true' : 'false'}
                data-group-start={String(column().groupStart)}
                data-bar-start={String(column().barStart)}
              >
                <span
                  class="velocity-bar"
                  style={{ transform: `scaleY(${level().toFixed(3)})` }}
                />
              </span>
            );
          }}
        </For>
      </div>
    </div>
  );
}

export interface PitchEditorProps {
  track: number;
  grid: TrackGrid;
  page: GridPage;
}

export function PitchEditor(props: PitchEditorProps) {
  const session = useContext(SessionContext);
  const columns = createMemo(() => columnsOf(props.grid, props.page));
  const [height, setHeight] = createSignal(8 * ROW_PX);
  const fitting = createMemo(() => Math.max(FEWEST_ROWS, Math.floor(height() / ROW_PX)));
  let area: HTMLDivElement | null = null;
  let wheel = 0;

  const sliced = createMemo(() => {
    const kind = session.mirror.track(props.track)?.kind;
    const sound = kind?.type === 'melodic' ? session.mirror.instrument(kind.instrument) : undefined;
    const used = sound?.sample ?? null;
    if (used === null || used.parts.length === 0) return null;
    const sample = session.mirror.samples().samples.find((one) => one.sample === used.sample);
    return { parts: used.parts, levels: sample === undefined ? null : new PeakLevels(sample.peaks, sample.frames) };
  });
  const sliceWords = createMemo(() => session.mirror.catalog()?.sample_words.screen.slice_name ?? '{number}');
  const ladder = createMemo<readonly PitchRow[]>(() => {
    const pitches = session.mirror.pitches();
    const slices = sliced();
    if (slices !== null) return sliceRows(slices.parts, pitches, sliceWords());
    return pitches
      .map((view, pitch) => ({ pitch, view, part: null }))
      .filter((row) => row.view.offered)
      .toReversed();
  });
  const clipPitches = createMemo(() =>
    Array.from({ length: props.grid.steps }, (_, step) => step).flatMap(
      (step) => session.mirror.step(props.track, 0, step)?.notes.map((note) => note.pitch) ?? [],
    ),
  );
  const clipTop = createMemo(() => {
    const pitches = clipPitches();
    return pitches.length === 0 ? null : Math.max(...pitches);
  });
  const noteRows = createMemo(() => {
    const rowOfPitch = new Map(ladder().map((row, index) => [row.pitch, index]));
    return clipPitches().flatMap((pitch) => {
      const row = rowOfPitch.get(pitch);
      return row === undefined ? [] : [row];
    });
  });
  const firstTop = untrack(sliced)?.parts[0]?.pitch ?? untrack(clipTop) ?? START_PITCH + 11;
  const [topPitch, setTopPitch] = createSignal<number | undefined>((shown) => {
    const pitch = session.selection.current()?.pitch;
    const room = fitting();
    const all = ladder();
    const at = all.findIndex((row) => row.pitch === pitch);
    const top = topIndexOf(all, shown ?? firstTop, room);
    if (at < 0 || (at >= top && at < top + room)) return shown;
    return all[Math.max(0, at < top ? at : at - room + 1)]?.pitch ?? shown;
  });
  const topIndex = createMemo(() =>
    sliced() === null ? topIndexOf(ladder(), topPitch() ?? firstTop, fitting()) : sliceTopOf(ladder(), topPitch(), fitting()),
  );
  const harmony = createMemo(() => session.mirror.harmony());
  const guides = createMemo(() => {
    const spans = guideOf(session);
    return columns().map((column) => guideAt(spans, column.column * props.grid.step_ticks));
  });
  const roles = createMemo<ReadonlyMap<string, NoteRoleView>>(
    () =>
      new Map(
        (harmony()?.notes ?? [])
          .filter((role) => role.track === props.track)
          .map((role) => [`${role.step}/${role.pitch}`, role]),
      ),
  );
  const rows = createMemo(() => ladder().slice(topIndex(), topIndex() + fitting()));

  createEffect(
    () => session.reveal.wanted(props.track),
    (line) => {
      if (line !== null) setTopPitch(line.top);
    },
  );

  const shown = createMemo(() => ({ top: topIndex(), room: rows().length, rows: ladder().length }));
  const showFrom = (top: number): void => {
    const row = untrack(ladder)[clampTop(top, untrack(shown))];
    if (row === undefined) return;
    setTopPitch(row.pitch);
    flush();
  };
  const scrollBy = (count: number): void => {
    showFrom(untrack(topIndex) + count);
  };
  const scrollsRows = (event: KeyboardEvent, row: number): boolean => {
    const page = Math.max(1, untrack(rows).length - 1);
    const last = untrack(rows).length - 1;
    const count =
      event.key === 'PageUp'
        ? -page
        : event.key === 'PageDown'
          ? page
          : event.key === 'ArrowUp' && row === 0
            ? -1
            : event.key === 'ArrowDown' && row === last
              ? 1
              : 0;
    if (count === 0) return false;
    event.preventDefault();
    scrollBy(count);
    return true;
  };

  onSettled(() => {
    const box = area;
    if (box === null) throw new Error('the pitch editor settled before it was attached');
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const around = cssPixels(box, '--ruler') + cssPixels(box, '--lane');
        setHeight(Math.max(0, Math.floor(entry.contentRect.height) - around));
        flush();
      }
    });
    observer.observe(box);
    return () => {
      observer.disconnect();
    };
  });

  const writer = new StepWriter(session, {
    keyOf: (cell) => {
      const key = { track: props.track, row: 0, step: cell.step };
      const pitch = untrack(rows)[cell.row]?.pitch;
      return pitch === undefined ? key : { ...key, pitch };
    },
    put: (key, gesture) => {
      if (key.pitch === undefined) return;
      session.dispatch({
        type: 'put_note',
        track: key.track,
        step: key.step,
        pitch: key.pitch,
        gesture_id: gesture,
      });
    },
    clear: (key, gesture) => {
      if (key.pitch === undefined) return;
      session.dispatch({
        type: 'remove_note',
        track: key.track,
        step: key.step,
        pitch: key.pitch,
        gesture_id: gesture,
      });
    },
    touched: () => {
      session.setRow(0);
    },
  });
  const pointers = new GridPointers(
    writer,
    {
      rows: () => untrack(rows).length,
      columns: () => props.page.count,
      stepAt: (column) => untrack(columns)[column]?.step ?? column,
    },
    () => session.gestureId(),
  );
  onSettled(() => pointers.dispose);
  const release = (event: PointerEvent): void => {
    session.release(`pitch:${event.pointerId}`);
  };

  return (
    <div
      class="pitch-area"
      data-hue={hueAt(props.track)}
      style={{ '--row': `${Math.max(ROW_PX, height() / fitting())}px`, '--rows-shown': String(rows().length) }}
      data-scrolls={shown().rows > shown().room ? 'true' : 'false'}
      ref={(element) => {
        area = element;
      }}
      onWheel={(event) => {
        wheel += event.deltaY;
        const count = Math.trunc(wheel / WHEEL_ROW_PX);
        if (count === 0) return;
        wheel -= count * WHEEL_ROW_PX;
        scrollBy(count);
      }}
    >
      <GridFrame grid={props.grid} page={props.page}>
        <div
          class="row-list"
          data-testid="pitch-rows"
          onPointerDown={pointers.down}
          onPointerMove={pointers.move}
          onPointerUp={pointers.up}
          onPointerCancel={pointers.cancel}
          onLostPointerCapture={pointers.lose}
          onContextMenu={(event) => {
            event.preventDefault();
          }}
        >
          <For each={rows()} keyed={false}>
            {(row, index) => {
              let lastY = 0;
              let travelled = 0;
              return (
                <div
                  class="row pitch-row"
                  data-slice={row().part === null ? undefined : String(row().part?.slice)}
                  data-hue={row().part === null ? hueAt(props.track) : hueAt(row().part?.slice ?? 0)}
                  data-tonic={row().view.tonic ? 'true' : 'false'}
                  data-outside={row().view.in_scale ? 'false' : 'true'}
                >
                  <div class="row-head">
                    <button
                      type="button"
                      class="row-name pitch-name"
                      data-testid={`pitch-name-${row().pitch}`}
                      onPointerDown={(event) => {
                        if (event.button !== 0) return;
                        lastY = event.clientY;
                        travelled = 0;
                        capture(event.currentTarget, event.pointerId);
                        session.press(`pitch:${event.pointerId}`, {
                          track: props.track,
                          row: 0,
                          pitch: row().pitch,
                          velocity: session.mirror.playSurface().velocity,
                        });
                      }}
                      onPointerMove={(event) => {
                        if (event.buttons === 0) return;
                        travelled += lastY - event.clientY;
                        lastY = event.clientY;
                        const count = Math.trunc(travelled / ROW_PX);
                        if (count === 0) return;
                        travelled -= count * ROW_PX;
                        scrollBy(count);
                      }}
                      onPointerUp={release}
                      onPointerCancel={release}
                      onLostPointerCapture={release}
                    >
                      <span class="row-title">{row().view.name}</span>
                      <Show when={row().part}>
                        {(part) => <SliceShape part={part()} levels={sliced()?.levels ?? null} />}
                      </Show>
                      <span class="tonic-mark" />
                    </button>
                  </div>
                  <div class="cells">
                    <For each={columns()} keyed={false}>
                      {(column, at) => {
                        const key = () => ({
                          track: props.track,
                          row: 0,
                          step: column().step,
                          pitch: row().pitch,
                        });
                        const on = createMemo(() => session.mirror.isOn(key()));
                        const guide = createMemo(() =>
                          rowOf(row().part === null ? (guides()[at] ?? null) : null, row().view.class),
                        );
                        const role = createMemo(() =>
                          on() ? roles().get(`${column().column}/${row().pitch}`) : undefined,
                        );
                        return (
                          <StepCell
                            testid={`pitch-${row().pitch}-${column().column}`}
                            label={
                              on()
                                ? `${row().view.name}, step ${column().step + 1}, ${lengthLabel(session.mirror.length(props.track, column().step, row().pitch))}`
                                : `${row().view.name}, step ${column().step + 1}`
                            }
                            keyShortcuts={on() ? LENGTH_SHORTCUTS : undefined}
                            column={column()}
                            track={props.track}
                            row={0}
                            guide={guide()?.level ?? null}
                            words={() => {
                              const known = role();
                              if (known !== undefined) return `${known.name}. ${known.text}`;
                              const words = guide()?.words ?? '';
                              return words === '' ? null : words;
                            }}
                            on={on()}
                            level={session.mirror.level(key())}
                            step={
                              on()
                                ? session.mirror.step(props.track, 0, column().step)
                                : undefined
                            }
                            first={index === 0 && column().column === props.page.first}
                            onKeyDown={(event) => {
                              if (entersStrip(event)) return;
                              const direction = lengthKey(event);
                              if (direction !== null && on()) {
                                event.preventDefault();
                                const { track } = props;
                                const { step } = column();
                                const { pitch } = row();
                                session.dispatch({
                                  type: 'resize_note',
                                  track,
                                  row: 0,
                                  step,
                                  pitch,
                                  length_steps: steppedLength(
                                    session.mirror.length(track, step, pitch),
                                    direction,
                                    event.shiftKey,
                                  ),
                                });
                                return;
                              }
                              if (picksStep(event, writer, { row: index, step: column().step })) {
                                return;
                              }
                              if (scrollsRows(event, index)) return;
                              if (moveFocus(event) || !togglesStep(event)) return;
                              event.preventDefault();
                              writer.toggle({ row: index, step: column().step });
                            }}
                          >
                            <Show when={on()}>
                              <Note
                                session={session}
                                track={props.track}
                                pitch={row().pitch}
                                step={column().step}
                                column={column().column}
                                role={role()}
                                stepTicks={props.grid.step_ticks}
                                left={props.page.first + props.page.count - column().column}
                              />
                            </Show>
                          </StepCell>
                        );
                      }}
                    </For>
                  </div>
                </div>
              );
            }}
          </For>
        </div>
        <VelocityLane track={props.track} columns={columns()} />
      </GridFrame>
      <Show when={shown().rows > shown().room}>
        <PitchWindowStrip
          shown={shown()}
          noteRows={noteRows()}
          topName={rows()[0]?.view.name ?? ''}
          bottomName={rows().at(-1)?.view.name ?? ''}
          onShow={showFrom}
        />
      </Show>
    </div>
  );
}
