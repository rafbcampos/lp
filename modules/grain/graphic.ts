import type { ModuleView } from '../../web/src/generated/protocol.ts';
import { Reals } from '../../web/src/ui/illustration/curves.ts';
import { Drawing } from '../../web/src/ui/illustration/drawing.ts';
import type { Levels, Pen } from '../../web/src/ui/illustration/illustration.ts';
import { scopeAt } from '../../web/src/ui/illustration/ink.ts';

const POSITION = 0;
const SIZE = 1;
const DENSITY = 2;
const TEXTURE = 3;
const PITCH = 4;
const FREEZE = 5;

const BUFFER_SECONDS = 3;
const SHORTEST_GRAIN_SECONDS = 1_024 / 32_000;
const MOST_GRAINS = 32;
const SPARSEST_OVERLAP = 0.3;
const OVERLAP_SPAN = 2.12;
const REGULAR_UNTIL = 0.47;
const WINDOW_UNTIL = 0.75;
const GRAINS_DRAWN = 12;
const GRAIN_POINTS = 24;
const SCATTER = [0.13, 0.71, 0.42, 0.93, 0.27, 0.58, 0.05, 0.84, 0.36, 0.66, 0.19, 0.49];

export const grainMark = 'M3 16a3 3 0 0 1 6 0M8 12a3 3 0 0 1 6 0M14 16a3 3 0 0 1 6 0M3 20h18';

function overlap(density: number): number {
  const sparsest = REGULAR_UNTIL - SPARSEST_OVERLAP / OVERLAP_SPAN;
  const share = density < 0.5 ? 1 - density / 0.5 : (density - 0.5) / 0.5;
  return SPARSEST_OVERLAP + share * sparsest * OVERLAP_SPAN;
}

function windowAt(share: number, texture: number): number {
  const shape = texture < WINDOW_UNTIL ? texture * 1.333 : 1;
  const rise = share < 0.5 ? share * 2 : 2 - share * 2;
  if (shape < 0.5) return Math.min(1, rise * (0.5 / (shape + 0.01)));
  const smooth = (1 - Math.cos(Math.PI * rise)) / 2;
  return rise + (shape - 0.5) * 2 * (smooth - rise);
}

export class GrainGraphic extends Drawing {
  private readonly reals: Reals;

  constructor(module: ModuleView) {
    super();
    this.reals = new Reals(module.params);
  }

  protected override paint(ctx: Pen, values: Float32Array, telemetry: Levels): void {
    const position = values[POSITION] ?? 0;
    const size = values[SIZE] ?? 0;
    const density = values[DENSITY] ?? 0;
    const texture = values[TEXTURE] ?? 0;
    const semitones = this.reals.at(values, PITCH);
    const frozen = this.reals.position(values, FREEZE) === 1;
    const { width, height } = this;
    const left = width * 0.06;
    const span = width * 0.88;
    const base = height * 0.78;
    const tall = height * 0.5;

    this.pen(ctx, 'hair', 1, 1);
    this.line(ctx, left, base, left + span, base);
    this.pen(ctx, frozen ? 'slate' : 'hair', 1, frozen ? 2 : 1);
    this.line(ctx, left + span, base + 6, left + span, base - tall - 6);

    const grainSeconds = SHORTEST_GRAIN_SECONDS * 2 ** (size * 4);
    const grainWidth = (span * grainSeconds) / BUFFER_SECONDS;
    const readAt = left + span * (1 - position) - grainWidth;
    const count = Math.max(1, Math.min(GRAINS_DRAWN, Math.round(MOST_GRAINS * overlap(density) ** 3)));
    const random = density >= 0.5;
    const lean = Math.max(-1, Math.min(1, semitones / 24));
    for (let grain = 0; grain < count; grain++) {
      const order = random ? (SCATTER[grain] ?? 0) : grain / count;
      const lift = order * 0.35;
      const x = readAt + (random ? ((SCATTER[(grain + 5) % GRAINS_DRAWN] ?? 0) - 0.5) * grainWidth * 0.6 : 0);
      const y = base - tall * lift;
      this.pen(ctx, grain === 0 ? 'ochre' : 'terracotta', 0.4 + 0.6 * (1 - lift), 1.75);
      ctx.beginPath();
      for (let point = 0; point <= GRAIN_POINTS; point++) {
        const share = point / GRAIN_POINTS;
        const life = 1 + 0.25 * scopeAt(telemetry, share * 0.5);
        const px = x + share * grainWidth;
        const py = y - tall * 0.45 * windowAt(share, texture) * life + lean * (share - 0.5) * tall * 0.3;
        if (point === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.stroke();
    }

    if (texture > WINDOW_UNTIL) {
      const haze = (texture - WINDOW_UNTIL) * 4;
      this.pen(ctx, 'slate', 0.25 + 0.5 * haze, 1);
      this.dot(ctx, readAt + grainWidth / 2, base - tall * 0.55, grainWidth * (0.3 + 0.4 * haze));
    }

    this.pen(ctx, 'sage', 1, 2);
    this.line(ctx, readAt + grainWidth, base + 8, readAt + grainWidth, base - 4);
    this.mark(ctx, 0, 'sage', readAt + grainWidth, base + 18);
    this.mark(ctx, 1, 'ochre', readAt + grainWidth / 2, base - tall * 0.5 - 14);
    this.mark(ctx, 2, 'terracotta', readAt - 14, base - tall * 0.2);
    this.mark(ctx, 3, 'slate', readAt + grainWidth + 14, base - tall * 0.3);
  }
}
