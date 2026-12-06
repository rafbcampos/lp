pub const TRACKS: usize = 16;
pub const KIT_ROWS: usize = 16;
pub const CHOKE_GROUPS: usize = 16;
pub const PATTERNS: usize = 128;
pub const CLIPS: usize = 1024;
pub const STEPS: u16 = 128;
pub const NOTES: usize = 6;
pub const LOCKS: usize = 8;
pub const COMMANDS: usize = 3;
pub const INSTRUMENTS: usize = 64;
pub const MOD_SLOTS: usize = 4;
pub const SAMPLES: usize = 128;
pub const SAMPLE_FRAMES: u32 = 60 * 48_000;
pub const SAMPLE_POOL_BYTES: u64 = 96 * 1024 * 1024;
pub const SLICES: usize = 64;
pub const PEAK_BUCKETS: usize = 1_024;
pub const PEAK_SPAN_FRAMES: u32 = 256;

#[must_use]
pub const fn most_peak_pairs(frames: u32) -> usize {
    let fine = frames.div_ceil(PEAK_SPAN_FRAMES) as usize;
    if fine > PEAK_BUCKETS { fine } else { PEAK_BUCKETS }
}
pub const ONSETS: usize = 4_096;
pub const SAMPLE_NAME_CHARS: usize = 64;
pub const SONG_ROWS: usize = 256;
pub const INSERTS: usize = 4;
pub const BUSES: usize = 2;
pub const TEMPO_MIN: u32 = 4_000;
pub const TEMPO_MAX: u32 = 24_000;
pub const MIDI_MAX: u8 = 127;
pub const GATE_TICKS: u32 = 128 * 480;
pub const BEND_SEMITONES: f32 = 48.0;
pub const RETRIG_HITS: u8 = 16;
