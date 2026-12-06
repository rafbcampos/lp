import type { Action, BankSample, BankWords, Budget } from '../../generated/protocol.ts';

const MEGABYTE = 1_000_000;
const RATE = 48_000;

function filled(text: string, values: Readonly<Record<string, string | number>>): string {
  return text.replaceAll(/\{(\w+)\}/g, (whole, key: string) => String(values[key] ?? whole));
}

export function megabytes(bytes: number, words: BankWords): string {
  return filled(words.megabytes, { megabytes: (bytes / MEGABYTE).toFixed(1) });
}

export function budgetLines(budget: Budget, words: BankWords): readonly string[] {
  const held = megabytes(budget.bank_bytes, words);
  const bank =
    budget.bank_room === null
      ? filled(words.held_unknown, { held })
      : filled(words.held, { held, left: megabytes(budget.bank_room, words) });
  const song = filled(words.song, {
    used: megabytes(budget.song_bytes, words),
    most: megabytes(budget.song_most_bytes, words),
    count: budget.song_samples,
    samples: budget.song_most_samples,
  });
  return [bank, song];
}

export function sampleLine(sample: BankSample, words: BankWords): string {
  const seconds = filled(words.seconds, { seconds: (sample.frames / RATE).toFixed(1) });
  const songs = sample.songs.map((use) => use.name).join(', ');
  const where = songs === '' ? words.in_no_song : filled(words.in_songs, { songs });
  return `${seconds}, ${megabytes(sample.bytes, words)}. ${where}`;
}

export type Deletion =
  | { readonly kind: 'outright'; readonly action: Action }
  | { readonly kind: 'confirm'; readonly words: string; readonly action: Action };

export function deletion(sample: BankSample, words: BankWords): Deletion {
  if (sample.open !== null) {
    return {
      kind: 'confirm',
      words: filled(words.remove_confirm, { instruments: sample.instruments }),
      action: { type: 'remove_sample', sample: sample.open },
    };
  }
  const forget: Action = { type: 'forget_sample', hash: sample.hash };
  if (sample.songs.length === 0) return { kind: 'outright', action: forget };
  const songs = sample.songs.map((use) => use.name).join(', ');
  return { kind: 'confirm', words: filled(words.forget_confirm, { songs }), action: forget };
}
