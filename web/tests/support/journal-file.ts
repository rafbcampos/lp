import type { JournalFile } from '../../src/host/journal.ts';

export class FakeJournalFile implements JournalFile {
  bytes = new Uint8Array(0);
  flushed = 0;
  full = false;

  getSize(): number {
    return this.bytes.length;
  }

  read(buffer: Uint8Array, options: { at: number }): number {
    const part = this.bytes.subarray(options.at, options.at + buffer.length);
    buffer.set(part);
    return part.length;
  }

  write(buffer: Uint8Array, options: { at: number }): number {
    if (this.full) return 0;
    const whole = new Uint8Array(Math.max(this.bytes.length, options.at + buffer.length));
    whole.set(this.bytes);
    whole.set(buffer, options.at);
    this.bytes = whole;
    return buffer.length;
  }

  truncate(size: number): void {
    this.bytes = this.bytes.slice(0, size);
  }

  flush(): void {
    this.flushed += 1;
  }
}
