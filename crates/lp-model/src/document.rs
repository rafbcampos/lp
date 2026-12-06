use std::collections::BTreeMap;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::samples::Samples;
use crate::{
    ClipId, InstrumentId, Key, Meter, ParamId, PatternId, PitchClass, SampleId, StepDiv, Swing,
    Tones, TrackId, limits,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub meta: Meta,
    pub tempo_cbpm: u32,
    pub key: Key,
    pub seed: u32,
    pub tracks: [Track; limits::TRACKS],
    pub instruments: Vec<Arc<Instrument>>,
    pub clips: Vec<Arc<Clip>>,
    pub patterns: Vec<Arc<Pattern>>,
    pub song: Vec<SongRow>,
    pub buses: [Bus; limits::BUSES],
    pub master: Master,
    pub samples: Samples,
}

fn same_parts<T: PartialEq>(ours: &[Arc<T>], theirs: &[Arc<T>]) -> bool {
    ours.len() == theirs.len()
        && ours.iter().zip(theirs).all(|(one, other)| Arc::ptr_eq(one, other) || one == other)
}

impl PartialEq for Project {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            meta,
            tempo_cbpm,
            key,
            seed,
            tracks,
            instruments,
            clips,
            patterns,
            song,
            buses,
            master,
            samples,
        } = self;
        *meta == other.meta
            && *tempo_cbpm == other.tempo_cbpm
            && *key == other.key
            && *seed == other.seed
            && *tracks == other.tracks
            && *song == other.song
            && *buses == other.buses
            && *master == other.master
            && *samples == other.samples
            && same_parts(instruments, &other.instruments)
            && same_parts(patterns, &other.patterns)
            && same_parts(clips, &other.clips)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    pub kind: TrackKind,
    pub arp: Option<Arp>,
    pub inserts: Vec<Fx>,
    pub eq: Eq,
    pub level: f32,
    pub pan: f32,
    pub sends: [f32; limits::BUSES],
    pub mute: bool,
    pub solo: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TrackKind {
    Empty,
    Melodic { instrument: InstrumentId, line: Option<Line> },
    Kit { rows: Vec<KitRow> },
    Chords { instrument: InstrumentId, part: ChordPart },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Line {
    Bass,
    Lead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrackRole {
    Drums,
    Bass,
    Chords,
    Lead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct ChordPart {
    pub rhythm: ChordRhythm,
    pub spread: ChordSpread,
    pub low: u8,
    pub high: u8,
}

impl ChordPart {
    pub const NARROWEST: u8 = 12;

    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.high <= limits::MIDI_MAX && self.low.saturating_add(Self::NARROWEST) <= self.high
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChordRhythm {
    Held,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChordSpread {
    Close,
    Open,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KitRow {
    pub name: String,
    pub instrument: InstrumentId,
    pub level: f32,
    pub pan: f32,
    pub sends: [f32; limits::BUSES],
    pub choke_group: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arp {
    pub mode: ArpMode,
    pub rate: StepDiv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArpMode {
    Up,
    Down,
    UpDown,
    AsPlayed,
    Random,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleRef {
    pub module: String,
    pub version: u16,
    pub params: BTreeMap<ParamId, f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instrument {
    pub name: String,
    pub source: ModuleRef,
    pub shell: BTreeMap<ParamId, f32>,
    pub slots: [Option<ModSlot>; limits::MOD_SLOTS],
    pub sample: Option<SampleUse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SampleUse {
    pub sample: SampleId,
    pub mode: SampleMode,
    pub slices: Vec<u32>,
    pub cut: Option<SliceBy>,
    pub reversed: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SliceBy {
    Onsets { sensitivity: f32 },
    Equal { parts: u8 },
    Grid { step: StepDiv },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SampleMode {
    Pitched { root: u8 },
    Sliced,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModSlot {
    pub kind: ModKind,
    pub target: ModTarget,
    pub params: BTreeMap<ParamId, f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModKind {
    Lfo,
    Envelope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ModTarget {
    Source { param: ParamId },
    Shell { param: ParamId },
    Slot { slot: u8, param: ParamId },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fx {
    pub module: ModuleRef,
    pub bypass: bool,
    pub wet: f32,
    pub sidechain: Option<TrackId>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Eq {
    pub params: BTreeMap<ParamId, f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Bus {
    pub inserts: Vec<Fx>,
    pub eq: Eq,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Master {
    pub inserts: Vec<Fx>,
    pub eq: Eq,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub name: String,
    pub meter: Meter,
    pub bars: u8,
    pub swing: Swing,
    pub key: Option<Key>,
    pub chords: Vec<ChordEvent>,
    pub clips: [Option<ClipId>; limits::TRACKS],
}

impl Pattern {
    #[must_use]
    pub fn length_ticks(&self) -> u32 {
        u32::from(self.bars) * self.meter.bar_ticks()
    }

    #[must_use]
    pub fn chord_steps(&self) -> u32 {
        self.length_ticks() / u32::from(ChordEvent::STEP.ticks())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub step: StepDiv,
    pub length: Option<u16>,
    pub lanes: Vec<BTreeMap<u16, Step>>,
}

impl Clip {
    #[must_use]
    pub fn steps_in(&self, pattern: &Pattern) -> u32 {
        self.length.map_or_else(|| pattern.length_ticks() / u32::from(self.step.ticks()), u32::from)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Step {
    pub notes: Vec<Note>,
    pub instrument: Option<InstrumentId>,
    pub probability: u8,
    pub condition: Condition,
    pub locks: Vec<Lock>,
    pub commands: Vec<StepCommand>,
}

impl Step {
    #[must_use]
    pub fn new(notes: Vec<Note>) -> Self {
        Self {
            notes,
            instrument: None,
            probability: 100,
            condition: Condition::Always,
            locks: Vec::new(),
            commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Note {
    pub pitch: u8,
    pub velocity: u8,
    pub gate_ticks: u32,
    pub offset_ticks: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Condition {
    Always,
    Nth { play: u8, of: u8 },
    First,
    NotFirst,
    Fill,
    NotFill,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Lock {
    pub target: ParamTarget,
    pub param: ParamId,
    pub value: f32,
    pub mode: LockMode,
    pub ramp: bool,
    pub random: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LockMode {
    Absolute,
    Relative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamTarget {
    Source,
    Shell,
    ModSlot { slot: u8 },
    Insert { slot: u8 },
    TrackMix,
    TrackEq,
    BusInsert { bus: u8, slot: u8 },
    MasterInsert { slot: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StepCommand {
    Glide { time: f32 },
    Bend { semitones: f32, shape: f32 },
    Vibrato { rate: f32, depth: f32 },
    Retrig { count: u8, velocity_ramp: f32 },
    Arp { mode: ArpMode, rate: StepDiv },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongRow {
    pub pattern: PatternId,
    pub repeats: u8,
    pub muted_tracks: u16,
    pub transpose: i8,
    pub fill: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct ChordEvent {
    pub step: u16,
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: Option<PitchClass>,
    pub added: Tones,
    pub omitted: Tones,
}

impl ChordEvent {
    pub const STEP: StepDiv = StepDiv::Sixteenth;

    #[must_use]
    pub fn plain(step: u16, root: PitchClass, quality: ChordQuality) -> Self {
        Self { step, root, quality, bass: None, added: Tones::NONE, omitted: Tones::NONE }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Diminished7,
    Major9,
    Minor9,
    Dominant9,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SampleMeta {
    pub name: String,
    pub hash: String,
    pub frames: u32,
    pub channels: u8,
    pub peaks: Vec<i8>,
    pub onsets: Vec<OnsetMark>,
    pub crossings: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
pub struct OnsetMark {
    pub frame: u32,
    pub strength: f32,
}

impl SampleMeta {
    #[must_use]
    pub fn pcm_bytes(&self) -> u64 {
        u64::from(self.frames) * u64::from(self.channels) * 4
    }
}

impl Track {
    #[must_use]
    pub fn empty(level: f32) -> Self {
        Self {
            name: String::new(),
            kind: TrackKind::Empty,
            arp: None,
            inserts: Vec::new(),
            eq: Eq::default(),
            level,
            pan: 0.5,
            sends: [0.0; limits::BUSES],
            mute: false,
            solo: false,
        }
    }

    #[must_use]
    pub fn lanes(&self) -> usize {
        match &self.kind {
            TrackKind::Empty | TrackKind::Chords { .. } => 0,
            TrackKind::Melodic { .. } => 1,
            TrackKind::Kit { rows } => rows.len(),
        }
    }

    #[must_use]
    pub fn role(&self) -> Option<TrackRole> {
        match &self.kind {
            TrackKind::Empty | TrackKind::Melodic { line: None, .. } => None,
            TrackKind::Melodic { line: Some(Line::Bass), .. } => Some(TrackRole::Bass),
            TrackKind::Melodic { line: Some(Line::Lead), .. } => Some(TrackRole::Lead),
            TrackKind::Kit { .. } => Some(TrackRole::Drums),
            TrackKind::Chords { .. } => Some(TrackRole::Chords),
        }
    }

    #[must_use]
    pub fn chord_part(&self) -> Option<ChordPart> {
        match self.kind {
            TrackKind::Chords { part, .. } => Some(part),
            TrackKind::Empty | TrackKind::Melodic { .. } | TrackKind::Kit { .. } => None,
        }
    }

    pub fn instruments(&self) -> impl Iterator<Item = InstrumentId> + '_ {
        let sounds = match &self.kind {
            TrackKind::Chords { .. } => 1,
            TrackKind::Empty | TrackKind::Melodic { .. } | TrackKind::Kit { .. } => self.lanes(),
        };
        (0..sounds).filter_map(|lane| self.instrument(lane))
    }

    #[must_use]
    pub fn instrument(&self, lane: usize) -> Option<InstrumentId> {
        match &self.kind {
            TrackKind::Empty => None,
            TrackKind::Melodic { instrument, .. } | TrackKind::Chords { instrument, .. } => {
                (lane == 0).then_some(*instrument)
            }
            TrackKind::Kit { rows } => rows.get(lane).map(|row| row.instrument),
        }
    }
}

impl Project {
    #[must_use]
    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.get(id.index())
    }

    #[must_use]
    pub fn pattern(&self, id: PatternId) -> Option<&Arc<Pattern>> {
        self.patterns.get(id.index())
    }

    #[must_use]
    pub fn clip(&self, id: ClipId) -> Option<&Arc<Clip>> {
        self.clips.get(id.index())
    }

    #[must_use]
    pub fn instrument(&self, id: InstrumentId) -> Option<&Arc<Instrument>> {
        self.instruments.get(id.index())
    }

    #[must_use]
    pub fn length_ticks(&self) -> u64 {
        self.song
            .iter()
            .filter_map(|row| {
                let pattern = self.pattern(row.pattern)?;
                Some(u64::from(row.repeats) * u64::from(pattern.length_ticks()))
            })
            .sum()
    }
}
