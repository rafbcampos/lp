use bytemuck::{Pod, Zeroable};

use crate::command::{SetParam, TRACKS};
use crate::ids::{InstrumentId, PatternId, RowId, SampleId, TrackId};
use crate::modulation::MOD_SLOTS;
use crate::place::ParamRecord;
use crate::record::{self, Records};

pub const KIND_TELEMETRY: u16 = 1;
pub const KIND_NOTE_STAMP: u16 = 2;
pub const KIND_SCOPE: u16 = 3;
pub const KIND_SONG_ENDED: u16 = 4;
pub const KIND_PARAM_STAMP: u16 = 5;
pub const KIND_RECORD_CHUNK: u16 = 6;
pub const KIND_RECORD_STOPPED: u16 = 7;
pub const KIND_SAMPLE_REFUSED: u16 = 8;
pub const KIND_LOST: u16 = 9;

pub const NO_SONG_ROW: u16 = u16::MAX;

pub const SCOPE_FRAMES: usize = 512;
pub const SCOPE_CHUNK: usize = 32;

pub const TELEMETRY_INTERVAL: u32 = lp_module::SAMPLE_RATE / 30;

pub const RECORD_CHUNK_FRAMES: usize = crate::SUB_BLOCK;

pub const STAGE_INSERTS: usize = 4;
pub const STAGE_BUSES: usize = 2;
pub const CHAIN_STAGES: usize = STAGE_INSERTS + 2;
pub const CHAIN_STAGE_IN: usize = 0;
pub const CHAIN_STAGE_EQ: usize = CHAIN_STAGES - 1;

#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[cfg_attr(feature = "schema", derive(ts_rs::TS, schemars::JsonSchema))]
#[repr(C, packed)]
pub struct Telemetry {
    #[cfg_attr(feature = "schema", ts(type = "number"))]
    pub frame: u64,
    pub peak_left: f32,
    pub peak_right: f32,
    pub active_voices: u32,
    pub tempo_cbpm: u32,
    #[cfg_attr(feature = "schema", ts(type = "number"))]
    pub tick: u64,
    #[cfg_attr(feature = "schema", ts(type = "number"))]
    pub row_start: u64,
    #[cfg_attr(feature = "schema", ts(type = "number"), schemars(with = "u16"))]
    pub pattern: PatternId,
    #[cfg_attr(feature = "schema", ts(type = "number"), schemars(with = "u16"))]
    pub queued: PatternId,
    pub playing: u8,
    #[cfg_attr(feature = "schema", ts(type = "Array<number>"))]
    pub track_peaks: [f32; TRACKS],
    #[cfg_attr(feature = "schema", ts(type = "Array<number>"))]
    pub mod_slots: [f32; MOD_SLOTS],
    #[cfg_attr(feature = "schema", ts(type = "number"), schemars(with = "u16"))]
    pub mod_instrument: InstrumentId,
    pub load: f32,
    pub song_row: u16,
    pub meter: f32,
    pub metered: u8,
    #[cfg_attr(feature = "schema", ts(type = "Array<number>"))]
    pub playheads: [u32; PLAYHEADS],
    #[cfg_attr(feature = "schema", ts(type = "number"), schemars(with = "u16"))]
    pub playhead_instrument: InstrumentId,
    #[cfg_attr(feature = "schema", ts(type = "Array<number>"))]
    pub stages_track: [f32; CHAIN_STAGES],
    pub stage_fader: f32,
    #[cfg_attr(feature = "schema", ts(type = "Array<number>"))]
    pub stages_buses: [f32; STAGE_BUSES * CHAIN_STAGES],
    #[cfg_attr(feature = "schema", ts(type = "Array<number>"))]
    pub stages_master: [f32; CHAIN_STAGES],
}

