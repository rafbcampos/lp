import { BATCH_BYTES, BATCH_CAPACITY, BATCH_HEADER_BYTES, setBatchLength } from './batch.ts';

export interface RepliedEngine {
  readonly replies: Uint8Array;
  drain(): number;
}

interface Batch {
  readonly buffer: ArrayBuffer;
  readonly view: DataView;
  readonly bytes: Uint8Array;
}

function batchOf(buffer: ArrayBuffer): Batch {
  return { buffer, view: new DataView(buffer), bytes: new Uint8Array(buffer) };
}

export class ReplyBatches {
  private readonly engine: RepliedEngine;
  private readonly spare: Batch[] = [];
  private readonly transfer: ArrayBuffer[] = [];
  private readonly post: (buffer: ArrayBuffer, transfer: ArrayBuffer[]) => void;

  constructor(
    engine: RepliedEngine,
    spare: number,
    post: (buffer: ArrayBuffer, transfer: ArrayBuffer[]) => void,
  ) {
    this.engine = engine;
    this.post = post;
    for (let i = 0; i < spare; i++) this.spare.push(batchOf(new ArrayBuffer(BATCH_BYTES)));
  }

  give(buffer: ArrayBuffer): void {
    this.spare.push(batchOf(buffer));
  }

  send(): void {
    const batch = this.spare.pop();
    if (batch === undefined) return;
    const length = Math.min(this.engine.drain(), BATCH_CAPACITY);
    if (length === 0) {
      this.spare.push(batch);
      return;
    }
    for (let i = 0; i < length; i++) {
      batch.bytes[BATCH_HEADER_BYTES + i] = this.engine.replies[i] ?? 0;
    }
    setBatchLength(batch.view, length);
    this.transfer[0] = batch.buffer;
    this.post(batch.buffer, this.transfer);
  }
}
