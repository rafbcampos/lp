import { describe, expect, it } from 'vitest';

import type { BankSample } from '../../src/generated/protocol.ts';
import { budgetLines, deletion, sampleLine } from '../../src/ui/state/bank.ts';
import { sampleWords } from '../support/sample-words.ts';

const words = sampleWords().bank;

function sample(changes: Partial<BankSample>): BankSample {
  return {
    hash: 'ab'.repeat(32),
    name: 'Break',
    frames: 96_000,
    channels: 2,
    bytes: 768_044,
    songs: [],
    open: null,
    instruments: 0,
    ...changes,
  };
}

describe('the sample bank', () => {
  it('says in plain words how much is held, how much is left and what this song holds', () => {
    const lines = budgetLines(
      {
        bank_bytes: 12_500_000,
        bank_room: 500_000_000,
        song_bytes: 2_000_000,
        song_most_bytes: 100_663_296,
        song_samples: 3,
        song_most_samples: 128,
        sample_most_frames: 2_880_000,
      },
      words,
    );
    expect(lines).toEqual(['12.5 MB held, 500.0 MB left', 'This song: 2.0 MB of 100.7 MB, 3 of 128 samples']);
  });

  it('names each sample with its length, its size and where it is used', () => {
    expect(sampleLine(sample({ songs: [{ song: 1, name: 'House 1' }] }), words)).toBe('2.0 s, 0.8 MB. In House 1');
    expect(sampleLine(sample({}), words)).toBe('2.0 s, 0.8 MB. Not in any song');
  });

  it('deletes an unused sample outright, and asks first for one that something still plays', () => {
    expect(deletion(sample({}), words)).toEqual({ kind: 'outright', action: { type: 'forget_sample', hash: 'ab'.repeat(32) } });
    const open = deletion(sample({ open: 2, instruments: 1, songs: [{ song: 1, name: 'House 1' }] }), words);
    expect(open).toMatchObject({ kind: 'confirm', action: { type: 'remove_sample', sample: 2 } });
    const elsewhere = deletion(sample({ songs: [{ song: 3, name: 'Old song' }] }), words);
    expect(elsewhere).toMatchObject({ kind: 'confirm', action: { type: 'forget_sample' } });
    expect(elsewhere.kind === 'confirm' ? elsewhere.words : '').toContain('Old song');
  });
});
