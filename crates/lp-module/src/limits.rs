/// Engine capacity. The engine preallocates for every value here when it is
/// created, so a small device runs a smaller configuration of the same code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Voices that can sound at once across the whole engine.
    pub voices: u16,
    /// Voices one melodic track can use.
    pub voices_per_track: u16,
    /// Tracks.
    pub tracks: u16,
    /// Rows of one kit track.
    pub kit_rows: u16,
    /// Instruments.
    pub instruments: u16,
    /// Clips: the document's own, and after them one voiced chord part for
    /// each pattern on each track.
    pub clips: u16,
    /// Patterns.
    pub patterns: u16,
    /// Rows of the song.
    pub song_rows: u16,
    /// Send buses.
    pub buses: u16,
    /// Insert slots on each track, each bus and the master.
    pub inserts: u16,
    /// Slots of the sample pool.
    pub samples: u16,
    /// Frames in the longest sample the pool takes.
    pub sample_frames: u32,
    /// Bytes of PCM the samples in the pool's slots may hold together.
    pub sample_pool_bytes: u32,
}

impl Limits {
    /// The configuration the full document model is designed for.
    pub const FULL: Self = Self {
        voices: 64,
        voices_per_track: 8,
        tracks: 16,
        kit_rows: 16,
        instruments: 64,
        clips: 1024 + 128 * 16,
        patterns: 128,
        song_rows: 256,
        buses: 2,
        inserts: 4,
        samples: 128,
        sample_frames: 60 * crate::SAMPLE_RATE,
        sample_pool_bytes: 96 * 1024 * 1024,
    };
}
