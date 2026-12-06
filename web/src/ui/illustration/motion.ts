export const SINE = 0;
export const TRIANGLE = 1;
export const SAW = 2;
export const SQUARE = 3;
export const RANDOM = 4;

export const MOST_CYCLES = 16;

const TAU = Math.PI * 2;
const SILENT_LEVEL = 1e-4;
const LN_OF_SILENT_LEVEL = Math.log(SILENT_LEVEL);
const QUIET = 0.002;
const FOLLOW_MS = 40;
const WRAP = 0.25;
const SLIGHTLY_BACK = 0.75;

const ATTACK_ENDS = 1;
const DECAY_ENDS = 2;
const HOLD_ENDS = 3;

const UNHEARD_PLACES: readonly number[] = [
  0.55, -0.3, 0.85, -0.7, 0.2, -0.9, 0.4, -0.15, 0.7, -0.5, 0.1, 0.95, -0.8, 0.3, -0.4, 0.6,
];

function fraction(value: number): number {
  return value - Math.floor(value);
}

function ease(step: number): number {
  return 1 - Math.exp(-step / FOLLOW_MS);
}

export function waveAt(shape: number, phase: number): number {
  const at = fraction(phase);
  switch (shape) {
    case SINE:
      return Math.sin(TAU * at);
    case TRIANGLE:
      return 1 - 4 * Math.abs(fraction(at + 0.25) - 0.5);
    case SAW:
      return 1 - 2 * at;
    case SQUARE:
      return at < 0.5 ? 1 : -1;
    default:
      return 0;
  }
}

export function phaseOf(shape: number, value: number, rising: boolean): number {
  const heard = Math.min(1, Math.max(-1, value));
  switch (shape) {
    case SINE: {
      const quarter = Math.asin(heard) / TAU;
      return rising ? fraction(quarter) : 0.5 - quarter;
    }
    case TRIANGLE:
      return rising ? fraction(heard / 4) : 0.5 - heard / 4;
    case SAW:
      return (1 - heard) / 2;
    case SQUARE:
      return heard >= 0 ? 0.25 : 0.75;
    default:
      return 0.5;
  }
}

export function fallAt(progress: number): number {
  return Math.exp(LN_OF_SILENT_LEVEL * progress);
}

function fallenTo(share: number): number {
  const progress = Math.log(Math.max(SILENT_LEVEL, share)) / LN_OF_SILENT_LEVEL;
  return Math.min(1, Math.max(0, progress));
}

export function envelopeTravel(level: number, rising: boolean, sustain: number): number {
  if (level <= QUIET) return 0;
  if (rising) return Math.min(ATTACK_ENDS, level);
  if (level > sustain + QUIET) return ATTACK_ENDS + fallenTo((level - sustain) / (1 - sustain));
  if (level >= sustain - QUIET) return DECAY_ENDS;
  return HOLD_ENDS + fallenTo(level / sustain);
}

export function envelopeLevel(travel: number, sustain: number): number {
  if (travel <= ATTACK_ENDS) return Math.max(0, travel);
  if (travel <= DECAY_ENDS) return sustain + (1 - sustain) * fallAt(travel - ATTACK_ENDS);
  if (travel <= HOLD_ENDS) return sustain;
  return sustain * fallAt(travel - HOLD_ENDS);
}

class Heading {
  rising = true;
  moved = 0;
  private heard = 0;

  hear(value: number): void {
    this.moved = value - this.heard;
    if (this.moved > QUIET) this.rising = true;
    else if (this.moved < -QUIET) this.rising = false;
    this.heard = value;
  }

  forget(): void {
    this.rising = true;
    this.moved = 0;
    this.heard = 0;
  }
}

export class EnvelopeTrace {
  at = 0;
  private readonly heading = new Heading();

  follow(level: number, sustain: number, step: number): void {
    this.heading.hear(level);
    const to = envelopeTravel(level, this.heading.rising, sustain);
    this.at = to < this.at ? to : this.at + (to - this.at) * ease(step);
  }
}

export class LfoTrace {
  at = 0;
  resting = true;
  readonly levels = Float32Array.from(UNHEARD_PLACES);
  private readonly heading = new Heading();
  private phase = 0;
  private cycle = 0;

  follow(shape: number, value: number, sounding: boolean, span: number, step: number): void {
    if (!sounding && value === 0) {
      this.rest();
      return;
    }
    const first = this.resting;
    this.resting = false;
    this.heading.hear(value);
    const phase = shape === RANDOM ? 0.5 : phaseOf(shape, value, this.heading.rising);
    const began =
      shape === RANDOM ? Math.abs(this.heading.moved) > QUIET : phase < this.phase - WRAP;
    if (began && !first) this.cycle += 1;
    this.cycle %= span;
    this.phase = phase;
    if (shape === RANDOM) this.levels[this.cycle] = value;
    const to = this.cycle + phase;
    if (first) {
      this.at = to;
      return;
    }
    const ahead = fraction((to - this.at) / span) * span;
    const gap = ahead > span * SLIGHTLY_BACK ? ahead - span : ahead;
    this.at = fraction((this.at + gap * ease(step)) / span) * span;
  }

  private rest(): void {
    this.resting = true;
    this.at = 0;
    this.phase = 0;
    this.cycle = 0;
    this.heading.forget();
  }
}
