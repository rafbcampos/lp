import type { ModKind, ModuleView } from '../../generated/protocol.ts';
import { MOD_SLOTS } from '../../generated/records.ts';
import { DASH, Reals, SOLID } from './curves.ts';
import {
  emptyPalette,
  type Hue,
  type Illustration,
  type Levels,
  type ModuleGraphic,
  type ModuleParams,
  type Palette,
  type Pen,
} from './illustration.ts';
import { identities } from './identity.ts';
import { drawMarker, isSounding } from './ink.ts';
import {
  EnvelopeTrace,
  LfoTrace,
  MOST_CYCLES,
  RANDOM,
  envelopeLevel,
  fallAt,
  waveAt,
} from './motion.ts';

const ATTACK = 0;
const DECAY = 1;
const SUSTAIN = 2;
const RELEASE = 3;
const ENVELOPE_AMOUNT = 4;
const SUSTAIN_FULL = 100;

const SHAPE = 0;
const RATE = 1;
const SYNC = 2;
const LFO_AMOUNT = 3;
const FREE = 0;
const FREE_MOST_CYCLES = 8;
const SYNCED_CYCLES: readonly number[] = [1, 1, 1, 1, 2, 4, 8, 16];
const SYNCED_BEATS: readonly number[] = [0, 16, 8, 4, 4, 4, 4, 4];
const THUMB_MOST_CYCLES = 3;

const PLAIN_HUE: Hue = 'sage';
const MAX_STEP_MS = 100;
const TAU = Math.PI * 2;

const CENTRED = 1e-3;
const TURN_HINT_AWAY = 0.55;
const TURN_HINT_SIZE = 6;
const TURN_HINT_ALPHA = 0.8;
const GAUGE_ROOM = 64;
const GAUGE_BACK = 30;
const SIDE_ROOM = 40;
const MARK_ROOM = 24;
const MARK_AWAY = 13;
const THUMB_ROOM = 6;
const HOLD_SHARE = 0.22;
const FALL_POINTS = 18;
const CONTOUR_PITCH = 1 / 8;
const THUMB_PITCH = 1 / 3;

export const SLOT_AMOUNT: Readonly<Record<ModKind, number>> = {
  lfo: LFO_AMOUNT,
  envelope: ENVELOPE_AMOUNT,
};

export const lfoMark ='M3 12c2.2-9 6.8-9 9 0s6.8 9 9 0';
export const envelopeMark = 'M3 19L8 5l3.5 8h5.5l4 6';

export const FRAME_INSET_PX = 12;
export const FRAME_WIDTH_PX = 88;
export const FRAME_EDGE_PX = 8;

abstract class Plot {
  protected readonly palette: Palette = emptyPalette();
  protected readonly reals: Reals;
  protected readonly detailed: boolean;
  protected left = 0;
  protected right = 0;
  protected mid = 0;
  protected reach = 0;
  private readonly hues: Hue[] = [];
  private readonly markers: number[] = [];

  constructor(module: ModuleView, detailed: boolean) {
    this.reals = new Reals(module.params);
    this.detailed = detailed;
    const known = identities(module.params, module.params);
    module.params.forEach((param, order) => {
      this.hues[param.param] = detailed ? (known[order]?.hue ?? PLAIN_HUE) : PLAIN_HUE;
      this.markers[param.param] = known[order]?.marker ?? order;
    });
  }

  setPalette(palette: Palette): void {
    Object.assign(this.palette, palette);
  }

  place(x: number, y: number, width: number, height: number): void {
    this.left = x + (this.detailed ? GAUGE_ROOM : THUMB_ROOM);
    this.right = x + width - (this.detailed ? SIDE_ROOM : THUMB_ROOM);
    this.mid = y + height / 2;
    this.reach = Math.max(4, height / 2 - (this.detailed ? MARK_ROOM : THUMB_ROOM));
  }

  abstract paint(
    ctx: Pen,
    values: Float32Array,
    signal: number,
    sounding: boolean,
    step: number,
  ): void;

