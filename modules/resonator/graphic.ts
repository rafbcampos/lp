import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { Reals, lowPass } from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { scopeAt } from '../../web/src/ui/illustration/ink.ts';

const MODEL = 0;
const NOTE = 1;
const STRUCTURE = 2;
const BRIGHTNESS = 3;
const DAMPING = 4;

const PLATE = 0;
const STRINGS = 1;
const HIGHEST_STRUCTURE = 0.9995;
const HIGHEST_DAMPING = 0.8;
const PARTIALS = 14;
const LOW_HZ = 25;
const OCTAVES = 9;
const SECONDS_SHOWN = 8;
const SIXTY_DB = 6.908;
const TAIL_POINTS = 120;
const CHORDS: readonly (readonly number[])[] = [
  [-12, -0.01, 0, 0.01, 0.02, 11.98, 11.99, 12],
  [-12, -5, 0, 6.99, 7, 11.99, 12, 19],
  [-12, -5, 0, 5, 7, 11.99, 12, 17],
  [-12, -5, 0, 3, 7, 3.01, 12, 19],
  [-12, -5, 0, 3, 7, 3.01, 10, 19],
  [-12, -5, 0, 3, 14, 3.01, 10, 19],
  [-12, -5, 0, 3, 7, 3.01, 10, 17],
  [-12, -5, 0, 2, 7, 9, 16, 19],
  [-12, -5, 0, 4, 7, 11, 14, 19],
  [-12, -5, 0, 4, 7, 11, 10.99, 19],
  [-12, -5, 0, 4, 7, 11.99, 12, 19],
];

export const resonatorMark = 'M5 20V8M9 20V4M13 20V10M17 20V6M3 20h18';

function stiffness(structure: number): number {
  if (structure < 0.25) return -(0.25 - structure) * 0.25;
  if (structure < 0.3) return 0;
  if (structure < 0.9) return 0.01 * 10 ** (((structure - 0.3) / 0.6) * 2.005) - 0.01;
  const g = ((structure - 0.9) / 0.1) ** 2;
  return 1.5 - Math.cos(g * Math.PI) / 2;
}

function stringSeconds(damping: number): number {
  const lf = damping * (2 - damping);
  return 0.07 * 2 ** (lf * 8);
}

export class ChordChooser {
  private chord = 0;

  choose(control: number): number {
    const last = CHORDS.length - 1;
    const wanted = Math.min(1, Math.max(0, control)) * last;
    const hysteresis = wanted - this.chord > 0 ? -0.1 : 0.1;
    this.chord = Math.min(last, Math.floor(wanted + hysteresis + 0.5));
    return this.chord;
  }
}

export class ResonatorGraphic extends Drawing {
  private readonly chords = new ChordChooser();
  private readonly reals: Reals;
  private readonly hz = new Float64Array(PARTIALS);
  private readonly heights = new Float64Array(PARTIALS);

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(ctx: Pen, values: Float32Array, telemetry: Levels): void {
    const model = this.reals.position(values, MODEL);
    const note = this.reals.at(values, NOTE);
    const structure = (values[STRUCTURE] ?? 0) * HIGHEST_STRUCTURE;
    const brightness = values[BRIGHTNESS] ?? 0;
    const damping = (values[DAMPING] ?? 0) * HIGHEST_DAMPING;
    const root = 440 * 2 ** ((note - 69) / 12);
    const chord = this.chords.choose(values[STRUCTURE] ?? 0);
    const count = this.partials(model, root, structure, brightness, damping, chord);
    this.lines(ctx, count, root, telemetry);
    const seconds =
      model === PLATE ? (SIXTY_DB * 500 * 10 ** (4 * damping)) / Math.PI / 48_000 : stringSeconds(damping);
    this.tail(ctx, seconds);
  }

  private partials(
    model: number,
    root: number,
    structure: number,
    brightness: number,
    damping: number,
    chosen: number,
  ): number {
    if (model === STRINGS) {
      const chord = CHORDS[chosen] ?? [];
      for (let string = 0; string < chord.length; string++) {
        this.hz[string] = root * 2 ** ((chord[string] ?? 0) / 12);
        const own = damping + (string / chord.length) * (0.95 - damping);
        this.heights[string] = Math.min(1, stringSeconds(own) / stringSeconds(0.95));
      }
      return chord.length;
    }
    if (model === PLATE) {
      let stiff = stiffness(structure);
      let stretch = 1;
      const bright = brightness * brightness;
      const loss = bright * (2 - bright) * 0.85 + 0.15;
      for (let k = 0; k < PARTIALS; k++) {
        this.hz[k] = root * (k + 1) * stretch;
        this.heights[k] = loss ** k;
        stretch += stiff;
        stiff *= stiff < 0 ? 0.93 : 0.98;
      }
      return PARTIALS;
    }
    const cutoff = root * 2 ** (Math.min(84, 24 + damping * damping * 48 + brightness * brightness * 24) / 12);
    for (let k = 0; k < PARTIALS; k++) {
      this.hz[k] = root * (k + 1);
      this.heights[k] = lowPass(this.hz[k] ?? root, cutoff);
    }
    return PARTIALS;
  }

  private x(hz: number): number {
    const share = Math.log2(Math.max(LOW_HZ, hz) / LOW_HZ) / OCTAVES;
    return this.width * (0.06 + 0.88 * Math.min(1, share));
  }

  private lines(ctx: Pen, count: number, root: number, telemetry: Levels): void {
    const base = this.height * 0.66;
    const tall = this.height * 0.55;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, this.width * 0.04, base, this.width * 0.96, base);
    let brightTop = base;
    let brightX = this.x(root);
    for (let k = 0; k < count; k++) {
      const x = this.x(this.hz[k] ?? root);
      const height = tall * (this.heights[k] ?? 0) * (0.9 + 0.1 * scopeAt(telemetry, k / count));
      this.pen(ctx, k === 0 ? 'sage' : 'ochre', 0.35 + 0.65 * (this.heights[k] ?? 0), 2);
      this.line(ctx, x, base, x, base - Math.max(2, height));
      if (k === count - 1) {
        brightX = x;
        brightTop = base - height;
      }
    }
    this.mark(ctx, 0, 'sage', this.x(root), base + 12);
    this.mark(ctx, 1, 'ochre', this.x(this.hz[1] ?? root), base + 12);
    this.mark(ctx, 2, 'terracotta', brightX, brightTop - 12);
  }

  private tail(ctx: Pen, seconds: number): void {
    const left = this.width * 0.08;
    const span = this.width * 0.84;
    const base = this.height * 0.95;
    const tall = this.height * 0.14;
    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, base, left + span, base);
    this.pen(ctx, 'slate', 1, 1.75);
    ctx.beginPath();
    for (let point = 0; point <= TAIL_POINTS; point++) {
      const at = (point / TAIL_POINTS) * SECONDS_SHOWN;
      const y = base - tall * Math.exp((-SIXTY_DB * at) / seconds);
      if (point === 0) ctx.moveTo(left, y);
      else ctx.lineTo(left + (at / SECONDS_SHOWN) * span, y);
    }
    ctx.stroke();
    const shown = Math.min(1, seconds / SECONDS_SHOWN);
    this.mark(ctx, 3, 'slate', left + shown * span, base - tall * 0.5);
  }
}
