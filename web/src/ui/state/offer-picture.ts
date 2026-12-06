import type { LoopView, OfferChord, OfferHit, OfferNote } from '../../generated/protocol.ts';

const LOUDEST = 127;

export type CellMark = 'own' | 'added' | 'fill' | 'removed';

export interface GridCell {
  readonly row: number;
  readonly step: number;
  readonly level: number;
  readonly mark: CellMark;
}

export interface MiniGrid {
  readonly rows: number;
  readonly steps: number;
  readonly cells: readonly GridCell[];
}

export interface OwnHit {
  readonly row: number;
  readonly step: number;
  readonly level: number;
}

export interface StepWindow {
  readonly first: number;
  readonly count: number;
}

export interface ChordBox {
  readonly from: number;
  readonly to: number;
  readonly name: string;
}

export interface ContourPoint {
  readonly x: number;
  readonly y: number;
}

export function loopGrid(loop: LoopView): MiniGrid {
  const playing = loop.lanes.filter((lane) => lane.length > 0);
  return {
    rows: playing.length,
    steps: loop.steps,
    cells: playing.flatMap((lane, row) =>
      lane.map((hit): GridCell => ({ row, step: hit.step, level: hit.velocity / LOUDEST, mark: 'added' })),
    ),
  };
}

const CHANGE_MARKS: Readonly<Record<OfferHit['change'], CellMark>> = {
  added: 'added',
  added_for_fills: 'fill',
  removed: 'removed',
};

export function hitsGrid(own: readonly OwnHit[], hits: readonly OfferHit[], window: StepWindow): MiniGrid {
  const inside = (step: number): boolean => step >= window.first && step < window.first + window.count;
  const shownOwn = own.filter((hit) => inside(hit.step));
  const shownHits = hits.filter((hit) => inside(hit.step));
  const rows = [...new Set([...shownOwn.map((hit) => hit.row), ...shownHits.map((hit) => hit.row)])].toSorted(
    (a, b) => a - b,
  );
  const rowOf = (row: number): number => rows.indexOf(row);
  const removed = new Set(
    shownHits.filter((hit) => hit.change === 'removed').map((hit) => `${hit.row}/${hit.step}`),
  );
  const ownCells = shownOwn.map(
    (hit): GridCell => ({
      row: rowOf(hit.row),
      step: hit.step - window.first,
      level: hit.level,
      mark: removed.has(`${hit.row}/${hit.step}`) ? 'removed' : 'own',
    }),
  );
  const changeCells = shownHits
    .filter((hit) => hit.change !== 'removed')
    .map((hit): GridCell => ({
      row: rowOf(hit.row),
      step: hit.step - window.first,
      level: hit.velocity / LOUDEST,
      mark: CHANGE_MARKS[hit.change],
    }));
  return { rows: rows.length, steps: window.count, cells: [...ownCells, ...changeCells] };
}

export function changedWindow(hits: readonly OfferHit[], stepsPerBar: number): StepWindow {
  const first = Math.min(...hits.map((hit) => hit.step));
  const bar = Number.isFinite(first) ? Math.floor(first / stepsPerBar) : 0;
  return { first: bar * stepsPerBar, count: stepsPerBar };
}

export function chordBars(chords: readonly OfferChord[], bars: number, stepsPerBar: number): ChordBox[] {
  const total = Math.max(1, bars * stepsPerBar);
  return chords.map((chord, index) => ({
    from: chord.step / total,
    to: (chords[index + 1]?.step ?? total) / total,
    name: chord.name,
  }));
}

export function contourPoints(notes: readonly OfferNote[], totalSteps: number): ContourPoint[] {
  const pitches = notes.map((note) => note.pitch);
  const highest = Math.max(...pitches);
  const lowest = Math.min(...pitches);
  const span = highest - lowest;
  return notes.map((note) => ({
    x: note.step / Math.max(1, totalSteps),
    y: span === 0 ? 0.5 : (highest - note.pitch) / span,
  }));
}
