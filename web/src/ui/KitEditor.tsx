import { For, Show, createMemo, onSettled, useContext } from 'solid-js';
import type { KitRowView, TrackGrid } from '../generated/protocol.ts';
import { GridFrame } from './GridFrame.tsx';
import { columnsOf } from './state/columns.ts';
import { GridPointers, entersStrip, moveFocus, picksStep, togglesStep } from './grid-pointer.ts';
import { hueAt } from './illustration/illustration.ts';
import type { GridPage } from './state/pages.ts';
import { RowsBelow } from './RowsBelow.tsx';
import { rowSound } from './state/row-sound.ts';
import { SessionContext } from './state/session.ts';
import { StepCell } from './StepCell.tsx';
import { StepWriter } from './step-writer.ts';

export interface KitEditorProps {
  track: number;
  rows: readonly KitRowView[];
  grid: TrackGrid;
  page: GridPage;
}

export function KitEditor(props: KitEditorProps) {
  const session = useContext(SessionContext);
  const columns = createMemo(() => columnsOf(props.grid, props.page));
  const writer = new StepWriter(session, {
    keyOf: (cell) => ({ track: props.track, row: cell.row, step: cell.step }),
    put: (key, gesture) => {
      session.dispatch({
        type: 'put_step',
        track: key.track,
        row: key.row,
        step: key.step,
        gesture_id: gesture,
      });
    },
    clear: (key, gesture) => {
      session.dispatch({
        type: 'clear_step',
        track: key.track,
        row: key.row,
        step: key.step,
        gesture_id: gesture,
      });
    },
    touched: (key) => {
      session.setRow(key.row);
    },
  });
  const pointers = new GridPointers(
    writer,
    {
      rows: () => props.rows.length,
      columns: () => props.page.count,
      stepAt: (column) => columns()[column]?.step ?? column,
    },
    () => session.gestureId(),
  );
  onSettled(() => pointers.dispose);

  return (
    <GridFrame grid={props.grid} page={props.page}>
      <div
        class="row-list"
        onPointerDown={pointers.down}
        onPointerMove={pointers.move}
        onPointerUp={pointers.up}
        onPointerCancel={pointers.cancel}
        onLostPointerCapture={pointers.lose}
        onContextMenu={(event) => {
          event.preventDefault();
        }}
      >
        <For each={props.rows} keyed={false}>
          {(row, index) => {
            const release = (event: PointerEvent): void => {
              session.release(`row:${event.pointerId}`);
            };
            return (
              <div
                class="row"
                data-hue={hueAt(index)}
                data-focus={session.row() === index ? 'true' : 'false'}
              >
                <div class="row-head">
                  <button
                    type="button"
                    class="row-name"
                    data-testid={`kit-row-${index}`}
                    data-on={session.row() === index ? 'true' : 'false'}
                    onPointerDown={(event) => {
                      if (event.button !== 0) return;
                      session.setRow(index);
                      session.press(`row:${event.pointerId}`, {
                        track: props.track,
                        row: index,
                        pitch: row().pitch,
                        velocity: session.mirror.playSurface().velocity,
                      });
                    }}
                    onPointerUp={release}
                    onPointerCancel={release}
                    onPointerLeave={release}
                    onClick={() => {
                      session.setRow(index);
                    }}
                  >
                    <span class="row-title">{row().name}</span>
                    <Show when={rowSound(row().name, session.mirror.instrument(row().instrument), session.mirror.samples().samples)}>
                      {(sound) => (
                        <span class="row-sound" data-testid={`kit-row-sound-${index}`}>
                          {sound()}
                        </span>
                      )}
                    </Show>
                  </button>
                </div>
                <div class="cells">
                  <For each={columns()} keyed={false}>
                    {(column) => (
                      <StepCell
                        testid={`kit-${index}-${column().column}`}
                        label={`${row().name}, step ${column().step + 1}`}
                        column={column()}
                        track={props.track}
                        row={index}
                        on={session.mirror.isOn({
                          track: props.track,
                          row: index,
                          step: column().step,
                        })}
                        level={session.mirror.level({
                          track: props.track,
                          row: index,
                          step: column().step,
                        })}
                        step={session.mirror.step(props.track, index, column().step)}
                        first={index === 0 && column().column === props.page.first}
                        onKeyDown={(event) => {
                          if (entersStrip(event)) return;
                          if (picksStep(event, writer, { row: index, step: column().step })) return;
                          if (moveFocus(event) || !togglesStep(event)) return;
                          event.preventDefault();
                          writer.toggle({ row: index, step: column().step });
                        }}
                      />
                    )}
                  </For>
                </div>
              </div>
            );
          }}
        </For>
      </div>
      <RowsBelow />
    </GridFrame>
  );
}
