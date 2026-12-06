use alloc::vec::Vec;
use core::mem::size_of;

use bytemuck::{Pod, Zeroable};
use lp_module::ParamId;
pub use lp_module::SampleMode;

pub use crate::ids::{
    BusId, ChokeGroup, ClipId, InstrumentId, ModSlotId, ModuleNumber, PatternId, RowId, SampleId,
    SlotId, TrackId,
};
pub use crate::modulation::{ModKind, ModTarget};
pub use crate::place::{
    CHAIN_BUS, CHAIN_MASTER, CHAIN_TRACK, ChainPlace, InsertRecord, LockTarget, ParamPlace,
};
use crate::place::{
    FocusRecord, InsertMixRecord, InsertSidechainRecord, LockRecord, ModSlotRecord, NO_CHAIN,
    ParamRecord, RecordStartRecord, SamplerRecord, StepCommandRecord, StepRecord,
};
use crate::record::{self, Records};

pub const KIND_NOTE_ON: u16 = 1;
pub const KIND_NOTE_OFF: u16 = 2;
pub const KIND_LIVE_NOTE_ON: u16 = 3;
pub const KIND_LIVE_NOTE_OFF: u16 = 4;
pub const KIND_SET_TEMPO: u16 = 5;
pub const KIND_PLAY: u16 = 6;
pub const KIND_STOP: u16 = 7;
pub const KIND_QUEUE_PATTERN: u16 = 8;
pub const KIND_SET_RECORD: u16 = 9;
pub const KIND_SET_FOCUS: u16 = 10;
pub const KIND_SET_TRACK: u16 = 11;
pub const KIND_SET_TRACK_STATE: u16 = 12;
pub const KIND_SET_KIT_ROW: u16 = 13;
pub const KIND_SET_INSTRUMENT: u16 = 14;
pub const KIND_SET_INSERT: u16 = 15;
pub const KIND_SET_INSERT_MIX: u16 = 16;
pub const KIND_SET_PARAM: u16 = 17;
pub const KIND_SET_PATTERN: u16 = 18;
pub const KIND_CLIP_BEGIN: u16 = 19;
pub const KIND_CLIP_NOTE: u16 = 20;
pub const KIND_CLIP_LOCK: u16 = 21;
pub const KIND_CLIP_END: u16 = 22;
pub const KIND_CLIP_REMOVE: u16 = 23;
pub const KIND_SET_SONG_ROW: u16 = 24;
pub const KIND_SET_SONG_LENGTH: u16 = 25;
pub const KIND_PLAY_SONG: u16 = 26;
pub const KIND_SHIFT_SONG_ROWS: u16 = 27;
pub const KIND_SET_INSERT_SIDECHAIN: u16 = 28;
pub const KIND_SET_MOD_SLOT: u16 = 29;
pub const KIND_CLIP_STEP: u16 = 30;
pub const KIND_SET_FILL: u16 = 31;
pub const KIND_CLIP_COMMAND: u16 = 32;
pub const KIND_SAMPLE_BEGIN: u16 = 33;
pub const KIND_SAMPLE_CHUNK: u16 = 34;
pub const KIND_SAMPLE_READY: u16 = 35;
pub const KIND_SAMPLE_FREE: u16 = 36;
pub const KIND_SAMPLER_BEGIN: u16 = 37;
pub const KIND_SAMPLER_SLICE: u16 = 38;
pub const KIND_SAMPLER_END: u16 = 39;
pub const KIND_RECORD_START: u16 = 40;
pub const KIND_RECORD_STOP: u16 = 41;
pub const KIND_SAMPLER_REVERSE: u16 = 42;

pub const TRACKS: usize = 16;

pub const TRACK_EMPTY: u8 = 0;
pub const TRACK_MELODIC: u8 = 1;
pub const TRACK_KIT: u8 = 2;

pub const SAMPLE_CHUNK_FRAMES: usize = 960;
pub const SAMPLE_CHUNK_HEADER_BYTES: usize = size_of::<SampleChunkHeader>();

const SAMPLE_BYTES: usize = size_of::<f32>();

