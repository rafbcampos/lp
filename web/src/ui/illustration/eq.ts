import type { ModuleView, ParamView } from '../../generated/protocol.ts';
import { SAMPLE_RATE } from '../../generated/records.ts';
import { realValue } from '../state/values.ts';
import { DASH, SOLID } from './curves.ts';
import { Drawing } from './drawing.ts';
import { type Levels, hueAt, type Pen } from './illustration.ts';
import { isSounding, scopeAt } from './ink.ts';

const TAU = Math.PI * 2;
const COLUMNS = 220;
const LOW_HZ = 20;
const HIGH_HZ = 20_000;
const CONTOURS = 8;
const RANGE_DB = 24;
const DECADES = [100, 1_000, 10_000];

export const eqMark = 'M3 14c4 0 4-7 8-7s4 10 7 10h3';

export interface EqBand {
  readonly frequency: ParamView;
  readonly gain: ParamView;
  readonly width: ParamView;
}

export function eqBands(module: ModuleView): EqBand[] {
  return module.params.flatMap((gain, index) => {
    const frequency = module.params[index - 1];
    const width = module.params[index + 1];
    if (!gain.main || frequency === undefined || width === undefined) return [];
    return [{ frequency, gain, width }];
  });
}

export type BandKind = 'low_shelf' | 'peak' | 'high_shelf';

export function bandKind(band: number, bands: number): BandKind {
  if (band === 0) return 'low_shelf';
  return band === bands - 1 ? 'high_shelf' : 'peak';
}

export class BandResponse {
  private b0 = 1;
  private b1 = 0;
  private b2 = 0;
  private a1 = 0;
  private a2 = 0;

  set(kind: BandKind, hz: number, gainDb: number, width: number): void {
    const omega = (TAU * Math.min(hz, SAMPLE_RATE * 0.49)) / SAMPLE_RATE;
    const alpha = Math.sin(omega) / (2 * width);
    const a = 10 ** (gainDb / 40);
    if (kind === 'peak') {
      const odd = -2 * Math.cos(omega);
      this.put(1 + alpha * a, odd, 1 - alpha * a, 1 + alpha / a, odd, 1 - alpha / a);
      return;
    }
    const side = kind === 'low_shelf' ? 1 : -1;
    const cos = Math.cos(omega) * side;
    const slope = 2 * Math.sqrt(a) * alpha;
    const above = a + 1 - (a - 1) * cos;
    const under = a + 1 + (a - 1) * cos;
    this.put(
      a * (above + slope),
      side * 2 * a * (a - 1 - (a + 1) * cos),
      a * (above - slope),
      under + slope,
      side * -2 * (a - 1 + (a + 1) * cos),
      under - slope,
    );
  }

  decibels(cos: number, sin: number): number {
    const cos2 = 2 * cos * cos - 1;
    const sin2 = 2 * sin * cos;
    const top =
      (this.b0 + this.b1 * cos + this.b2 * cos2) ** 2 + (this.b1 * sin + this.b2 * sin2) ** 2;
    const under = (1 + this.a1 * cos + this.a2 * cos2) ** 2 + (this.a1 * sin + this.a2 * sin2) ** 2;
    return 10 * Math.log10(Math.max(top / under, 1e-9));
  }

  private put(b0: number, b1: number, b2: number, a0: number, a1: number, a2: number): void {
    this.b0 = b0 / a0;
    this.b1 = b1 / a0;
    this.b2 = b2 / a0;
    this.a1 = a1 / a0;
    this.a2 = a2 / a0;
  }
}

interface DrawnBand extends EqBand {
  readonly response: BandResponse;
  readonly kind: BandKind;
}

export class EqGraphic extends Drawing {
  private readonly bands: readonly DrawnBand[];
  private readonly cos = new Float64Array(COLUMNS + 1);
  private readonly sin = new Float64Array(COLUMNS + 1);

