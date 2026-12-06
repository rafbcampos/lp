export interface Cell {
  readonly row: number;
  readonly step: number;
}

export interface GridPoint {
  readonly cell: Cell;
  readonly x: number;
  readonly y: number;
}

export interface GridTarget {
  isOn(cell: Cell): boolean;
  level(cell: Cell): number;
  put(cell: Cell, gesture: number): void;
  clear(cell: Cell, gesture: number): void;
  setLevel(cell: Cell, level: number, gesture: number): void;
  cancel(gesture: number): void;
  finish(gesture: number): void;
  hold(cell: Cell, gesture: number): void;
  stick(cell: Cell, gesture: number): void;
  unhold(cell: Cell, gesture: number): void;
  extend(cell: Cell, to: Cell, gesture: number): void;
  heldStepWasTurned(): boolean;
}

export interface GestureTools {
  gestureId(): number;
  after(ms: number, run: () => void): () => void;
}

const LONG_PRESS_MS = 250;
const AXIS_PX = 6;
const FULL_RANGE_PX = 128;

type Phase = 'pressed' | 'stuck' | 'painting' | 'erasing' | 'velocity';

interface Press {
  readonly gesture: number;
  readonly start: GridPoint;
  readonly wasOn: boolean;
  changed: boolean;
  startLevel: number;
  phase: Phase;
  last: Cell;
  forget: () => void;
}

function cellsBetween(from: Cell, to: Cell): Cell[] {
  const span = Math.max(Math.abs(to.step - from.step), Math.abs(to.row - from.row));
  return Array.from({ length: span }, (_, index) => {
    const share = (index + 1) / span;
    return {
      row: Math.round(from.row + (to.row - from.row) * share),
      step: Math.round(from.step + (to.step - from.step) * share),
    };
  });
}

export class GridGestures {
  private readonly presses = new Map<number, Press>();
  private readonly target: GridTarget;
  private readonly tools: GestureTools;

  constructor(target: GridTarget, tools: GestureTools) {
    this.target = target;
    this.tools = tools;
  }

  down(pointer: number, point: GridPoint): void {
    if (this.presses.has(pointer)) return;
    const gesture = this.tools.gestureId();
    const wasOn = this.target.isOn(point.cell);
    const press: Press = {
      gesture,
      start: point,
      wasOn,
      changed: false,
      startLevel: this.target.level(point.cell),
      phase: 'pressed',
      last: point.cell,
      forget: this.tools.after(LONG_PRESS_MS, () => {
        if (press.phase !== 'pressed') return;
        press.phase = 'stuck';
        this.target.stick(point.cell, gesture);
      }),
    };
    this.presses.set(pointer, press);
    this.target.hold(point.cell, gesture);
    if (wasOn) return;
    this.put(press, point.cell);
    press.startLevel = this.target.level(point.cell);
  }

  move(pointer: number, point: GridPoint): void {
    const press = this.presses.get(pointer);
    if (press === undefined) return;
    if (press.phase === 'stuck') {
      this.extend(press, point.cell);
      return;
    }
    if (press.phase === 'pressed') this.chooseAxis(press, point);
    if (press.phase === 'velocity') {
      const raised = press.startLevel + (press.start.y - point.y) / FULL_RANGE_PX;
      const level = Math.min(1, Math.max(0, raised));
      press.changed = true;
      this.target.setLevel(press.start.cell, level, press.gesture);
    } else if (press.phase === 'painting' || press.phase === 'erasing') {
      for (const cell of cellsBetween(press.last, point.cell)) this.touch(press, cell);
      press.last = point.cell;
    }
  }

  up(pointer: number): void {
    const press = this.end(pointer);
    if (press === undefined) return;
    const tapped = press.phase === 'pressed' && !this.target.heldStepWasTurned();
    if (tapped && press.wasOn) this.target.clear(press.start.cell, press.gesture);
    this.target.unhold(press.start.cell, press.gesture);
    this.target.finish(press.gesture);
  }

  cancel(pointer: number): void {
    const press = this.end(pointer);
    if (press === undefined) return;
    if (press.changed) this.target.cancel(press.gesture);
    this.target.unhold(press.start.cell, press.gesture);
    this.target.finish(press.gesture);
  }

  leave(pointer: number): void {
    const press = this.end(pointer);
    if (press === undefined) return;
    this.target.unhold(press.start.cell, press.gesture);
    this.target.finish(press.gesture);
  }

  leaveAll(): void {
    for (const pointer of this.presses.keys()) this.leave(pointer);
  }

  private put(press: Press, cell: Cell): void {
    press.changed = true;
    this.target.put(cell, press.gesture);
  }

  private clear(press: Press, cell: Cell): void {
    press.changed = true;
    this.target.clear(cell, press.gesture);
  }

  private extend(press: Press, cell: Cell): void {
    if (cell.step === press.last.step) return;
    press.last = cell;
    this.target.extend(press.start.cell, cell, press.gesture);
  }

  private end(pointer: number): Press | undefined {
    const press = this.presses.get(pointer);
    this.presses.delete(pointer);
    press?.forget();
    return press;
  }

  private chooseAxis(press: Press, point: GridPoint): void {
    const across = Math.abs(point.x - press.start.x);
    const along = Math.abs(point.y - press.start.y);
    if (Math.max(across, along) < AXIS_PX) return;
    press.forget();
    this.target.unhold(press.start.cell, press.gesture);
    if (along > across) {
      press.phase = 'velocity';
      return;
    }
    press.phase = press.wasOn ? 'erasing' : 'painting';
    if (press.wasOn) this.clear(press, press.start.cell);
  }

  private touch(press: Press, cell: Cell): void {
    const on = this.target.isOn(cell);
    if (press.phase === 'painting' && !on) this.put(press, cell);
    else if (press.phase === 'erasing' && on) this.clear(press, cell);
  }
}
