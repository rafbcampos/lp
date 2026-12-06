// Generated from the Rust core by `lp-cli generate`. Do not edit.
// Records are little-endian: kind u16, length u16, payload.

export const SAMPLE_RATE = 48000;
export const SAMPLE_FILE_MOST_BYTES = 100663296;
export const TICK_RATE_DIVISOR = 300000;
export const RECORD_HEADER_BYTES = 4;
export const RECORD_KIND_OFFSET = 0;
export const RECORD_LENGTH_OFFSET = 2;
export const NOTE_ON_KIND = 1;
export const NOTE_ON_BYTES = 2;
export const NOTE_ON_PITCH_OFFSET = 0;
export const NOTE_ON_VELOCITY_OFFSET = 1;
export const NOTE_OFF_KIND = 2;
export const NOTE_OFF_BYTES = 1;
export const NOTE_OFF_PITCH_OFFSET = 0;
export const NO_SONG_ROW = 65535;
export const SONG_ENDED_KIND = 4;
export const SONG_ENDED_BYTES = 4;
export const PARAM_STAMP_KIND = 5;
export const PARAM_STAMP_BYTES = 28;
export const LOST_KIND = 9;
export const LOST_BYTES = 8;
export const LOST_STAMPS_OFFSET = 0;
export const LOST_COMMAND_BATCHES_OFFSET = 4;
export const TRACKS = 16;
export const MOD_SLOTS = 4;
export const BUSES = 2;
export const INSERT_SLOTS = 4;
export const CHAIN_TRACK = 1;
export const CHAIN_BUS = 2;
export const CHAIN_MASTER = 3;
export const SET_INSERT_KIND = 15;
export const SET_INSERT_BYTES = 5;
export const SET_INSERT_CHAIN_OFFSET = 0;
export const SET_INSERT_OWNER_OFFSET = 1;
export const SET_INSERT_SLOT_OFFSET = 2;
export const SET_INSERT_MODULE_OFFSET = 3;
export const NO_PATTERN = 65535;
export const LIVE_NOTE_ON_KIND = 3;
export const LIVE_NOTE_ON_BYTES = 4;
export const LIVE_NOTE_ON_TRACK_OFFSET = 0;
export const LIVE_NOTE_ON_ROW_OFFSET = 1;
export const LIVE_NOTE_ON_PITCH_OFFSET = 2;
export const LIVE_NOTE_ON_VELOCITY_OFFSET = 3;
export const LIVE_NOTE_OFF_KIND = 4;
export const LIVE_NOTE_OFF_BYTES = 3;
export const LIVE_NOTE_OFF_TRACK_OFFSET = 0;
export const LIVE_NOTE_OFF_ROW_OFFSET = 1;
export const LIVE_NOTE_OFF_PITCH_OFFSET = 2;
export const NOTE_STAMP_KIND = 2;
export const NOTE_STAMP_BYTES = 23;
export const SCOPE_KIND = 3;
export const SCOPE_BYTES = 130;
export const SCOPE_SAMPLES_OFFSET = 2;
export const SCOPE_FIRST_OFFSET = 0;
export const SCOPE_FRAMES = 512;
export const SCOPE_CHUNK = 32;
export const TELEMETRY_INTERVAL_FRAMES = 1600;
export const SAMPLE_BEGIN_KIND = 33;
export const SAMPLE_BEGIN_BYTES = 7;
export const SAMPLE_BEGIN_SAMPLE_OFFSET = 0;
export const SAMPLE_BEGIN_FRAMES_OFFSET = 2;
export const SAMPLE_BEGIN_CHANNELS_OFFSET = 6;
export const SAMPLE_CHUNK_KIND = 34;
export const SAMPLE_CHUNK_HEADER_BYTES = 6;
export const SAMPLE_CHUNK_SAMPLE_OFFSET = 0;
export const SAMPLE_CHUNK_FIRST_FRAME_OFFSET = 2;
export const SAMPLE_CHUNK_FRAMES = 960;
export const SAMPLE_READY_KIND = 35;
export const SAMPLE_READY_BYTES = 2;
export const TELEMETRY_KIND = 1;
export const TELEMETRY_BYTES = 256;
export const TELEMETRY_FRAME_OFFSET = 0;
export const TELEMETRY_PEAK_LEFT_OFFSET = 8;
export const TELEMETRY_PEAK_RIGHT_OFFSET = 12;
export const TELEMETRY_ACTIVE_VOICES_OFFSET = 16;
export const TELEMETRY_TEMPO_OFFSET = 20;
export const TELEMETRY_TICK_OFFSET = 24;
export const TELEMETRY_ROW_START_OFFSET = 32;
export const TELEMETRY_PATTERN_OFFSET = 40;
export const TELEMETRY_QUEUED_OFFSET = 42;
export const TELEMETRY_PLAYING_OFFSET = 44;
export const TELEMETRY_TRACK_PEAKS_OFFSET = 45;
export const TELEMETRY_MOD_SLOTS_OFFSET = 109;
export const TELEMETRY_MOD_INSTRUMENT_OFFSET = 125;
export const TELEMETRY_LOAD_OFFSET = 127;
export const TELEMETRY_SONG_ROW_OFFSET = 131;
export const TELEMETRY_METER_OFFSET = 133;
export const TELEMETRY_METERED_OFFSET = 137;
export const TELEMETRY_PLAYHEADS_OFFSET = 138;
export const TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET = 154;
export const TELEMETRY_STAGES_TRACK_OFFSET = 156;
export const TELEMETRY_STAGE_FADER_OFFSET = 180;
export const TELEMETRY_STAGES_BUSES_OFFSET = 184;
export const TELEMETRY_STAGES_MASTER_OFFSET = 232;
export const CHAIN_STAGES = 6;
export const CHAIN_STAGE_IN = 0;
export const CHAIN_STAGE_EQ = 5;
export const PLAYHEADS = 4;
export const NO_PLAYHEAD = 4294967295;

export const moduleNumbers = {
  'lp.va': 0,
  'lp.drum': 1,
  'lp.fm': 10,
  'lp.wavetable': 11,
  'lp.acid': 9,
  'lp.string': 12,
  'lp.pad': 13,
  'lp.sampler': 17,
  'lp.reverb': 2,
  'lp.delay': 3,
  'lp.chorus': 4,
  'lp.drive': 5,
  'lp.distortion': 6,
  'lp.filter': 7,
  'lp.compressor': 8,
  'lp.space': 14,
  'lp.resonator': 15,
  'lp.grain': 16,
} as const;