pub const PLAYHEADS: usize = 4;
pub const NO_PLAYHEAD: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct NoteStamp {
    pub track: TrackId,
    pub row: RowId,
    pub pitch: u8,
    pub velocity: u8,
    pub tick: u64,
    pub row_start: u64,
    pub pattern: PatternId,
    pub playing: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct Scope {
    pub first: u16,
    pub frames: [f32; SCOPE_CHUNK],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SongEnded {
    pub run: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct ParamStamp {
    set: ParamRecord,
    pub tick: u64,
    pub row_start: u64,
    pub pattern: PatternId,
}

impl ParamStamp {
    #[must_use]
    pub fn new(set: SetParam, tick: u64, row_start: u64, pattern: PatternId) -> Self {
        Self { set: ParamRecord::new(set.place, set.param, set.value), tick, row_start, pattern }
    }

    #[must_use]
    pub fn set(&self) -> Option<SetParam> {
        let record = self.set;
        Some(SetParam { place: record.place()?, param: record.param(), value: record.value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct RecordChunk {
    pub first_frame: u32,
    pub frames: [f32; RECORD_CHUNK_FRAMES * 2],
}

impl RecordChunk {
    pub fn stereo(&self) -> impl Iterator<Item = (f32, f32)> {
        let frames = self.frames;
        (0..RECORD_CHUNK_FRAMES)
            .filter_map(move |frame| Some((*frames.get(2 * frame)?, *frames.get(2 * frame + 1)?)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct RecordStopped {
    pub frames: u32,
    pub overrun: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedBecause {
    NoSuchSlot,
    TooLong,
    PoolFull,
    OutOfMemory,
    Incomplete,
}

impl RefusedBecause {
    const ALL: [Self; 5] =
        [Self::NoSuchSlot, Self::TooLong, Self::PoolFull, Self::OutOfMemory, Self::Incomplete];

    fn code(self) -> u8 {
        match self {
            Self::NoSuchSlot => 0,
            Self::TooLong => 1,
            Self::PoolFull => 2,
            Self::OutOfMemory => 3,
            Self::Incomplete => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SampleRefused {
    pub sample: SampleId,
    because: u8,
}

impl SampleRefused {
    #[must_use]
    pub fn new(sample: SampleId, because: RefusedBecause) -> Self {
        Self { sample, because: because.code() }
    }

    #[must_use]
    pub fn because(&self) -> Option<RefusedBecause> {
        RefusedBecause::ALL.into_iter().find(|reason| reason.code() == self.because)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct Lost {
    pub stamps: u32,
    pub command_batches: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reply {
    Telemetry(Telemetry),
    NoteStamp(NoteStamp),
    Scope(Scope),
    SongEnded(SongEnded),
    ParamStamp(ParamStamp),
    RecordChunk(RecordChunk),
    RecordStopped(RecordStopped),
    SampleRefused(SampleRefused),
    Lost(Lost),
}

impl Reply {
    pub fn encode(&self, out: &mut alloc::vec::Vec<u8>) {
        let (kind, payload) = self.record();
        record::append(out, kind, payload);
    }

    pub(crate) fn write(&self, out: &mut [u8]) -> Option<usize> {
        let (kind, payload) = self.record();
        record::write(out, kind, payload)
    }

    fn record(&self) -> (u16, &[u8]) {
        match self {
            Self::Telemetry(payload) => (KIND_TELEMETRY, bytemuck::bytes_of(payload)),
            Self::NoteStamp(payload) => (KIND_NOTE_STAMP, bytemuck::bytes_of(payload)),
            Self::Scope(payload) => (KIND_SCOPE, bytemuck::bytes_of(payload)),
            Self::SongEnded(payload) => (KIND_SONG_ENDED, bytemuck::bytes_of(payload)),
            Self::ParamStamp(payload) => (KIND_PARAM_STAMP, bytemuck::bytes_of(payload)),
            Self::RecordChunk(payload) => (KIND_RECORD_CHUNK, bytemuck::bytes_of(payload)),
            Self::RecordStopped(payload) => (KIND_RECORD_STOPPED, bytemuck::bytes_of(payload)),
            Self::SampleRefused(payload) => (KIND_SAMPLE_REFUSED, bytemuck::bytes_of(payload)),
            Self::Lost(payload) => (KIND_LOST, bytemuck::bytes_of(payload)),
        }
    }

    fn from_record(kind: u16, payload: &[u8]) -> Option<Self> {
        match kind {
            KIND_TELEMETRY => bytemuck::try_pod_read_unaligned(payload).ok().map(Self::Telemetry),
            KIND_NOTE_STAMP => bytemuck::try_pod_read_unaligned(payload).ok().map(Self::NoteStamp),
            KIND_SCOPE => bytemuck::try_pod_read_unaligned(payload).ok().map(Self::Scope),
            KIND_SONG_ENDED => bytemuck::try_pod_read_unaligned(payload).ok().map(Self::SongEnded),
            KIND_PARAM_STAMP => {
                bytemuck::try_pod_read_unaligned(payload).ok().map(Self::ParamStamp)
            }
            KIND_RECORD_CHUNK => {
                bytemuck::try_pod_read_unaligned(payload).ok().map(Self::RecordChunk)
            }
            KIND_RECORD_STOPPED => bytemuck::try_pod_read_unaligned(payload)
                .ok()
                .filter(|stopped: &RecordStopped| stopped.overrun <= 1)
                .map(Self::RecordStopped),
            KIND_SAMPLE_REFUSED => bytemuck::try_pod_read_unaligned(payload)
                .ok()
                .filter(|refused: &SampleRefused| refused.because().is_some())
                .map(Self::SampleRefused),
            KIND_LOST => bytemuck::try_pod_read_unaligned(payload).ok().map(Self::Lost),
            _ => None,
        }
    }
}

pub fn decode(records: &[u8]) -> impl Iterator<Item = Reply> + '_ {
    Records::new(records).filter_map(|(kind, payload)| Reply::from_record(kind, payload))
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;

    #[test]
    fn a_recorded_chunk_and_the_end_of_a_recording_survive_encoding() {
        let mut frames = [0.0; RECORD_CHUNK_FRAMES * 2];
        for (value, number) in frames.iter_mut().zip(0_u8..) {
            *value = f32::from(number);
        }
        let chunk = RecordChunk { first_frame: 0x0102_0304, frames };
        let stopped = RecordStopped { frames: 0x0506_0708, overrun: 1 };
        let mut bytes = Vec::new();
        Reply::RecordChunk(chunk).encode(&mut bytes);
        Reply::RecordStopped(stopped).encode(&mut bytes);
        assert_eq!(bytes[..8], [6, 0, 132, 0, 4, 3, 2, 1]);
        assert_eq!(bytes[12..16], 1.0_f32.to_le_bytes());
        assert_eq!(bytes[136..], [7, 0, 5, 0, 8, 7, 6, 5, 1]);
        let decoded: Vec<Reply> = decode(&bytes).collect();
        assert_eq!(decoded, [Reply::RecordChunk(chunk), Reply::RecordStopped(stopped)]);
        let refused = SampleRefused::new(SampleId(0x0102), RefusedBecause::PoolFull);
        let mut bytes = Vec::new();
        Reply::SampleRefused(refused).encode(&mut bytes);
        assert_eq!(bytes, [8, 0, 3, 0, 2, 1, 2]);
        assert_eq!(decode(&bytes).collect::<Vec<Reply>>(), [Reply::SampleRefused(refused)]);
        bytes[6] = 5;
        assert_eq!(decode(&bytes).count(), 0, "a reason no build knows");
        let sides: Vec<(f32, f32)> = chunk.stereo().collect();
        assert_eq!(sides.len(), RECORD_CHUNK_FRAMES);
        assert_eq!((sides[0], sides[15]), ((0.0, 1.0), (30.0, 31.0)));
    }

    #[test]
    fn the_largest_reply_is_encoded_whole() {
        let telemetry: Telemetry = Zeroable::zeroed();
        let scope: Scope = Zeroable::zeroed();
        let chunk: RecordChunk = Zeroable::zeroed();
        for reply in [Reply::Telemetry(telemetry), Reply::Scope(scope), Reply::RecordChunk(chunk)] {
            let mut bytes = Vec::new();
            reply.encode(&mut bytes);
            assert_eq!(decode(&bytes).collect::<Vec<Reply>>(), [reply]);
        }
    }
}
