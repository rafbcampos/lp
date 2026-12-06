import { describe, expect, it } from 'vitest';

import type { Telemetry } from '../src/generated/protocol.ts';
import {
  MOD_SLOTS,
  NOTE_STAMP_BYTES,
  NOTE_STAMP_KIND,
  PARAM_STAMP_BYTES,
  PARAM_STAMP_KIND,
  RECORD_HEADER_BYTES,
  SONG_ENDED_BYTES,
  SONG_ENDED_KIND,
  TELEMETRY_BYTES,
  TELEMETRY_LOAD_OFFSET,
  TELEMETRY_METERED_OFFSET,
  TELEMETRY_METER_OFFSET,
  TELEMETRY_PLAYHEADS_OFFSET,
  TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET,
  TELEMETRY_STAGES_BUSES_OFFSET,
  TELEMETRY_STAGES_MASTER_OFFSET,
  TELEMETRY_STAGES_TRACK_OFFSET,
  TELEMETRY_STAGE_FADER_OFFSET,
  BUSES,
  CHAIN_STAGES,
  PLAYHEADS,
  TELEMETRY_MOD_INSTRUMENT_OFFSET,
  TELEMETRY_MOD_SLOTS_OFFSET,
  TELEMETRY_SONG_ROW_OFFSET,
  TELEMETRY_TRACK_PEAKS_OFFSET,
  TRACKS,
} from '../src/generated/records.ts';
import { readReplies } from '../src/host/records.ts';
import { goldenCases, loadEngine } from './support/golden.ts';

interface Heard {
  readonly telemetry: Telemetry[];
  readonly forEditor: number[][];
  readonly order: string[];
}

function hear(bytes: Uint8Array, length = bytes.length): Heard {
  const heard: Heard = { telemetry: [], forEditor: [], order: [] };
  readReplies(new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), 0, length, {
    telemetry: (telemetry) => {
      heard.telemetry.push(telemetry);
      heard.order.push('telemetry');
    },
    scope: () => {},
    lost: () => {},
    forEditor: (forwarded) => {
      heard.forEditor.push(Array.from(forwarded));
      heard.order.push(`editor:${forwarded[0] ?? -1}`);
    },
  });
  return heard;
}

function goldenTelemetryRecord(): Uint8Array {
  const [golden] = goldenCases();
  if (golden === undefined) throw new Error('no golden cases');
  return Uint8Array.from(
    golden.reference.replies.subarray(0, RECORD_HEADER_BYTES + TELEMETRY_BYTES),
  );
}

function record(kind: number, size: number, fill: number): Uint8Array {
  const bytes = new Uint8Array(RECORD_HEADER_BYTES + size).fill(fill);
  const view = new DataView(bytes.buffer);
  view.setUint16(0, kind, true);
  view.setUint16(2, size, true);
  return bytes;
}

