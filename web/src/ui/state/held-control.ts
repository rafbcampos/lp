import { FrameThrottle, type Schedule } from './throttle.ts';

const SETTLE_MS = 600;
const CLOSE = 1e-4;

export interface HeldControlOptions<Target> {
  readonly gestureId: () => number;
  readonly target: () => Target;
  readonly sameTarget: (a: Target, b: Target) => boolean;
  readonly mirror: () => number;
  readonly paint: (value: number) => void;
  readonly send: (value: number, gesture: number, target: Target) => void;
  readonly cancel: (gesture: number, before: number) => void;
  readonly released: () => void;
  readonly schedule?: Schedule;
}

interface Gesture<Target> {
  readonly id: number;
  readonly target: Target;
  readonly before: number;
}

interface Sending<Target> {
  readonly value: number;
  readonly gesture: Gesture<Target>;
}

type Phase = 'mirror' | 'held' | 'settling';

export class HeldControl<Target> {
  private phase: Phase = 'mirror';
  private value = 0;
  private lastSent = 0;
  private gesture: Gesture<Target> | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private readonly options: HeldControlOptions<Target>;
  private readonly throttle: FrameThrottle<Sending<Target>>;

  constructor(options: HeldControlOptions<Target>) {
    this.options = options;
    this.throttle = new FrameThrottle<Sending<Target>>(({ value, gesture }) => {
      this.lastSent = gesture.id;
      options.send(value, gesture.id, gesture.target);
    }, options.schedule);
  }

  shown(): number {
    return this.value;
  }

  begunOn(): Target | null {
    return this.gesture?.target ?? null;
  }

  begin(): void {
    clearTimeout(this.timer);
    this.throttle.finish();
    this.gesture = {
      id: this.options.gestureId(),
      target: this.options.target(),
      before: this.value,
    };
    this.phase = 'held';
  }

  set(value: number): boolean {
    if (this.phase !== 'held' || this.gesture === null) return false;
    if (value === this.value) return true;
    this.value = value;
    this.options.paint(value);
    this.throttle.push({ value, gesture: this.gesture });
    return true;
  }

  end(): void {
    if (this.phase !== 'held') return;
    this.throttle.finish();
    this.settle();
  }

  cancel(): void {
    if (this.phase !== 'held' || this.gesture === null) return;
    this.throttle.cancel();
    const { id, before } = this.gesture;
    if (this.lastSent !== id) {
      this.follow();
      return;
    }
    this.options.cancel(id, before);
    this.value = before;
    this.options.paint(before);
    this.settle();
  }

  before(): number {
    return this.gesture?.before ?? this.value;
  }

  private settle(): void {
    this.phase = 'settling';
    if (this.agrees()) this.follow();
    else {
      this.timer = setTimeout(() => {
        this.follow();
      }, SETTLE_MS);
    }
  }

  mirrorChanged(): void {
    if (this.phase === 'mirror') {
      this.value = this.options.mirror();
      this.options.paint(this.value);
    } else if (this.phase === 'settling' && this.agrees()) {
      this.follow();
    }
  }

  rejected(gesture: number | null): void {
    if (this.phase === 'mirror' || gesture === null || this.gesture?.id !== gesture) return;
    this.throttle.cancel();
    this.follow();
  }

  dispose(): void {
    clearTimeout(this.timer);
    this.throttle.finish();
    if (this.phase === 'mirror') return;
    this.phase = 'mirror';
    this.options.released();
  }

  private agrees(): boolean {
    if (this.gesture === null) return true;
    if (!this.options.sameTarget(this.gesture.target, this.options.target())) return true;
    return Math.abs(this.options.mirror() - this.value) < CLOSE;
  }

  private follow(): void {
    clearTimeout(this.timer);
    this.phase = 'mirror';
    this.value = this.options.mirror();
    this.options.released();
    this.options.paint(this.value);
  }
}
