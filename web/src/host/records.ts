import type { Telemetry } from '../generated/protocol.ts';
import {
  LIVE_NOTE_OFF_BYTES,
  LIVE_NOTE_OFF_KIND,
  LIVE_NOTE_OFF_PITCH_OFFSET,
  LIVE_NOTE_OFF_ROW_OFFSET,
  LIVE_NOTE_OFF_TRACK_OFFSET,
  LIVE_NOTE_ON_BYTES,
  LIVE_NOTE_ON_KIND,
  LIVE_NOTE_ON_PITCH_OFFSET,
  LIVE_NOTE_ON_ROW_OFFSET,
  LIVE_NOTE_ON_TRACK_OFFSET,
  LIVE_NOTE_ON_VELOCITY_OFFSET,
  LOST_BYTES,
  LOST_COMMAND_BATCHES_OFFSET,
  LOST_KIND,
  LOST_STAMPS_OFFSET,
  MOD_SLOTS,
  NOTE_OFF_BYTES,
  NOTE_OFF_KIND,
  NOTE_OFF_PITCH_OFFSET,
  NOTE_ON_BYTES,
  NOTE_ON_KIND,
  NOTE_ON_PITCH_OFFSET,
  NOTE_ON_VELOCITY_OFFSET,
  NOTE_STAMP_KIND,
  PARAM_STAMP_KIND,
  RECORD_HEADER_BYTES,
  RECORD_KIND_OFFSET,
  RECORD_LENGTH_OFFSET,
  SCOPE_BYTES,
  SCOPE_CHUNK,
  SCOPE_FIRST_OFFSET,
  SCOPE_FRAMES,
  SCOPE_KIND,
  SCOPE_SAMPLES_OFFSET,
  SONG_ENDED_KIND,
  TELEMETRY_ACTIVE_VOICES_OFFSET,
  TELEMETRY_BYTES,
  TELEMETRY_FRAME_OFFSET,
  TELEMETRY_KIND,
  TELEMETRY_LOAD_OFFSET,
  TELEMETRY_METERED_OFFSET,
  TELEMETRY_PLAYHEADS_OFFSET,
  TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET,
  TELEMETRY_STAGES_TRACK_OFFSET,
  TELEMETRY_STAGE_FADER_OFFSET,
  TELEMETRY_STAGES_BUSES_OFFSET,
  TELEMETRY_STAGES_MASTER_OFFSET,
  CHAIN_STAGES,
  BUSES,
  PLAYHEADS,
  TELEMETRY_METER_OFFSET,
  TELEMETRY_MOD_INSTRUMENT_OFFSET,
  TELEMETRY_MOD_SLOTS_OFFSET,
  TELEMETRY_PATTERN_OFFSET,
  TELEMETRY_PEAK_LEFT_OFFSET,
  TELEMETRY_PEAK_RIGHT_OFFSET,
  TELEMETRY_PLAYING_OFFSET,
  TELEMETRY_QUEUED_OFFSET,
  TELEMETRY_ROW_START_OFFSET,
  TELEMETRY_SONG_ROW_OFFSET,
  TELEMETRY_TEMPO_OFFSET,
  TELEMETRY_TICK_OFFSET,
  TELEMETRY_TRACK_PEAKS_OFFSET,
  TRACKS,
} from '../generated/records.ts';
import { isTelemetry } from '../generated/validators.js';

export const NOTE_ON_RECORD_BYTES = RECORD_HEADER_BYTES + NOTE_ON_BYTES;
export const NOTE_OFF_RECORD_BYTES = RECORD_HEADER_BYTES + NOTE_OFF_BYTES;
export const LIVE_NOTE_ON_RECORD_BYTES = RECORD_HEADER_BYTES + LIVE_NOTE_ON_BYTES;
export const LIVE_NOTE_OFF_RECORD_BYTES = RECORD_HEADER_BYTES + LIVE_NOTE_OFF_BYTES;

export interface TrackNote {
  readonly track: number;
  readonly row: number;
  readonly pitch: number;
}

