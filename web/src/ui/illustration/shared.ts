import type { ParamView, ParamVisual } from '../../generated/protocol.ts';
import {
  type Response,
  Reals,
  SHELL_CUTOFF,
  SHELL_FILTER,
  SHELL_KEY_TRACK,
  SHELL_RESONANCE,
  shellFilterGain,
} from './curves.ts';
import { realValue } from '../state/values.ts';
import {
  emptyPalette,
  type Hue,
  type Levels,
  type ModuleGraphic,
  type ModuleParams,
  type Palette,
  type Pen,
} from './illustration.ts';
import { identities } from './identity.ts';
import { drawMarker, isSounding, scopeAt } from './ink.ts';

const TAU = Math.PI * 2;
const LINE_STEP_PX = 2;
const PANE_INSET = 28;
const CONTOURS = 9;
const LANE_CYCLES = 3;
const ENVELOPE_HOLD_SHARE = 0.22;
const DEPTH_RISE_SHARE = 0.08;
const DEPTH_FALL_SHARE = 0.85;
const MEASURED_DB = 36;
const RESPONSE_LOW_HZ = 20;
const RESPONSE_OCTAVES = Math.log2(1_000);

interface Member {
  readonly param: ParamView;
  readonly marker: number;
  readonly hue: Hue;
}

interface Box {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
}

interface Pane {
  readonly visual: ParamVisual;
  readonly members: readonly Member[];
  x: number;
  width: number;
}

function panesOf(all: readonly ParamView[], params: readonly ParamView[]): Pane[] {
  const known = identities(all, params);
  const panes: Pane[] = [];
  params.forEach((param, order) => {
    const { hue, marker } = known[order] ?? { hue: 'sage', marker: order };
    const member: Member = { param, marker, hue };
    const pane = panes.find((other) => other.visual === param.visual);
    if (pane === undefined) {
      panes.push({ visual: param.visual, members: [member], x: 0, width: 0 });
    } else {
      panes.splice(panes.indexOf(pane), 1, { ...pane, members: [...pane.members, member] });
    }
  });
  return panes;
}

function isStepped(member: Member): boolean {
  return member.param.steps !== null;
}

export type Wave = (param: number, values: Float32Array, phase: number) => number;

const plainWave: Wave = (_param, _values, phase) => Math.sin(phase * TAU);

export class PageGraphic implements ModuleGraphic {
  private readonly wave: Wave;
  private readonly measured: Response | undefined;
  private readonly reals: Reals;
  private readonly panes: Pane[];
  private readonly palette: Palette = emptyPalette();
  private width = 0;
  private height = 0;

  constructor(
    all: readonly ParamView[],
    params: readonly ParamView[],
    wave: Wave = plainWave,
    measured?: Response,
  ) {
    this.panes = panesOf(all, params);
    this.wave = wave;
    this.measured = measured;
    this.reals = new Reals(all);
  }

  resize(width: number, height: number): void {
    this.width = width;
    this.height = height;
    const weights = this.panes.map((pane) => Math.max(1, Math.sqrt(pane.members.length)));
    const total = weights.reduce((sum, weight) => sum + weight, 0);
    let x = 0;
    this.panes.forEach((pane, index) => {
      pane.x = x;
      pane.width = (width * (weights[index] ?? 1)) / total;
      x += pane.width;
    });
  }

  setPalette(palette: Palette): void {
    Object.assign(this.palette, palette);
  }

  draw(
    ctx: Pen,
    params: ModuleParams,
    telemetry: Levels,
    time: number,
  ): void {
    ctx.clearRect(0, 0, this.width, this.height);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    for (let i = 0; i < this.panes.length; i++) {
      const pane = this.panes[i];
      if (pane === undefined) continue;
      ctx.globalAlpha = 1;
      if (i > 0) {
        ctx.strokeStyle = this.palette.hair;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(pane.x + 0.5, 0);
        ctx.lineTo(pane.x + 0.5, this.height);
        ctx.stroke();
      }
      switch (pane.visual) {
        case 'envelope':
          this.envelope(ctx, pane, params.values, telemetry);
          break;
        case 'response':
          if (this.measured === undefined) this.response(ctx, pane, params.values);
          else this.measure(ctx, pane, params.values, this.measured);
          break;
        case 'waveform':
          this.waveform(ctx, pane, params.values, telemetry);
          break;
        case 'modulation':
          this.modulation(ctx, pane, params.values, telemetry, time);
          break;
        case 'level':
          this.level(ctx, pane, params.values, telemetry);
      }
    }
  }

