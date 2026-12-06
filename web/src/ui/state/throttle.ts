export type Schedule = (run: () => void) => void;

const onNextFrame: Schedule = (run) => {
  requestAnimationFrame(run);
};

export class FrameThrottle<T> {
  private waiting: { readonly value: T } | null = null;
  private inFrame = false;
  private readonly send: (value: T) => void;
  private readonly schedule: Schedule;

  constructor(send: (value: T) => void, schedule: Schedule = onNextFrame) {
    this.send = send;
    this.schedule = schedule;
  }

  push(value: T): void {
    if (this.inFrame) {
      this.waiting = { value };
      return;
    }
    this.sendInNewFrame(value);
  }

  cancel(): void {
    this.waiting = null;
  }

  finish(): void {
    const waiting = this.waiting;
    this.waiting = null;
    if (waiting !== null) this.send(waiting.value);
  }

  private sendInNewFrame(value: T): void {
    this.inFrame = true;
    this.schedule(() => {
      this.inFrame = false;
      const waiting = this.waiting;
      this.waiting = null;
      if (waiting !== null) this.sendInNewFrame(waiting.value);
    });
    this.send(value);
  }
}