  constructor(module: ModuleView) {
    super();
    const bands = eqBands(module);
    this.bands = bands.map((band, index) => ({
      frequency: band.frequency,
      gain: band.gain,
      width: band.width,
      response: new BandResponse(),
      kind: bandKind(index, bands.length),
    }));
    for (let column = 0; column <= COLUMNS; column++) {
      const hz = LOW_HZ * (HIGH_HZ / LOW_HZ) ** (column / COLUMNS);
      this.cos[column] = Math.cos((TAU * hz) / SAMPLE_RATE);
      this.sin[column] = Math.sin((TAU * hz) / SAMPLE_RATE);
    }
  }

  protected override paint(
    ctx: Pen,
    values: Float32Array,
    telemetry: Levels,
  ): void {
    const { width, height } = this;
    const left = width * 0.04;
    const span = width * 0.92;
    const middle = height * 0.5;
    const perDb = (height * 0.45) / RANGE_DB;

    this.pen(ctx, 'hair', 0.7, 1);
    for (let decade = 0; decade < DECADES.length; decade++) {
      const x = this.place(DECADES[decade] ?? LOW_HZ);
      this.line(ctx, x, height * 0.05, x, height * 0.95);
    }
    this.pen(ctx, 'hair', 1, 1);
    ctx.setLineDash(DASH);
    this.line(ctx, left, middle, left + span, middle);
    ctx.setLineDash(SOLID);

    for (let index = 0; index < this.bands.length; index++) {
      const band = this.bands[index];
      if (band === undefined) continue;
      const gain = realValue(band.gain, values[band.gain.param] ?? 0.5);
      band.response.set(
        band.kind,
        realValue(band.frequency, values[band.frequency.param] ?? 0.5),
        gain,
        realValue(band.width, values[band.width.param] ?? 0.5),
      );
      for (let contour = 0; contour < CONTOURS; contour++) {
        const share = 1 - contour / CONTOURS;
        this.pen(ctx, hueAt(index), contour === 0 ? 0.9 : 0.12 + share * 0.4, 1);
        ctx.beginPath();
        for (let column = 0; column <= COLUMNS; column++) {
          const db = band.response.decibels(this.cos[column] ?? 1, this.sin[column] ?? 0);
          const y = middle - db * share * perDb;
          const x = left + (column / COLUMNS) * span;
          if (column === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
      }
    }

    const alive = isSounding(telemetry) ? Math.min(1, telemetry.track * 3) : 0;
    this.pen(ctx, 'ink', 1, 2);
    ctx.beginPath();
    for (let column = 0; column <= COLUMNS; column++) {
      const share = column / COLUMNS;
      const edge = Math.min(1, Math.min(share, 1 - share) * 12);
      const y =
        middle - this.sum(column) * perDb - scopeAt(telemetry, share * 0.9) * alive * 5 * edge;
      if (column === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + share * span, y);
    }
    ctx.stroke();

    for (let index = 0; index < this.bands.length; index++) {
      const band = this.bands[index];
      if (band === undefined) continue;
      const hz = realValue(band.frequency, values[band.frequency.param] ?? 0.5);
      const x = this.place(hz);
      const db = this.sum(Math.round(((x - left) / span) * COLUMNS));
      const y = middle - db * perDb;
      this.pen(ctx, hueAt(index), 1, 1);
      this.line(ctx, x, y, x, middle);
      this.mark(ctx, index, hueAt(index), x, y + (db >= 0 ? -14 : 14));
    }
  }

  private place(hz: number): number {
    return this.width * (0.04 + (0.92 * Math.log(hz / LOW_HZ)) / Math.log(HIGH_HZ / LOW_HZ));
  }

  private sum(column: number): number {
    let total = 0;
    for (let index = 0; index < this.bands.length; index++) {
      total +=
        this.bands[index]?.response.decibels(this.cos[column] ?? 1, this.sin[column] ?? 0) ?? 0;
    }
    return total;
  }
}
