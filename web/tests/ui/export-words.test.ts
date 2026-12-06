import { expect, it } from 'vitest';
import { exportProgress } from '../../src/ui/state/export-words.ts';

it('says nothing while nothing is exported', () => {
  expect(exportProgress({ type: 'idle' })).toBeNull();
});

it('says how much of the song is rendered', () => {
  expect(exportProgress({ type: 'rendering', song: 1, percent: 42, ringing: false })).toEqual({
    share: 0.42,
    words: '42%',
  });
});

it('says that the song has ended and is fading out', () => {
  expect(exportProgress({ type: 'rendering', song: 1, percent: 100, ringing: true })).toEqual({
    share: 1,
    words: 'Ringing out',
  });
});