  protected ink(param: number): string {
    return this.palette[this.hues[param] ?? PLAIN_HUE];
  }

  protected pitch(): number {
    return this.detailed ? CONTOUR_PITCH : THUMB_PITCH;
  }

  protected bold(): number {
    return this.detailed ? 1.75 : 1.5;
  }

  protected segment(
    ctx: Pen,
    fromX: number,
    fromY: number,
    toX: number,
    toY: number,
  ): void {
    ctx.beginPath();
    ctx.moveTo(fromX, fromY);
    ctx.lineTo(toX, toY);
    ctx.stroke();
  }

  protected zeroLine(ctx: Pen): void {
    ctx.globalAlpha = 1;
    ctx.strokeStyle = this.palette.hair;
    ctx.lineWidth = 1;
    this.segment(ctx, this.left, this.mid, this.right, this.mid);
  }

  protected mark(
    ctx: Pen,
    param: number,
    x: number,
    y: number,
    alpha: number,
  ): void {
    ctx.globalAlpha = alpha;
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = this.ink(param);
    drawMarker(ctx, this.markers[param] ?? 0, x, y);
  }

  protected amountGauge(ctx: Pen, param: number, amount: number): void {
    const x = this.left - GAUGE_BACK;
    const pushed = this.mid - amount * this.reach;
    ctx.globalAlpha = 1;
    ctx.strokeStyle = this.palette.hair;
    ctx.lineWidth = 1;
    this.segment(ctx, x, this.mid - this.reach, x, this.mid + this.reach);
    this.segment(ctx, x - 5, this.mid, x + 5, this.mid);
    this.segment(ctx, x - 3, this.mid - this.reach, x + 3, this.mid - this.reach);
    this.segment(ctx, x - 3, this.mid + this.reach, x + 3, this.mid + this.reach);
    ctx.strokeStyle = this.ink(param);
    ctx.lineWidth = this.bold();
    this.segment(ctx, x, this.mid, x, pushed);
    this.mark(ctx, param, x, pushed, 1);
    if (Math.abs(amount) < CENTRED) this.turnEitherWay(ctx, x);
  }

  private turnEitherWay(ctx: Pen, x: number): void {
    const away = this.reach * TURN_HINT_AWAY;
    ctx.globalAlpha = TURN_HINT_ALPHA;
    ctx.lineWidth = this.bold();
    for (const way of [-1, 1]) {
      const tip = this.mid + way * away;
      const back = tip - way * TURN_HINT_SIZE;
      ctx.beginPath();
      ctx.moveTo(x - TURN_HINT_SIZE, back);
      ctx.lineTo(x, tip);
      ctx.lineTo(x + TURN_HINT_SIZE, back);
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
  }

  protected point(ctx: Pen, x: number, y: number, resting: boolean): void {
    ctx.setLineDash(SOLID);
    if (!resting && Math.abs(y - this.mid) > 1) {
      ctx.globalAlpha = 0.7;
      ctx.strokeStyle = this.palette.inkSoft;
      ctx.lineWidth = 1;
      this.segment(ctx, x, this.mid, x, y);
    }
    ctx.globalAlpha = 1;
    ctx.strokeStyle = resting ? this.palette.inkSoft : this.palette.ink;
    ctx.lineWidth = resting ? 1 : this.detailed ? 2 : 1.5;
    ctx.beginPath();
    ctx.arc(x, y, this.detailed ? 4.5 : 2.75, 0, TAU);
    ctx.stroke();
  }
}

class EnvelopePlot extends Plot {
  private readonly trace = new EnvelopeTrace();
  private peakX = 0;
  private fallX = 0;
  private holdX = 0;
  private endX = 0;

