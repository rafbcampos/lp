import {
  RECORD_HEADER_BYTES,
  RECORD_KIND_OFFSET,
  RECORD_LENGTH_OFFSET,
  SAMPLE_BEGIN_BYTES,
  SAMPLE_BEGIN_CHANNELS_OFFSET,
  SAMPLE_BEGIN_FRAMES_OFFSET,
  SAMPLE_BEGIN_KIND,
  SAMPLE_BEGIN_SAMPLE_OFFSET,
  SAMPLE_CHUNK_FIRST_FRAME_OFFSET,
  SAMPLE_CHUNK_FRAMES,
  SAMPLE_CHUNK_HEADER_BYTES,
  SAMPLE_CHUNK_KIND,
  SAMPLE_CHUNK_SAMPLE_OFFSET,
  SAMPLE_RATE,
  SAMPLE_READY_BYTES,
  SAMPLE_READY_KIND,
} from '../generated/records.ts';

const FLOAT_FORMAT = 3;
const FLOAT_BITS = 32;
const BYTES_PER_VALUE = 4;
const RIFF_HEADER_BYTES = 12;
const CHUNK_HEADER_BYTES = 8;

export interface StoredAudio {
  readonly channels: number;
  readonly values: Float32Array;
}

function text(view: DataView, at: number): string {
  return String.fromCharCode(
    view.getUint8(at),
    view.getUint8(at + 1),
    view.getUint8(at + 2),
    view.getUint8(at + 3),
  );
}

export function readStoredWav(bytes: Uint8Array): StoredAudio | null {
  if (bytes.length < RIFF_HEADER_BYTES) return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (text(view, 0) !== 'RIFF' || text(view, 8) !== 'WAVE') return null;
  let channels = 0;
  let at = RIFF_HEADER_BYTES;
  while (at + CHUNK_HEADER_BYTES <= bytes.length) {
    const id = text(view, at);
    const size = view.getUint32(at + 4, true);
    const body = at + CHUNK_HEADER_BYTES;
    if (body + size > bytes.length) return null;
    if (id === 'fmt ' && size >= 16) {
      const format = view.getUint16(body, true);
      channels = view.getUint16(body + 2, true);
      const rate = view.getUint32(body + 4, true);
      const bits = view.getUint16(body + 14, true);
      const usable = format === FLOAT_FORMAT && bits === FLOAT_BITS && rate === SAMPLE_RATE;
      if (!usable || (channels !== 1 && channels !== 2)) return null;
    } else if (id === 'data') {
      if (channels === 0 || size % (BYTES_PER_VALUE * channels) !== 0) return null;
      const values = new Float32Array(size / BYTES_PER_VALUE);
      for (let i = 0; i < values.length; i++) {
        values[i] = view.getFloat32(body + i * BYTES_PER_VALUE, true);
      }
      return { channels, values };
    }
    at = body + size + (size % 2);
  }
  return null;
}

function header(view: DataView, at: number, kind: number, length: number): number {
  view.setUint16(at + RECORD_KIND_OFFSET, kind, true);
  view.setUint16(at + RECORD_LENGTH_OFFSET, length, true);
  return at + RECORD_HEADER_BYTES;
}

export interface Upload {
  readonly sample: number;
  readonly audio: StoredAudio;
  sentFrames: number;
}

export interface UploadProgress {
  readonly sample: number;
  readonly sentFrames: number;
  readonly frames: number;
}

function framesOf(upload: Upload): number {
  return upload.audio.values.length / upload.audio.channels;
}

export function progressOf(upload: Upload): UploadProgress {
  return { sample: upload.sample, sentFrames: upload.sentFrames, frames: framesOf(upload) };
}

export function nextRecords(upload: Upload): Uint8Array {
  const frames = framesOf(upload);
  const begins = upload.sentFrames === 0;
  const count = Math.min(SAMPLE_CHUNK_FRAMES, frames - upload.sentFrames);
  const ends = upload.sentFrames + count === frames;
  const chunkPayload = SAMPLE_CHUNK_HEADER_BYTES + count * upload.audio.channels * BYTES_PER_VALUE;
  const size =
    (begins ? RECORD_HEADER_BYTES + SAMPLE_BEGIN_BYTES : 0) +
    (count > 0 ? RECORD_HEADER_BYTES + chunkPayload : 0) +
    (ends ? RECORD_HEADER_BYTES + SAMPLE_READY_BYTES : 0);
  const records = new Uint8Array(size);
  const view = new DataView(records.buffer);
  let at = 0;
  if (begins) {
    const body = header(view, at, SAMPLE_BEGIN_KIND, SAMPLE_BEGIN_BYTES);
    view.setUint16(body + SAMPLE_BEGIN_SAMPLE_OFFSET, upload.sample, true);
    view.setUint32(body + SAMPLE_BEGIN_FRAMES_OFFSET, frames, true);
    view.setUint8(body + SAMPLE_BEGIN_CHANNELS_OFFSET, upload.audio.channels);
    at = body + SAMPLE_BEGIN_BYTES;
  }
  if (count > 0) {
    const body = header(view, at, SAMPLE_CHUNK_KIND, chunkPayload);
    view.setUint16(body + SAMPLE_CHUNK_SAMPLE_OFFSET, upload.sample, true);
    view.setUint32(body + SAMPLE_CHUNK_FIRST_FRAME_OFFSET, upload.sentFrames, true);
    const first = upload.sentFrames * upload.audio.channels;
    const values = count * upload.audio.channels;
    for (let i = 0; i < values; i++) {
      const value = upload.audio.values[first + i] ?? 0;
      view.setFloat32(body + SAMPLE_CHUNK_HEADER_BYTES + i * BYTES_PER_VALUE, value, true);
    }
    at = body + chunkPayload;
  }
  if (ends) {
    const body = header(view, at, SAMPLE_READY_KIND, SAMPLE_READY_BYTES);
    view.setUint16(body, upload.sample, true);
  }
  upload.sentFrames += count;
  return records;
}

export function isFinished(upload: Upload): boolean {
  return upload.sentFrames >= framesOf(upload);
}

export class Uploads {
  private readonly waiting: Upload[] = [];

  add(sample: number, audio: StoredAudio): void {
    this.cancel(sample);
    this.waiting.push({ sample, audio, sentFrames: 0 });
  }

  cancel(sample: number): boolean {
    const at = this.waiting.findIndex((upload) => upload.sample === sample);
    if (at < 0) return false;
    this.waiting.splice(at, 1);
    return true;
  }

  current(): Upload | null {
    return this.waiting[0] ?? null;
  }

  next(): { readonly records: Uint8Array; readonly progress: UploadProgress } | null {
    const upload = this.waiting[0];
    if (upload === undefined) return null;
    const records = nextRecords(upload);
    if (isFinished(upload)) this.waiting.shift();
    return { records, progress: progressOf(upload) };
  }
}
