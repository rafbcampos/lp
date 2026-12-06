import type { Telemetry } from '../../generated/protocol.ts';
import { NO_SONG_ROW, SAMPLE_RATE, TICK_RATE_DIVISOR } from '../../generated/records.ts';

const FRAMES_PER_MS = SAMPLE_RATE / 1_000;
const RESYNC_FRAMES = SAMPLE_RATE / 10;
const DRIFT_SHARE = 0.1;

export class Clock {
  pattern = -1;
  queued = -1;
  private playing = false;
  private heard = false;
  private frame = 0;
  private frameAtZeroMs = 0;
  private tick = 0;
  private rowStart = 0;
  private tempo = 0;
  private row = NO_SONG_ROW;

  hear(telemetry: Telemetry, nowMs: number): void {
    const frameAtZeroMs = telemetry.frame - nowMs * FRAMES_PER_MS;
    const error = frameAtZeroMs - this.frameAtZeroMs;
    const snaps = !this.heard || Math.abs(error) > RESYNC_FRAMES;
    this.frameAtZeroMs += snaps ? error : error * DRIFT_SHARE;
    this.heard = true;
    this.frame = telemetry.frame;
    this.tick = telemetry.tick;
    this.rowStart = telemetry.row_start;
    this.tempo = telemetry.tempo_cbpm;
    this.playing = telemetry.playing === 1;
    this.pattern = telemetry.pattern;
    this.queued = telemetry.queued;
    this.row = telemetry.song_row;
  }

  stop(): void {
    this.heard = false;
    this.playing = false;
  }

  songRow(): number | null {
    return this.playing && this.row !== NO_SONG_ROW ? this.row : null;
  }

  position(nowMs: number, latencySeconds: number, lengthTicks: number): number | null {
    if (!this.playing || lengthTicks <= 0) return null;
    const heardFrame =
      this.frameAtZeroMs + nowMs * FRAMES_PER_MS - latencySeconds * SAMPLE_RATE - this.frame;
    const tick = this.tick + (heardFrame * this.tempo) / TICK_RATE_DIVISOR - this.rowStart;
    return Math.max(0, tick) % lengthTicks;
  }
}
