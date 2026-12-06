import type { Action, ChordView, OfferChord, PaletteChord, PatternMeta } from '../../generated/protocol.ts';

export const CHORD_STEP_TICKS = 240;
const MOST_CHORD_STEPS = 128;
const WHOLE_NOTE_TICKS = 3_840;

export interface BoardShape {
  readonly barSteps: number;
  readonly beatSteps: number;
  readonly bars: number;
  readonly shownBars: number;
}

export interface Span {
  readonly start: number;
  readonly end: number;
}

export interface Placed<Item> {
  readonly item: Item;
  readonly span: Span;
  readonly left: number;
  readonly width: number;
}

export function boardOf(
  meta: Pick<PatternMeta, 'bars' | 'bar_ticks' | 'meter'>,
  heard: readonly OfferChord[],
): BoardShape {
  const barSteps = Math.max(1, Math.round(meta.bar_ticks / CHORD_STEP_TICKS));
  const beatSteps = Math.max(1, Math.round(WHOLE_NOTE_TICKS / meta.meter.denominator / CHORD_STEP_TICKS));
  const grows = (meta.bars + 1) * barSteps <= MOST_CHORD_STEPS;
  const ghostBars = Math.max(0, ...heard.map((ghost) => Math.floor(ghost.step / barSteps) + 1));
  const shownBars = Math.max(meta.bars + (grows ? 1 : 0), ghostBars);
  return { barSteps, beatSteps, bars: meta.bars, shownBars };
}

export function shownSteps(shape: BoardShape): number {
  return shape.shownBars * shape.barSteps;
}

export function patternSteps(shape: BoardShape): number {
  return shape.bars * shape.barSteps;
}

export function percentOf(shape: BoardShape, step: number): number {
  return (100 * step) / shownSteps(shape);
}

export function stepAt(shape: BoardShape, fraction: number): number {
  const total = shownSteps(shape);
  const raw = Math.min(Math.max(fraction, 0), 0.999_999) * total;
  return Math.min(Math.floor(raw / shape.beatSteps) * shape.beatSteps, total - shape.beatSteps);
}

function placed<Item>(shape: BoardShape, item: Item, span: Span): Placed<Item> {
  const left = percentOf(shape, span.start);
  return { item, span, left, width: percentOf(shape, span.end) - left };
}

export function placedChords(shape: BoardShape, chords: readonly ChordView[]): Placed<ChordView>[] {
  return chords.map((chord) =>
    placed(shape, chord, {
      start: chord.start_tick / CHORD_STEP_TICKS,
      end: chord.end_tick / CHORD_STEP_TICKS,
    }),
  );
}

export function placedGhosts(shape: BoardShape, heard: readonly OfferChord[]): Placed<OfferChord>[] {
  return heard.map((ghost, index) => {
    const next = heard[index + 1]?.step;
    const end = next ?? Math.max(patternSteps(shape), ghost.step + shape.barSteps);
    return placed(shape, ghost, { start: ghost.step, end: Math.min(end, shownSteps(shape)) });
  });
}

export function nextFreeBar(shape: BoardShape, chords: readonly ChordView[]): number {
  const last = chords.at(-1);
  if (last === undefined) return 0;
  const bar = Math.floor(last.step / shape.barSteps) + 1;
  return Math.min(bar, shape.shownBars - 1) * shape.barSteps;
}

export function afterPlacing(shape: BoardShape, step: number): number {
  const bar = Math.floor(step / shape.barSteps) + 1;
  const lastBar = Math.floor(MOST_CHORD_STEPS / shape.barSteps) - 1;
  return Math.min(bar, lastBar) * shape.barSteps;
}

export interface Carried {
  readonly from: number;
  readonly to: number;
}

export function selectedStep(
  picked: number | null,
  carried: Carried | null,
  chords: readonly Pick<ChordView, 'step'>[],
): number | null {
  if (carried === null || carried.from !== picked) return picked;
  const stands = (step: number): boolean => chords.some((chord) => chord.step === step);
  return !stands(carried.from) && stands(carried.to) ? carried.to : picked;
}

export function putAt(chord: PaletteChord, step: number): Action {
  return { type: 'put_chord', step, root: chord.root, quality: chord.quality, bass: chord.bass };
}

export function moveTo(chords: readonly ChordView[], step: number, to: number): Action | null {
  if (to === step || chords.some((chord) => chord.step === to)) return null;
  return { type: 'move_chord', step, to };
}

export function edgeTo(
  shape: BoardShape,
  chords: readonly ChordView[],
  index: number,
  to: number,
): Action | null {
  const chord = chords[index];
  const next = chords[index + 1];
  if (chord === undefined || next === undefined) return null;
  const after = chords[index + 2]?.step ?? patternSteps(shape);
  const clamped = Math.min(Math.max(to, chord.step + shape.beatSteps), after - shape.beatSteps);
  return clamped === next.step ? null : { type: 'move_chord', step: next.step, to: clamped };
}

export function splitAt(shape: BoardShape, chord: ChordView): Action | null {
  const length = chord.end_tick / CHORD_STEP_TICKS - chord.step;
  const half = Math.floor(length / 2 / shape.beatSteps) * shape.beatSteps;
  if (half < shape.beatSteps) return null;
  return { type: 'put_chord', step: chord.step + half, ...chordOf(chord) };
}

function chordOf(chord: ChordView): Pick<Extract<Action, { type: 'put_chord' }>, 'root' | 'quality' | 'bass'> {
  return { root: chord.root, quality: chord.quality, bass: chord.bass };
}
