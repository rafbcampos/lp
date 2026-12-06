import type { ChordView, GuideLevel, GuideRow, OfferChord, PitchClass } from '../../generated/protocol.ts';

const CHORD_STEP_TICKS = 240;

export interface GuideSpan {
  readonly start: number;
  readonly end: number;
  readonly guide: readonly GuideRow[];
}

export interface Idea {
  readonly chords: readonly OfferChord[];
  readonly bars: number;
}

export function guideSpans(
  kept: readonly Pick<ChordView, 'start_tick' | 'end_tick' | 'guide'>[],
  idea: Idea | null,
  barTicks: number,
): GuideSpan[] {
  const ideaSpans = (idea?.chords ?? []).map((chord, index, all) => {
    const next = all[index + 1];
    const end = next === undefined ? (idea?.bars ?? 0) * barTicks : next.step * CHORD_STEP_TICKS;
    return { start: chord.step * CHORD_STEP_TICKS, end, guide: chord.guide };
  });
  const keptSpans = kept.map((chord) => ({ start: chord.start_tick, end: chord.end_tick, guide: chord.guide }));
  return [...ideaSpans, ...keptSpans];
}

export function guideAt(spans: readonly GuideSpan[], tick: number): readonly GuideRow[] | null {
  return spans.find((span) => tick >= span.start && tick < span.end)?.guide ?? null;
}

export function rowOf(guide: readonly GuideRow[] | null, pitch: PitchClass): GuideRow | null {
  return guide?.find((row) => row.class === pitch) ?? null;
}

export function levelOf(guide: readonly GuideRow[] | null, pitch: PitchClass): GuideLevel | null {
  return rowOf(guide, pitch)?.level ?? null;
}