export interface EngineLoss {
  readonly stamps: number;
  readonly commandBatches: number;
}

export interface ReplyListeners {
  telemetry(telemetry: Telemetry): void;
  scope(samples: Float32Array): void;
  lost(loss: EngineLoss): void;
  forEditor(record: Uint8Array): void;
}

const scopeSamples = new Float32Array(SCOPE_FRAMES);

function writeHeader(view: DataView, offset: number, kind: number, length: number): number {
  view.setUint16(offset + RECORD_KIND_OFFSET, kind, true);
  view.setUint16(offset + RECORD_LENGTH_OFFSET, length, true);
  return offset + RECORD_HEADER_BYTES;
}

export function writeNoteOn(
  view: DataView,
  offset: number,
  pitch: number,
  velocity: number,
): number {
  const payload = writeHeader(view, offset, NOTE_ON_KIND, NOTE_ON_BYTES);
  view.setUint8(payload + NOTE_ON_PITCH_OFFSET, pitch);
  view.setUint8(payload + NOTE_ON_VELOCITY_OFFSET, velocity);
  return payload + NOTE_ON_BYTES;
}

export function writeNoteOff(view: DataView, offset: number, pitch: number): number {
  const payload = writeHeader(view, offset, NOTE_OFF_KIND, NOTE_OFF_BYTES);
  view.setUint8(payload + NOTE_OFF_PITCH_OFFSET, pitch);
  return payload + NOTE_OFF_BYTES;
}

export function writeLiveNoteOn(
  view: DataView,
  offset: number,
  note: TrackNote,
  velocity: number,
): number {
  const payload = writeHeader(view, offset, LIVE_NOTE_ON_KIND, LIVE_NOTE_ON_BYTES);
  view.setUint8(payload + LIVE_NOTE_ON_TRACK_OFFSET, note.track);
  view.setUint8(payload + LIVE_NOTE_ON_ROW_OFFSET, note.row);
  view.setUint8(payload + LIVE_NOTE_ON_PITCH_OFFSET, note.pitch);
  view.setUint8(payload + LIVE_NOTE_ON_VELOCITY_OFFSET, velocity);
  return payload + LIVE_NOTE_ON_BYTES;
}

export function writeLiveNoteOff(view: DataView, offset: number, note: TrackNote): number {
  const payload = writeHeader(view, offset, LIVE_NOTE_OFF_KIND, LIVE_NOTE_OFF_BYTES);
  view.setUint8(payload + LIVE_NOTE_OFF_TRACK_OFFSET, note.track);
  view.setUint8(payload + LIVE_NOTE_OFF_ROW_OFFSET, note.row);
  view.setUint8(payload + LIVE_NOTE_OFF_PITCH_OFFSET, note.pitch);
  return payload + LIVE_NOTE_OFF_BYTES;
}

const FOR_THE_EDITOR: ReadonlySet<number> = new Set([
  NOTE_STAMP_KIND,
  SONG_ENDED_KIND,
  PARAM_STAMP_KIND,
]);

