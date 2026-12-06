import { KeyTurn } from './key-turn.ts';
import { type Shape, Turning, WHEEL_PER_DRAG, type WheelLike, keyMove, wheelPixels } from './turning.ts';

const FINGER_TAP_PX = 4;
const MOUSE = 'mouse';
const DOUBLE_TAP_MS = 350;
const BURST_IDLE_MS = 400;

export interface Turned {
  begin(): void;
  set(value: number): void;
  end(): void;
  cancel(): void;
  shown(): number;
}

export interface Press {
  readonly pointerId: number;
  readonly pointerType: string;
  readonly clientX: number;
  readonly clientY: number;
  readonly shiftKey: boolean;
  readonly timeStamp: number;
  readonly button: number;
}

export interface KeyPress {
  readonly key: string;
  readonly shiftKey: boolean;
}

export type Axis = 'vertical' | 'both';

export interface DragWay {
  share(across: number, down: number, at: number): number;
}
export type Wait = (run: () => void, ms: number) => () => void;

export interface TurnGestureOptions {
  readonly turned: Turned;
  readonly shape: () => Shape;
  readonly dragSpanPx: () => number;
  readonly axis: Axis;
  readonly reset: () => number | null;
  readonly tapped: (onValue: boolean, time: number) => boolean;
  readonly fineChanged: (fine: boolean) => void;
  readonly wait?: Wait;
}

interface Grip {
  readonly pointer: number;
  readonly startX: number;
  readonly startY: number;
  readonly onValue: boolean;
  readonly tapSlop: number;
  readonly way: DragWay | null;
  lastX: number;
  lastY: number;
  farthest: number;
}

const waitFor: Wait = (run, ms) => {
  const timer = setTimeout(run, ms);
  return () => {
    clearTimeout(timer);
  };
};

export class TurnGesture {
  private grip: Grip | null = null;
  private readonly fingers = new Set<number>();
  private burst: (() => void) | null = null;
  private fine = false;
  private lastTap = Number.NEGATIVE_INFINITY;
  private readonly turning: Turning;
  private readonly keys: KeyTurn;
  private readonly options: TurnGestureOptions;
  private readonly wait: Wait;

  constructor(options: TurnGestureOptions) {
    this.options = options;
    this.wait = options.wait ?? waitFor;
    this.turning = new Turning(options.shape);
    this.keys = new KeyTurn(options.turned);
  }

  gripped(): boolean {
    return this.grip !== null;
  }

  down(event: Press, onValue: boolean, way: DragWay | null = null): boolean {
    if (this.grip !== null) {
      if (event.pointerId !== this.grip.pointer) this.fingers.add(event.pointerId);
      return false;
    }
    if (event.button !== 0) return false;
    this.settle();
    this.grip = {
      pointer: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      onValue,
      tapSlop: event.pointerType === MOUSE ? 0 : FINGER_TAP_PX,
      way,
      lastX: event.clientX,
      lastY: event.clientY,
      farthest: 0,
    };
    this.options.turned.begin();
    this.turning.place(this.options.turned.shown());
    return true;
  }

  move(event: Press): void {
    const { grip } = this;
    if (grip === null || grip.pointer !== event.pointerId) return;
    const rise = grip.lastY - event.clientY;
    const across = event.clientX - grip.lastX;
    grip.lastX = event.clientX;
    grip.lastY = event.clientY;
    grip.farthest = Math.max(
      grip.farthest,
      Math.hypot(event.clientX - grip.startX, event.clientY - grip.startY),
    );
    this.showFine(event.shiftKey || this.fingers.size > 0);
    this.options.turned.set(this.turning.turn(this.shareOf(grip.way, across, rise), this.fine));
  }

  up(event: Press): void {
    if (this.fingers.delete(event.pointerId)) return;
    const grip = this.release(event);
    if (grip === null) return;
    if (grip.farthest > grip.tapSlop) {
      this.options.turned.end();
      return;
    }
    this.options.turned.cancel();
    this.tap(event.timeStamp, grip.onValue);
  }

  cancel(event: Pick<Press, 'pointerId'>): void {
    if (this.fingers.delete(event.pointerId)) return;
    if (this.release(event) !== null) this.options.turned.cancel();
  }

  lost(event: Pick<Press, 'pointerId'>): void {
    if (this.release(event) !== null) this.options.turned.end();
  }

  wheel(event: WheelLike): boolean {
    if (this.grip !== null) return true;
    const pixels = wheelPixels(event);
    if (pixels === 0) return false;
    this.turnBy(pixels / (this.options.dragSpanPx() * WHEEL_PER_DRAG), event.shiftKey);
    return true;
  }

  turnBy(share: number, fine: boolean): void {
    if (this.grip !== null) return;
    this.keys.releaseAll();
    if (this.burst === null) {
      this.options.turned.begin();
      this.turning.place(this.options.turned.shown());
    } else {
      this.burst();
    }
    this.burst = this.wait(() => {
      this.burst = null;
      this.showFine(false);
      this.options.turned.end();
    }, BURST_IDLE_MS);
    this.showFine(fine);
    this.options.turned.set(this.turning.turn(share, fine));
  }

  key(event: KeyPress): boolean {
    if (this.grip !== null) return false;
    const move = keyMove(event.key, event.shiftKey, this.options.shape());
    if (move === null) return false;
    this.settleBurst();
    this.keys.press(event.key);
    this.turning.place(this.options.turned.shown());
    if (move.type === 'place') {
      this.turning.place(move.value);
      this.options.turned.set(this.turning.value());
    } else {
      this.options.turned.set(this.turning.nudge(move.share));
    }
    return true;
  }

  keyUp(key: string): void {
    this.keys.release(key);
  }

  place(value: number): void {
    this.settle();
    this.turning.place(value);
    this.options.turned.begin();
    this.options.turned.set(this.turning.value());
    this.options.turned.end();
  }

  settle(): void {
    this.keys.releaseAll();
    this.settleBurst();
  }

  private settleBurst(): void {
    const { burst } = this;
    if (burst === null) return;
    burst();
    this.burst = null;
    this.showFine(false);
    this.options.turned.end();
  }

  private shareOf(way: DragWay | null, across: number, rise: number): number {
    if (way !== null) return way.share(across, -rise, this.options.turned.shown());
    const pixels = this.options.axis === 'both' ? rise + across : rise;
    return pixels / this.options.dragSpanPx();
  }

  private release(event: Pick<Press, 'pointerId'>): Grip | null {
    const { grip } = this;
    if (grip === null || grip.pointer !== event.pointerId) return null;
    this.grip = null;
    this.fingers.clear();
    this.showFine(false);
    return grip;
  }

  private tap(time: number, onValue: boolean): void {
    if (this.options.tapped(onValue, time)) return;
    const reset = this.options.reset();
    if (reset !== null && time - this.lastTap < DOUBLE_TAP_MS) {
      this.lastTap = Number.NEGATIVE_INFINITY;
      this.place(reset);
      return;
    }
    this.lastTap = time;
  }

  private showFine(fine: boolean): void {
    if (fine === this.fine) return;
    this.fine = fine;
    this.options.fineChanged(fine);
  }
}
