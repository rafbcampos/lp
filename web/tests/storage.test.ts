import { describe, expect, it } from 'vitest';

import { type Directory, type FileHandle, Storage, writeAll } from '../src/host/storage.ts';

class ShortWriter {
  readonly stored: number[] = [];
  private readonly mostAtOnce: number;

  constructor(mostAtOnce: number) {
    this.mostAtOnce = mostAtOnce;
  }

  write(buffer: Uint8Array, options: { at: number }): number {
    const taken = buffer.subarray(0, this.mostAtOnce);
    taken.forEach((byte, index) => {
      this.stored[options.at + index] = byte;
    });
    return taken.length;
  }
}

describe('writing a file', () => {
  it('goes on until every byte is stored', () => {
    const file = new ShortWriter(3);
    writeAll(file, Uint8Array.from([1, 2, 3, 4, 5, 6, 7, 8]));
    expect(file.stored).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
  });

  it('fails when the file takes no more', () => {
    expect(() => {
      writeAll(new ShortWriter(0), Uint8Array.from([1]));
    }).toThrow('full');
  });
});

class FakeDirectory implements Directory {
  readonly files = new Map<string, string>();
  problem: DOMException | null = null;

  private check(): void {
    if (this.problem !== null) throw this.problem;
  }

  getFileHandle(name: string): Promise<FileHandle> {
    this.check();
    const text = this.files.get(name);
    if (text === undefined) return Promise.reject(new DOMException('gone', 'NotFoundError'));
    return Promise.resolve({
      getFile: () => Promise.resolve(new Blob([text])),
      createSyncAccessHandle: () => Promise.reject(new Error('not used here')),
      move: () => Promise.resolve(),
    });
  }

  async *keys(): AsyncIterable<string> {
    this.check();
    yield* await Promise.resolve([...this.files.keys()]);
  }

  removeEntry(name: string): Promise<void> {
    this.check();
    this.files.delete(name);
    return Promise.resolve();
  }
}

describe('reading a file', () => {
  it('tells a key that is not stored from one that cannot be read', async () => {
    const directory = new FakeDirectory();
    const storage = new Storage(() => Promise.resolve(directory));
    directory.files.set('song', 'hello');
    expect(await storage.read('song')).toEqual(new TextEncoder().encode('hello'));
    expect(await storage.read('other')).toBeNull();
    directory.problem = new DOMException('no', 'NotReadableError');
    await expect(storage.read('song')).rejects.toThrow('no');
  });
});

describe('opening the directory', () => {
  it('is tried again after a failure', async () => {
    const directory = new FakeDirectory();
    let attempts = 0;
    const storage = new Storage(() => {
      attempts += 1;
      return attempts === 1
        ? Promise.reject(new Error('not now'))
        : Promise.resolve(directory);
    });
    await expect(storage.list()).rejects.toThrow('not now');
    expect(await storage.list()).toEqual([]);
    expect(await storage.list()).toEqual([]);
    expect(attempts).toBe(2);
  });

  it('keeps keys that are not file names', async () => {
    const directory = new FakeDirectory();
    const storage = new Storage(() => Promise.resolve(directory));
    directory.files.set(encodeURIComponent('songs/1?'), '');
    expect(await storage.list()).toEqual(['songs/1?']);
  });
});
