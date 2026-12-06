import type { SlicePart } from '../../generated/protocol.ts';
import type { Hue, Illustration, Levels, ModuleParams, Palette, Pen } from './illustration.ts';
import { NO_VOICE, emptyPalette, hueAt } from './illustration.ts';
import { NO_PLAYHEAD } from '../../generated/records.ts';
import { type PeakLevels, type Region, type Window, playedRegions, whole, xOf } from '../sample-view.ts';

export interface WaveState {
  levels: PeakLevels | null;
  window: Window;
  slices: readonly number[];
  sliced: boolean;
  parts: readonly SlicePart[];
  lit: readonly number[];
  source: ModuleParams;
  chosen: number | null;
  instrument: number;
  trim: { start: number; end: number } | null;
}

const START = 0;
const END = 1;

export function emptyWave(): WaveState {
  return {
    levels: null,
    window: whole(1),
    slices: [],
    sliced: false,
    parts: [],
    lit: [],
    source: { values: Float32Array.of(0, 1) },
    chosen: null,
    instrument: NO_VOICE,
    trim: null,
  };
}

const MARGIN = 0.08;
const HANDLE = 6;
const PLAYED: Hue = 'sage';
const MARKER: Hue = 'ochre';
const CHOSEN: Hue = 'terracotta';
const PLAYHEAD_WIDTH = 2;
const HANDLE_TOP = 0.6;
const HANDLE_FOOT = 8;
const HANDLE_LINE = 3;
const TRIM_START: Hue = 'sage';
const TRIM_END: Hue = 'ochre';

function trimOf(state: WaveState): { start: number; end: number } {
  return state.trim ?? { start: state.source.values[START] ?? 0, end: state.source.values[END] ?? 1 };
}
const RIBBON = 3;
const RIBBON_LIT = 6;
const RIBBON_ALPHA = 0.55;
const RIBBON_INSET = 3;

function inside(regions: readonly Region[], frame: number): boolean {
  return regions.some((region) => frame >= region.from && frame < region.to);
}

export class SampleWave implements Illustration<WaveState> {
  private width = 1;
  private height = 1;
  private palette: Palette = emptyPalette();
  private readonly column = new Float32Array(2);

  resize(width: number, height: number): void {
    this.width = Math.max(1, Math.round(width));
    this.height = height;
  }

  setPalette(palette: Palette): void {
    this.palette = { ...palette };
  }

  draw(ctx: Pen, state: WaveState, telemetry: Levels, _time: number): void {
    const middle = this.height / 2;
    const reach = this.height * (0.5 - MARGIN);
    ctx.clearRect(0, 0, this.width, this.height);
    ctx.lineCap = 'butt';
    ctx.globalAlpha = 1;
    ctx.setLineDash([]);
    ctx.lineWidth = 1;
    ctx.strokeStyle = this.palette.hair;
    ctx.beginPath();
    ctx.moveTo(0, middle);
    ctx.lineTo(this.width, middle);
    ctx.stroke();
    const levels = state.levels;
    if (levels !== null) this.wave(ctx, state, levels, middle, reach);
    this.markers(ctx, state);
    this.ribbons(ctx, state);
    this.handles(ctx, state);
    if (telemetry.playheadsOf === state.instrument) this.playheads(ctx, state, telemetry.playheads);
  }

  private handles(ctx: Pen, state: WaveState): void {
    const total = state.levels?.frames ?? 0;
    const part = state.sliced ? state.parts[state.chosen ?? -1] : undefined;
    if (total === 0 || (state.sliced && part === undefined)) return;
    const from = part?.first ?? 0;
    const length = (part?.end ?? total) - from;
    const { start, end } = trimOf(state);
    const top = this.height * HANDLE_TOP;
    this.bracket(ctx, xOf(state.window, from + start * length, this.width), top, TRIM_START, HANDLE_FOOT);
    this.bracket(ctx, xOf(state.window, from + end * length, this.width), top, TRIM_END, -HANDLE_FOOT);
    ctx.lineCap = 'butt';
    ctx.lineWidth = 1;
  }