  private valueOf(values: Float32Array, member: Member | undefined): number {
    return member === undefined ? 0 : (values[member.param.param] ?? 0);
  }

  private baseline(ctx: Pen, left: number, right: number, y: number): void {
    ctx.strokeStyle = this.palette.hair;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(left, y);
    ctx.lineTo(right, y);
    ctx.stroke();
  }

  private envelope(
    ctx: Pen,
    pane: Pane,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const left = pane.x + PANE_INSET;
    const right = pane.x + pane.width - PANE_INSET;
    const top = this.height * 0.16;
    const bottom = this.height * 0.84;
    this.baseline(ctx, left, right, bottom);
    const lift = isSounding(telemetry) ? Math.min(1, telemetry.track * 2.5) : 0;
    if (pane.members.length >= 4) this.stages(ctx, pane, values, { left, right, top, bottom }, lift);
    else this.depths(ctx, pane, values, { left, right, top, bottom }, lift);
  }

  private stages(ctx: Pen, pane: Pane, values: Float32Array, box: Box, lift: number): void {
    const { left, right, top, bottom } = box;
    const reach = right - left;
    const a = this.valueOf(values, pane.members[0]);
    const b = this.valueOf(values, pane.members[1]);
    const c = this.valueOf(values, pane.members[2]);
    const d = this.valueOf(values, pane.members[3]);
    const stage = (reach * (1 - ENVELOPE_HOLD_SHARE)) / 3;
    const peakX = left + 6 + a * stage;
    const fallX = peakX + 6 + b * stage;
    const floor = bottom - (bottom - top) * c;
    const holdX = fallX + reach * ENVELOPE_HOLD_SHARE;
    const endX = holdX + 6 + d * stage;
    for (let line = 0; line < CONTOURS; line++) {
      const share = 1 - line / CONTOURS;
      const height = bottom - (bottom - top) * share;
      const level = bottom - (bottom - floor) * share;
      ctx.globalAlpha = line === 0 ? 1 : 0.18 + 0.4 * share + lift * 0.3 * share;
      ctx.lineWidth = line === 0 ? 1.75 : 1;
      ctx.strokeStyle = this.palette[pane.members[0]?.hue ?? 'sage'];
      ctx.beginPath();
      ctx.moveTo(left, bottom);
      ctx.lineTo(peakX, height);
      ctx.stroke();
      ctx.strokeStyle = this.palette[pane.members[1]?.hue ?? 'sage'];
      ctx.beginPath();
      ctx.moveTo(peakX, height);
      ctx.quadraticCurveTo(peakX + (fallX - peakX) * 0.22, level, fallX, level);
      ctx.stroke();
      ctx.strokeStyle = this.palette[pane.members[2]?.hue ?? 'sage'];
      ctx.beginPath();
      ctx.moveTo(fallX, level);
      ctx.lineTo(holdX, level);
      ctx.stroke();
      ctx.strokeStyle = this.palette[pane.members[3]?.hue ?? 'sage'];
      ctx.beginPath();
      ctx.moveTo(holdX, level);
      ctx.quadraticCurveTo(holdX + (endX - holdX) * 0.22, bottom, endX, bottom);
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1.5;
    this.marker(ctx, pane.members[0], peakX, top - 14);
    this.marker(ctx, pane.members[1], fallX, floor - 14);
    this.marker(ctx, pane.members[2], (fallX + holdX) / 2, floor - 14);
    this.marker(ctx, pane.members[3], endX, bottom + 16);
  }

  private depths(ctx: Pen, pane: Pane, values: Float32Array, box: Box, lift: number): void {
    const { left, right, top, bottom } = box;
    const column = (right - left) / pane.members.length;
    pane.members.forEach((member, index) => {
      const start = left + column * index;
      const peakX = start + column * DEPTH_RISE_SHARE;
      const endX = start + column * DEPTH_FALL_SHARE;
      const depth = this.valueOf(values, member);
      ctx.strokeStyle = this.palette[member.hue];
      for (let line = 0; line < CONTOURS; line++) {
        const share = 1 - line / CONTOURS;
        const height = bottom - (bottom - top) * depth * share;
        ctx.globalAlpha = line === 0 ? 1 : 0.18 + 0.4 * share + lift * 0.3 * share;
        ctx.lineWidth = line === 0 ? 1.75 : 1;
        ctx.beginPath();
        ctx.moveTo(start, bottom);
        ctx.lineTo(peakX, height);
        ctx.quadraticCurveTo(peakX + (endX - peakX) * 0.22, bottom, endX, bottom);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      ctx.lineWidth = 1.5;
      this.marker(ctx, member, peakX, bottom - (bottom - top) * depth - 14);
    });
  }

  private response(ctx: Pen, pane: Pane, values: Float32Array): void {
    const left = pane.x + PANE_INSET;
    const right = pane.x + pane.width - PANE_INSET;
    const mid = this.height * 0.42;
    const bottom = this.height * 0.84;
    const memberOf = (id: number): Member | undefined =>
      pane.members.find((member) => member.param.param === id);
    const mode = memberOf(SHELL_FILTER);
    const cutoff = memberOf(SHELL_CUTOFF);
    const peak = memberOf(SHELL_RESONANCE);
    const tilt = memberOf(SHELL_KEY_TRACK);
    const cutoffHz = this.reals.at(values, SHELL_CUTOFF);
    const cutoffOctave = Math.log2(cutoffHz / RESPONSE_LOW_HZ);
    const resonance = this.reals.at(values, SHELL_RESONANCE) / 100;
    const kind = this.reals.position(values, SHELL_FILTER);
    this.baseline(ctx, left, right, bottom);
    ctx.setLineDash(DASH);
    this.baseline(ctx, left, right, mid);
    ctx.setLineDash(SOLID);
    const tracking = this.reals.at(values, SHELL_KEY_TRACK) / 100;
    const cutoffX = left + (right - left) * (cutoffOctave / RESPONSE_OCTAVES);
    for (let line = CONTOURS - 1; line >= 0; line--) {
      const depth = line / CONTOURS;
      const tuned = cutoffHz * 2 ** -(tracking * line * 0.32);
      ctx.globalAlpha = line === 0 ? 1 : 0.5 - depth * 0.35;
      ctx.lineWidth = line === 0 ? 1.75 : 1;
      ctx.strokeStyle = this.palette[(line === 0 ? cutoff : (peak ?? tilt))?.hue ?? 'sage'];
      ctx.beginPath();
      for (let x = left; x <= right; x += LINE_STEP_PX) {
        const hz = RESPONSE_LOW_HZ * 2 ** (((x - left) / (right - left)) * RESPONSE_OCTAVES);
        const gain = Math.max(-1.6, Math.log10(shellFilterGain(kind, hz, tuned, resonance)));
        const y = Math.min(bottom, mid - gain * this.height * 0.26 + line * this.height * 0.022);
        if (x === left) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1.5;
    this.marker(ctx, cutoff, Math.min(right, cutoffX), bottom + 16);
    this.marker(ctx, peak, Math.min(right, cutoffX), this.height * 0.08 + 8);
    this.marker(ctx, mode, left + 8, this.height * 0.08 + 8);
    this.marker(ctx, tilt, right - 8, this.height * 0.08 + 8);
  }

  private measure(
    ctx: Pen,
    pane: Pane,
    values: Float32Array,
    measured: Response,
  ): void {
    const left = pane.x + PANE_INSET;
    const span = pane.width - PANE_INSET * 2;
    const flat = this.height * 0.36;
    const bottom = this.height * 0.84;
    const perDb = (bottom - flat) / MEASURED_DB;
    this.baseline(ctx, left, left + span, bottom);
    ctx.setLineDash(DASH);
    this.baseline(ctx, left, left + span, flat);
    ctx.setLineDash(SOLID);
    for (let line = CONTOURS - 1; line >= 0; line--) {
      const member = pane.members[line % pane.members.length];
      const share = 1 - line / CONTOURS;
      ctx.globalAlpha = line === 0 ? 1 : 0.15 + share * 0.35;
      ctx.lineWidth = line === 0 ? 1.75 : 1;
      ctx.strokeStyle = this.palette[member?.hue ?? 'sage'];
      ctx.beginPath();
      for (let x = 0; x <= span; x += LINE_STEP_PX) {
        const hz = RESPONSE_LOW_HZ * 2 ** ((x / span) * RESPONSE_OCTAVES);
        let gain = 1;
        for (let index = 0; index < pane.members.length; index++) {
          const id = pane.members[index]?.param.param ?? 0;
          gain *= measured(id, values, this.reals, hz);
        }
        const db = Math.max(-MEASURED_DB, 20 * Math.log10(Math.max(gain, 1e-6)));
        const y = bottom - (MEASURED_DB + db) * perDb * share;
        if (x === 0) ctx.moveTo(left, y);
        else ctx.lineTo(left + x, y);
      }
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1.5;
    for (let index = 0; index < pane.members.length; index++) {
      const member = pane.members[index];
      if (member === undefined) continue;
      if (member.param.unit !== 'hertz') {
        this.marker(ctx, member, left + 8 + index * 26, this.height * 0.1);
        continue;
      }
      const hz = realValue(member.param, this.valueOf(values, member));
      const x = left + (span * Math.log2(hz / RESPONSE_LOW_HZ)) / RESPONSE_OCTAVES;
      this.marker(ctx, member, Math.min(left + span, x), bottom + 16);
    }
  }

  private waveform(
    ctx: Pen,
    pane: Pane,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const left = pane.x + PANE_INSET;
    const right = pane.x + pane.width - PANE_INSET;
    const lane = (this.height - 24) / pane.members.length;
    const sounding = isSounding(telemetry);
    for (let i = 0; i < pane.members.length; i++) {
      const member = pane.members[i];
      if (member === undefined) continue;
      const middle = 12 + lane * (i + 0.5);
      const reach = Math.min(90, lane * 0.36);
      ctx.globalAlpha = 1;
      this.baseline(ctx, left + 22, right, middle);
      ctx.strokeStyle = this.palette[member.hue];
      for (let line = 0; line < 4; line++) {
        ctx.globalAlpha = line === 0 ? 1 : 0.5 - line * 0.12;
        ctx.lineWidth = line === 0 ? 1.75 : 1;
        ctx.beginPath();
        for (let x = left + 22; x <= right; x += LINE_STEP_PX) {
          const share = (x - left - 22) / (right - left - 22);
          const steep = this.wave(member.param.param, values, share * LANE_CYCLES);
          const moving = sounding && line > 0 ? scopeAt(telemetry, share) * 0.25 * line : 0;
          const y = middle - (steep * (1 - line * 0.2) + moving) * reach;
          if (x === left + 22) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      ctx.lineWidth = 1.5;
      this.marker(ctx, member, left, middle);
    }
  }

  private modulation(
    ctx: Pen,
    pane: Pane,
    values: Float32Array,
    telemetry: Levels,
    time: number,
  ): void {
    const left = pane.x + PANE_INSET;
    const right = pane.x + pane.width - PANE_INSET;
    const lane = (this.height - 24) / pane.members.length;
    const beat = isSounding(telemetry) ? time / 900 : 0;
    for (let i = 0; i < pane.members.length; i++) {
      const member = pane.members[i];
      if (member === undefined) continue;
      const value = this.valueOf(values, member);
      const middle = 12 + lane * (i + 0.5);
      const steps = member.param.steps;
      const lines = steps === null ? 5 : 1 + Math.round(value * (steps - 1));
      const open = steps === null ? value : 0.7;
      ctx.strokeStyle = this.palette[member.hue];
      for (let line = 0; line < lines; line++) {
        const offset = lines === 1 ? 0 : (line / (lines - 1)) * 2 - 1;
        ctx.globalAlpha = offset === 0 ? 1 : 0.75;
        ctx.lineWidth = offset === 0 ? 1.75 : 1.25;
        ctx.beginPath();
        for (let x = left + 22; x <= right; x += LINE_STEP_PX) {
          const share = (x - left - 22) / (right - left - 22);
          const phase = share * TAU * 2 + offset * open * 1.6 + beat * offset * open;
          const y = middle - (offset * open * 0.34 * share + Math.sin(phase) * 0.13) * lane;
          if (x === left + 22) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      ctx.lineWidth = 1.5;
      this.marker(ctx, member, left, middle);
    }
  }

  private level(
    ctx: Pen,
    pane: Pane,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const top = this.height * 0.14;
    const bottom = this.height * 0.84;
    const column = (pane.width - PANE_INSET * 2) / pane.members.length;
    const half = Math.min(44, column * 0.34);
    const lift = Math.min(1, telemetry.track * 2);
    for (let i = 0; i < pane.members.length; i++) {
      const member = pane.members[i];
      if (member === undefined) continue;
      const value = this.valueOf(values, member);
      const centre = pane.x + PANE_INSET + column * (i + 0.5);
      const surface = bottom - (bottom - top) * value;
      if (isStepped(member)) {
        this.rungs(ctx, member, value, centre, half, top, bottom);
        continue;
      }
      ctx.globalAlpha = 1;
      ctx.strokeStyle = this.palette.hair;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(centre - half, top);
      ctx.lineTo(centre - half, bottom);
      ctx.lineTo(centre + half, bottom);
      ctx.lineTo(centre + half, top);
      ctx.stroke();
      ctx.strokeStyle = this.palette[member.hue];
      for (let y = bottom - 7; y > surface + 3; y -= 8) {
        const depth = (y - surface) / (bottom - top);
        const swell = lift * 4 * (1 - depth);
        ctx.globalAlpha = 0.75 - depth * 0.5;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(centre - half + 4, y);
        ctx.bezierCurveTo(centre - half / 3, y - swell, centre + half / 3, y + swell, centre + half - 4, y);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      ctx.lineWidth = 1.75;
      ctx.beginPath();
      ctx.moveTo(centre - half, surface);
      ctx.bezierCurveTo(
        centre - half / 3,
        surface - lift * 6,
        centre + half / 3,
        surface + lift * 6,
        centre + half,
        surface,
      );
      ctx.stroke();
      ctx.lineWidth = 1.5;
      this.marker(ctx, member, centre, bottom + 18);
    }
  }

  private rungs(
    ctx: Pen,
    member: Member,
    value: number,
    centre: number,
    half: number,
    top: number,
    bottom: number,
  ): void {
    const last = Math.max(1, (member.param.steps ?? 2) - 1);
    const chosen = Math.round(value * last);
    ctx.globalAlpha = 1;
    for (let rung = 0; rung <= last; rung++) {
      const y = bottom - ((bottom - top) * rung) / last;
      const on = rung === chosen;
      ctx.strokeStyle = on ? this.palette[member.hue] : this.palette.hair;
      ctx.lineWidth = on ? 2 : 1;
      ctx.beginPath();
      ctx.moveTo(centre - half, y);
      ctx.lineTo(centre + half, y);
      ctx.stroke();
    }
    ctx.lineWidth = 1.5;
    this.marker(ctx, member, centre, bottom + 18);
  }

  private marker(
    ctx: Pen,
    member: Member | undefined,
    x: number,
    y: number,
  ): void {
    if (member === undefined) return;
    ctx.strokeStyle = this.palette[member.hue];
    drawMarker(ctx, member.marker, x, y);
  }
}

const DASH: number[] = [2, 5];
const SOLID: number[] = [];
