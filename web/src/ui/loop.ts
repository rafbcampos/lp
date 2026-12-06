import type { Telemetry } from '../generated/protocol.ts';
import { MOD_SLOTS, NO_PLAYHEAD, PLAYHEADS, SCOPE_FRAMES, TRACKS } from '../generated/records.ts';
import {
  type Illustration,
  type Levels,
  NO_VOICE,
  type Palette,
  type Pen,
  emptyPalette,
  readPalette,
} from './illustration/illustration.ts';
import { type Fit, type Size, fitInside } from './illustration/design.ts';
import { type MarkTrace, traceMarks } from './illustration/marks.ts';
import { Clock } from './state/clock.ts';
import { PathLevels } from './state/path-levels.ts';

const MAX_PIXEL_RATIO = 2;
const FOLLOW_MS = 40;
const STALE_MS = 250;
const MAX_STEP_MS = 100;
const UNFITTED: Fit = { scale: 1, x: 0, y: 0 };

interface Surface {
  frame(pixelRatio: number, levels: Levels, time: number): void;
  restyle(): void;
  dispose(): void;
}

export interface Hears {
  readonly track: (levels: Levels) => number;
  readonly key: (levels: Levels) => number;
}

export type Redraw<Params> = (params: Params, pen: Pen) => void;

export interface TracedMarks<Params> {
  readonly trace: MarkTrace;
  readonly redrawWith: (redraw: Redraw<Params>) => void;
}

export type FrameWatcher = (levels: Levels, time: number) => void;

function risingCrossing(samples: Float32Array): number {
  const half = samples.length / 2;
  for (let i = 1; i < half; i++) {
    if ((samples[i - 1] ?? 0) < 0 && (samples[i] ?? 0) >= 0) return i;
  }
  return 0;
}

export class FrameLoop {
  readonly clock = new Clock();
  readonly path = new PathLevels();
  private readonly surfaces: Surface[] = [];
  private readonly watchers: FrameWatcher[] = [];
  private readonly targets = new Float32Array(TRACKS);
  private readonly levels: Levels = {
    peakLeft: 0,
    peakRight: 0,
    peak: 0,
    voices: 0,
    track: 0,
    key: 0,
    tracks: new Float32Array(TRACKS),
    slots: new Float32Array(MOD_SLOTS),
    slotsOf: NO_VOICE,
    scope: new Float32Array(SCOPE_FRAMES),
    scopeStart: 0,
    meter: null,
    playheads: new Uint32Array(PLAYHEADS).fill(NO_PLAYHEAD),
    playheadsOf: NO_VOICE,
    stages: this.path.shown,
  };
  private focus = 0;
  private targetLeft = 0;
  private targetRight = 0;
  private targetMeter: number | null = null;
  private heardAt = 0;
  private last = 0;
  private handle = 0;

  private readonly focused: Hears = {
    track: (levels) => levels.tracks[this.focus] ?? 0,
    key: (levels) => levels.tracks[this.focus] ?? 0,
  };

  private readonly frame = (time: number): void => {
    this.handle = requestAnimationFrame(this.frame);
    const step = this.last === 0 ? 0 : Math.min(MAX_STEP_MS, time - this.last);
    this.last = time;

    const levels = this.levels;
    const live = performance.now() - this.heardAt < STALE_MS;
    const follow = 1 - Math.exp(-step / FOLLOW_MS);
    levels.peakLeft += ((live ? this.targetLeft : 0) - levels.peakLeft) * follow;
    levels.peakRight += ((live ? this.targetRight : 0) - levels.peakRight) * follow;
    levels.peak = Math.max(levels.peakLeft, levels.peakRight);
    const meter = live ? this.targetMeter : null;
    const shown = levels.meter ?? meter;
    levels.meter = meter === null || shown === null ? null : shown + (meter - shown) * follow;
    for (let i = 0; i < levels.tracks.length; i++) {
      const level = levels.tracks[i] ?? 0;
      levels.tracks[i] = level + ((live ? (this.targets[i] ?? 0) : 0) - level) * follow;
    }
    this.path.advance(step, live);
    if (!live) {
      levels.voices = 0;
      levels.slots.fill(0);
      levels.slotsOf = NO_VOICE;
      levels.playheads.fill(NO_PLAYHEAD);
      levels.playheadsOf = NO_VOICE;
      this.clock.stop();
    }

    const pixelRatio = Math.min(window.devicePixelRatio, MAX_PIXEL_RATIO);
    for (let i = 0; i < this.surfaces.length; i++) {
      this.surfaces[i]?.frame(pixelRatio, levels, time);
    }
    for (let i = 0; i < this.watchers.length; i++) {
      this.watchers[i]?.(levels, time);
    }
  };

