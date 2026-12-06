import type { ControlHints, Meter } from '../../generated/protocol.ts';

export interface PatternShape {
  readonly name: string;
  readonly bars: number;
  readonly meter: Meter;
}

export function meterName(meter: Meter): string {
  return `${meter.numerator}/${meter.denominator}`;
}

export function barsWords(hints: ControlHints, bars: number): string {
  return (bars === 1 ? hints.bar : hints.bars).replace('{count}', String(bars));
}

export function patternWords(hints: ControlHints, pattern: PatternShape): string {
  return hints.pattern
    .replace('{name}', pattern.name)
    .replace('{length}', barsWords(hints, pattern.bars))
    .replace('{meter}', meterName(pattern.meter));
}