  private bracket(ctx: Pen, x: number, top: number, hue: Hue, foot: number): void {
    if (x < -HANDLE_FOOT || x > this.width + HANDLE_FOOT) return;
    ctx.strokeStyle = this.palette[hue];
    ctx.lineWidth = HANDLE_LINE;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(x + foot, top);
    ctx.lineTo(x, top);
    ctx.lineTo(x, this.height - HANDLE_LINE);
    ctx.lineTo(x + foot, this.height - HANDLE_LINE);
    ctx.stroke();
  }

  private playheads(ctx: Pen, state: WaveState, heads: Uint32Array): void {
    ctx.strokeStyle = this.palette.ink;
    ctx.lineWidth = PLAYHEAD_WIDTH;
    for (const head of heads) {
      if (head === NO_PLAYHEAD) continue;
      const x = xOf(state.window, head, this.width);
      if (x < 0 || x > this.width) continue;
      ctx.beginPath();
      ctx.moveTo(x, HANDLE * 2);
      ctx.lineTo(x, this.height);
      ctx.stroke();
    }
    ctx.lineWidth = 1;
  }

  private ribbons(ctx: Pen, state: WaveState): void {
    ctx.lineCap = 'round';
    for (const part of state.parts) {
      const from = Math.max(0, xOf(state.window, part.first, this.width)) + RIBBON_INSET;
      const to = Math.min(this.width, xOf(state.window, part.end, this.width)) - RIBBON_INSET;
      if (to <= from) continue;
      const lit = state.lit.includes(part.slice);
      ctx.strokeStyle = this.palette[hueAt(part.slice)];
      ctx.lineWidth = lit ? RIBBON_LIT : RIBBON;
      ctx.globalAlpha = lit ? 1 : RIBBON_ALPHA;
      ctx.beginPath();
      ctx.moveTo(from, this.height - RIBBON_LIT);
      ctx.lineTo(to, this.height - RIBBON_LIT);
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1;
    ctx.lineCap = 'butt';
  }

  private wave(ctx: Pen, state: WaveState, levels: PeakLevels, middle: number, reach: number): void {
    const { start, end } = trimOf(state);
    const regions = playedRegions(state.slices, state.sliced, levels.frames, start, end);
    for (const played of [false, true]) {
      ctx.strokeStyle = played ? this.palette[PLAYED] : this.palette.inkSoft;
      ctx.beginPath();
      for (let x = 0; x < this.width; x++) {
        const frame = state.window.first + ((x + 0.5) / this.width) * state.window.frames;
        if (inside(regions, frame) !== played) continue;
        levels.column(state.window, x, this.width, this.column);
        const low = this.column[0] ?? 0;
        const high = this.column[1] ?? 0;
        const top = middle - high * reach;
        ctx.moveTo(x + 0.5, top);
        ctx.lineTo(x + 0.5, Math.max(middle - low * reach, top + 1));
      }
      ctx.stroke();
    }
    for (const slice of state.lit) {
      const part = state.parts[slice];
      if (part === undefined) continue;
      const from = Math.max(0, Math.floor(xOf(state.window, part.first, this.width)));
      const to = Math.min(this.width, Math.ceil(xOf(state.window, part.end, this.width)));
      ctx.strokeStyle = this.palette[hueAt(part.slice)];
      ctx.beginPath();
      for (let x = from; x < to; x++) {
        levels.column(state.window, x, this.width, this.column);
        const top = middle - (this.column[1] ?? 0) * reach;
        ctx.moveTo(x + 0.5, top);
        ctx.lineTo(x + 0.5, Math.max(middle - (this.column[0] ?? 0) * reach, top + 1));
      }
      ctx.stroke();
    }
  }

  private markers(ctx: Pen, state: WaveState): void {
    state.slices.forEach((frame, index) => {
      const x = xOf(state.window, frame, this.width);
      if (x < -HANDLE || x > this.width + HANDLE) return;
      const chosen = state.chosen === index;
      ctx.strokeStyle = this.palette[chosen ? CHOSEN : MARKER];
      ctx.lineWidth = chosen ? 3 : 2;
      ctx.beginPath();
      ctx.moveTo(x, HANDLE * 2);
      ctx.lineTo(x, this.height);
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(x, HANDLE, HANDLE - 1, 0, Math.PI * 2);
      ctx.stroke();
    });
    ctx.lineWidth = 1;
  }
}
