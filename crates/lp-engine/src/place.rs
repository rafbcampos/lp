use bytemuck::{Pod, Zeroable};
use lp_module::ParamId;

use lp_module::SampleMode;

use crate::command::{
    ArpMode, ClipLock, ClipStep, Condition, RecordSource, SamplerBegin, SetModSlot, StepCommand,
    TRACKS,
};
use crate::modulation::{ModKind, ModTarget};

use crate::ids::RowId;
use crate::ids::{BusId, InstrumentId, ModSlotId, ModuleNumber, SampleId, SlotId, TrackId};

pub const CHAIN_TRACK: u8 = 1;
pub const CHAIN_BUS: u8 = 2;
pub const CHAIN_MASTER: u8 = 3;
pub(crate) const NO_CHAIN: u8 = 0;

const INSTRUMENT_SOURCE: u8 = 0;
const INSTRUMENT_SHELL: u8 = 1;
const TRACK_MIX: u8 = 2;
const TRACK_EQ: u8 = 3;
const TRACK_INSERT: u8 = 4;
const KIT_ROW_MIX: u8 = 5;
const BUS_EQ: u8 = 6;
const BUS_INSERT: u8 = 7;
const MASTER_EQ: u8 = 8;
const MASTER_INSERT: u8 = 9;
const INSTRUMENT_SLOT: u8 = 10;