  hear(telemetry: Telemetry): void {
    const now = performance.now();
    this.targetLeft = telemetry.peak_left;
    this.targetRight = telemetry.peak_right;
    this.targetMeter = telemetry.metered === 1 ? telemetry.meter : null;
    this.levels.voices = telemetry.active_voices;
    this.targets.set(telemetry.track_peaks);
    this.levels.slots.set(telemetry.mod_slots);
    this.levels.slotsOf = telemetry.mod_instrument;
    this.levels.playheads.set(telemetry.playheads);
    this.levels.playheadsOf = telemetry.playhead_instrument;
    this.path.hear(telemetry);
    this.heardAt = now;
    this.clock.hear(telemetry, now);
  }

  hearScope(samples: Float32Array): void {
    this.levels.scope.set(samples);
    this.levels.scopeStart = risingCrossing(samples);
  }

  setFocus(track: number): void {
    this.focus = track;
  }

  mount<Params>(
    canvas: HTMLCanvasElement,
    illustration: Illustration<Params>,
    params: Params,
    hears: Hears = this.focused,
    design?: Size,
    marks?: TracedMarks<Params>,
  ): () => void {
    const ctx = canvas.getContext('2d');
    if (ctx === null) throw new Error('Canvas 2D is not available');
    const heard = this.levels;
    let drawnAt = 0;
    if (marks !== undefined) {
      traceMarks(ctx, marks.trace);
      marks.redrawWith((probed, pen) => {
        heard.track = hears.track(heard);
        heard.key = hears.key(heard);
        illustration.draw(pen, probed, heard, drawnAt);
      });
    }

    const palette: Palette = emptyPalette();
    const box = canvas.getBoundingClientRect();
    let width = box.width;
    let height = box.height;
    let sizedFor = 0;
    let resized = true;
    let fit: Fit = UNFITTED;

    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        width = entry.contentRect.width;
        height = entry.contentRect.height;
        resized = true;
      }
    });
    observer.observe(canvas);

    const surface: Surface = {
      frame(pixelRatio, levels, time) {
        if (resized || pixelRatio !== sizedFor) {
          resized = false;
          sizedFor = pixelRatio;
          canvas.width = Math.round(width * pixelRatio);
          canvas.height = Math.round(height * pixelRatio);
          illustration.resize(design?.width ?? width, design?.height ?? height);
          fit = design === undefined ? UNFITTED : fitInside({ width, height }, design);
        }
        if (canvas.width === 0 || canvas.height === 0) return;
        if (design !== undefined) {
          ctx.setTransform(1, 0, 0, 1, 0, 0);
          ctx.clearRect(0, 0, canvas.width, canvas.height);
        }
        const scale = pixelRatio * fit.scale;
        ctx.setTransform(scale, 0, 0, scale, fit.x * pixelRatio, fit.y * pixelRatio);
        levels.track = hears.track(levels);
        levels.key = hears.key(levels);
        marks?.trace.begin(fit.scale, fit.x, fit.y);
        drawnAt = time;
        illustration.draw(ctx, params, levels, time);
      },
      restyle() {
        readPalette(canvas, palette);
        illustration.setPalette(palette);
      },
      dispose() {
        observer.disconnect();
      },
    };
    surface.restyle();
    this.surfaces.push(surface);

    return () => {
      const index = this.surfaces.indexOf(surface);
      if (index !== -1) this.surfaces.splice(index, 1);
      surface.dispose();
    };
  }

  watch(watcher: FrameWatcher): () => void {
    this.watchers.push(watcher);
    return () => {
      const index = this.watchers.indexOf(watcher);
      if (index !== -1) this.watchers.splice(index, 1);
    };
  }

  restyle(): void {
    for (const surface of this.surfaces) surface.restyle();
  }

  start(): () => void {
    this.handle = requestAnimationFrame(this.frame);
    return () => {
      cancelAnimationFrame(this.handle);
      this.last = 0;
    };
  }
}