function readTelemetry(view: DataView, payload: number): Telemetry | null {
  const telemetry = {
    frame: Number(view.getBigUint64(payload + TELEMETRY_FRAME_OFFSET, true)),
    peak_left: view.getFloat32(payload + TELEMETRY_PEAK_LEFT_OFFSET, true),
    peak_right: view.getFloat32(payload + TELEMETRY_PEAK_RIGHT_OFFSET, true),
    active_voices: view.getUint32(payload + TELEMETRY_ACTIVE_VOICES_OFFSET, true),
    tempo_cbpm: view.getUint32(payload + TELEMETRY_TEMPO_OFFSET, true),
    tick: Number(view.getBigUint64(payload + TELEMETRY_TICK_OFFSET, true)),
    row_start: Number(view.getBigUint64(payload + TELEMETRY_ROW_START_OFFSET, true)),
    pattern: view.getUint16(payload + TELEMETRY_PATTERN_OFFSET, true),
    queued: view.getUint16(payload + TELEMETRY_QUEUED_OFFSET, true),
    playing: view.getUint8(payload + TELEMETRY_PLAYING_OFFSET),
    track_peaks: Array.from({ length: TRACKS }, (_, track) =>
      view.getFloat32(payload + TELEMETRY_TRACK_PEAKS_OFFSET + track * 4, true),
    ),
    mod_slots: Array.from({ length: MOD_SLOTS }, (_, slot) =>
      view.getFloat32(payload + TELEMETRY_MOD_SLOTS_OFFSET + slot * 4, true),
    ),
    mod_instrument: view.getUint16(payload + TELEMETRY_MOD_INSTRUMENT_OFFSET, true),
    load: view.getFloat32(payload + TELEMETRY_LOAD_OFFSET, true),
    song_row: view.getUint16(payload + TELEMETRY_SONG_ROW_OFFSET, true),
    meter: view.getFloat32(payload + TELEMETRY_METER_OFFSET, true),
    metered: view.getUint8(payload + TELEMETRY_METERED_OFFSET),
    playheads: Array.from({ length: PLAYHEADS }, (_, head) =>
      view.getUint32(payload + TELEMETRY_PLAYHEADS_OFFSET + head * 4, true),
    ),
    playhead_instrument: view.getUint16(payload + TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET, true),
    stages_track: Array.from({ length: CHAIN_STAGES }, (_, stage) =>
      view.getFloat32(payload + TELEMETRY_STAGES_TRACK_OFFSET + stage * 4, true),
    ),
    stage_fader: view.getFloat32(payload + TELEMETRY_STAGE_FADER_OFFSET, true),
    stages_buses: Array.from({ length: BUSES * CHAIN_STAGES }, (_, stage) =>
      view.getFloat32(payload + TELEMETRY_STAGES_BUSES_OFFSET + stage * 4, true),
    ),
    stages_master: Array.from({ length: CHAIN_STAGES }, (_, stage) =>
      view.getFloat32(payload + TELEMETRY_STAGES_MASTER_OFFSET + stage * 4, true),
    ),
  };
  return isTelemetry(telemetry) ? telemetry : null;
}

function readScopeChunk(view: DataView, payload: number): boolean {
  const first = view.getUint16(payload + SCOPE_FIRST_OFFSET, true);
  for (let i = 0; i < SCOPE_CHUNK; i++) {
    scopeSamples[first + i] = view.getFloat32(payload + SCOPE_SAMPLES_OFFSET + i * 4, true);
  }
  return first + SCOPE_CHUNK >= SCOPE_FRAMES;
}

export function readReplies(
  view: DataView,
  start: number,
  length: number,
  listeners: ReplyListeners,
): void {
  const end = Math.min(start + length, view.byteLength);
  let offset = start;
  while (offset + RECORD_HEADER_BYTES <= end) {
    const kind = view.getUint16(offset + RECORD_KIND_OFFSET, true);
    const size = view.getUint16(offset + RECORD_LENGTH_OFFSET, true);
    const payload = offset + RECORD_HEADER_BYTES;
    if (payload + size > end) return;
    if (kind === TELEMETRY_KIND && size === TELEMETRY_BYTES) {
      const telemetry = readTelemetry(view, payload);
      if (telemetry !== null) listeners.telemetry(telemetry);
    } else if (kind === SCOPE_KIND && size === SCOPE_BYTES) {
      if (readScopeChunk(view, payload)) listeners.scope(scopeSamples);
    } else if (kind === LOST_KIND && size === LOST_BYTES) {
      listeners.lost({
        stamps: view.getUint32(payload + LOST_STAMPS_OFFSET, true),
        commandBatches: view.getUint32(payload + LOST_COMMAND_BATCHES_OFFSET, true),
      });
    } else if (FOR_THE_EDITOR.has(kind)) {
      listeners.forEditor(
        new Uint8Array(view.buffer, view.byteOffset + offset, RECORD_HEADER_BYTES + size).slice(),
      );
    }
    offset = payload + size;
  }
}
