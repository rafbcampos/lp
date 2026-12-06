import type { ParamView } from '../../generated/protocol.ts';
import { SAMPLE_RATE } from '../../generated/records.ts';
import { realValue } from '../state/values.ts';

export const DASH: number[] = [2, 5];
export const SOLID: number[] = [];

export function softClip(x: number): number {
  const at = Math.min(3, Math.max(-3, x));
  return (at * (27 + at * at)) / (27 + 9 * at * at);
}

export function between(from: number, to: number, share: number): number {
  return from + (to - from) * share;
}

export function exponential(from: number, to: number, share: number): number {
  return from * (to / from) ** share;
}

export function decibels(level: number): number {
  return 20 * Math.log10(Math.max(level, 1e-6));
}

export function gainOf(db: number): number {
  return 10 ** (db / 20);
}

export type Response = (
  param: number,
  values: Float32Array,
  reals: Reals,
  hz: number,
) => number;

const LOWEST_CUTOFF_HZ = 5;
const HIGHEST_CUTOFF_SHARE = 0.49;
const HIGHEST_PROBE_SHARE = 0.4999;
const FLAT_DAMPING = Math.SQRT2;
const MOST_RESONANT_DAMPING = 0.125;

export type StateVariableOutput = 'low' | 'high' | 'band' | 'notch';

export const LADDER_RATE = SAMPLE_RATE * 2;

export function probeTan(hz: number, rate: number): number {
  return Math.tan((Math.PI * Math.min(HIGHEST_PROBE_SHARE * rate, Math.max(0, hz))) / rate);
}

export function cutoffTan(cutoff: number, rate: number): number {
  const tuned = Math.min(HIGHEST_CUTOFF_SHARE * rate, Math.max(LOWEST_CUTOFF_HZ, cutoff));
  return Math.tan((Math.PI * tuned) / rate);
}

export function dampingOf(resonance: number): number {
  return exponential(FLAT_DAMPING, MOST_RESONANT_DAMPING, Math.min(1, Math.max(0, resonance)));
}

export function stateVariableAt(w: number, damping: number, output: StateVariableOutput): number {
  const w2 = w * w;
  const under = Math.sqrt((1 - w2) * (1 - w2) + damping * damping * w2);
  if (output === 'low') return 1 / under;
  if (output === 'high') return w2 / under;
  if (output === 'band') return (damping * w) / under;
  return Math.abs(1 - w2) / under;
}

export function stateVariableGain(
  hz: number,
  cutoff: number,
  damping: number,
  output: StateVariableOutput,
): number {
  return stateVariableAt(probeTan(hz, SAMPLE_RATE) / cutoffTan(cutoff, SAMPLE_RATE), damping, output);
}

export function lowPass(hz: number, cutoff: number): number {
  return stateVariableGain(hz, cutoff, FLAT_DAMPING, 'low');
}

export function highPass(hz: number, cutoff: number): number {
  return stateVariableGain(hz, cutoff, FLAT_DAMPING, 'high');
}

export const LADDER_FEEDBACK = 4.4;
const LADDER_BASS_COMPENSATION = 0.5;

export function ladderAt(w: number, feedback: number): number {
  const w2 = w * w;
  const real = (1 - w2) * (1 - w2) - 4 * w2 + feedback;
  const imaginary = 4 * w * (1 - w2);
  const size = Math.sqrt(real * real + imaginary * imaginary);
  return (1 + LADDER_BASS_COMPENSATION * feedback) / Math.max(1e-6, size);
}

export function ladderGain(hz: number, cutoff: number, feedback: number): number {
  return ladderAt(probeTan(hz, LADDER_RATE) / cutoffTan(cutoff, LADDER_RATE), feedback);
}

export const SHELL_FILTER = 0;
export const SHELL_CUTOFF = 1;
export const SHELL_RESONANCE = 2;
export const SHELL_KEY_TRACK = 3;

const SHELL_OUTPUTS: readonly StateVariableOutput[] = ['low', 'high', 'band'];

export function shellFilterGain(kind: number, hz: number, cutoff: number, resonance: number): number {
  const output = SHELL_OUTPUTS[kind];
  return output === undefined
    ? ladderGain(hz, cutoff, LADDER_FEEDBACK * resonance)
    : stateVariableGain(hz, cutoff, dampingOf(resonance), output);
}

export class Reals {
  private readonly params: readonly ParamView[];

  constructor(all: readonly ParamView[]) {
    const params: ParamView[] = [];
    for (const param of all) params[param.param] = param;
    this.params = params;
  }

  at(values: Float32Array, id: number): number {
    const param = this.params[id];
    return param === undefined ? 0 : realValue(param, values[id] ?? param.default);
  }

  position(values: Float32Array, id: number): number {
    const steps = this.params[id]?.steps ?? 1;
    return Math.round((values[id] ?? 0) * (steps - 1));
  }
}
