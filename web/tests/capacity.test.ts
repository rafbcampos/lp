import { describe, expect, it } from 'vitest';

import { RECORD_HEADER_BYTES, RECORD_KIND_OFFSET, RECORD_LENGTH_OFFSET } from '../src/generated/records.ts';
import {
  DELAY_MODULE,
  OWNERS,
  SET_INSERT_BYTES,
  SET_INSERT_INDEX_OFFSET,
  SET_INSERT_KIND,
  SET_INSERT_MODULE_OFFSET,
  SET_INSERT_OWNER_OFFSET,
  SET_INSERT_SLOT_OFFSET,
} from './support/inserts.ts';
import { loadEngine } from './support/golden.ts';

function delaysEverywhere(): Uint8Array {
  const size = RECORD_HEADER_BYTES + SET_INSERT_BYTES;
  const places = OWNERS.flatMap(({ owner, count }) =>
    Array.from({ length: count * 4 }, (_, place) => ({
      owner,
      index: Math.floor(place / 4),
      slot: place % 4,
    })),
  );
  const bytes = new Uint8Array(places.length * size);
  const view = new DataView(bytes.buffer);
  places.forEach((place, position) => {
    const record = position * size;
    const payload = record + RECORD_HEADER_BYTES;
    view.setUint16(record + RECORD_KIND_OFFSET, SET_INSERT_KIND, true);
    view.setUint16(record + RECORD_LENGTH_OFFSET, SET_INSERT_BYTES, true);
    view.setUint8(payload + SET_INSERT_OWNER_OFFSET, place.owner);
    view.setUint8(payload + SET_INSERT_INDEX_OFFSET, place.index);
    view.setUint8(payload + SET_INSERT_SLOT_OFFSET, place.slot);
    view.setUint16(payload + SET_INSERT_MODULE_OFFSET, DELAY_MODULE, true);
  });
  return bytes;
}

describe('the engine memory', () => {
  it('holds a delay in every slot, replaced over and over while nothing plays', () => {
    const engine = loadEngine();
    const delays = delaysEverywhere();
    expect(delays.length / (RECORD_HEADER_BYTES + SET_INSERT_BYTES)).toBe(76);
    for (let round = 0; round < 6; round++) engine.push(delays);
    for (let quantum = 0; quantum < 800; quantum++) {
      engine.process(128);
      engine.drain();
    }
    engine.push(delays);
    for (let quantum = 0; quantum < 400; quantum++) {
      engine.process(128);
      engine.drain();
    }
    expect(engine.process(128)).toBe(128);
  });
});
