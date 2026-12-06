import { expect, it } from 'vitest';
import type { InstrumentView, SampleView } from '../../src/generated/protocol.ts';
import { rowSound, rowsBelow } from '../../src/ui/state/row-sound.ts';

function instrument(name: string, sample: number | null): InstrumentView {
  return {
    instrument: 3,
    name,
    preset: null,
    named_after: null,
    module: sample === null ? 'lp.drum' : 'lp.sampler',
    available: true,
    source: [],
    shell: [],
    slots: [],
    sample:
      sample === null
        ? null
        : {
            sample,
            mode: { type: 'sliced' },
            slices: [],
            cut: null,
            parts: [],
            ways: {
              whole: { type: 'sliced' },
              hits: { type: 'onsets', sensitivity: 0.5 },
              equal: { type: 'equal', parts: 4 },
              grid: { type: 'grid', step: 'sixteenth' },
              part_counts: [],
              grid_steps: [],
            },
          },
  };
}

const RECORDINGS: readonly SampleView[] = [
  { sample: 7, name: 'Brushed snare', frames: 100, channels: 1, peaks: [] },
  { sample: 8, name: 'kick', frames: 100, channels: 1, peaks: [] },
];

it('names the preset a synthesised row plays', () => {
  expect(rowSound('Kick', instrument('Punchy Kick', null), RECORDINGS)).toBe('Punchy Kick');
});

it('names the recording a sampled row plays rather than its preset', () => {
  expect(rowSound('Snare', instrument('One-shot', 7), RECORDINGS)).toBe('Brushed snare');
});

it('says nothing when the sound is named as the row is, or when there is no sound', () => {
  expect(rowSound('Kick', instrument('One-shot', 8), RECORDINGS)).toBeNull();
  expect(rowSound('Kick', undefined, RECORDINGS)).toBeNull();
});

it('falls back to the preset when the recording is not in the song', () => {
  expect(rowSound('Kick', instrument('One-shot', 99), RECORDINGS)).toBe('One-shot');
});

it('knows rows are out of sight below until the list is scrolled to its end', () => {
  expect(rowsBelow({ scrollHeight: 552, scrollTop: 0, clientHeight: 400 })).toBe(true);
  expect(rowsBelow({ scrollHeight: 552, scrollTop: 152, clientHeight: 400 })).toBe(false);
  expect(rowsBelow({ scrollHeight: 400, scrollTop: 0, clientHeight: 400 })).toBe(false);
});
