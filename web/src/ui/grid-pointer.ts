import { flush } from 'solid-js';
import { capture } from './pointer.ts';
import { type Cell, type GridPoint, GridGestures, type GridTarget } from './state/grid-gestures.ts';

export interface StepPicker extends GridTarget {
  reach(cell: Cell): boolean;
  select(cell: Cell): void;
}

export interface GridExtent {
  readonly rows: () => number;
  readonly columns: () => number;
  readonly stepAt: (column: number) => number;
}

interface Area {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

function clampIndex(value: number, count: number): number {
  return Math.min(count - 1, Math.max(0, Math.floor(value)));
}

function measureCells(container: HTMLElement): Area | null {
  const cells = container.querySelector('.cells');
  if (cells === null) return null;
  const box = cells.getBoundingClientRect();
  const rows = container.getBoundingClientRect();
  return { left: box.left, width: box.width, top: rows.top, height: rows.height };
}

export class GridPointers {
  private readonly areas = new Map<number, Area>();
  private readonly gestures: GridGestures;
  private readonly extent: GridExtent;
  private readonly target: StepPicker;

  constructor(target: StepPicker, extent: GridExtent, gestureId: () => number) {
    this.extent = extent;
    this.target = target;
    this.gestures = new GridGestures(target, {
      gestureId,
      after: (ms, run) => {
        const timer = setTimeout(() => {
          run();
          flush();
        }, ms);
        return () => {
          clearTimeout(timer);
        };
      },
    });
  }

  readonly down = (event: PointerEvent): void => {
    const container = event.currentTarget;
    if (event.button !== 0 || !(container instanceof HTMLElement)) return;
    if (!(event.target instanceof Element) || event.target.closest('[data-cell]') === null) return;
    const area = measureCells(container);
    if (area === null) return;
    event.preventDefault();
    if (event.shiftKey && this.target.reach(this.point(event, area).cell)) {
      flush();
      return;
    }
    this.areas.set(event.pointerId, area);
    capture(container, event.pointerId);
    this.gestures.down(event.pointerId, this.point(event, area));
    flush();
  };

  readonly move = (event: PointerEvent): void => {
    const area = this.areas.get(event.pointerId);
    if (area === undefined) return;
    this.gestures.move(event.pointerId, this.point(event, area));
    flush();
  };

  readonly up = (event: PointerEvent): void => {
    if (!this.areas.delete(event.pointerId)) return;
    this.gestures.up(event.pointerId);
    flush();
  };

  readonly cancel = (event: PointerEvent): void => {
    if (!this.areas.delete(event.pointerId)) return;
    this.gestures.cancel(event.pointerId);
    flush();
  };

  readonly lose = (event: PointerEvent): void => {
    if (!this.areas.delete(event.pointerId)) return;
    this.gestures.leave(event.pointerId);
    flush();
  };

  readonly dispose = (): void => {
    this.areas.clear();
    this.gestures.leaveAll();
  };

  private point(event: PointerEvent, area: Area): GridPoint {
    const rows = this.extent.rows();
    const columns = this.extent.columns();
    const row = ((event.clientY - area.top) / Math.max(1, area.height)) * rows;
    const column = ((event.clientX - area.left) / Math.max(1, area.width)) * columns;
    return {
      cell: {
        row: clampIndex(row, rows),
        step: this.extent.stepAt(clampIndex(column, columns)),
      },
      x: event.clientX,
      y: event.clientY,
    };
  }
}

const MOVES: ReadonlyMap<string, readonly [number, number]> = new Map<string, readonly [number, number]>([
  ['ArrowLeft', [0, -1]],
  ['ArrowRight', [0, 1]],
  ['ArrowUp', [-1, 0]],
  ['ArrowDown', [1, 0]],
]);

export function moveFocus(event: KeyboardEvent): boolean {
  const move = MOVES.get(event.key);
  const cell = event.target;
  if (move === undefined || !(cell instanceof HTMLElement)) return false;
  const row = cell.closest('.row');
  const cells = row === null ? [] : [...row.querySelectorAll<HTMLElement>('[data-cell]')];
  const column = cells.indexOf(cell);
  if (row === null || column < 0) return false;
  const rows = [...(row.parentElement?.querySelectorAll('.row') ?? [])];
  const targetRow = rows[rows.indexOf(row) + move[0]] ?? row;
  const targets = [...targetRow.querySelectorAll<HTMLElement>('[data-cell]')];
  targets[column + move[1]]?.focus();
  event.preventDefault();
  return true;
}

export function entersStrip(event: KeyboardEvent): boolean {
  const cell = event.target;
  if (event.key !== 'Tab' || event.shiftKey || !(cell instanceof HTMLElement)) return false;
  if (cell.getAttribute('data-selected') !== 'true') return false;
  const chip = cell.closest('.grid-panel')?.querySelector<HTMLElement>('.step-strip .step-chip');
  if (chip === null || chip === undefined) return false;
  event.preventDefault();
  chip.focus();
  return true;
}

export function picksStep(event: KeyboardEvent, target: StepPicker, cell: Cell): boolean {
  if (!event.shiftKey) return false;
  if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault();
    if (!event.repeat) target.select(cell);
    flush();
    return true;
  }
  const move = MOVES.get(event.key);
  if (move === undefined || move[0] !== 0) return false;
  target.reach({ row: cell.row, step: cell.step + move[1] });
  flush();
  return false;
}

export function togglesStep(event: KeyboardEvent): boolean {
  return !event.repeat && (event.key === 'Enter' || event.key === ' ');
}