const MIDI_MAX: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct NoteOn {
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct NoteOff {
    pub pitch: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct LiveNoteOn {
    pub track: TrackId,
    pub row: RowId,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct LiveNoteOff {
    pub track: TrackId,
    pub row: RowId,
    pub pitch: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetTempo {
    pub cbpm: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct Play {
    pub pattern: PatternId,
    pub seed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct QueuePattern {
    pub pattern: PatternId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetRecord {
    pub armed: u8,
    pub window: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetFocus {
    pub track: TrackId,
    pub insert: Option<(ChainPlace, SlotId)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetTrack {
    pub track: TrackId,
    pub kind: u8,
    pub instrument: InstrumentId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetTrackState {
    pub track: TrackId,
    pub mute: u8,
    pub solo: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetKitRow {
    pub track: TrackId,
    pub row: RowId,
    pub instrument: InstrumentId,
    pub choke: ChokeGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetInstrument {
    pub instrument: InstrumentId,
    pub module: ModuleNumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetInsert {
    pub chain: ChainPlace,
    pub slot: SlotId,
    pub module: ModuleNumber,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetInsertMix {
    pub chain: ChainPlace,
    pub slot: SlotId,
    pub bypass: bool,
    pub wet: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetInsertSidechain {
    pub chain: ChainPlace,
    pub slot: SlotId,
    pub source: TrackId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetModSlot {
    pub instrument: InstrumentId,
    pub slot: ModSlotId,
    pub kind: ModKind,
    pub target: ModTarget,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetParam {
    pub place: ParamPlace,
    pub param: ParamId,
    pub value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetPattern {
    pub pattern: PatternId,
    pub length: u32,
    pub bar: u32,
    pub swing_interval: u16,
    pub swing_delay: u16,
    pub clips: [ClipId; TRACKS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct ClipBegin {
    pub clip: ClipId,
    pub length: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct ClipNote {
    pub lane: RowId,
    pub pitch: u8,
    pub velocity: u8,
    pub tick: i32,
    pub gate: u32,
    pub instrument: InstrumentId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    Always,
    Nth { play: u8, of: u8 },
    First,
    NotFirst,
    Fill,
    NotFill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipStep {
    pub lane: RowId,
    pub tick: i32,
    pub length: u16,
    pub probability: u8,
    pub condition: Condition,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipLock {
    pub target: LockTarget,
    pub param: ParamId,
    pub value: f32,
    pub relative: bool,
    pub ramp: bool,
    pub random: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpMode {
    Up,
    Down,
    UpDown,
    AsPlayed,
    Random,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StepCommand {
    Glide { time: f32 },
    Bend { semitones: f32, shape: f32 },
    Vibrato { rate: f32, depth: f32 },
    Retrig { count: u8, velocity_ramp: f32 },
    Arp { mode: ArpMode, rate: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetFill {
    pub held: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct ClipRemove {
    pub clip: ClipId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetSongRow {
    pub row: u16,
    pub pattern: PatternId,
    pub repeats: u8,
    pub muted_tracks: u16,
    pub transpose: i8,
    pub fill: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SetSongLength {
    pub rows: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct PlaySong {
    pub row: u16,
    pub seed: u32,
    pub run: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct ShiftSongRows {
    pub from: u16,
    pub by: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SampleBegin {
    pub sample: SampleId,
    pub frames: u32,
    pub channels: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SampleChunkHeader {
    pub sample: SampleId,
    pub first_frame: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleChunk<'a> {
    pub sample: SampleId,
    pub first_frame: u32,
    pcm: &'a [u8],
}

impl SampleChunk<'_> {
    #[must_use]
    pub fn len(&self) -> usize {
        self.pcm.len() / SAMPLE_BYTES
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pcm.is_empty()
    }

    pub fn values(&self) -> impl Iterator<Item = f32> + '_ {
        self.pcm.as_chunks::<SAMPLE_BYTES>().0.iter().map(|bytes| f32::from_le_bytes(*bytes))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SampleReady {
    pub sample: SampleId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SampleFree {
    pub sample: SampleId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SamplerBegin {
    pub instrument: InstrumentId,
    pub sample: SampleId,
    pub mode: SampleMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SamplerSlice {
    pub frame: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct SamplerReverse {
    pub slice: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordSource {
    Master,
    Track(TrackId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordStart {
    pub source: RecordSource,
}

fn normalised(value: f32) -> bool {
    (0.0..=1.0).contains(&value)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    NoteOn(NoteOn),
    NoteOff(NoteOff),
    LiveNoteOn(LiveNoteOn),
    LiveNoteOff(LiveNoteOff),
    SetTempo(SetTempo),
    Play(Play),
    Stop,
    QueuePattern(QueuePattern),
    SetRecord(SetRecord),
    SetFocus(SetFocus),
    SetTrack(SetTrack),
    SetTrackState(SetTrackState),
    SetKitRow(SetKitRow),
    SetInstrument(SetInstrument),
    SetInsert(SetInsert),
    SetInsertMix(SetInsertMix),
    SetParam(SetParam),
    SetPattern(SetPattern),
    ClipBegin(ClipBegin),
    ClipNote(ClipNote),
    ClipLock(ClipLock),
    ClipEnd,
    ClipRemove(ClipRemove),
    SetSongRow(SetSongRow),
    SetSongLength(SetSongLength),
    PlaySong(PlaySong),
    ShiftSongRows(ShiftSongRows),
    SetInsertSidechain(SetInsertSidechain),
    SetModSlot(SetModSlot),
    ClipStep(ClipStep),
    SetFill(SetFill),
    ClipCommand(StepCommand),
    SampleBegin(SampleBegin),
    SampleReady(SampleReady),
    SampleFree(SampleFree),
    SamplerBegin(SamplerBegin),
    SamplerSlice(SamplerSlice),
    SamplerReverse(SamplerReverse),
    SamplerEnd,
    RecordStart(RecordStart),
    RecordStop,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Record<'a> {
    Command(Command),
    SampleChunk(SampleChunk<'a>),
}

impl Command {
    pub fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::NoteOn(payload) => put(out, KIND_NOTE_ON, payload),
            Self::NoteOff(payload) => put(out, KIND_NOTE_OFF, payload),
            Self::LiveNoteOn(payload) => put(out, KIND_LIVE_NOTE_ON, payload),
            Self::LiveNoteOff(payload) => put(out, KIND_LIVE_NOTE_OFF, payload),
            Self::SetTempo(payload) => put(out, KIND_SET_TEMPO, payload),
            Self::Play(payload) => put(out, KIND_PLAY, payload),
            Self::Stop => record::append(out, KIND_STOP, &[]),
            Self::QueuePattern(payload) => put(out, KIND_QUEUE_PATTERN, payload),
            Self::SetRecord(payload) => put(out, KIND_SET_RECORD, payload),
            Self::SetFocus(set) => {
                let (chain, owner) = set.insert.map_or((NO_CHAIN, 0), |(chain, _)| chain.encode());
                let slot = set.insert.map_or(SlotId(0), |(_, slot)| slot);
                put(out, KIND_SET_FOCUS, &FocusRecord { track: set.track, chain, owner, slot });
            }
            Self::SetTrack(payload) => put(out, KIND_SET_TRACK, payload),
            Self::SetTrackState(payload) => put(out, KIND_SET_TRACK_STATE, payload),
            Self::SetKitRow(payload) => put(out, KIND_SET_KIT_ROW, payload),
            Self::SetInstrument(payload) => put(out, KIND_SET_INSTRUMENT, payload),
            Self::SetInsert(set) => {
                let (chain, owner) = set.chain.encode();
                let record = InsertRecord { chain, owner, slot: set.slot, module: set.module };
                put(out, KIND_SET_INSERT, &record);
            }
            Self::SetInsertMix(set) => {
                let (chain, owner) = set.chain.encode();
                let (slot, bypass, wet) = (set.slot, u8::from(set.bypass), set.wet);
                let record = InsertMixRecord { chain, owner, slot, bypass, wet };
                put(out, KIND_SET_INSERT_MIX, &record);
            }
            Self::SetParam(set) => {
                put(out, KIND_SET_PARAM, &ParamRecord::new(set.place, set.param, set.value));
            }
            Self::SetPattern(payload) => put(out, KIND_SET_PATTERN, payload),
            Self::ClipBegin(payload) => put(out, KIND_CLIP_BEGIN, payload),
            Self::ClipNote(payload) => put(out, KIND_CLIP_NOTE, payload),
            Self::ClipLock(lock) => put(out, KIND_CLIP_LOCK, &LockRecord::new(lock)),
            Self::ClipEnd => record::append(out, KIND_CLIP_END, &[]),
            Self::ClipRemove(payload) => put(out, KIND_CLIP_REMOVE, payload),
            Self::SetSongRow(payload) => put(out, KIND_SET_SONG_ROW, payload),
            Self::SetSongLength(payload) => put(out, KIND_SET_SONG_LENGTH, payload),
            Self::PlaySong(payload) => put(out, KIND_PLAY_SONG, payload),
            Self::ShiftSongRows(payload) => put(out, KIND_SHIFT_SONG_ROWS, payload),
            Self::SetInsertSidechain(set) => {
                let (chain, owner) = set.chain.encode();
                let (slot, source) = (set.slot, set.source);
                let record = InsertSidechainRecord { chain, owner, slot, source };
                put(out, KIND_SET_INSERT_SIDECHAIN, &record);
            }
            Self::SetModSlot(set) => put(out, KIND_SET_MOD_SLOT, &ModSlotRecord::new(*set)),
            Self::ClipStep(step) => put(out, KIND_CLIP_STEP, &StepRecord::new(step)),
            Self::SetFill(payload) => put(out, KIND_SET_FILL, payload),
            Self::ClipCommand(command) => {
                put(out, KIND_CLIP_COMMAND, &StepCommandRecord::new(command));
            }
            Self::SampleBegin(payload) => put(out, KIND_SAMPLE_BEGIN, payload),
            Self::SampleReady(payload) => put(out, KIND_SAMPLE_READY, payload),
            Self::SampleFree(payload) => put(out, KIND_SAMPLE_FREE, payload),
            Self::SamplerBegin(begin) => put(out, KIND_SAMPLER_BEGIN, &SamplerRecord::new(*begin)),
            Self::SamplerSlice(payload) => put(out, KIND_SAMPLER_SLICE, payload),
            Self::SamplerReverse(payload) => put(out, KIND_SAMPLER_REVERSE, payload),
            Self::SamplerEnd => record::append(out, KIND_SAMPLER_END, &[]),
            Self::RecordStart(start) => {
                put(out, KIND_RECORD_START, &RecordStartRecord::new(start.source));
            }
            Self::RecordStop => record::append(out, KIND_RECORD_STOP, &[]),
        }
    }

    fn from_record(kind: u16, payload: &[u8]) -> Option<Self> {
        match kind {
            KIND_NOTE_ON => {
                let note: NoteOn = bytemuck::try_pod_read_unaligned(payload).ok()?;
                let valid = note.pitch <= MIDI_MAX && (1..=MIDI_MAX).contains(&note.velocity);
                valid.then_some(Self::NoteOn(note))
            }
            KIND_NOTE_OFF => {
                let note: NoteOff = bytemuck::try_pod_read_unaligned(payload).ok()?;
                (note.pitch <= MIDI_MAX).then_some(Self::NoteOff(note))
            }
            KIND_LIVE_NOTE_ON => read(payload)
                .filter(|p: &LiveNoteOn| {
                    p.pitch <= MIDI_MAX && (1..=MIDI_MAX).contains(&p.velocity)
                })
                .map(Self::LiveNoteOn),
            KIND_LIVE_NOTE_OFF => {
                read(payload).filter(|p: &LiveNoteOff| p.pitch <= MIDI_MAX).map(Self::LiveNoteOff)
            }
            KIND_SET_TEMPO => read(payload)
                .filter(|p: &SetTempo| (4_000..=24_000).contains(&{ p.cbpm }))
                .map(Self::SetTempo),
            KIND_PLAY => read(payload).map(Self::Play),
            KIND_STOP => payload.is_empty().then_some(Self::Stop),
            KIND_QUEUE_PATTERN => read(payload).map(Self::QueuePattern),
            KIND_SET_RECORD => {
                read(payload).filter(|p: &SetRecord| p.armed <= 1).map(Self::SetRecord)
            }
            KIND_SET_FOCUS => read(payload).and_then(set_focus).map(Self::SetFocus),
            KIND_SET_TRACK => {
                read(payload).filter(|p: &SetTrack| p.kind <= TRACK_KIT).map(Self::SetTrack)
            }
            KIND_SET_TRACK_STATE => read(payload)
                .filter(|p: &SetTrackState| p.mute <= 1 && p.solo <= 1)
                .map(Self::SetTrackState),
            KIND_SET_KIT_ROW => read(payload).map(Self::SetKitRow),
            KIND_SET_INSTRUMENT => read(payload).map(Self::SetInstrument),
            KIND_SET_INSERT => read(payload).and_then(set_insert).map(Self::SetInsert),
            KIND_SET_INSERT_MIX => read(payload).and_then(set_insert_mix).map(Self::SetInsertMix),
            KIND_SET_PARAM => read(payload).and_then(set_param).map(Self::SetParam),
            KIND_SET_PATTERN => read(payload)
                .filter(|p: &SetPattern| p.bar > 0 && p.swing_delay <= p.swing_interval / 2)
                .map(Self::SetPattern),
            KIND_CLIP_BEGIN => read(payload).map(Self::ClipBegin),
            KIND_CLIP_NOTE => read(payload)
                .filter(|p: &ClipNote| {
                    p.pitch <= MIDI_MAX && (1..=MIDI_MAX).contains(&p.velocity) && p.gate > 0
                })
                .map(Self::ClipNote),
            KIND_CLIP_LOCK => read(payload).and_then(clip_lock).map(Self::ClipLock),
            KIND_CLIP_END => payload.is_empty().then_some(Self::ClipEnd),
            KIND_CLIP_REMOVE => read(payload).map(Self::ClipRemove),
            KIND_SET_SONG_ROW => read(payload)
                .filter(|p: &SetSongRow| p.repeats > 0 && p.fill <= 1)
                .map(Self::SetSongRow),
            KIND_SET_SONG_LENGTH => read(payload).map(Self::SetSongLength),
            KIND_PLAY_SONG => read(payload).map(Self::PlaySong),
            KIND_SHIFT_SONG_ROWS => read(payload).map(Self::ShiftSongRows),
            KIND_SET_INSERT_SIDECHAIN => {
                read(payload).and_then(set_insert_sidechain).map(Self::SetInsertSidechain)
            }
            KIND_SET_MOD_SLOT => {
                read(payload).and_then(|record: ModSlotRecord| record.set()).map(Self::SetModSlot)
            }
            KIND_CLIP_STEP => read(payload).map(|record: StepRecord| Self::ClipStep(record.step())),
            KIND_SET_FILL => read(payload).filter(|p: &SetFill| p.held <= 1).map(Self::SetFill),
            KIND_CLIP_COMMAND => read(payload)
                .and_then(|record: StepCommandRecord| record.command())
                .map(Self::ClipCommand),
            KIND_SAMPLE_BEGIN => read(payload)
                .filter(|p: &SampleBegin| (1..=2).contains(&p.channels) && p.frames > 0)
                .map(Self::SampleBegin),
            KIND_SAMPLE_READY => read(payload).map(Self::SampleReady),
            KIND_SAMPLE_FREE => read(payload).map(Self::SampleFree),
            KIND_SAMPLER_BEGIN => read(payload)
                .and_then(|record: SamplerRecord| record.begin())
                .map(Self::SamplerBegin),
            KIND_SAMPLER_SLICE => read(payload).map(Self::SamplerSlice),
            KIND_SAMPLER_REVERSE => read(payload).map(Self::SamplerReverse),
            KIND_SAMPLER_END => payload.is_empty().then_some(Self::SamplerEnd),
            KIND_RECORD_START => read(payload)
                .and_then(|record: RecordStartRecord| record.source())
                .map(|source| Self::RecordStart(RecordStart { source })),
            KIND_RECORD_STOP => payload.is_empty().then_some(Self::RecordStop),
            _ => None,
        }
    }
}

fn set_focus(record: FocusRecord) -> Option<SetFocus> {
    let insert = match record.chain {
        NO_CHAIN => None,
        chain => Some((ChainPlace::decode(chain, record.owner)?, record.slot)),
    };
    Some(SetFocus { track: record.track, insert })
}

fn chunk(payload: &[u8]) -> Option<SampleChunk<'_>> {
    let (header, pcm) = payload.split_at_checked(SAMPLE_CHUNK_HEADER_BYTES)?;
    let header: SampleChunkHeader = read(header)?;
    let whole_values = pcm.len().is_multiple_of(SAMPLE_BYTES);
    let fits = pcm.len() <= SAMPLE_CHUNK_FRAMES * 2 * SAMPLE_BYTES;
    (whole_values && fits && !pcm.is_empty()).then_some(SampleChunk {
        sample: header.sample,
        first_frame: header.first_frame,
        pcm,
    })
}

fn whole_frames(channels: u8, values: usize) -> Option<usize> {
    let per_frame = usize::from(channels);
    ((1..=2).contains(&channels) && values.is_multiple_of(per_frame)).then(|| values / per_frame)
}

pub fn sample_chunk(
    out: &mut Vec<u8>,
    sample: SampleId,
    first_frame: u32,
    channels: u8,
    frames: &[f32],
) {
    let count = whole_frames(channels, frames.len());
    if !count.is_some_and(|count| (1..=SAMPLE_CHUNK_FRAMES).contains(&count)) {
        return;
    }
    let Ok(len) = u16::try_from(SAMPLE_CHUNK_HEADER_BYTES + frames.len() * SAMPLE_BYTES) else {
        return;
    };
    out.extend_from_slice(&KIND_SAMPLE_CHUNK.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(bytemuck::bytes_of(&SampleChunkHeader { sample, first_frame }));
    for value in frames {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

pub fn sample(out: &mut Vec<u8>, sample: SampleId, channels: u8, pcm: &[f32]) {
    let frames = whole_frames(channels, pcm.len()).and_then(|frames| u32::try_from(frames).ok());
    let Some(frames) = frames.filter(|frames| *frames > 0) else { return };
    Command::SampleBegin(SampleBegin { sample, frames, channels }).encode(out);
    let chunks = pcm.chunks(SAMPLE_CHUNK_FRAMES * usize::from(channels));
    for (first_frame, chunk) in (0..frames).step_by(SAMPLE_CHUNK_FRAMES).zip(chunks) {
        sample_chunk(out, sample, first_frame, channels, chunk);
    }
    Command::SampleReady(SampleReady { sample }).encode(out);
}

fn set_insert(record: InsertRecord) -> Option<SetInsert> {
    let chain = ChainPlace::decode(record.chain, record.owner)?;
    Some(SetInsert { chain, slot: record.slot, module: record.module })
}

fn set_insert_mix(record: InsertMixRecord) -> Option<SetInsertMix> {
    let chain = ChainPlace::decode(record.chain, record.owner)?;
    let valid = record.bypass <= 1 && normalised(record.wet);
    let (slot, bypass, wet) = (record.slot, record.bypass == 1, record.wet);
    valid.then_some(SetInsertMix { chain, slot, bypass, wet })
}

fn set_insert_sidechain(record: InsertSidechainRecord) -> Option<SetInsertSidechain> {
    let chain = ChainPlace::decode(record.chain, record.owner)?;
    Some(SetInsertSidechain { chain, slot: record.slot, source: record.source })
}

fn set_param(record: ParamRecord) -> Option<SetParam> {
    let place = record.place()?;
    let (param, value) = (record.param(), record.value);
    normalised(value).then_some(SetParam { place, param, value })
}

fn clip_lock(record: LockRecord) -> Option<ClipLock> {
    let target = record.target()?;
    let (param, value, relative) = (record.param(), record.value, record.relative == 1);
    let (ramp, random) = (record.ramp == 1, record.random);
    let in_range = if relative { (-1.0..=1.0).contains(&value) } else { normalised(value) };
    let valid = record.relative <= 1 && record.ramp <= 1 && in_range && normalised(random);
    valid.then_some(ClipLock { target, param, value, relative, ramp, random })
}

fn put<T: Pod>(out: &mut Vec<u8>, kind: u16, payload: &T) {
    record::append(out, kind, bytemuck::bytes_of(payload));
}

fn read<T: Pod>(payload: &[u8]) -> Option<T> {
    bytemuck::try_pod_read_unaligned(payload).ok()
}

pub fn decode(records: &[u8]) -> impl Iterator<Item = Command> + '_ {
    Records::new(records).filter_map(|(kind, payload)| Command::from_record(kind, payload))
}

pub fn records(bytes: &[u8]) -> impl Iterator<Item = Record<'_>> + '_ {
    Records::new(bytes).filter_map(|(kind, payload)| {
        if kind == KIND_SAMPLE_CHUNK {
            chunk(payload).map(Record::SampleChunk)
        } else {
            Command::from_record(kind, payload).map(Record::Command)
        }
    })
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    fn encoded(commands: &[Command]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for command in commands {
            command.encode(&mut bytes);
        }
        bytes
    }

    #[test]
    fn commands_survive_encoding_in_order() {
        let commands = [
            Command::NoteOn(NoteOn { pitch: 69, velocity: 100 }),
            Command::NoteOff(NoteOff { pitch: 69 }),
            Command::NoteOn(NoteOn { pitch: 0, velocity: 1 }),
            Command::NoteOn(NoteOn { pitch: 127, velocity: 127 }),
        ];
        let decoded: Vec<Command> = decode(&encoded(&commands)).collect();
        assert_eq!(decoded, commands);
    }

    #[test]
    fn a_record_is_kind_then_length_then_payload_little_endian() {
        let bytes = encoded(&[Command::NoteOn(NoteOn { pitch: 60, velocity: 90 })]);
        assert_eq!(bytes, vec![1, 0, 2, 0, 60, 90]);
    }

    #[test]
    fn an_unknown_kind_is_skipped_and_later_commands_still_decode() {
        let mut bytes = vec![0xEE, 0xEE, 3, 0, 9, 9, 9];
        Command::NoteOff(NoteOff { pitch: 40 }).encode(&mut bytes);
        let decoded: Vec<Command> = decode(&bytes).collect();
        assert_eq!(decoded, [Command::NoteOff(NoteOff { pitch: 40 })]);
    }

    #[test]
    fn a_record_cut_short_ends_decoding_without_inventing_a_command() {
        let mut bytes = encoded(&[Command::NoteOn(NoteOn { pitch: 60, velocity: 90 })]);
        bytes.extend_from_slice(&[1, 0, 2, 0, 61]);
        let decoded: Vec<Command> = decode(&bytes).collect();
        assert_eq!(decoded, [Command::NoteOn(NoteOn { pitch: 60, velocity: 90 })]);
        assert_eq!(decode(&[1, 0, 2]).count(), 0);
    }

    #[test]
    fn values_outside_the_midi_range_are_rejected() {
        let silent_velocity = [1, 0, 2, 0, 60, 0];
        let high_velocity = [1, 0, 2, 0, 60, 128];
        let high_pitch = [1, 0, 2, 0, 128, 100];
        let high_release = [2, 0, 1, 0, 200];
        for bytes in [&silent_velocity[..], &high_velocity, &high_pitch, &high_release] {
            assert_eq!(decode(bytes).count(), 0, "{bytes:?}");
        }
    }

    #[test]
    fn a_payload_of_the_wrong_size_is_rejected() {
        assert_eq!(decode(&[1, 0, 3, 0, 60, 90, 1]).count(), 0);
        assert_eq!(decode(&[2, 0, 0, 0]).count(), 0);
    }

    #[test]
    fn every_place_a_value_can_live_survives_encoding() {
        let (track, row, bus) = (TrackId(15), RowId(14), BusId(1));
        let (slot, instrument) = (SlotId(3), InstrumentId(0x1234));
        let places = [
            ParamPlace::InstrumentSource(instrument),
            ParamPlace::InstrumentShell(instrument),
            ParamPlace::TrackMix(track),
            ParamPlace::TrackEq(track),
            ParamPlace::TrackInsert(track, slot),
            ParamPlace::KitRowMix(track, row),
            ParamPlace::BusEq(bus),
            ParamPlace::BusInsert(bus, slot),
            ParamPlace::MasterEq,
            ParamPlace::MasterInsert(slot),
            ParamPlace::InstrumentSlot(instrument, ModSlotId(3)),
        ];
        let targets = [
            LockTarget::Source,
            LockTarget::Shell,
            LockTarget::ModSlot(ModSlotId(2)),
            LockTarget::Insert(slot),
            LockTarget::TrackMix,
            LockTarget::TrackEq,
            LockTarget::BusInsert(bus, slot),
            LockTarget::MasterInsert(slot),
        ];
        let param = ParamId(0x4321);
        let mut commands: Vec<Command> =
            places.map(|place| Command::SetParam(SetParam { place, param, value: 0.25 })).into();
        commands.extend(targets.map(|target| {
            Command::ClipLock(ClipLock {
                target,
                param,
                value: -0.5,
                relative: true,
                ramp: false,
                random: 0.0,
            })
        }));
        for chain in [ChainPlace::Track(track), ChainPlace::Bus(bus), ChainPlace::Master] {
            let module = ModuleNumber(0x0203);
            commands.push(Command::SetInsert(SetInsert { chain, slot, module }));
            let mix = SetInsertMix { chain, slot, bypass: true, wet: 0.75 };
            commands.push(Command::SetInsertMix(mix));
            for source in [track, TrackId::NONE] {
                let set = SetInsertSidechain { chain, slot, source };
                commands.push(Command::SetInsertSidechain(set));
            }
            commands.push(Command::SetFocus(SetFocus { track, insert: Some((chain, slot)) }));
        }
        commands.push(Command::SetFocus(SetFocus { track, insert: None }));
        let aims = [
            ModTarget::Source(param),
            ModTarget::Shell(param),
            ModTarget::Slot(ModSlotId(1), param),
        ];
        for (kind, target) in [ModKind::None, ModKind::Lfo, ModKind::Envelope].into_iter().zip(aims)
        {
            let slot = ModSlotId(3);
            commands.push(Command::SetModSlot(SetModSlot { instrument, slot, kind, target }));
        }
        let decoded: Vec<Command> = decode(&encoded(&commands)).collect();
        assert_eq!(decoded, commands);
    }

    #[test]
    fn steps_fill_and_the_shape_of_a_lock_survive_encoding_and_only_when_they_can_be_played() {
        let step = ClipStep {
            lane: RowId(3),
            tick: -7,
            length: 240,
            probability: 40,
            condition: Condition::Always,
        };
        let conditions = [
            Condition::Always,
            Condition::Nth { play: 2, of: 3 },
            Condition::First,
            Condition::NotFirst,
            Condition::Fill,
            Condition::NotFill,
        ];
        let lock = ClipLock {
            target: LockTarget::TrackMix,
            param: ParamId(1),
            value: 0.25,
            relative: false,
            ramp: true,
            random: 0.5,
        };
        let mut commands: Vec<Command> =
            conditions.map(|condition| Command::ClipStep(ClipStep { condition, ..step })).into();
        commands.extend([Command::ClipLock(lock), Command::SetFill(SetFill { held: 1 })]);
        commands.extend(
            [
                StepCommand::Glide { time: 0.3 },
                StepCommand::Bend { semitones: -7.0, shape: 0.25 },
                StepCommand::Vibrato { rate: 0.5, depth: 0.75 },
                StepCommand::Retrig { count: 3, velocity_ramp: -0.5 },
                StepCommand::Arp { mode: ArpMode::UpDown, rate: 120 },
                StepCommand::Arp { mode: ArpMode::Random, rate: 480 },
            ]
            .map(Command::ClipCommand),
        );
        let decoded: Vec<Command> = decode(&encoded(&commands)).collect();
        assert_eq!(decoded, commands);
        let never_plays =
            Command::ClipStep(ClipStep { probability: 0, condition: Condition::Always, ..step });
        for unplayable in [
            ClipStep { probability: 101, ..step },
            ClipStep { condition: Condition::Nth { play: 0, of: 3 }, ..step },
            ClipStep { condition: Condition::Nth { play: 4, of: 3 }, ..step },
        ] {
            let decoded: Vec<Command> =
                decode(&encoded(&[Command::ClipStep(unplayable)])).collect();
            assert_eq!(decoded, [never_plays], "{unplayable:?} keeps its place and stays silent");
        }
        let unplayable = [
            Command::ClipLock(ClipLock { random: 1.5, ..lock }),
            Command::ClipLock(ClipLock { random: f32::NAN, ..lock }),
            Command::SetFill(SetFill { held: 2 }),
            Command::ClipCommand(StepCommand::Glide { time: 1.5 }),
            Command::ClipCommand(StepCommand::Bend { semitones: 60.0, shape: 0.5 }),
            Command::ClipCommand(StepCommand::Bend { semitones: f32::NAN, shape: 0.5 }),
            Command::ClipCommand(StepCommand::Vibrato { rate: -0.1, depth: 0.5 }),
            Command::ClipCommand(StepCommand::Retrig { count: 0, velocity_ramp: 0.0 }),
            Command::ClipCommand(StepCommand::Arp { mode: ArpMode::Up, rate: 0 }),
        ];
        for command in unplayable {
            assert_eq!(decode(&encoded(&[command])).count(), 0, "{command:?}");
        }
    }

    #[test]
    fn a_modulation_slot_of_an_unknown_kind_or_aim_is_rejected() {
        let set = SetModSlot {
            instrument: InstrumentId(0),
            slot: ModSlotId(0),
            kind: ModKind::Lfo,
            target: ModTarget::Shell(ParamId(1)),
        };
        for field in [3, 4] {
            let mut bytes = encoded(&[Command::SetModSlot(set)]);
            bytes[crate::HEADER_BYTES + field] = 9;
            assert_eq!(decode(&bytes).count(), 0, "field {field}");
        }
    }

    #[test]
    fn song_commands_survive_encoding_and_a_row_must_repeat_and_have_a_plain_fill() {
        let row = SetSongRow {
            row: 0x0102,
            pattern: PatternId(0x0304),
            repeats: 5,
            muted_tracks: 0x0607,
            transpose: -1,
            fill: 1,
        };
        let commands = [
            Command::SetSongRow(row),
            Command::SetSongLength(SetSongLength { rows: 0x0809 }),
            Command::PlaySong(PlaySong { row: 1, seed: 2, run: 3 }),
            Command::ShiftSongRows(ShiftSongRows { from: 0x0A0B, by: -2 }),
        ];
        let bytes = encoded(&commands);
        assert_eq!(bytes[..13], [24, 0, 9, 0, 2, 1, 4, 3, 5, 7, 6, 0xFF, 1]);
        let decoded: Vec<Command> = decode(&bytes).collect();
        assert_eq!(decoded, commands);
        assert_eq!(bytes[bytes.len() - 8..], [27, 0, 4, 0, 0x0B, 0x0A, 0xFE, 0xFF]);
        for wrong in [SetSongRow { repeats: 0, ..row }, SetSongRow { fill: 2, ..row }] {
            assert_eq!(decode(&encoded(&[Command::SetSongRow(wrong)])).count(), 0, "{wrong:?}");
        }
    }

    #[test]
    fn values_and_places_out_of_range_are_rejected() {
        let place = ParamPlace::TrackMix(TrackId(0));
        let param = ParamId(0);
        let target = LockTarget::TrackMix;
        for value in [-0.1, 1.1, f32::NAN] {
            let set = Command::SetParam(SetParam { place, param, value });
            let lock = Command::ClipLock(ClipLock {
                target,
                param,
                value,
                relative: false,
                ramp: false,
                random: 0.0,
            });
            assert_eq!(decode(&encoded(&[set, lock])).count(), 0, "{value}");
        }
        let mut bytes = encoded(&[Command::SetParam(SetParam { place, param, value: 0.5 })]);
        bytes[crate::HEADER_BYTES] = 200;
        assert_eq!(decode(&bytes).count(), 0, "an unknown place");
        let on_a_track_too_far = Command::SetParam(SetParam { place, param, value: 0.5 });
        let mut bytes = encoded(&[on_a_track_too_far]);
        bytes[crate::HEADER_BYTES + 2] = 1;
        assert_eq!(decode(&bytes).count(), 0, "a track number beyond a byte");
    }

    #[test]
    fn sample_sampler_and_recording_commands_survive_encoding() {
        let instrument = InstrumentId(0x0102);
        let sample = SampleId(0x0304);
        let modes = [SampleMode::Pitched { root: 61 }, SampleMode::Sliced];
        let mut commands: Vec<Command> = modes
            .map(|mode| Command::SamplerBegin(SamplerBegin { instrument, sample, mode }))
            .into();
        commands.extend([
            Command::SamplerBegin(SamplerBegin {
                instrument,
                sample: SampleId::NONE,
                mode: SampleMode::Sliced,
            }),
            Command::SamplerSlice(SamplerSlice { frame: 0x0A0B_0C0D }),
            Command::SamplerReverse(SamplerReverse { slice: 63 }),
            Command::SamplerEnd,
            Command::SampleBegin(SampleBegin { sample, frames: 0x0506_0708, channels: 2 }),
            Command::SampleReady(SampleReady { sample }),
            Command::SampleFree(SampleFree { sample }),
            Command::RecordStart(RecordStart { source: RecordSource::Master }),
            Command::RecordStart(RecordStart { source: RecordSource::Track(TrackId(15)) }),
            Command::RecordStop,
        ]);
        let bytes = encoded(&commands);
        let decoded: Vec<Command> = decode(&bytes).collect();
        assert_eq!(decoded, commands);
        assert_eq!(bytes[..10], [37, 0, 6, 0, 2, 1, 4, 3, 0, 61]);
        let begin = encoded(&[Command::SampleBegin(SampleBegin {
            sample,
            frames: 0x0506_0708,
            channels: 2,
        })]);
        assert_eq!(begin, [33, 0, 7, 0, 4, 3, 8, 7, 6, 5, 2]);
        let start = encoded(&[Command::RecordStart(RecordStart {
            source: RecordSource::Track(TrackId(9)),
        })]);
        assert_eq!(start, [40, 0, 2, 0, 1, 9]);
        assert_eq!(encoded(&[Command::RecordStop]), [41, 0, 0, 0]);
    }

    #[test]
    fn sample_sampler_and_recording_commands_that_make_no_sense_are_rejected() {
        let sample = SampleId(1);
        let begin =
            |frames, channels| Command::SampleBegin(SampleBegin { sample, frames, channels });
        for wrong in [begin(0, 1), begin(10, 0), begin(10, 3)] {
            assert_eq!(decode(&encoded(&[wrong])).count(), 0, "{wrong:?}");
        }
        let pitched = SamplerBegin {
            instrument: InstrumentId(0),
            sample,
            mode: SampleMode::Pitched { root: 60 },
        };
        let mut unknown_mode = encoded(&[Command::SamplerBegin(pitched)]);
        unknown_mode[crate::HEADER_BYTES + 4] = 2;
        let mut root_too_high = encoded(&[Command::SamplerBegin(pitched)]);
        root_too_high[crate::HEADER_BYTES + 5] = 128;
        let track = RecordSource::Track(TrackId(15));
        let mut track_too_far = encoded(&[Command::RecordStart(RecordStart { source: track })]);
        track_too_far[crate::HEADER_BYTES + 1] = 16;
        let mut unknown_source = encoded(&[Command::RecordStart(RecordStart { source: track })]);
        unknown_source[crate::HEADER_BYTES] = 2;
        for bytes in [unknown_mode, root_too_high, track_too_far, unknown_source] {
            assert_eq!(decode(&bytes).count(), 0, "{bytes:?}");
        }
    }

    #[test]
    fn a_chunk_carries_interleaved_frames_after_its_sample_and_first_frame() {
        let mut bytes = Vec::new();
        sample_chunk(&mut bytes, SampleId(0x0102), 0x0304_0506, 2, &[0.5, -0.25, 1.0, 0.0]);
        assert_eq!(bytes[..10], [34, 0, 22, 0, 2, 1, 6, 5, 4, 3]);
        assert_eq!(bytes[10..14], 0.5_f32.to_le_bytes());
        let decoded: Vec<Record> = records(&bytes).collect();
        let [Record::SampleChunk(chunk)] = decoded[..] else { panic!("{decoded:?}") };
        assert_eq!(
            (chunk.sample, chunk.first_frame, chunk.len()),
            (SampleId(0x0102), 0x0304_0506, 4)
        );
        assert_eq!(chunk.values().collect::<Vec<f32>>(), [0.5, -0.25, 1.0, 0.0]);
        assert_eq!(decode(&bytes).count(), 0, "a chunk is not a command");
    }

    #[test]
    fn a_chunk_is_whole_frames_and_at_most_960_of_them() {
        let mut bytes = Vec::new();
        sample_chunk(&mut bytes, SampleId(0), 0, 2, &[0.5; 3]);
        sample_chunk(&mut bytes, SampleId(0), 0, 3, &[0.5; 3]);
        sample_chunk(&mut bytes, SampleId(0), 0, 1, &[]);
        sample_chunk(&mut bytes, SampleId(0), 0, 1, &[0.5; SAMPLE_CHUNK_FRAMES + 1]);
        sample_chunk(&mut bytes, SampleId(0), 0, 2, &[0.5; 2 * SAMPLE_CHUNK_FRAMES + 2]);
        assert_eq!(bytes, Vec::<u8>::new());
        sample_chunk(&mut bytes, SampleId(0), 0, 2, &[0.5; 2 * SAMPLE_CHUNK_FRAMES]);
        assert_eq!(bytes.len(), crate::HEADER_BYTES + SAMPLE_CHUNK_HEADER_BYTES + 7_680);
        assert_eq!(records(&bytes).count(), 1);

        let odd = [34, 0, 9, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3];
        let empty = [34, 0, 6, 0, 0, 0, 0, 0, 0, 0];
        let headless = [34, 0, 2, 0, 0, 0];
        for wrong in [&odd[..], &empty, &headless] {
            assert_eq!(records(wrong).count(), 0, "{wrong:?}");
        }
        let mut too_long = bytes.clone();
        too_long.extend_from_slice(&[0; 4]);
        too_long[2..4].copy_from_slice(&7_690_u16.to_le_bytes());
        assert_eq!(records(&too_long).count(), 0);
    }

    #[test]
    fn a_whole_sample_is_a_begin_its_chunks_in_order_and_a_ready() {
        let sample = SampleId(7);
        let pcm: Vec<f32> = (0..2 * 2_000_u16).map(f32::from).collect();
        let mut bytes = Vec::new();
        super::sample(&mut bytes, sample, 2, &pcm);
        let decoded: Vec<Record> = records(&bytes).collect();
        let begin = Command::SampleBegin(SampleBegin { sample, frames: 2_000, channels: 2 });
        assert_eq!(decoded.first(), Some(&Record::Command(begin)));
        let ready = Command::SampleReady(SampleReady { sample });
        assert_eq!(decoded.last(), Some(&Record::Command(ready)));
        let chunks: Vec<SampleChunk> = decoded
            .iter()
            .filter_map(|record| match record {
                Record::SampleChunk(chunk) => Some(*chunk),
                Record::Command(_) => None,
            })
            .collect();
        let firsts: Vec<u32> = chunks.iter().map(|chunk| chunk.first_frame).collect();
        assert_eq!(firsts, [0, 960, 1_920]);
        assert!(chunks.iter().all(|chunk| chunk.sample == sample));
        let carried: Vec<f32> = chunks.iter().flat_map(SampleChunk::values).collect();
        assert_eq!(carried, pcm);

        let mut nothing = Vec::new();
        super::sample(&mut nothing, sample, 2, &pcm[..3]);
        super::sample(&mut nothing, sample, 0, &pcm);
        super::sample(&mut nothing, sample, 1, &[]);
        assert_eq!(nothing, Vec::<u8>::new());
    }
}
