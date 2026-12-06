import { describe, expect, it } from 'vitest';

import { BATCH_BYTES, BATCH_CAPACITY, BATCH_HEADER_BYTES, batchLength } from '../src/host/batch.ts';
import { type RepliedEngine, ReplyBatches } from '../src/host/reply-batches.ts';

class FakeEngine implements RepliedEngine {
  readonly replies = new Uint8Array(BATCH_CAPACITY);
  readonly waiting: number[] = [];
  drains = 0;

  drain(): number {
    this.drains += 1;
    const taken = this.waiting.splice(0, this.replies.length);
    this.replies.set(taken);
    return taken.length;
  }
}

function rig(spare: number) {
  const engine = new FakeEngine();
  const sent: number[][] = [];
  const held: ArrayBuffer[] = [];
  const batches = new ReplyBatches(engine, spare, (buffer) => {
    const length = batchLength(new DataView(buffer));
    sent.push(Array.from(new Uint8Array(buffer, BATCH_HEADER_BYTES, length)));
    held.push(buffer);
  });
  return { engine, sent, held, batches };
}

describe('replies on their way out of the engine', () => {
  it('stay in the engine while no batch is free and leave in order once one comes back', () => {
    const { engine, sent, held, batches } = rig(2);
    engine.waiting.push(1, 2);
    batches.send();
    engine.waiting.push(3);
    batches.send();
    expect(sent).toEqual([[1, 2], [3]]);

    engine.waiting.push(4, 5);
    const drainsSoFar = engine.drains;
    batches.send();
    batches.send();
    expect(engine.drains).toBe(drainsSoFar);
    expect(engine.waiting).toEqual([4, 5]);

    const returned = held.shift();
    if (returned === undefined) throw new Error('a batch was sent');
    batches.give(returned);
    engine.waiting.push(6);
    batches.send();
    expect(sent).toEqual([[1, 2], [3], [4, 5, 6]]);
  });

  it('keep a batch that had nothing to carry', () => {
    const { engine, sent, batches } = rig(1);
    batches.send();
    batches.send();
    engine.waiting.push(9);
    batches.send();
    expect(sent).toEqual([[9]]);
  });

  it('send whole batches of the size the page expects', () => {
    const { engine, held, batches } = rig(1);
    engine.waiting.push(1);
    batches.send();
    expect(held.map((buffer) => buffer.byteLength)).toEqual([BATCH_BYTES]);
  });
});
