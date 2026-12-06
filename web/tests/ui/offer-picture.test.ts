import { describe, expect, it } from 'vitest';
import type { LoopView, OfferHit } from '../../src/generated/protocol.ts';
import {
  chordBars,
  contourPoints,
  hitsGrid,
  loopGrid,
} from '../../src/ui/state/offer-picture.ts';

const fourFour = { numerator: 4, denominator: 4, grouping: [1, 1, 1, 1] };

function loopOf(lanes: LoopView['lanes'], steps: number): LoopView {
  return {
    template: 'house/test',
    name: 'Test',
    kind: 'Basic',
    why: '',
    meter: fourFour,
    meter_words: null,
    steps,
    lanes,
  };
}

describe('the picture of a loop', () => {
  it('is a row per lane that plays, with a cell on every hit, louder hits fuller', () => {
    const grid = loopGrid(
      loopOf(
        [
          [
            { step: 0, velocity: 127 },
            { step: 8, velocity: 64 },
          ],
          [],
          [{ step: 4, velocity: 100 }],
        ],
        16,
      ),
    );
    expect(grid.rows).toBe(2);
    expect(grid.steps).toBe(16);
    expect(grid.cells.map((cell) => [cell.row, cell.step, cell.mark])).toEqual([
      [0, 0, 'added'],
      [0, 8, 'added'],
      [1, 4, 'added'],
    ]);
    expect(grid.cells[0]?.level).toBeGreaterThan(grid.cells[1]?.level ?? 1);
  });
});

describe('the picture of a break or a fill', () => {
  const own = [
    { row: 0, step: 0, level: 1 },
    { row: 0, step: 8, level: 1 },
    { row: 2, step: 4, level: 0.8 },
    { row: 2, step: 20, level: 0.8 },
  ];
  const hits: OfferHit[] = [
    { row: 0, step: 14, velocity: 40, change: 'added' },
    { row: 3, step: 15, velocity: 90, change: 'added_for_fills' },
    { row: 0, step: 8, velocity: 100, change: 'removed' },
  ];

  it('shows the bar it changes, with the beat that is there and what the idea adds or takes away', () => {
    const grid = hitsGrid(own, hits, { first: 0, count: 16 });
    expect(grid.steps).toBe(16);
    expect(grid.rows).toBe(3);
    const marks = grid.cells.map((cell) => `${cell.row}:${cell.step}:${cell.mark}`);
    expect(marks).toEqual(['0:0:own', '0:8:removed', '1:4:own', '0:14:added', '2:15:fill']);
  });
});

describe('the picture of chords', () => {
  it('is a box per chord from its step to the next chord or the end of its bars', () => {
    const boxes = chordBars(
      [
        { step: 0, name: 'C', pad: 0, guide: [] },
        { step: 16, name: 'Am', pad: 5, guide: [] },
        { step: 48, name: 'G', pad: 4, guide: [] },
      ],
      4,
      16,
    );
    expect(boxes).toEqual([
      { from: 0, to: 0.25, name: 'C' },
      { from: 0.25, to: 0.75, name: 'Am' },
      { from: 0.75, to: 1, name: 'G' },
    ]);
  });

  it('places chords that start later in the pattern on the bars they fill', () => {
    const boxes = chordBars([{ step: 32, name: 'F', pad: 3, guide: [] }], 3, 16);
    expect(boxes).toEqual([{ from: 32 / 48, to: 1, name: 'F' }]);
  });
});

describe('the picture of a line', () => {
  it('rises where the line rises and spans the time the notes take', () => {
    const points = contourPoints(
      [
        { step: 0, pitch: 40, velocity: 100, gate_ticks: 240 },
        { step: 4, pitch: 47, velocity: 100, gate_ticks: 240 },
        { step: 8, pitch: 36, velocity: 100, gate_ticks: 240 },
      ],
      16,
    );
    expect(points.map((point) => point.x)).toEqual([0, 0.25, 0.5]);
    const [first, high, low] = points.map((point) => point.y);
    expect(high).toBe(0);
    expect(low).toBe(1);
    expect(first).toBeGreaterThan(0);
    expect(first).toBeLessThan(1);
  });
});
