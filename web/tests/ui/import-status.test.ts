import { describe, expect, it } from 'vitest';

import { type Arrival, arrivalAfter, importStatus } from '../../src/ui/state/import-status.ts';
import type { ImportProgress } from '../../src/host/links.ts';
import { sampleWords } from '../support/sample-words.ts';

const words = sampleWords().progress;

describe('import progress', () => {
  it('names what is happening to which file, and may be cancelled until the audio is being stored', () => {
    expect(importStatus({ stage: 'analysing', name: 'break.wav', done: 0, of: 1 }, null, words)).toEqual({
      words: 'Analysing',
      named: 'Analysing break.wav',
      share: 0,
      cancellable: true,
    });
    expect(importStatus({ stage: 'storing', name: 'blobs/ab', done: 0, of: 1 }, null, words)?.cancellable).toBe(false);
  });

  it('counts the files of a kit', () => {
    const status = importStatus({ stage: 'fetching', name: 'acoustic', done: 2, of: 12 }, null, words);
    expect(status?.words).toBe('Fetching 3/12');
    expect(status?.named).toBe('Fetching acoustic 3/12');
    expect(status?.share).toBeCloseTo(2 / 12);
  });

  it('shows how far a sample has reached the engine, and nothing once all is done', () => {
    expect(importStatus(null, { sample: 0, sentFrames: 960, frames: 3_840 }, words)?.words).toBe('Loading 25%');
    expect(importStatus({ stage: 'finished', name: 'x', done: 1, of: 1 }, null, words)).toBeNull();
    expect(importStatus(null, { sample: 0, sentFrames: 3_840, frames: 3_840 }, words)).toBeNull();
  });
});

function through(steps: readonly ImportProgress[]): Arrival {
  return steps.reduce(arrivalAfter, 'none');
}

describe('an arrival to announce', () => {

  it('is a single file that was analysed and stored', () => {
    expect(
      through([
        { stage: 'reading', name: 'loop.mp3', done: 0, of: 1 },
        { stage: 'analysing', name: 'loop.mp3', done: 0, of: 1 },
        { stage: 'storing', name: 'blobs/ab', done: 0, of: 1 },
        { stage: 'finished', name: 'blobs/ab', done: 1, of: 1 },
      ]),
    ).toBe('stored');
  });

  it('is not a kit, nor a file that failed', () => {
    expect(
      through([
        { stage: 'fetching', name: 'acoustic', done: 0, of: 12 },
        { stage: 'analysing', name: 'acoustic', done: 0, of: 12 },
        { stage: 'finished', name: 'acoustic', done: 12, of: 12 },
      ]),
    ).toBe('none');
    expect(
      through([
        { stage: 'analysing', name: 'notes.txt', done: 0, of: 1 },
        { stage: 'failed', name: 'notes.txt', done: 0, of: 1 },
      ]),
    ).toBe('none');
  });
});
