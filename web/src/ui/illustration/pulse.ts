const RISE = 0.04;
const FALL_MS = 320;
const REFRACTORY_MS = 90;

export class Pulse {
  hits = 0;
  private level = 0;
  private since = FALL_MS;

  hear(level: number, step: number): void {
    this.since = Math.min(FALL_MS, this.since + step);
    if (level > this.level + RISE && this.since > REFRACTORY_MS) {
      this.since = 0;
      this.hits += 1;
    }
    this.level = level;
  }

  travel(): number {
    return this.since / FALL_MS;
  }

  force(): number {
    const left = 1 - this.travel();
    return left * left;
  }
}