  paint(
    ctx: Pen,
    values: Float32Array,
    signal: number,
    _sounding: boolean,
    step: number,
  ): void {
    const sustain = this.reals.at(values, SUSTAIN) / SUSTAIN_FULL;
    const amount = 2 * (values[ENVELOPE_AMOUNT] ?? 0.5) - 1;
    const size = Math.abs(amount);
    const full = amount < 0 ? -this.reach : this.reach;
    this.trace.follow(signal, sustain, step);
    this.layOut(values);
    this.zeroLine(ctx);

    ctx.setLineDash(DASH);
    ctx.globalAlpha = 0.6;
    ctx.strokeStyle = this.palette.inkSoft;
    ctx.lineWidth = 1;
    this.contour(ctx, full, sustain, false);
    ctx.setLineDash(SOLID);

    ctx.lineWidth = 1;
    for (let share = this.pitch(); share < size - this.pitch() / 2; share += this.pitch()) {
      ctx.globalAlpha = 0.22 + (0.38 * share) / size;
      this.contour(ctx, full * share, sustain, true);
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = this.bold();
    this.contour(ctx, amount * this.reach, sustain, true);

    if (this.detailed) this.marks(ctx, sustain, amount);
    const level = envelopeLevel(this.trace.at, sustain);
    this.point(ctx, this.xAt(this.trace.at), this.mid - amount * this.reach * level, this.trace.at === 0);
  }

  private layOut(values: Float32Array): void {
    const across = this.right - this.left;
    const edge = this.detailed ? 6 : 2;
    const hold = across * HOLD_SHARE;
    const stage = (across - hold) / 3 - edge;
    this.peakX = this.left + edge + (values[ATTACK] ?? 0) * stage;
    this.fallX = this.peakX + edge + (values[DECAY] ?? 0) * stage;
    this.holdX = this.fallX + hold;
    this.endX = this.holdX + edge + (values[RELEASE] ?? 0) * stage;
  }

  private xAt(travel: number): number {
    if (travel <= 1) return this.left + (this.peakX - this.left) * travel;
    if (travel <= 2) return this.peakX + (this.fallX - this.peakX) * (travel - 1);
    if (travel <= 3) return this.fallX + (this.holdX - this.fallX) * (travel - 2);
    return this.holdX + (this.endX - this.holdX) * (travel - 3);
  }

  private turn(ctx: Pen, x: number, y: number, param: number): void {
    ctx.stroke();
    ctx.strokeStyle = this.ink(param);
    ctx.beginPath();
    ctx.moveTo(x, y);
  }

  private contour(
    ctx: Pen,
    height: number,
    sustain: number,
    staged: boolean,
  ): void {
    const { left, mid, peakX, fallX, holdX, endX } = this;
    const held = mid - height * sustain;
    if (staged) ctx.strokeStyle = this.ink(ATTACK);
    ctx.beginPath();
    ctx.moveTo(left, mid);
    ctx.lineTo(peakX, mid - height);
    if (staged) this.turn(ctx, peakX, mid - height, DECAY);
    for (let point = 1; point <= FALL_POINTS; point++) {
      const progress = (point / FALL_POINTS) ** 2;
      const level = sustain + (1 - sustain) * fallAt(progress);
      ctx.lineTo(peakX + (fallX - peakX) * progress, mid - height * level);
    }
    if (staged) this.turn(ctx, fallX, held, SUSTAIN);
    ctx.lineTo(holdX, held);
    if (staged) this.turn(ctx, holdX, held, RELEASE);
    for (let point = 1; point <= FALL_POINTS; point++) {
      const progress = (point / FALL_POINTS) ** 2;
      ctx.lineTo(holdX + (endX - holdX) * progress, mid - height * sustain * fallAt(progress));
    }
    ctx.stroke();
  }

  private marks(ctx: Pen, sustain: number, amount: number): void {
    const way = amount < 0 ? -1 : 1;
    const { mid, reach } = this;
    this.amountGauge(ctx, ENVELOPE_AMOUNT, amount);
    this.mark(ctx, ATTACK, this.peakX, mid - way * (reach + MARK_AWAY), 1);
    this.mark(ctx, DECAY, this.fallX, mid + way * MARK_AWAY, 1);
    this.mark(
      ctx,
      SUSTAIN,
      (this.fallX + this.holdX) / 2,
      mid - way * (reach * sustain + MARK_AWAY),
      1,
    );
    this.mark(ctx, RELEASE, this.endX, mid + way * MARK_AWAY, 1);
  }
}

class LfoPlot extends Plot {
  private readonly trace = new LfoTrace();

