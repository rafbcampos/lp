import { flush } from 'solid-js';
import type { Cell, GridTarget } from './state/grid-gestures.ts';
import { OFF, PLACED } from './state/mirror.ts';
import type { SelectedStep } from './state/selection.ts';
import type { Session } from './state/session.ts';
import type { StepKey } from './state/steps-ahead.ts';
import { FrameThrottle, type Schedule } from './state/throttle.ts';

export interface StepPlace {
  readonly keyOf: (cell: Cell) => StepKey;
  readonly put: (key: StepKey, gesture: number) => void;
  readonly clear: (key: StepKey, gesture: number) => void;
  readonly touched: (key: StepKey) => void;
}

export type StepSession = Pick<Session, 'mirror' | 'selection' | 'dispatch' | 'gestureId'>;

interface Start {
  readonly cell: Cell;
  readonly key: StepKey;
}

export class StepWriter implements GridTarget {
  private readonly throttles = new Map<number, FrameThrottle<number>>();
  private readonly starts = new Map<number, Start>();
  private readonly session: StepSession;
  private readonly place: StepPlace;
  private readonly schedule: Schedule | undefined;

  constructor(session: StepSession, place: StepPlace, schedule?: Schedule) {
    this.session = session;
    this.place = place;
    this.schedule = schedule;
  }

  isOn(cell: Cell): boolean {
    return this.session.mirror.isOnNow(this.place.keyOf(cell));
  }

  level(cell: Cell): number {
    return this.session.mirror.levelNow(this.place.keyOf(cell));
  }

  put(cell: Cell, gesture: number): void {
    const key = this.keyIn(cell, gesture);
    this.session.mirror.ahead.set(key, PLACED, gesture);
    this.place.put(key, gesture);
  }

  clear(cell: Cell, gesture: number): void {
    const key = this.keyIn(cell, gesture);
    this.session.mirror.ahead.set(key, OFF, gesture);
    this.place.clear(key, gesture);
  }

  setLevel(cell: Cell, level: number, gesture: number): void {
    if (this.session.mirror.wasRejected(gesture)) return;
    const key = this.keyIn(cell, gesture);
    this.session.mirror.ahead.set(key, { on: true, level }, gesture);
    let throttle = this.throttles.get(gesture);
    if (throttle === undefined) {
      throttle = new FrameThrottle<number>((next) => {
        if (this.session.mirror.wasRejected(gesture)) return;
        this.session.dispatch({
          type: 'set_step_velocity',
          track: key.track,
          row: key.row,
          step: key.step,
          pitch: key.pitch ?? null,
          velocity: next,
          gesture_id: gesture,
        });
      }, this.schedule);
      this.throttles.set(gesture, throttle);
    }
    throttle.push(level);
  }

  cancel(gesture: number): void {
    this.throttles.get(gesture)?.cancel();
    this.session.dispatch({ type: 'cancel_gesture', gesture_id: gesture });
    this.session.mirror.ahead.reject(gesture);
  }

  finish(gesture: number): void {
    this.throttles.get(gesture)?.finish();
    this.throttles.delete(gesture);
    this.starts.delete(gesture);
    this.session.mirror.ahead.release(gesture);
  }

  hold(cell: Cell, gesture: number): void {
    const key = this.place.keyOf(cell);
    this.starts.set(gesture, { cell, key });
    this.place.touched(key);
    this.session.selection.hold(this.stepOf(key));
  }

  stick(cell: Cell, gesture: number): void {
    this.session.selection.stick(this.stepOf(this.keyIn(cell, gesture)));
  }

  unhold(cell: Cell, gesture: number): void {
    this.session.selection.unhold(this.stepOf(this.keyIn(cell, gesture)));
  }

  extend(cell: Cell, to: Cell, gesture: number): void {
    this.session.selection.extend(this.stepOf(this.keyIn(cell, gesture)), to.step);
  }

  reach(cell: Cell): boolean {
    return this.session.selection.reachTo(this.stepOf(this.place.keyOf(cell)));
  }

  select(cell: Cell): void {
    if (!this.isOn(cell)) return;
    const key = this.place.keyOf(cell);
    this.place.touched(key);
    this.session.selection.select(this.stepOf(key));
  }

  heldStepWasTurned(): boolean {
    return this.session.selection.wasTurned();
  }

  toggle(cell: Cell): void {
    const gesture = this.session.gestureId();
    if (this.isOn(cell)) this.clear(cell, gesture);
    else this.put(cell, gesture);
    this.finish(gesture);
    flush();
  }

  private keyIn(cell: Cell, gesture: number): StepKey {
    const start = this.starts.get(gesture);
    if (start?.cell.row === cell.row && start.cell.step === cell.step) return start.key;
    return this.place.keyOf(cell);
  }

  private stepOf({ track, row, step, pitch }: StepKey): SelectedStep {
    return pitch === undefined ? { track, row, step } : { track, row, step, pitch };
  }
}
