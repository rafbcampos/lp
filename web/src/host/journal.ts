import { type WritableFile, writeAll } from './storage.ts';

export interface JournalFile extends WritableFile {
  read(buffer: Uint8Array, options: { at: number }): number;
  getSize(): number;
  truncate(size: number): void;
  flush(): void;
}

export interface RecoveryFiles {
  write(key: string, bytes: Uint8Array): Promise<void>;
  replace(from: string, to: string): Promise<void>;
}

type Entries = ReadonlyMap<string, Uint8Array>;

const HEADER_BYTES = 8;
const ENTRY_HEADER_BYTES = 8;
const CHECKSUM_START = 0x811c9dc5;
const CHECKSUM_PRIME = 0x01000193;

function checksum(bytes: Uint8Array): number {
  let sum = CHECKSUM_START;
  for (let at = 0; at < bytes.length; at++) sum = Math.imul(sum ^ (bytes[at] ?? 0), CHECKSUM_PRIME);
  return sum >>> 0;
}

function encode(entries: Entries): Uint8Array {
  const parts = [...entries].map(([key, bytes]) => ({ name: new TextEncoder().encode(key), bytes }));
  const length = parts.reduce(
    (sum, { name, bytes }) => sum + ENTRY_HEADER_BYTES + name.length + bytes.length,
    0,
  );
  const whole = new Uint8Array(HEADER_BYTES + length);
  const view = new DataView(whole.buffer);
  let at = HEADER_BYTES;
  for (const { name, bytes } of parts) {
    view.setUint32(at, name.length, true);
    view.setUint32(at + 4, bytes.length, true);
    at += ENTRY_HEADER_BYTES;
    whole.set(name, at);
    at += name.length;
    whole.set(bytes, at);
    at += bytes.length;
  }
  view.setUint32(0, length, true);
  view.setUint32(4, checksum(whole.subarray(HEADER_BYTES)), true);
  return whole;
}

function decode(whole: Uint8Array): Entries {
  const entries = new Map<string, Uint8Array>();
  if (whole.length < HEADER_BYTES) return entries;
  const view = new DataView(whole.buffer, whole.byteOffset, whole.length);
  const body = whole.subarray(HEADER_BYTES, HEADER_BYTES + view.getUint32(0, true));
  if (checksum(body) !== view.getUint32(4, true)) return entries;
  let at = HEADER_BYTES;
  while (at < HEADER_BYTES + body.length) {
    const nameEnd = at + ENTRY_HEADER_BYTES + view.getUint32(at, true);
    const end = nameEnd + view.getUint32(at + 4, true);
    const key = new TextDecoder().decode(whole.subarray(at + ENTRY_HEADER_BYTES, nameEnd));
    entries.set(key, whole.slice(nameEnd, end));
    at = end;
  }
  return entries;
}

function readAll(file: JournalFile): Uint8Array {
  const whole = new Uint8Array(file.getSize());
  let read = 0;
  while (read < whole.length) {
    const count = file.read(whole.subarray(read), { at: read });
    if (count === 0) break;
    read += count;
  }
  return whole.subarray(0, read);
}

export class Journal {
  private file: JournalFile | null = null;
  private readonly left = new Map<string, Uint8Array>();
  private readonly entries = new Map<string, Uint8Array>();
  private readonly open: () => Promise<JournalFile>;

  constructor(open: () => Promise<JournalFile>) {
    this.open = open;
  }

  async recover(files: RecoveryFiles): Promise<void> {
    if (this.file === null) {
      const file = await this.open();
      for (const [key, bytes] of decode(readAll(file))) {
        if (!this.entries.has(key)) this.left.set(key, bytes);
      }
      this.file = file;
    }
    await [...this.left].reduce(async (before, [key, bytes]) => {
      await before;
      const temporary = `${key}.tmp`;
      await files.write(temporary, bytes);
      await files.replace(temporary, key);
      this.left.delete(key);
    }, Promise.resolve());
    this.save();
  }

  record(key: string, bytes: Uint8Array): void {
    this.left.delete(key);
    this.entries.set(key, bytes);
    this.save();
  }

  forget(key: string): void {
    this.left.delete(key);
    this.entries.delete(key);
    this.save();
  }

  private save(): void {
    if (this.file === null) return;
    try {
      writeAll(this.file, encode(new Map([...this.left, ...this.entries])));
    } catch {
      this.file.truncate(0);
    }
    this.file.flush();
  }
}
