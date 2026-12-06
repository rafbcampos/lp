import { RECORD_HEADER_BYTES, RECORD_LENGTH_OFFSET } from '../generated/records.ts';

export const BATCH_BYTES = 8192;
export const BATCH_HEADER_BYTES = 4;
export const BATCH_CAPACITY = BATCH_BYTES - BATCH_HEADER_BYTES;

export function batchLength(view: DataView): number {
  return Math.min(view.getUint32(0, true), BATCH_CAPACITY);
}

export function setBatchLength(view: DataView, length: number): void {
  view.setUint32(0, length, true);
}

export function wholeRecordsWithin(records: Uint8Array, start: number, capacity: number): number {
  const view = new DataView(records.buffer, records.byteOffset, records.byteLength);
  let end = start;
  while (end + RECORD_HEADER_BYTES <= records.length) {
    const size = RECORD_HEADER_BYTES + view.getUint16(end + RECORD_LENGTH_OFFSET, true);
    if (end + size > records.length || end + size - start > capacity) break;
    end += size;
  }
  return end;
}

export class BatchPool {
  private readonly spare: ArrayBuffer[] = [];
  private readonly capacity: number;

  constructor(capacity: number) {
    this.capacity = capacity;
  }

  take(): ArrayBuffer {
    return this.spare.pop() ?? new ArrayBuffer(BATCH_BYTES);
  }

  give(batch: ArrayBuffer): boolean {
    if (this.spare.length >= this.capacity) return false;
    this.spare.push(batch);
    return true;
  }
}

export function sendRecords(port: MessagePort, pool: BatchPool, records: Uint8Array): void {
  let start = 0;
  while (start < records.length) {
    const end = wholeRecordsWithin(records, start, BATCH_CAPACITY);
    if (end === start) return;
    const batch = pool.take();
    new Uint8Array(batch).set(records.subarray(start, end), BATCH_HEADER_BYTES);
    setBatchLength(new DataView(batch), end - start);
    port.postMessage(batch, [batch]);
    start = end;
  }
}
