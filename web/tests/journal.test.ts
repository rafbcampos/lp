import { describe, expect, it } from 'vitest';

import { Journal, type RecoveryFiles } from '../src/host/journal.ts';
import { FakeJournalFile } from './support/journal-file.ts';

class Disk implements RecoveryFiles {
  readonly files = new Map<string, string>();
  refuses = false;

  write(key: string, bytes: Uint8Array): Promise<void> {
    if (this.refuses) return Promise.reject(new Error('no'));
    this.files.set(key, new TextDecoder().decode(bytes));
    return Promise.resolve();
  }

  replace(from: string, to: string): Promise<void> {
    const moved = this.files.get(from);
    if (moved === undefined) return Promise.reject(new Error('missing'));
    this.files.delete(from);
    this.files.set(to, moved);
    return Promise.resolve();
  }
}

function text(value: string): Uint8Array {
  return new TextEncoder().encode(value);
}

async function opened(file: FakeJournalFile, disk = new Disk()): Promise<Journal> {
  const journal = new Journal(() => Promise.resolve(file));
  await journal.recover(disk);
  return journal;
}

async function recovered(file: FakeJournalFile): Promise<Record<string, string>> {
  const disk = new Disk();
  await opened(file, disk);
  return Object.fromEntries(disk.files);
}

describe('a journal', () => {
  it('holds a change the moment it is recorded and gives it back after a restart', async () => {
    const file = new FakeJournalFile();
    const journal = await opened(file);
    const before = file.flushed;
    journal.record('song', text('one'));
    journal.record('profile', text('p'));
    journal.record('song', text('two'));
    expect(file.flushed).toBeGreaterThan(before);
    expect(await recovered(file)).toEqual({ song: 'two', profile: 'p' });
    expect(await recovered(file)).toEqual({});
  });

  it('gives back nothing that was forgotten', async () => {
    const file = new FakeJournalFile();
    const journal = await opened(file);
    journal.record('song', text('a long first version'));
    journal.record('other', text('b'));
    journal.forget('song');
    expect(await recovered(file)).toEqual({ other: 'b' });
  });

  it('gives back nothing that was only half written', async () => {
    const file = new FakeJournalFile();
    const journal = await opened(file);
    journal.record('song', text('a whole song'));
    const { bytes } = file;
    const cuts = await Promise.all(
      Array.from({ length: bytes.length }, (_, length) => {
        const cut = new FakeJournalFile();
        cut.bytes = bytes.slice(0, length);
        return recovered(cut);
      }),
    );
    expect(cuts).toEqual(cuts.map(() => ({})));
    file.bytes = bytes.map((byte, index) => (index === bytes.length - 1 ? byte ^ 1 : byte));
    expect(await recovered(file)).toEqual({});
  });

  it('keeps what could not be recovered until it can be', async () => {
    const file = new FakeJournalFile();
    (await opened(file)).record('song', text('kept'));
    const disk = new Disk();
    disk.refuses = true;
    const journal = new Journal(() => Promise.resolve(file));
    await expect(journal.recover(disk)).rejects.toThrow('no');
    journal.record('profile', text('p'));
    expect(await recovered(file)).toEqual({ song: 'kept', profile: 'p' });
  });

  it('never brings back an older version when the newest did not fit', async () => {
    const file = new FakeJournalFile();
    const journal = await opened(file);
    journal.record('song', text('old'));
    file.full = true;
    journal.record('song', text('new'));
    expect(await recovered(file)).toEqual({});
  });
});
