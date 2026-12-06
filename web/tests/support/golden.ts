
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

import { WasmEngine } from '../../src/host/engine-wasm.ts';

const here = dirname(fileURLToPath(import.meta.url));
const ROOT = join(here, '../../..');
const MODULES_DIR = join(ROOT, 'modules');
const GOLDEN_DIRS = [
  join(ROOT, 'crates/lp-engine/golden'),
  ...readdirSync(MODULES_DIR, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => join(MODULES_DIR, entry.name, 'golden')),
];
const WASM_PATH = join(here, '../../wasm/lp_web_engine.wasm');

const QUANTUM = 128;
const LOG_HEADER_BYTES = 16;
const ENTRY_HEADER_BYTES = 12;

export interface LogEntry {
  readonly frame: number;
  readonly records: Uint8Array;
}

export interface CommandLog {
  readonly frames: number;
  readonly entries: readonly LogEntry[];
}

export interface Rendered {
  readonly left: Float32Array;
  readonly right: Float32Array;
  readonly replies: Uint8Array;
}

export interface GoldenCase {
  readonly name: string;
  readonly log: CommandLog;
  readonly reference: Rendered;
}

function viewOf(bytes: Uint8Array): DataView {
  return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
}

function tag(bytes: Uint8Array, offset: number): string {
  return String.fromCodePoint(...bytes.subarray(offset, offset + 4));
}

export function parseLog(bytes: Uint8Array): CommandLog {
  const view = viewOf(bytes);
  if (bytes.length < LOG_HEADER_BYTES || tag(bytes, 0) !== 'LPCL') {
    throw new Error('not a command log');
  }
  const version = view.getUint16(4, true);
  if (version !== 1) throw new Error(`command log version ${version} is not supported`);
  const frames = Number(view.getBigUint64(8, true));
  const entries: LogEntry[] = [];
  let offset = LOG_HEADER_BYTES;
  while (offset < bytes.length) {
    if (offset + ENTRY_HEADER_BYTES > bytes.length) throw new Error('command log is cut short');
    const frame = Number(view.getBigUint64(offset, true));
    const length = view.getUint32(offset + 8, true);
    const start = offset + ENTRY_HEADER_BYTES;
    if (start + length > bytes.length) throw new Error('command log is cut short');
    entries.push({ frame, records: bytes.subarray(start, start + length) });
    offset = start + length;
  }
  return { frames, entries };
}
export function parseWav(bytes: Uint8Array): { left: Float32Array; right: Float32Array } {
  const view = viewOf(bytes);
  if (tag(bytes, 0) !== 'RIFF' || tag(bytes, 8) !== 'WAVE') throw new Error('not a WAV file');
  let channels = 0;
  let bits = 0;
  let offset = 12;
  while (offset + 8 <= bytes.length) {
    const id = tag(bytes, offset);
    const size = view.getUint32(offset + 4, true);
    const body = offset + 8;
    if (id === 'fmt ') {
      channels = view.getUint16(body + 2, true);
      bits = view.getUint16(body + 14, true);
    } else if (id === 'data') {
      if (channels !== 2 || bits !== 32) throw new Error('expected stereo 32-bit float');
      const frames = size / 8;
      const left = new Float32Array(frames);
      const right = new Float32Array(frames);
      for (let frame = 0; frame < frames; frame++) {
        left[frame] = view.getFloat32(body + frame * 8, true);
        right[frame] = view.getFloat32(body + frame * 8 + 4, true);
      }
      return { left, right };
    }
    offset = body + size + (size % 2);
  }
  throw new Error('the WAV file has no data');
}

export function loadEngine(): WasmEngine {
  return new WasmEngine(readFileSync(WASM_PATH));
}

function goldenCasesIn(directory: string): GoldenCase[] {
  return readdirSync(directory)
    .filter((file) => file.endsWith('.lplog'))
    .toSorted()
    .map((file) => {
      const name = file.slice(0, -'.lplog'.length);
      return {
        name: join(relative(ROOT, directory), name),
        log: parseLog(readFileSync(join(directory, file))),
        reference: {
          ...parseWav(readFileSync(join(directory, `${name}.wav`))),
          replies: new Uint8Array(readFileSync(join(directory, `${name}.replies`))),
        },
      };
    });
}

export function goldenCases(): GoldenCase[] {
  return GOLDEN_DIRS.flatMap(goldenCasesIn);
}

export function replay(engine: WasmEngine, log: CommandLog): Rendered {
  const left = new Float32Array(log.frames);
  const right = new Float32Array(log.frames);
  const replies: number[] = [];
  let next = 0;
  let frame = 0;
  while (frame < log.frames) {
    for (let entry = log.entries[next]; entry !== undefined && entry.frame <= frame; ) {
      engine.push(entry.records);
      next += 1;
      entry = log.entries[next];
    }
    const count = engine.process(Math.min(QUANTUM, log.frames - frame));
    if (count === 0) throw new Error('the engine rendered nothing');
    left.set(engine.left.subarray(0, count), frame);
    right.set(engine.right.subarray(0, count), frame);
    for (let written = engine.drain(); written > 0; written = engine.drain()) {
      replies.push(...engine.replies.subarray(0, written));
    }
    frame += count;
  }
  return { left, right, replies: Uint8Array.from(replies) };
}