  paint(
    ctx: Pen,
    values: Float32Array,
    signal: number,
    sounding: boolean,
    step: number,
  ): void {
    const shape = this.reals.position(values, SHAPE);
    const sync = this.reals.position(values, SYNC);
    const amount = 2 * (values[LFO_AMOUNT] ?? 0.5) - 1;
    const size = Math.abs(amount);
    const full = amount < 0 ? -this.reach : this.reach;
    const drawn =
      sync === FREE
        ? 1 + (values[RATE] ?? 0) * (FREE_MOST_CYCLES - 1)
        : (SYNCED_CYCLES[sync] ?? 1);
    const cycles = this.detailed ? drawn : Math.min(THUMB_MOST_CYCLES, drawn);
    this.trace.follow(shape, signal, sounding, Math.max(1, Math.floor(cycles)), step);
    this.zeroLine(ctx);
    if (this.detailed) this.beats(ctx, sync);

    ctx.setLineDash(DASH);
    ctx.globalAlpha = 0.6;
    ctx.strokeStyle = this.palette.inkSoft;
    ctx.lineWidth = 1;
    this.wave(ctx, shape, cycles, full);
    ctx.setLineDash(SOLID);

    ctx.strokeStyle = this.ink(SHAPE);
    ctx.lineWidth = 1;
    for (let share = this.pitch(); share < size - this.pitch() / 2; share += this.pitch()) {
      ctx.globalAlpha = 0.22 + (0.38 * share) / size;
      this.wave(ctx, shape, cycles, full * share);
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = this.bold();
    this.wave(ctx, shape, cycles, amount * this.reach);

    if (this.detailed) this.marks(ctx, sync, cycles, amount);
    if (this.trace.resting) {
      this.point(ctx, this.left, this.mid, true);
      return;
    }
    const x = this.left + (this.trace.at / cycles) * (this.right - this.left);
    const y = this.mid - amount * this.reach * this.valueAt(shape, this.trace.at);
    this.point(ctx, x, y, false);
  }

  private valueAt(shape: number, phase: number): number {
    if (shape !== RANDOM) return waveAt(shape, phase);
    return this.trace.levels[Math.floor(phase) % MOST_CYCLES] ?? 0;
  }

  private wave(
    ctx: Pen,
    shape: number,
    cycles: number,
    height: number,
  ): void {
    const { left, right, mid } = this;
    const across = right - left;
    const stride = this.detailed ? 2 : 1;
    ctx.beginPath();
    ctx.moveTo(left, mid - height * this.valueAt(shape, 0));
    for (let x = left + stride; x <= right; x += stride) {
      ctx.lineTo(x, mid - height * this.valueAt(shape, ((x - left) / across) * cycles));
    }
    ctx.stroke();
  }

  private beats(ctx: Pen, sync: number): void {
    const beats = SYNCED_BEATS[sync] ?? 0;
    if (beats === 0) return;
    ctx.globalAlpha = 0.9;
    ctx.strokeStyle = this.ink(SYNC);
    ctx.lineWidth = 1;
    for (let beat = 0; beat <= beats; beat++) {
      const x = this.left + (beat / beats) * (this.right - this.left);
      this.segment(ctx, x, this.mid - 4, x, this.mid + 4);
    }
  }

  private marks(ctx: Pen, sync: number, cycles: number, amount: number): void {
    const { left, right, mid, reach } = this;
    const cycleEnd = left + (right - left) / cycles;
    const under = mid + reach + 10;
    const governs = sync === FREE ? RATE : SYNC;
    this.amountGauge(ctx, LFO_AMOUNT, amount);
    this.mark(ctx, SHAPE, left + 8, mid - reach - MARK_AWAY, 1);
    this.mark(ctx, SYNC, right + 18, mid, 1);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = this.ink(governs);
    ctx.lineWidth = 1.25;
    ctx.beginPath();
    ctx.moveTo(left, under - 4);
    ctx.lineTo(left, under);
    ctx.lineTo(cycleEnd, under);
    ctx.lineTo(cycleEnd, under - 4);
    ctx.stroke();
    this.mark(ctx, RATE, cycleEnd + 14, under, sync === FREE ? 1 : 0.35);
  }
}

function plotOf(kind: ModKind, module: ModuleView, detailed: boolean): Plot {
  return kind === 'lfo' ? new LfoPlot(module, detailed) : new EnvelopePlot(module, detailed);
}

class Pace {
  private last = 0;

