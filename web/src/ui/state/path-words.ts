import type { ChainAddress, EffectsWords, ModuleCost } from '../../generated/protocol.ts';
import { type Reading, WORTH_SAYING_DB } from './path-levels.ts';

const FULLY_WET = 1;
const SHARED_FROM = 2;
const LOAD_FOLLOW_MS = 900;
const COST_BARS: Readonly<Record<ModuleCost, number>> = { light: 1, medium: 2, heavy: 3 };

export type Filled = Readonly<Record<string, string>>;

export function fill(template: string, values: Filled): string {
  return template.replace(/\{(\w+)\}/g, (blank, key: string) => values[key] ?? blank);
}

export interface Placed {
  readonly chain: ChainAddress['type'];
  readonly slot: number;
  readonly before: string | null;
  readonly after: string | null;
}

export interface SlotSaid extends Placed {
  readonly name: string;
  readonly teaches: string;
  readonly bypass: boolean;
  readonly wet: number;
  readonly cost: ModuleCost;
  readonly tracksWithIt: number;
  readonly reading: Reading;
}

function sourceOf(words: EffectsWords, chain: ChainAddress['type']): string {
  if (chain === 'track') return words.from_track;
  return chain === 'bus' ? words.from_bus : words.from_master;
}

export function orderWords(words: EffectsWords, placed: Placed): string {
  return fill(words.order, {
    place: words.places[placed.slot] ?? String(placed.slot + 1),
    before: placed.before ?? sourceOf(words, placed.chain),
    after: placed.after ?? words.to_eq,
  });
}

function decibelsOf(change: number): string {
  return String(Math.round(Math.abs(change)));
}

export function levelWords(words: EffectsWords, reading: Reading): string {
  if (reading.mark === 'hot') return words.hot;
  if (reading.starved) return words.starved;
  if (reading.mark === 'silent') return words.silent;
  if (reading.change <= -WORTH_SAYING_DB) {
    return fill(words.quieter, { db: decibelsOf(reading.change) });
  }
  if (reading.change >= WORTH_SAYING_DB) {
    return fill(words.louder, { db: decibelsOf(reading.change) });
  }
  return '';
}

export function costWords(words: EffectsWords, cost: ModuleCost): string {
  return fill(words.cost, { cost: words[cost] });
}

export function costBars(cost: ModuleCost): number {
  return COST_BARS[cost];
}

export function isWorthSharing(cost: ModuleCost, tracksWithIt: number): boolean {
  return cost !== 'light' && tracksWithIt >= SHARED_FROM;
}

function sounds(said: string[]): string {
  return said.filter((sentence) => sentence !== '').join(' ');
}

export function slotWords(words: EffectsWords, slot: SlotSaid): string {
  const lost = slot.reading.mark === 'silent' || slot.reading.mark === 'quiet';
  const state = slot.bypass
    ? [words.bypassed]
    : [
        levelWords(words, slot.reading),
        lost && !slot.reading.starved && slot.wet >= FULLY_WET ? words.fully_wet : '',
      ];
  return sounds([
    fill(words.named, { name: slot.name, teaches: slot.teaches }),
    orderWords(words, slot),
    ...state,
    isWorthSharing(slot.cost, slot.tracksWithIt)
      ? fill(words.shared, { name: slot.name, count: String(slot.tracksWithIt) })
      : costWords(words, slot.cost),
  ]);
}

export function stageWords(words: EffectsWords, about: string, reading: Reading): string {
  return sounds([about, levelWords(words, reading)]);
}

export interface LoadLimits {
  readonly near: number;
  readonly shedsFrom: number;
}

export function isNearLimit(load: number, limits: LoadLimits): boolean {
  return load >= limits.near;
}

export function loadPercent(load: number): number {
  return Math.round(load * 100);
}

export function loadWords(words: EffectsWords, load: number | null, limits: LoadLimits): string {
  if (load === null) return words.load_unmeasured;
  return sounds([
    fill(words.load_about, { percent: String(loadPercent(load)) }),
    isNearLimit(load, limits) ? words.load_near : '',
  ]);
}

export function followLoad(shown: number, measured: number, stepMs: number): number {
  if (shown <= 0) return measured;
  return shown + (measured - shown) * (1 - Math.exp(-stepMs / LOAD_FOLLOW_MS));
}
