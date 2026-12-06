import { describe, expect, it } from 'vitest';

import {
  RECORD_HEADER_BYTES,
  SAMPLE_BEGIN_KIND,
  SAMPLE_CHUNK_FRAMES,
  SAMPLE_CHUNK_HEADER_BYTES,
  SAMPLE_CHUNK_KIND,
  SAMPLE_READY_KIND,
} from '../src/generated/records.ts';
import { BATCH_CAPACITY } from '../src/host/batch.ts';
import { Uploads, readStoredWav } from '../src/host/samples.ts';

function storedWav(channels: number, rate: number, values: readonly number[], bits = 32): Uint8Array {
  const data = values.length * 4;
  const bytes = new Uint8Array(44 + data);
  const view = new DataView(bytes.buffer);
  const word = (at: number, text: string): void => {
    for (let i = 0; i < 4; i++) view.setUint8(at + i, text.charCodeAt(i));
  };
  word(0, 'RIFF');
  view.setUint32(4, 36 + data, true);
  word(8, 'WAVE');
  word(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 3, true);
  view.setUint16(22, channels, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * channels * 4, true);
  view.setUint16(32, channels * 4, true);
  view.setUint16(34, bits, true);
  word(36, 'data');
  view.setUint32(40, data, true);
  values.forEach((value, index) => {
    view.setFloat32(44 + index * 4, value, true);
  });
  return bytes;
}

interface Written {
  readonly kind: number;
  readonly payload: DataView;
}

function records(bytes: Uint8Array): Written[] {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const found: Written[] = [];
  let at = 0;
  while (at + RECORD_HEADER_BYTES <= bytes.length) {
    const kind = view.getUint16(at, true);
    const length = view.getUint16(at + 2, true);
    found.push({ kind, payload: new DataView(bytes.buffer, bytes.byteOffset + at + 4, length) });
    at += RECORD_HEADER_BYTES + length;
  }
  return found;
}

describe('stored samples', () => {
  it('are read as the 48 kHz float audio the editor stored', () => {
    const audio = readStoredWav(storedWav(2, 48_000, [0.5, -0.25, 1, 0]));
    expect(audio?.channels).toBe(2);
    expect(Array.from(audio?.values ?? [])).toEqual([0.5, -0.25, 1, 0]);
  });

  it('are refused when they are anything else', () => {
    expect(readStoredWav(storedWav(1, 44_100, [0]))).toBeNull();
    expect(readStoredWav(storedWav(3, 48_000, [0, 0, 0]))).toBeNull();
    expect(readStoredWav(storedWav(1, 48_000, [0], 16))).toBeNull();
    expect(readStoredWav(new Uint8Array(20))).toBeNull();
    expect(readStoredWav(storedWav(1, 48_000, [0.1, 0.2]).subarray(0, 46))).toBeNull();
  });
});

describe('uploads', () => {
  const frames = 2 * SAMPLE_CHUNK_FRAMES + 5;
  const stereo = (): Float32Array => Float32Array.from({ length: frames * 2 }, (_, i) => i / 1000);

  it('send a begin, every frame in order in chunks that fit a batch, and a ready', () => {
    const uploads = new Uploads();
    uploads.add(7, { channels: 2, values: stereo() });
    const sent: Written[] = [];
    const progress: number[] = [];
    for (let step = uploads.next(); step !== null; step = uploads.next()) {
      expect(step.records.length).toBeLessThanOrEqual(BATCH_CAPACITY);
      sent.push(...records(step.records));
      progress.push(step.progress.sentFrames);
    }
    expect(sent.map((record) => record.kind)).toEqual([
      SAMPLE_BEGIN_KIND,
      SAMPLE_CHUNK_KIND,
      SAMPLE_CHUNK_KIND,
      SAMPLE_CHUNK_KIND,
      SAMPLE_READY_KIND,
    ]);
    expect(progress).toEqual([SAMPLE_CHUNK_FRAMES, 2 * SAMPLE_CHUNK_FRAMES, frames]);
    const begin = sent[0]?.payload;
    expect([begin?.getUint16(0, true), begin?.getUint32(2, true), begin?.getUint8(6)]).toEqual([
      7,
      frames,
      2,
    ]);
    const firsts = sent.slice(1, 4).map((record) => record.payload.getUint32(2, true));
    expect(firsts).toEqual([0, SAMPLE_CHUNK_FRAMES, 2 * SAMPLE_CHUNK_FRAMES]);
    const last = sent[3]?.payload;
    expect(last?.byteLength).toBe(SAMPLE_CHUNK_HEADER_BYTES + 5 * 2 * 4);
    expect(last?.getFloat32(SAMPLE_CHUNK_HEADER_BYTES, true)).toBeCloseTo((2 * SAMPLE_CHUNK_FRAMES * 2) / 1000, 5);
  });

  it('can be cancelled, and a new upload to the same slot replaces the old one', () => {
    const uploads = new Uploads();
    uploads.add(1, { channels: 2, values: stereo() });
    uploads.next();
    uploads.add(1, { channels: 1, values: new Float32Array(10) });
    const restarted = uploads.next();
    expect(records(restarted?.records ?? new Uint8Array()).map((record) => record.kind)).toEqual([
      SAMPLE_BEGIN_KIND,
      SAMPLE_CHUNK_KIND,
      SAMPLE_READY_KIND,
    ]);
    uploads.add(2, { channels: 2, values: stereo() });
    expect(uploads.cancel(2)).toBe(true);
    expect(uploads.next()).toBeNull();
  });
});
