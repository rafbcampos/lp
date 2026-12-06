import type { Limit, Reason, SampleWords } from '../../generated/protocol.ts';

const FULL: Record<Limit, string> = {
  songs: 'There is no room for another song',
  tracks: 'There is no room for another track',
  instruments: 'There is no room for another sound',
  clips: 'There is no room for more parts in this song',
  patterns: 'There is no room for another pattern',
  song_rows: 'There is no room for another section',
  notes: 'This step holds as many notes as it can',
  locks: 'This step holds as many knob settings as it can',
  commands: 'This step holds as many commands as it can',
  inserts: 'This chain holds as many effects as it can',
  file_size: 'This song is too long for a WAV file',
  samples: 'This song holds as many samples as it can',
  sample_memory:
    'The sound engine has no room for this sample: the samples of this song fill the memory it keeps for them',
  sample_length: 'A sample can be at most a minute long',
  slices: 'This sample has as many slices as it can',
};

const NOTICES: Partial<Record<Reason['type'], string>> = {
  song_unavailable: 'This song cannot be read right now',
  song_damaged: 'This song cannot be read',
  song_too_new: 'This song needs a newer version',
  module_too_new: 'This song needs a newer version',
  unknown_song: 'This song cannot be opened',
  invalid_file: 'This file cannot be read',
  not_a_sampler: 'Only the sampler plays a sample',
  exporting: 'One export at a time',
  storage_failed: 'Could not save. Trying again',
};

const MEGABYTE = 1_000_000;

function sized(bytes: number): string {
  return `${(bytes / MEGABYTE).toFixed(1)} MB`;
}

function noRoom(reason: Extract<Reason, { type: 'sample_no_room' }>, words: SampleWords): string {
  const said = {
    song: words.refused.no_room_song,
    bank: words.refused.no_room_bank,
    storage: words.refused.no_room_storage,
    engine: words.refused.no_room_engine,
  }[reason.place];
  const values: Readonly<Record<string, string>> = {
    sample: sized(reason.sample_bytes),
    held: sized(reason.held_bytes),
    most: sized(reason.most_bytes),
    room: sized(Math.max(0, reason.most_bytes - reason.held_bytes)),
  };
  return said.replaceAll(/\{(\w+)\}/g, (whole, key: string) => values[key] ?? whole);
}

export interface NoticeWords {
  readonly samples: SampleWords;
  readonly rootStays: string;
  readonly lastRow: string;
}

export function noticeFor(reason: Reason, words: NoticeWords | null = null): string | null {
  if (reason.type === 'limit_reached') return FULL[reason.limit];
  if (reason.type === 'sample_no_room') return words === null ? null : noRoom(reason, words.samples);
  if (reason.type === 'sample_refused') return words?.samples.refused[reason.problem] ?? null;
  if (reason.type === 'sample_in_use') return words?.samples.refused.in_use ?? null;
  if (reason.type === 'chord_keeps_its_root') return words?.rootStays.replaceAll('{note}', reason.root) ?? null;
  if (reason.type === 'kit_keeps_a_row') return words?.lastRow ?? null;
  return NOTICES[reason.type] ?? null;
}
