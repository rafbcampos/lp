//! The module API: one internal interface behind which every synth engine and
//! audio effect is compiled in.
//!
//! A module receives notes, resolved parameters, a [`Block`] and audio. It has
//! no I/O, no host access and no document access. Everything on the audio path
//! ([`Source::render`], [`Effect::process`], the note callbacks) must not
//! allocate, lock or panic.
#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod descriptor;
mod limits;
mod migration;
mod process;
mod sample;
mod swing;

pub use descriptor::{
    Cost, Curve, Descriptor, DescriptorError, Flags, Kind, MAX_MAIN_PARAMS, MAX_PARAMS, Page,
    Param, ParamId, Range, Unit, Visual,
};
pub use limits::Limits;
pub use migration::{Migration, NewerVersion, StoredValues};
pub use process::{Block, Effect, Init, NoteOn, ParamBlock, Source, Status, Stereo};
pub use sample::{FIRST_SLICE_NOTE, MAX_SLICES, Sample, SampleInit, SampleMode};
pub use swing::Swing;

/// The fixed rate the core runs at, in frames per second.
pub const SAMPLE_RATE: u32 = 48_000;

/// The key in a module's `help.toml` whose text explains the module itself, beside the
/// keys of its parameters.
pub const MODULE_HELP: &str = "module";

/// The largest number of frames a module is asked to render in one call.
pub const MAX_SUB_BLOCK: usize = 16;
