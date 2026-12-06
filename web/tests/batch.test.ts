import { describe, expect, it } from 'vitest';

import { PARAM_STAMP_KIND } from '../src/generated/records.ts';

import {
  BATCH_CAPACITY,
  BATCH_HEADER_BYTES,
  BatchPool,
  batchLength,
  sendRecords,
  wholeRecordsWithin,
} from '../src/host/batch.ts';
import {
  LIVE_NOTE_ON_RECORD_BYTES,
  readReplies,
  writeLiveNoteOff,
  writeLiveNoteOn,
} from '../src/host/records.ts';

function liveNotes(count: number): Uint8Array {
  const bytes = new Uint8Array(count * LIVE_NOTE_ON_RECORD_BYTES);
  const view = new DataView(bytes.buffer);
  let offset = 0;
  for (let i = 0; i < count; i++) {
    offset = writeLiveNoteOn(view, offset, { track: 0, row: 0, pitch: i % 128 }, 100);
  }
  return bytes;
}

async function batchesOf(records: Uint8Array): Promise<Uint8Array[]> {
  const { port1, port2 } = new MessageChannel();
  const received: Uint8Array[] = [];
  port2.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
    const view = new DataView(event.data);
    received.push(new Uint8Array(event.data, BATCH_HEADER_BYTES, batchLength(view)));
  });
  port2.start();
  sendRecords(port1, new BatchPool(4), records);
  await new Promise((resolve) => setTimeout(resolve, 20));
  port1.close();
  return received;
}

describe('batches', () => {
  it('carry a long command stream in order without splitting a record', async () => {
    const records = liveNotes(3000);
    const batches = await batchesOf(records);

    expect(batches.length).toBeGreaterThan(1);
    for (const batch of batches) expect(batch.length % LIVE_NOTE_ON_RECORD_BYTES).toBe(0);
    expect(batches.flatMap((batch) => Array.from(batch))).toEqual(Array.from(records));
  });

  it('drop a record that is cut short', () => {
    const records = liveNotes(2).subarray(0, LIVE_NOTE_ON_RECORD_BYTES + 3);
    expect(wholeRecordsWithin(records, 0, BATCH_CAPACITY)).toBe(LIVE_NOTE_ON_RECORD_BYTES);
  });
});

describe('live note records', () => {
  it('address a track and row', () => {
    const bytes = new Uint8Array(32);
    const view = new DataView(bytes.buffer);
    const end = writeLiveNoteOff(
      view,
      writeLiveNoteOn(view, 0, { track: 2, row: 3, pitch: 60 }, 90),
      { track: 2, row: 3, pitch: 60 },
    );
    expect(Array.from(bytes.subarray(0, end))).toEqual([3, 0, 4, 0, 2, 3, 60, 90, 4, 0, 3, 0, 2, 3, 60]);
  });
});

describe('note stamps', () => {
  it('reach the editor as the record the engine wrote', () => {
    const stamp = Uint8Array.from([2, 0, 3, 0, 7, 8, 9]);
    const stamps: number[][] = [];
    readReplies(new DataView(stamp.buffer), 0, stamp.length, {
      telemetry: () => {},
      scope: () => {},
      lost: () => {},
      forEditor: (record) => stamps.push(Array.from(record)),
    });
    expect(stamps).toEqual([Array.from(stamp)]);
  });

  it('a knob turned while recording reaches the editor too, and telemetry does not', () => {
    const turned = Uint8Array.from([PARAM_STAMP_KIND, 0, 2, 0, 5, 6]);
    const scope = Uint8Array.from([3, 0, 1, 0, 0]);
    const bytes = Uint8Array.from([...scope, ...turned]);
    const forwarded: number[][] = [];
    readReplies(new DataView(bytes.buffer), 0, bytes.length, {
      telemetry: () => {},
      scope: () => {},
      lost: () => {},
      forEditor: (record) => forwarded.push(Array.from(record)),
    });
    expect(forwarded).toEqual([Array.from(turned)]);
  });
});
