import { expect, it } from 'vitest';
import type { RefusedWords } from '../../src/generated/protocol.ts';
import { type NoticeWords, noticeFor } from '../../src/ui/state/notices.ts';
import { sampleWords } from '../support/sample-words.ts';

function wordsWith(refused: Partial<RefusedWords> = {}): NoticeWords {
  return { samples: sampleWords(refused), rootStays: '{note} is the root, so it stays.', lastRow: 'A kit keeps a row.' };
}

it('names what is full', () => {
  expect(noticeFor({ type: 'limit_reached', limit: 'tracks' })).toBe('There is no room for another track');
  expect(noticeFor({ type: 'limit_reached', limit: 'locks' })).toBe(
    'This step holds as many knob settings as it can',
  );
});

it('tells a song that cannot be read now from one that needs a newer version', () => {
  expect(noticeFor({ type: 'song_unavailable', song: 1 })).toBe('This song cannot be read right now');
  expect(noticeFor({ type: 'module_too_new', song: null, module: 'lp.va' })).toBe(
    'This song needs a newer version',
  );
});

it('stays quiet about rejections the screen already shows', () => {
  expect(noticeFor({ type: 'nothing_to_undo' })).toBeNull();
  expect(noticeFor({ type: 'storage_unavailable' })).toBeNull();
});

it('says why a sample was refused in the words of the content', () => {
  const words = wordsWith({ not_audio: 'not audio', too_long: 'too long', cancelled: 'cancelled', storage_full: 'storage full', in_use: 'in use' });
  expect(noticeFor({ type: 'sample_refused', problem: 'too_long' }, words)).toBe('too long');
  expect(noticeFor({ type: 'sample_refused', problem: 'storage_full' }, words)).toBe('storage full');
  expect(noticeFor({ type: 'sample_in_use' }, words)).toBe('in use');
});

it('says how large a refused sample is and how much the song or the browser still holds', () => {
  const words = wordsWith();
  const song = { type: 'sample_no_room', place: 'song', sample_bytes: 3_200_000, held_bytes: 1_100_000, most_bytes: 100_663_296 } as const;
  expect(noticeFor(song, words)).toBe('This sample is 3.2 MB; the song already holds 1.1 MB of 100.7 MB.');
  const storage = { type: 'sample_no_room', place: 'storage', sample_bytes: 192_044, held_bytes: 0, most_bytes: 100_000 } as const;
  expect(noticeFor(storage, words)).toBe('This sample is 0.2 MB; the browser grants only 0.1 MB more.');
});

it('says which note is the root when a chord refuses to lose it, wherever that happens', () => {
  expect(noticeFor({ type: 'chord_keeps_its_root', root: 'B♭' }, wordsWith())).toBe('B♭ is the root, so it stays.');
  expect(noticeFor({ type: 'chord_keeps_its_root', root: 'B♭' })).toBeNull();
});

it('says a kit keeps its last row in the words of the content', () => {
  expect(noticeFor({ type: 'kit_keeps_a_row' }, wordsWith())).toBe('A kit keeps a row.');
});