  step(time: number): number {
    const step = this.last === 0 ? 0 : Math.min(MAX_STEP_MS, time - this.last);
    this.last = time;
    return step;
  }
}

export interface SlotPlace {
  readonly instrument: number;
  readonly slot: number;
}

function hearsOwnVoice(telemetry: Levels, instrument: number): boolean {
  return telemetry.slotsOf === instrument && isSounding(telemetry);
}

export class SlotGraphic implements ModuleGraphic {
  private readonly plot: Plot;
  private readonly place: SlotPlace;
  private readonly pace = new Pace();
  private width = 0;
  private height = 0;

  constructor(kind: ModKind, module: ModuleView, place: SlotPlace) {
    this.plot = plotOf(kind, module, true);
    this.place = place;
  }

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
    this.plot.place(0, 0, width, height);
  }

  setPalette(palette: Palette): void {
    this.plot.setPalette(palette);
  }

  draw(ctx: Pen, params: ModuleParams, telemetry: Levels, time: number): void {
    ctx.clearRect(0, 0, this.width, this.height);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    const live = hearsOwnVoice(telemetry, this.place.instrument);
    this.plot.paint(
      ctx,
      params.values,
      live ? (telemetry.slots[this.place.slot] ?? 0) : 0,
      live,
      this.pace.step(time),
    );
    ctx.globalAlpha = 1;
  }
}

export interface SlotStrip {
  instrument: number;
  readonly kinds: (ModKind | null)[];
  readonly values: readonly Float32Array[];
}

export class SlotStripGraphic implements Illustration<SlotStrip> {
  private readonly lfos: readonly Plot[];
  private readonly envelopes: readonly Plot[];
  private readonly pace = new Pace();
  private width = 0;
  private height = 0;

  constructor(lfo: ModuleView, envelope: ModuleView) {
    this.lfos = Array.from({ length: MOD_SLOTS }, () => plotOf('lfo', lfo, false));
    this.envelopes = Array.from({ length: MOD_SLOTS }, () => plotOf('envelope', envelope, false));
  }

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
    const cell = height / MOD_SLOTS;
    const tall = cell - FRAME_EDGE_PX * 2;
    for (let slot = 0; slot < MOD_SLOTS; slot++) {
      const y = slot * cell + FRAME_EDGE_PX;
      this.lfos[slot]?.place(FRAME_INSET_PX, y, FRAME_WIDTH_PX, tall);
      this.envelopes[slot]?.place(FRAME_INSET_PX, y, FRAME_WIDTH_PX, tall);
    }
  }

  setPalette(palette: Palette): void {
    for (const plot of this.lfos) plot.setPalette(palette);
    for (const plot of this.envelopes) plot.setPalette(palette);
  }

  draw(ctx: Pen, params: SlotStrip, telemetry: Levels, time: number): void {
    const step = this.pace.step(time);
    const live = hearsOwnVoice(telemetry, params.instrument);
    ctx.clearRect(0, 0, this.width, this.height);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    for (let slot = 0; slot < MOD_SLOTS; slot++) {
      const kind = params.kinds[slot] ?? null;
      const values = params.values[slot];
      if (kind === null || values === undefined) continue;
      const plot = kind === 'lfo' ? this.lfos[slot] : this.envelopes[slot];
      plot?.paint(ctx, values, live ? (telemetry.slots[slot] ?? 0) : 0, live, step);
    }
    ctx.globalAlpha = 1;
  }
}
