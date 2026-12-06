import { describe, expect, it } from 'vitest';
import type { ChordView, Meter } from '../../src/generated/protocol.ts';
import {
  afterPlacing,
  boardOf,
  edgeTo,
  moveTo,
  nextFreeBar,
  placedChords,
  placedGhosts,
  selectedStep,
  splitAt,
  stepAt,
} from '../../src/ui/state/chord-board.ts';

const fourFour: Meter = { numerator: 4, denominator: 4, grouping: [1, 1, 1, 1] };
const sixEight: Meter = { numerator: 6, denominator: 8, grouping: [3, 3] };

function chord(step: number, end: number, name = 'C'): ChordView {
  return {
    step,
    steps: end - step,
    start_tick: step * 240,
    end_tick: end * 240,
    name,
    root: 'c',
    quality: 'major',
    bass: null,
    numeral: 'I',
    tones: [],
    guide: [],
    motion: null,
    cadence: null,
    out: [],
    alternatives: [],
    shape: [],
    inversions: [],
    said: '',
    pitches: [],
    kinds: [],
  };
}

describe('the chord board', () => {
  it('shows every bar of the pattern and one more to grow into', () => {
    const shape = boardOf({ bars: 2, bar_ticks: 3_840, meter: fourFour }, []);
    expect(shape).toEqual({ barSteps: 16, beatSteps: 4, bars: 2, shownBars: 3 });
    const full = boardOf({ bars: 8, bar_ticks: 3_840, meter: fourFour }, []);
    expect(full.shownBars).toBe(8);
  });

  it('shows the bars an idea on trial would fill', () => {
    const shape = boardOf({ bars: 1, bar_ticks: 3_840, meter: fourFour }, [
      { step: 0, name: 'C', pad: 0, guide: [] },
      { step: 48, name: 'G', pad: 4, guide: [] },
    ]);
    expect(shape.shownBars).toBe(4);
    const ghosts = placedGhosts(shape, [
      { step: 0, name: 'C', pad: 0, guide: [] },
      { step: 48, name: 'G', pad: 4, guide: [] },
    ]);
    expect(ghosts.map((ghost) => [ghost.left, ghost.width])).toEqual([
      [0, 75],
      [75, 25],
    ]);
  });

  it('snaps a place on the lane to the beat of the meter', () => {
    const shape = boardOf({ bars: 1, bar_ticks: 3_840, meter: fourFour }, []);
    expect(stepAt(shape, 0)).toBe(0);
    expect(stepAt(shape, 0.3)).toBe(8);
    expect(stepAt(shape, 1)).toBe(28);
    const eighths = boardOf({ bars: 1, bar_ticks: 2_880, meter: sixEight }, []);
    expect(eighths.beatSteps).toBe(2);
    expect(stepAt(eighths, 0.26)).toBe(6);
  });

  it('places chords across the whole width by their ticks', () => {
    const shape = boardOf({ bars: 3, bar_ticks: 3_840, meter: fourFour }, []);
    const shown = placedChords(shape, [chord(0, 16), chord(16, 48)]);
    expect(shown.map((item) => [item.left, item.width])).toEqual([
      [0, 25],
      [25, 50],
    ]);
  });

  it('puts the next chord in the bar after the last one', () => {
    const shape = boardOf({ bars: 2, bar_ticks: 3_840, meter: fourFour }, []);
    expect(nextFreeBar(shape, [])).toBe(0);
    expect(nextFreeBar(shape, [chord(0, 32)])).toBe(16);
    expect(nextFreeBar(shape, [chord(0, 16), chord(16, 32)])).toBe(32);
    expect(afterPlacing(shape, 20)).toBe(32);
    expect(afterPlacing(shape, 40)).toBe(48);
    expect(afterPlacing(shape, 120)).toBe(112);
  });

  it('drags an edge by moving the chord after it, inside its neighbours', () => {
    const shape = boardOf({ bars: 4, bar_ticks: 3_840, meter: fourFour }, []);
    const chords = [chord(0, 16), chord(16, 32), chord(32, 64)];
    expect(edgeTo(shape, chords, 0, 24)).toEqual({ type: 'move_chord', step: 16, to: 24 });
    expect(edgeTo(shape, chords, 0, 40)).toEqual({ type: 'move_chord', step: 16, to: 28 });
    expect(edgeTo(shape, chords, 0, 0)).toEqual({ type: 'move_chord', step: 16, to: 4 });
    expect(edgeTo(shape, chords, 0, 16)).toBeNull();
    expect(edgeTo(shape, chords, 2, 40)).toBeNull();
  });

  it('moves a chord to a free step only', () => {
    const chords = [chord(0, 16), chord(16, 32)];
    expect(moveTo(chords, 16, 20)).toEqual({ type: 'move_chord', step: 16, to: 20 });
    expect(moveTo(chords, 16, 0)).toBeNull();
    expect(moveTo(chords, 16, 16)).toBeNull();
  });

  it('splits a chord at the beat nearest its middle', () => {
    const shape = boardOf({ bars: 4, bar_ticks: 3_840, meter: fourFour }, []);
    expect(splitAt(shape, chord(16, 48))).toEqual({
      type: 'put_chord',
      step: 32,
      root: 'c',
      quality: 'major',
      bass: null,
    });
    expect(splitAt(shape, chord(0, 6))).toBeNull();
  });
});

describe('the selected chord through a move', () => {
  it('stays on the picked step while the chord still stands there, before the move lands or after it is undone', () => {
    expect(selectedStep(0, { from: 0, to: 8 }, [{ step: 0 }, { step: 16 }])).toBe(0);
  });

  it('follows the chord once it stands at the step it was moved to', () => {
    expect(selectedStep(0, { from: 0, to: 8 }, [{ step: 8 }, { step: 16 }])).toBe(8);
  });

  it('ignores a move of some other chord', () => {
    expect(selectedStep(16, { from: 0, to: 8 }, [{ step: 8 }, { step: 16 }])).toBe(16);
  });

  it('is nothing when nothing was picked', () => {
    expect(selectedStep(null, null, [{ step: 0 }])).toBeNull();
  });
});