const LOCK_SOURCE: u8 = 0;
const LOCK_SHELL: u8 = 1;
const LOCK_INSERT: u8 = 2;
const LOCK_TRACK_MIX: u8 = 3;
const LOCK_TRACK_EQ: u8 = 4;
const LOCK_BUS_INSERT: u8 = 5;
const LOCK_MASTER_INSERT: u8 = 6;
const LOCK_MOD_SLOT: u8 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainPlace {
    Track(TrackId),
    Bus(BusId),
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamPlace {
    InstrumentSource(InstrumentId),
    InstrumentShell(InstrumentId),
    TrackMix(TrackId),
    TrackEq(TrackId),
    TrackInsert(TrackId, SlotId),
    KitRowMix(TrackId, RowId),
    BusEq(BusId),
    BusInsert(BusId, SlotId),
    MasterEq,
    MasterInsert(SlotId),
    InstrumentSlot(InstrumentId, ModSlotId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LockTarget {
    Source,
    Shell,
    ModSlot(ModSlotId),
    Insert(SlotId),
    TrackMix,
    TrackEq,
    BusInsert(BusId, SlotId),
    MasterInsert(SlotId),
}

impl LockTarget {
    pub(crate) fn held_on(self, track: TrackId) -> Option<ParamPlace> {
        match self {
            Self::Source | Self::Shell | Self::ModSlot(_) => None,
            Self::Insert(slot) => Some(ParamPlace::TrackInsert(track, slot)),
            Self::TrackMix => Some(ParamPlace::TrackMix(track)),
            Self::TrackEq => Some(ParamPlace::TrackEq(track)),
            Self::BusInsert(bus, slot) => Some(ParamPlace::BusInsert(bus, slot)),
            Self::MasterInsert(slot) => Some(ParamPlace::MasterInsert(slot)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub struct InsertRecord {
    pub chain: u8,
    pub owner: u8,
    pub slot: SlotId,
    pub module: ModuleNumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct FocusRecord {
    pub(crate) track: TrackId,
    pub(crate) chain: u8,
    pub(crate) owner: u8,
    pub(crate) slot: SlotId,
}

#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct InsertMixRecord {
    pub(crate) chain: u8,
    pub(crate) owner: u8,
    pub(crate) slot: SlotId,
    pub(crate) bypass: u8,
    pub(crate) wet: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct InsertSidechainRecord {
    pub(crate) chain: u8,
    pub(crate) owner: u8,
    pub(crate) slot: SlotId,
    pub(crate) source: TrackId,
}

#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct ParamRecord {
    place: u8,
    owner: u16,
    part: u8,
    param: u16,
    pub(crate) value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct LockRecord {
    target: u8,
    bus: BusId,
    slot: SlotId,
    pub(crate) relative: u8,
    param: u16,
    pub(crate) value: f32,
    pub(crate) ramp: u8,
    pub(crate) random: f32,
}

impl ChainPlace {
    pub(crate) fn encode(self) -> (u8, u8) {
        match self {
            Self::Track(track) => (CHAIN_TRACK, track.0),
            Self::Bus(bus) => (CHAIN_BUS, bus.0),
            Self::Master => (CHAIN_MASTER, 0),
        }
    }

    pub(crate) fn decode(chain: u8, owner: u8) -> Option<Self> {
        match chain {
            CHAIN_TRACK => Some(Self::Track(TrackId(owner))),
            CHAIN_BUS => Some(Self::Bus(BusId(owner))),
            CHAIN_MASTER => Some(Self::Master),
            _ => None,
        }
    }
}

impl ParamRecord {
    pub(crate) fn new(place: ParamPlace, param: ParamId, value: f32) -> Self {
        let (place, owner, part) = match place {
            ParamPlace::InstrumentSource(instrument) => (INSTRUMENT_SOURCE, instrument.0, 0),
            ParamPlace::InstrumentShell(instrument) => (INSTRUMENT_SHELL, instrument.0, 0),
            ParamPlace::TrackMix(track) => (TRACK_MIX, u16::from(track.0), 0),
            ParamPlace::TrackEq(track) => (TRACK_EQ, u16::from(track.0), 0),
            ParamPlace::TrackInsert(track, slot) => (TRACK_INSERT, u16::from(track.0), slot.0),
            ParamPlace::KitRowMix(track, row) => (KIT_ROW_MIX, u16::from(track.0), row.0),
            ParamPlace::BusEq(bus) => (BUS_EQ, u16::from(bus.0), 0),
            ParamPlace::BusInsert(bus, slot) => (BUS_INSERT, u16::from(bus.0), slot.0),
            ParamPlace::MasterEq => (MASTER_EQ, 0, 0),
            ParamPlace::MasterInsert(slot) => (MASTER_INSERT, 0, slot.0),
            ParamPlace::InstrumentSlot(instrument, slot) => (INSTRUMENT_SLOT, instrument.0, slot.0),
        };
        Self { place, owner, part, param: param.0, value }
    }

    pub(crate) fn place(&self) -> Option<ParamPlace> {
        let instrument = InstrumentId(self.owner);
        let owner = u8::try_from({ self.owner }).ok();
        let (track, bus) = (owner.map(TrackId), owner.map(BusId));
        let (row, slot) = (RowId(self.part), SlotId(self.part));
        match self.place {
            INSTRUMENT_SOURCE => Some(ParamPlace::InstrumentSource(instrument)),
            INSTRUMENT_SHELL => Some(ParamPlace::InstrumentShell(instrument)),
            TRACK_MIX => track.map(ParamPlace::TrackMix),
            TRACK_EQ => track.map(ParamPlace::TrackEq),
            TRACK_INSERT => track.map(|track| ParamPlace::TrackInsert(track, slot)),
            KIT_ROW_MIX => track.map(|track| ParamPlace::KitRowMix(track, row)),
            BUS_EQ => bus.map(ParamPlace::BusEq),
            BUS_INSERT => bus.map(|bus| ParamPlace::BusInsert(bus, slot)),
            MASTER_EQ => Some(ParamPlace::MasterEq),
            MASTER_INSERT => Some(ParamPlace::MasterInsert(slot)),
            INSTRUMENT_SLOT => Some(ParamPlace::InstrumentSlot(instrument, ModSlotId(self.part))),
            _ => None,
        }
    }

    pub(crate) fn param(&self) -> ParamId {
        ParamId(self.param)
    }
}

impl LockRecord {
    pub(crate) fn new(lock: &ClipLock) -> Self {
        let ClipLock { target, param, value, relative, ramp, random } = *lock;
        let (target, bus, slot) = match target {
            LockTarget::Source => (LOCK_SOURCE, BusId(0), SlotId(0)),
            LockTarget::Shell => (LOCK_SHELL, BusId(0), SlotId(0)),
            LockTarget::ModSlot(slot) => (LOCK_MOD_SLOT, BusId(0), SlotId(slot.0)),
            LockTarget::Insert(slot) => (LOCK_INSERT, BusId(0), slot),
            LockTarget::TrackMix => (LOCK_TRACK_MIX, BusId(0), SlotId(0)),
            LockTarget::TrackEq => (LOCK_TRACK_EQ, BusId(0), SlotId(0)),
            LockTarget::BusInsert(bus, slot) => (LOCK_BUS_INSERT, bus, slot),
            LockTarget::MasterInsert(slot) => (LOCK_MASTER_INSERT, BusId(0), slot),
        };
        let (relative, ramp) = (u8::from(relative), u8::from(ramp));
        Self { target, bus, slot, relative, param: param.0, value, ramp, random }
    }

    pub(crate) fn target(&self) -> Option<LockTarget> {
        match self.target {
            LOCK_SOURCE => Some(LockTarget::Source),
            LOCK_SHELL => Some(LockTarget::Shell),
            LOCK_MOD_SLOT => Some(LockTarget::ModSlot(ModSlotId(self.slot.0))),
            LOCK_INSERT => Some(LockTarget::Insert(self.slot)),
            LOCK_TRACK_MIX => Some(LockTarget::TrackMix),
            LOCK_TRACK_EQ => Some(LockTarget::TrackEq),
            LOCK_BUS_INSERT => Some(LockTarget::BusInsert(self.bus, self.slot)),
            LOCK_MASTER_INSERT => Some(LockTarget::MasterInsert(self.slot)),
            _ => None,
        }
    }

    pub(crate) fn param(&self) -> ParamId {
        ParamId(self.param)
    }
}

const KIND_NONE: u8 = 0;
const KIND_LFO: u8 = 1;
const KIND_ENVELOPE: u8 = 2;

const AIM_SOURCE: u8 = 0;
const AIM_SHELL: u8 = 1;
const AIM_SLOT: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct ModSlotRecord {
    instrument: InstrumentId,
    slot: ModSlotId,
    kind: u8,
    aim: u8,
    aimed_slot: ModSlotId,
    param: u16,
}

impl ModSlotRecord {
    pub(crate) fn new(set: SetModSlot) -> Self {
        let kind = match set.kind {
            ModKind::None => KIND_NONE,
            ModKind::Lfo => KIND_LFO,
            ModKind::Envelope => KIND_ENVELOPE,
        };
        let (aim, aimed_slot, param) = match set.target {
            ModTarget::Source(param) => (AIM_SOURCE, ModSlotId(0), param),
            ModTarget::Shell(param) => (AIM_SHELL, ModSlotId(0), param),
            ModTarget::Slot(slot, param) => (AIM_SLOT, slot, param),
        };
        Self { instrument: set.instrument, slot: set.slot, kind, aim, aimed_slot, param: param.0 }
    }

    pub(crate) fn set(self) -> Option<SetModSlot> {
        let kind = match self.kind {
            KIND_NONE => ModKind::None,
            KIND_LFO => ModKind::Lfo,
            KIND_ENVELOPE => ModKind::Envelope,
            _ => return None,
        };
        let param = ParamId(self.param);
        let target = match self.aim {
            AIM_SOURCE => ModTarget::Source(param),
            AIM_SHELL => ModTarget::Shell(param),
            AIM_SLOT => ModTarget::Slot(self.aimed_slot, param),
            _ => return None,
        };
        Some(SetModSlot { instrument: self.instrument, slot: self.slot, kind, target })
    }
}

const ALWAYS: u8 = 0;
const NTH: u8 = 1;
const FIRST: u8 = 2;
const NOT_FIRST: u8 = 3;
const FILL: u8 = 4;
const NOT_FILL: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct StepRecord {
    lane: RowId,
    probability: u8,
    condition: u8,
    play: u8,
    of: u8,
    length: u16,
    tick: i32,
}

impl StepRecord {
    pub(crate) fn new(step: &ClipStep) -> Self {
        let (condition, play, of) = match step.condition {
            Condition::Always => (ALWAYS, 0, 0),
            Condition::Nth { play, of } => (NTH, play, of),
            Condition::First => (FIRST, 0, 0),
            Condition::NotFirst => (NOT_FIRST, 0, 0),
            Condition::Fill => (FILL, 0, 0),
            Condition::NotFill => (NOT_FILL, 0, 0),
        };
        let ClipStep { lane, tick, length, probability, .. } = *step;
        Self { lane, probability, condition, play, of, length, tick }
    }

    pub(crate) fn step(self) -> ClipStep {
        let condition = match self.condition {
            ALWAYS => Some(Condition::Always),
            NTH if (1..=self.of).contains(&self.play) => {
                Some(Condition::Nth { play: self.play, of: self.of })
            }
            FIRST => Some(Condition::First),
            NOT_FIRST => Some(Condition::NotFirst),
            FILL => Some(Condition::Fill),
            NOT_FILL => Some(Condition::NotFill),
            _ => None,
        };
        let (lane, tick, length) = (self.lane, self.tick, self.length);
        match condition.filter(|_| (1..=100).contains(&self.probability)) {
            Some(condition) => {
                ClipStep { lane, tick, length, probability: self.probability, condition }
            }
            None => ClipStep { lane, tick, length, probability: 0, condition: Condition::Always },
        }
    }
}

const GLIDE: u8 = 0;
const BEND: u8 = 1;
const VIBRATO: u8 = 2;
const RETRIG: u8 = 3;
const ARP: u8 = 4;

const ARP_MODES: [ArpMode; 5] =
    [ArpMode::Up, ArpMode::Down, ArpMode::UpDown, ArpMode::AsPlayed, ArpMode::Random];

pub const MOST_BEND_SEMITONES: f32 = 48.0;

const MOST_RETRIG_HITS: u8 = 16;
const ARP_RATES: [u16; 5] = [480, 320, 240, 160, 120];

#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct StepCommandRecord {
    kind: u8,
    count: u8,
    rate: u16,
    first: f32,
    second: f32,
}

impl StepCommandRecord {
    pub(crate) fn new(command: &StepCommand) -> Self {
        let plain =
            |kind: u8, first: f32, second: f32| Self { kind, count: 0, rate: 0, first, second };
        match *command {
            StepCommand::Glide { time } => plain(GLIDE, time, 0.0),
            StepCommand::Bend { semitones, shape } => plain(BEND, semitones, shape),
            StepCommand::Vibrato { rate, depth } => plain(VIBRATO, rate, depth),
            StepCommand::Retrig { count, velocity_ramp } => {
                Self { count, ..plain(RETRIG, velocity_ramp, 0.0) }
            }
            StepCommand::Arp { mode, rate } => {
                let count = ARP_MODES.iter().zip(0..).find(|(known, _)| **known == mode);
                Self { count: count.map_or(0, |(_, number)| number), rate, ..plain(ARP, 0.0, 0.0) }
            }
        }
    }

    pub(crate) fn command(self) -> Option<StepCommand> {
        let share = |value: f32| (0.0..=1.0).contains(&value);
        let (first, second) = (self.first, self.second);
        match self.kind {
            GLIDE => share(first).then_some(StepCommand::Glide { time: first }),
            BEND => (first.abs() <= MOST_BEND_SEMITONES && share(second))
                .then_some(StepCommand::Bend { semitones: first, shape: second }),
            VIBRATO => (share(first) && share(second))
                .then_some(StepCommand::Vibrato { rate: first, depth: second }),
            RETRIG => ((1..=MOST_RETRIG_HITS).contains(&self.count)
                && (-1.0..=1.0).contains(&first))
            .then_some(StepCommand::Retrig { count: self.count, velocity_ramp: first }),
            ARP => {
                let mode = *ARP_MODES.get(usize::from(self.count))?;
                ARP_RATES
                    .contains(&{ self.rate })
                    .then_some(StepCommand::Arp { mode, rate: self.rate })
            }
            _ => None,
        }
    }
}

const MODE_PITCHED: u8 = 0;
const MODE_SLICED: u8 = 1;

const MIDI_MAX: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct SamplerRecord {
    instrument: InstrumentId,
    sample: SampleId,
    mode: u8,
    root: u8,
}

impl SamplerRecord {
    pub(crate) fn new(begin: SamplerBegin) -> Self {
        let (mode, root) = match begin.mode {
            SampleMode::Pitched { root } => (MODE_PITCHED, root),
            SampleMode::Sliced => (MODE_SLICED, 0),
        };
        Self { instrument: begin.instrument, sample: begin.sample, mode, root }
    }

    pub(crate) fn begin(self) -> Option<SamplerBegin> {
        let mode = match self.mode {
            MODE_PITCHED if self.root <= MIDI_MAX => SampleMode::Pitched { root: self.root },
            MODE_SLICED => SampleMode::Sliced,
            _ => return None,
        };
        Some(SamplerBegin { instrument: self.instrument, sample: self.sample, mode })
    }
}

const RECORD_MASTER: u8 = 0;
const RECORD_TRACK: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C, packed)]
pub(crate) struct RecordStartRecord {
    source: u8,
    track: TrackId,
}

impl RecordStartRecord {
    pub(crate) fn new(source: RecordSource) -> Self {
        match source {
            RecordSource::Master => Self { source: RECORD_MASTER, track: TrackId(0) },
            RecordSource::Track(track) => Self { source: RECORD_TRACK, track },
        }
    }

    pub(crate) fn source(self) -> Option<RecordSource> {
        match self.source {
            RECORD_MASTER => Some(RecordSource::Master),
            RECORD_TRACK if self.track.index() < TRACKS => Some(RecordSource::Track(self.track)),
            _ => None,
        }
    }
}
