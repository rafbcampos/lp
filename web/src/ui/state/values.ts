import type { ParamUnit, ParamView } from '../../generated/protocol.ts';
import { DRAG_SPAN_PX, FINE, type Shape, continuousKeys, steppedKeys } from './turning.ts';

export type Scale = Pick<ParamView, 'unit' | 'min' | 'max' | 'curve' | 'steps' | 'labels'>;

const MINUS = '−';
const VISIBLE_FINE_PIXELS = 4;
const MOST_DECIMALS = 3;
const THOUSAND = 1_000;
const TYPED = /^([+\-−]?)\s*(\d+(?:[.,]\d*)?|[.,]\d+)\s*([a-z%]*)$/i;
const PREFIXES: ReadonlyMap<string, number> = new Map([
  ['', 1],
  ['k', THOUSAND],
  ['m', 1 / THOUSAND],
]);
const UNIT_SYMBOLS: Record<ParamUnit, string> = {
  percent: '%',
  hertz: 'hz',
  seconds: 's',
  decibels: 'db',
  semitones: 'st',
  none: '',
};

function clamp(value: number): number {
  return Math.min(1, Math.max(0, value));
}

function isStepped(scale: Scale): scale is Scale & { readonly steps: number } {
  return scale.steps !== null && scale.steps >= 2;
}

function position(steps: number, value: number): number {
  return Math.round(clamp(value) * (steps - 1));
}

export function snapValue(scale: Scale, value: number): number {
  if (!isStepped(scale)) return clamp(value);
  return position(scale.steps, value) / (scale.steps - 1);
}

export function realValue(scale: Scale, value: number): number {
  const at = snapValue(scale, value);
  return scale.curve === 'exponential'
    ? scale.min * (scale.max / scale.min) ** at
    : scale.min + (scale.max - scale.min) * at;
}

export function stillPoint(scale: Scale): number | null {
  const goesBothWays = scale.min < 0 && scale.max > 0;
  if (!goesBothWays || scale.steps !== null || scale.curve !== 'linear') return null;
  return -scale.min / (scale.max - scale.min);
}

export function shapeOf(scale: Scale): Shape {
  if (isStepped(scale)) return { steps: scale.steps, detent: null, keys: steppedKeys(scale.steps) };
  return { steps: null, detent: stillPoint(scale), keys: continuousKeys() };
}

function slope(scale: Scale, real: number): number {
  return scale.curve === 'exponential'
    ? Math.abs(real * Math.log(scale.max / scale.min))
    : Math.abs(scale.max - scale.min);
}

function visibleMove(scale: Scale, real: number): number {
  const rate = slope(scale, real);
  if (isStepped(scale)) return rate / (scale.steps - 1);
  return (rate * FINE * VISIBLE_FINE_PIXELS) / DRAG_SPAN_PX;
}

function decimals(move: number): number {
  if (!(move > 0)) return MOST_DECIMALS;
  return Math.min(MOST_DECIMALS, Math.max(0, Math.ceil(-Math.log10(move) - 1e-9)));
}

function signed(value: number, digits: number, plus: string): string {
  const text = Math.abs(value).toFixed(digits);
  if (Number(text) === 0) return text;
  return `${value < 0 ? MINUS : plus}${text}`;
}

function withThousands(real: number, move: number, small: string, large: string, below: number): string {
  const plain = real.toFixed(decimals(move));
  if (Number(plain) < below) return `${plain} ${small}`;
  return `${(real / below).toFixed(decimals(move / below))} ${large}`;
}

const UNIT_WORDS: Record<ParamUnit, (real: number, move: number) => string> = {
  percent: (real, move) => `${signed(real, decimals(move), '')}%`,
  hertz: (real, move) => withThousands(real, move, 'Hz', 'kHz', THOUSAND),
  seconds: (real, move) =>
    real * THOUSAND < THOUSAND
      ? withThousands(real * THOUSAND, move * THOUSAND, 'ms', 's', THOUSAND)
      : `${real.toFixed(decimals(move))} s`,
  decibels: (real, move) => `${signed(real, decimals(move), '')} dB`,
  semitones: (real, move) => `${signed(real, decimals(move), '+')} st`,
  none: (real, move) => signed(real, decimals(move), ''),
};

export function formatValue(scale: Scale, value: number): string {
  if (isStepped(scale)) {
    const label = scale.labels[position(scale.steps, value)];
    if (label !== undefined) return label;
  }
  const real = realValue(scale, value);
  return UNIT_WORDS[scale.unit](real, visibleMove(scale, real));
}

function typedReal(unit: ParamUnit, typed: string): number | null {
  const found = TYPED.exec(typed);
  if (found === null) return null;
  const [, sign = '', digits = '', suffix = ''] = found;
  const lowered = suffix.toLowerCase();
  const symbol = UNIT_SYMBOLS[unit];
  const prefix =
    symbol !== '' && lowered.endsWith(symbol) ? lowered.slice(0, -symbol.length) : lowered;
  const scale = PREFIXES.get(prefix);
  if (scale === undefined) return null;
  const size = Number(digits.replace(',', '.')) * scale;
  return sign === '' || sign === '+' ? size : -size;
}

function normalisedOf(scale: Scale, real: number): number | null {
  const slack = 1e-6 * Math.abs(scale.max - scale.min);
  if (real < scale.min - slack || real > scale.max + slack) return null;
  if (scale.curve === 'exponential') {
    if (real <= 0) return null;
    return snapValue(scale, Math.log(real / scale.min) / Math.log(scale.max / scale.min));
  }
  return snapValue(scale, (real - scale.min) / (scale.max - scale.min));
}

export function parseValue(scale: Scale, text: string): number | null {
  const typed = text.trim();
  if (isStepped(scale)) {
    const named = scale.labels.findIndex((label) => label.toLowerCase() === typed.toLowerCase());
    if (named >= 0) return named / (scale.steps - 1);
  }
  const real = typedReal(scale.unit, typed);
  return real === null ? null : normalisedOf(scale, real);
}
