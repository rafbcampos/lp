
import { describe, expect, it } from 'vitest';

import type { Telemetry } from '../src/generated/protocol.ts';
import {
  MOD_SLOTS,
  RECORD_HEADER_BYTES,
  TELEMETRY_BYTES,
  TELEMETRY_INTERVAL_FRAMES,
} from '../src/generated/records.ts';
import {
  type EngineLoss,
  NOTE_OFF_RECORD_BYTES,
  NOTE_ON_RECORD_BYTES,
  readReplies,
  writeNoteOff,
  writeNoteOn,
} from '../src/host/records.ts';
import { goldenCases, loadEngine } from './support/golden.ts';

function telemetryIn(bytes: Uint8Array, length = bytes.length): Telemetry[] {
  const reports: Telemetry[] = [];
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  readReplies(view, 0, length, {
    telemetry: (telemetry) => reports.push(telemetry),
    scope: () => {},
    lost: () => {},
    forEditor: () => {},
  });
  return reports;
}

function renderSeconds(engine: ReturnType<typeof loadEngine>, seconds: number): Telemetry[] {
  const reports: Telemetry[] = [];
  for (let quantum = 0; quantum < (seconds * 48_000) / 128; quantum++) {
    engine.process(128);
    reports.push(...telemetryIn(engine.replies, engine.drain()));
  }
  return reports;
}

describe('command records', () => {
  it('writes a note-on as kind, length, pitch, velocity', () => {
    const bytes = new Uint8Array(NOTE_ON_RECORD_BYTES);
    const end = writeNoteOn(new DataView(bytes.buffer), 0, 60, 90);
    expect(end).toBe(NOTE_ON_RECORD_BYTES);
    expect(Array.from(bytes)).toEqual([1, 0, 2, 0, 60, 90]);
  });

  it('writes a note-off after a note-on in one batch', () => {
    const bytes = new Uint8Array(NOTE_ON_RECORD_BYTES + NOTE_OFF_RECORD_BYTES);
    const view = new DataView(bytes.buffer);
    const end = writeNoteOff(view, writeNoteOn(view, 0, 69, 127), 69);
    expect(end).toBe(bytes.length);
    expect(Array.from(bytes)).toEqual([1, 0, 2, 0, 69, 127, 2, 0, 1, 0, 69]);
  });

  it('starts and releases a voice in the engine', () => {
    const engine = loadEngine();
    const on = new Uint8Array(NOTE_ON_RECORD_BYTES);
    writeNoteOn(new DataView(on.buffer), 0, 69, 127);
    engine.push(on);
    const held = renderSeconds(engine, 0.5);
    expect(held.at(-1)?.active_voices).toBe(1);
    expect(held.at(-1)?.peak_left).toBeGreaterThan(0.1);

    const off = new Uint8Array(NOTE_OFF_RECORD_BYTES);
    writeNoteOff(new DataView(off.buffer), 0, 69);
    engine.push(off);
    const released = renderSeconds(engine, 1);
    expect(released.at(-1)?.active_voices).toBe(0);
    expect(released.at(-1)?.peak_left).toBe(0);
  });
});

describe('a batch of commands larger than the engine takes', () => {
  it('is refused without an error and the engine says one was lost', () => {
    const engine = loadEngine();
    expect(engine.push(new Uint8Array(engine.commandCapacity + 1))).toBe(false);
    const losses: EngineLoss[] = [];
    for (let quantum = 0; quantum < 4; quantum++) {
      engine.process(128);
      const view = new DataView(engine.replies.buffer, engine.replies.byteOffset, engine.replies.byteLength);
      readReplies(view, 0, engine.drain(), {
        telemetry: () => {},
        scope: () => {},
        lost: (loss) => losses.push(loss),
        forEditor: () => {},
      });
    }
    expect(losses).toEqual([{ stamps: 0, commandBatches: 1 }]);

    const on = new Uint8Array(NOTE_ON_RECORD_BYTES);
    writeNoteOn(new DataView(on.buffer), 0, 69, 127);
    expect(engine.push(on)).toBe(true);
    expect(renderSeconds(engine, 0.5).at(-1)?.active_voices).toBe(1);
  });
});

describe('reply records', () => {
  it('reads the telemetry the native engine wrote', () => {
    for (const golden of goldenCases()) {
      const reports = telemetryIn(golden.reference.replies);
      const expected = Math.floor(golden.log.frames / TELEMETRY_INTERVAL_FRAMES);
      expect(reports.map((report) => report.frame)).toEqual(
        Array.from({ length: expected }, (_, index) => (index + 1) * TELEMETRY_INTERVAL_FRAMES),
      );
      expect(Math.max(...reports.map((report) => report.active_voices))).toBeGreaterThan(0);
      expect(reports.at(-1)?.active_voices).toBe(0);
      expect(reports.at(-1)?.mod_slots).toEqual(Array.from({ length: MOD_SLOTS }, () => 0));
      expect(reports.at(-1)?.load).toBe(0);
    }
  });

  it('skips unknown records and stops at one that is cut short', () => {
    const [golden] = goldenCases();
    if (golden === undefined) throw new Error('no golden cases');
    const first = golden.reference.replies.subarray(0, RECORD_HEADER_BYTES + TELEMETRY_BYTES);
    const unknown = Uint8Array.from([0xee, 0xee, 3, 0, 9, 9, 9]);
    const bytes = Uint8Array.from([...unknown, ...first, ...first.subarray(0, 10)]);
    expect(telemetryIn(bytes).map((report) => report.frame)).toEqual([TELEMETRY_INTERVAL_FRAMES]);
  });

  it('rejects telemetry that is not valid', () => {
    const [golden] = goldenCases();
    if (golden === undefined) throw new Error('no golden cases');
    const record = Uint8Array.from(golden.reference.replies.subarray(0, RECORD_HEADER_BYTES + TELEMETRY_BYTES));
    expect(telemetryIn(record)).toHaveLength(1);
    new DataView(record.buffer).setFloat32(4 + 8, Number.NaN, true);
    expect(telemetryIn(record)).toHaveLength(0);
  });
});
