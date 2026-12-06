#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)
)]

pub mod cadence;
pub mod chord;
pub mod diatonic;
pub mod key;
pub mod melody;
pub mod meter;
pub mod offer;
pub mod palette;
pub mod progression;
pub mod region;
pub mod rng;
pub mod roman;
pub mod scale;
pub mod span;
pub mod spelling;
pub mod suggest;
mod symbol;
pub mod text;
pub mod voice_leading;
pub mod voicing;

use lp_model::PitchClass;

fn raised(pitch: PitchClass, semitones: u8) -> PitchClass {
    PitchClass::of(pitch.semitones() + semitones % 12)
}

fn pitches_in(low: u8, high: u8) -> impl Iterator<Item = u8> {
    low..=high.min(lp_model::limits::MIDI_MAX)
}
