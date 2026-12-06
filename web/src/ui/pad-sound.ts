import type { Session } from './state/session.ts';

const HEARD_AT_LEAST_MS = 700;
const PAD_SOURCE = 'pad:';

export class PadSound {
  private started = 0;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private sounding: readonly string[] = [];
  private readonly session: Session;

  constructor(session: Session) {
    this.session = session;
  }

  play(pitches: readonly number[], track: number): void {
    this.stopNow();
    const velocity = this.session.mirror.playSurface().velocity;
    this.sounding = pitches.map((pitch) => `${PAD_SOURCE}${pitch}`);
    for (const pitch of pitches) {
      this.session.press(`${PAD_SOURCE}${pitch}`, { track, row: 0, pitch, velocity });
    }
    this.started = performance.now();
  }

  ring(pitches: readonly number[], track: number): void {
    this.play(pitches, track);
    this.letGo();
  }

  letGo(): void {
    const left = HEARD_AT_LEAST_MS - (performance.now() - this.started);
    if (left <= 0) {
      this.stopNow();
      return;
    }
    this.timer = setTimeout(() => {
      this.stopNow();
    }, left);
  }

  stopNow(): void {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
    for (const source of this.sounding) this.session.release(source);
    this.sounding = [];
  }
}
