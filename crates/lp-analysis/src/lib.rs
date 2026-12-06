#![forbid(unsafe_code)]

mod audio;
mod crossings;
mod hash;
mod header;
mod import;
#[cfg(test)]
mod onset_tests;
mod onsets;
mod peaks;
#[cfg(test)]
mod reference;
mod slices;
mod wav;

pub use audio::{Audio, Channels, MAX_FRAMES, RaggedFrames, SAMPLE_RATE};
pub use crossings::{CROSSING_SPAN, NO_CROSSING, crossings};
pub use hash::hash;
pub use header::{Container, Declared, MAX_FILE_BYTES, read_header};
pub use import::{ImportError, import};
pub use onsets::{MIN_SLICE_SPACING, Onset, Onsets, detect_onsets};
pub use peaks::{PEAK_BUCKETS, Peak, Peaks, peaks};
pub use slices::{MAX_SLICES, equal_slices, grid_slices};
pub use wav::{WavError, decode_wav, encode_wav};
