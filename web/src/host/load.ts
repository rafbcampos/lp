const QUANTA_PER_REPORT = 16;

export type Clock = () => number;

export function workletClock(): Clock {
  return typeof performance === 'undefined' ? Date.now : () => performance.now();
}

export class LoadMeter {
  private began = 0;
  private spentMs = 0;
  private availableMs = 0;
  private quanta = 0;
  private unmeasured = 0;
  private shortestMeasuredMs = Infinity;
  private readonly now: Clock;

  constructor(now: Clock) {
    this.now = now;
  }

  begin(): void {
    this.began = this.now();
  }

  end(quantumMs: number): number | null {
    const spent = this.now() - this.began;
    if (spent > 0) this.shortestMeasuredMs = Math.min(this.shortestMeasuredMs, spent);
    else this.unmeasured += 1;
    this.spentMs += spent;
    this.availableMs += quantumMs;
    this.quanta += 1;
    if (this.quanta < QUANTA_PER_REPORT) return null;
    const clockTooCoarse =
      this.unmeasured * 2 >= this.quanta &&
      this.shortestMeasuredMs !== Infinity &&
      this.shortestMeasuredMs >= quantumMs;
    const share = this.availableMs > 0 ? Math.max(0, this.spentMs / this.availableMs) : 0;
    this.spentMs = 0;
    this.availableMs = 0;
    this.quanta = 0;
    this.unmeasured = 0;
    this.shortestMeasuredMs = Infinity;
    return clockTooCoarse ? null : share;
  }
}
