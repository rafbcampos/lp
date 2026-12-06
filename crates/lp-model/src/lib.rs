#![forbid(unsafe_code)]

mod document;
mod ids;
mod json;
pub mod limits;
mod pitch;
mod samples;
mod time;
mod validate;

pub use document::{
    Arp, ArpMode, Bus, ChordEvent, ChordPart, ChordQuality, ChordRhythm, ChordSpread, Clip,
    Condition, Eq, Fx, Instrument, KitRow, Line, Lock, LockMode, Master, Meta, ModKind, ModSlot,
    ModTarget, ModuleRef, Note, OnsetMark, ParamTarget, Pattern, Project, SampleMeta, SampleMode,
    SampleUse, SliceBy, SongRow, Step, StepCommand, Track, TrackKind, TrackRole,
};
pub use ids::{ClipId, InstrumentId, ParamId, PatternId, RowId, SampleId, TrackId};
pub use json::{LoadError, SCHEMA_VERSION, from_json, to_json};
pub use pitch::{Key, PitchClass, ScaleId, Tones};
pub use samples::Samples;
pub use time::{Meter, StepDiv, Swing, TICKS_PER_QUARTER, TICKS_PER_WHOLE};
pub use validate::{Entity, ModelError, StepError, is_sample, validate, validate_change};