describe('telemetry decode of the phase 5 fields', () => {
  it('lays the fields out without gaps: track peaks, four slots, their sound, load, song row', () => {
    expect(TELEMETRY_MOD_SLOTS_OFFSET).toBe(TELEMETRY_TRACK_PEAKS_OFFSET + TRACKS * 4);
    expect(TELEMETRY_MOD_INSTRUMENT_OFFSET).toBe(TELEMETRY_MOD_SLOTS_OFFSET + MOD_SLOTS * 4);
    expect(TELEMETRY_LOAD_OFFSET).toBe(TELEMETRY_MOD_INSTRUMENT_OFFSET + 2);
    expect(TELEMETRY_SONG_ROW_OFFSET).toBe(TELEMETRY_LOAD_OFFSET + 4);
    expect(TELEMETRY_METER_OFFSET).toBe(TELEMETRY_SONG_ROW_OFFSET + 2);
    expect(TELEMETRY_METERED_OFFSET).toBe(TELEMETRY_METER_OFFSET + 4);
    expect(TELEMETRY_PLAYHEADS_OFFSET).toBe(TELEMETRY_METERED_OFFSET + 1);
    expect(TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET).toBe(TELEMETRY_PLAYHEADS_OFFSET + PLAYHEADS * 4);
    expect(TELEMETRY_STAGES_TRACK_OFFSET).toBe(TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET + 2);
    expect(TELEMETRY_BYTES).toBe(TELEMETRY_STAGES_MASTER_OFFSET + CHAIN_STAGES * 4);
  });

  it('reads the level after every stage of the focused track, each bus and the master', () => {
    const bytes = goldenTelemetryRecord();
    const view = new DataView(bytes.buffer);
    const put = (offset: number, count: number, first: number): number[] =>
      Array.from({ length: count }, (_, stage) => {
        const level = (first + stage) / 64;
        view.setFloat32(RECORD_HEADER_BYTES + offset + stage * 4, level, true);
        return level;
      });
    const track = put(TELEMETRY_STAGES_TRACK_OFFSET, CHAIN_STAGES, 1);
    const [fader] = put(TELEMETRY_STAGE_FADER_OFFSET, 1, 10);
    const buses = put(TELEMETRY_STAGES_BUSES_OFFSET, BUSES * CHAIN_STAGES, 20);
    const master = put(TELEMETRY_STAGES_MASTER_OFFSET, CHAIN_STAGES, 40);
    const [telemetry] = hear(bytes).telemetry;
    expect(telemetry?.stages_track).toEqual(track);
    expect(telemetry?.stage_fader).toBe(fader);
    expect(telemetry?.stages_buses).toEqual(buses);
    expect(telemetry?.stages_master).toEqual(master);
  });

  it('reads where the focused sampler voices read their sample, and for which sound', () => {
    const bytes = goldenTelemetryRecord();
    const view = new DataView(bytes.buffer);
    [12_000, 4_800, 0xffff_ffff, 0xffff_ffff].forEach((head, index) => {
      view.setUint32(RECORD_HEADER_BYTES + TELEMETRY_PLAYHEADS_OFFSET + index * 4, head, true);
    });
    view.setUint16(RECORD_HEADER_BYTES + TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET, 6, true);
    const [telemetry] = hear(bytes).telemetry;
    expect(telemetry?.playheads).toEqual([12_000, 4_800, 0xffff_ffff, 0xffff_ffff]);
    expect(telemetry?.playhead_instrument).toBe(6);
  });

  it('reads the meter of the open effect and whether it has one', () => {
    const bytes = goldenTelemetryRecord();
    const view = new DataView(bytes.buffer);
    view.setFloat32(RECORD_HEADER_BYTES + TELEMETRY_METER_OFFSET, 6.5, true);
    view.setUint8(RECORD_HEADER_BYTES + TELEMETRY_METERED_OFFSET, 1);
    const [telemetry] = hear(bytes).telemetry;
    expect(telemetry?.meter).toBe(6.5);
    expect(telemetry?.metered).toBe(1);
  });

  it('reads each slot from its own place and the load after them', () => {
    const bytes = goldenTelemetryRecord();
    const view = new DataView(bytes.buffer);
    const slots = [-1, 0.25, 0.5, 1];
    slots.forEach((value, slot) => {
      view.setFloat32(RECORD_HEADER_BYTES + TELEMETRY_MOD_SLOTS_OFFSET + slot * 4, value, true);
    });
    view.setFloat32(RECORD_HEADER_BYTES + TELEMETRY_LOAD_OFFSET, 1.5, true);
    view.setUint16(RECORD_HEADER_BYTES + TELEMETRY_SONG_ROW_OFFSET, 7, true);
    const [telemetry] = hear(bytes).telemetry;
    expect(telemetry?.mod_slots).toEqual(slots);
    expect(telemetry?.load).toBe(1.5);
    expect(telemetry?.song_row).toBe(7);
  });

  it('rejects a load, a slot or a meter that is not a finite number', () => {
    for (const offset of [
      TELEMETRY_LOAD_OFFSET,
      TELEMETRY_MOD_SLOTS_OFFSET + 8,
      TELEMETRY_METER_OFFSET,
    ]) {
      for (const value of [Number.NaN, Number.POSITIVE_INFINITY]) {
        const bytes = goldenTelemetryRecord();
        new DataView(bytes.buffer).setFloat32(RECORD_HEADER_BYTES + offset, value, true);
        expect(hear(bytes).telemetry).toHaveLength(0);
      }
    }
  });

  it('passes on the load the engine was told, and none before it is told', () => {
    const engine = loadEngine();
    const told: number[] = [];
    for (let quantum = 0; quantum < 60; quantum++) {
      if (quantum === 30) engine.setLoad(0.5);
      engine.process(128);
      told.push(...hear(engine.replies, engine.drain()).telemetry.map((report) => report.load));
    }
    expect(told[0]).toBe(0);
    expect(told.at(-1)).toBe(0.5);
  });

  it('keeps telemetry flowing when the engine is told a load that is not a number', () => {
    for (const load of [Number.NaN, Number.POSITIVE_INFINITY, -1]) {
      const engine = loadEngine();
      engine.setLoad(load);
      let reports = 0;
      for (let quantum = 0; quantum < 60; quantum++) {
        engine.process(128);
        reports += hear(engine.replies, engine.drain()).telemetry.length;
      }
      expect(reports).toBeGreaterThan(0);
    }
  });
});

describe('records for the editor', () => {
  it('forwards every param stamp whole, in order with note stamps and the song end', () => {
    const records = [
      record(PARAM_STAMP_KIND, PARAM_STAMP_BYTES, 1),
      record(NOTE_STAMP_KIND, NOTE_STAMP_BYTES, 2),
      goldenTelemetryRecord(),
      record(PARAM_STAMP_KIND, PARAM_STAMP_BYTES, 3),
      record(0xeeee, 9, 4),
      record(PARAM_STAMP_KIND, PARAM_STAMP_BYTES, 5),
      record(SONG_ENDED_KIND, SONG_ENDED_BYTES, 6),
    ];
    const bytes = Uint8Array.from(records.flatMap((each) => Array.from(each)));
    const heard = hear(bytes);
    expect(heard.order).toEqual([
      `editor:${PARAM_STAMP_KIND}`,
      `editor:${NOTE_STAMP_KIND}`,
      'telemetry',
      `editor:${PARAM_STAMP_KIND}`,
      `editor:${PARAM_STAMP_KIND}`,
      `editor:${SONG_ENDED_KIND}`,
    ]);
    expect(heard.forEditor[0]).toEqual(Array.from(records[0] ?? []));
    expect(heard.forEditor[3]).toEqual(Array.from(records[5] ?? []));
  });

  it('keeps a forwarded param stamp when the batch buffer is reused', () => {
    const stamp = record(PARAM_STAMP_KIND, PARAM_STAMP_BYTES, 9);
    const batch = Uint8Array.from(stamp);
    const kept: Uint8Array[] = [];
    readReplies(new DataView(batch.buffer), 0, batch.length, {
      telemetry: () => {},
      scope: () => {},
      lost: () => {},
      forEditor: (forwarded) => kept.push(forwarded),
    });
    batch.fill(0);
    expect(Array.from(kept[0] ?? [])).toEqual(Array.from(stamp));
  });

  it('does not forward a param stamp that is cut short', () => {
    const stamp = record(PARAM_STAMP_KIND, PARAM_STAMP_BYTES, 9);
    expect(hear(stamp, stamp.length - 1).forEditor).toEqual([]);
  });
});
