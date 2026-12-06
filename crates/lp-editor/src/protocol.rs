use std::any::TypeId;
use std::collections::BTreeSet;

pub use lp_model::{ChordPart, ChordRhythm, ChordSpread, Line, SliceBy, TrackRole};
use lp_model::{
    ChordQuality, ClipId, InstrumentId, Key, Lock, LockMode, Meter, ModKind, ModTarget, ParamId,
    ParamTarget, PatternId, PitchClass, RowId, SampleId, SampleMode, ScaleId, StepDiv, Swing,
    TrackId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::{TS, TypeVisitor};

use crate::agent::{AppMessage, BridgeMessage, BridgeTexts};
use crate::contract::ActionContract;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, JsonSchema,
)]
pub struct SongId(pub u32);

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
pub struct GestureId(pub u32);

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
pub struct TurnId(pub u32);

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
pub struct RequestId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
pub struct PresetId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
pub struct TemplateId(pub String);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Start,
    EngineReady,
    Save,
    Tick {
        #[ts(type = "number")]
        now_ms: u64,
    },
    NewSong,
    OpenSong {
        song: SongId,
    },
    CloseSong,
    DeleteSong {
        song: SongId,
    },
    RenameSong {
        song: SongId,
        name: String,
    },
    PreviewSong {
        song: SongId,
    },
    StopPreview,
    ExportSong {
        song: SongId,
    },
    ImportSong,
    Play,
    Stop,
    SetTempo {
        cbpm: u32,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    TapTempo {
        at_ms: f64,
    },
    SetScaleLock {
        on: bool,
    },
    ShiftOctave {
        by: i8,
    },
    ShiftPadBank {
        by: i8,
    },
    SetKey {
        key: Key,
    },
    SetParam {
        address: ParamAddress,
        value: f32,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    PutStep {
        track: TrackId,
        row: RowId,
        step: u16,
        #[serde(default)]
        #[ts(optional)]
        velocity: Option<f32>,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    ClearStep {
        track: TrackId,
        row: RowId,
        step: u16,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    PutNote {
        track: TrackId,
        step: u16,
        pitch: u8,
        #[serde(default)]
        #[ts(optional)]
        velocity: Option<f32>,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    RemoveNote {
        track: TrackId,
        step: u16,
        pitch: u8,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    SetStepVelocity {
        track: TrackId,
        row: RowId,
        step: u16,
        pitch: Option<u8>,
        velocity: f32,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    ResizeNote {
        track: TrackId,
        row: RowId,
        step: u16,
        pitch: Option<u8>,
        length_steps: f32,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    WriteLock {
        track: TrackId,
        row: RowId,
        step: u16,
        target: ParamTarget,
        param: ParamId,
        value: f32,
        mode: LockMode,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    ClearLock {
        track: TrackId,
        row: RowId,
        step: u16,
        target: ParamTarget,
        param: ParamId,
    },
    SetEngine {
        instrument: InstrumentId,
        module: String,
    },
    ApplyPreset {
        instrument: InstrumentId,
        preset: PresetId,
    },
    AddTrack {
        role: TrackRole,
    },
    RemoveTrack {
        track: TrackId,
    },
    SetTrackMute {
        track: TrackId,
        mute: bool,
    },
    SetTrackSolo {
        track: TrackId,
        solo: bool,
    },
    SelectPattern {
        pattern: PatternId,
    },
    NewPattern {
        meter: Meter,
        bars: u8,
    },
    DuplicatePattern {
        pattern: PatternId,
    },
    MakeUnique {
        pattern: PatternId,
        track: TrackId,
    },
    SetSwing {
        pattern: PatternId,
        percent: u8,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    ApplyPatternTemplate {
        template: TemplateId,
        track: TrackId,
    },
    PutChord {
        step: u16,
        root: PitchClass,
        quality: ChordQuality,
        bass: Option<PitchClass>,
    },
    RemoveChord {
        step: u16,
    },
    MoveChord {
        step: u16,
        to: u16,
    },
    SetChordPart {
        track: TrackId,
        part: ChordPart,
    },
    WriteChordNotes {
        track: TrackId,
        chords: ChordNotes,
    },
    AddSongRow {
        pattern: PatternId,
        at: u16,
    },
    DuplicateSongRow {
        row: u16,
    },
    RemoveSongRow {
        row: u16,
    },
    ShiftSongRepeats {
        row: u16,
        by: i8,
    },
    ToggleSongMute {
        row: u16,
        track: TrackId,
    },
    SelectSongRow {
        row: Option<u16>,
    },
    PlaySong {
        row: u16,
    },
    Audition {
        action: Box<Action>,
    },
    StopAudition,
    MidiController {
        controller: u8,
        value: u8,
        at_ms: f64,
    },
    SetRecordArm {
        armed: bool,
    },
    SetQuantise {
        amount: u8,
    },
    SetOutputLatency {
        frames: u32,
    },
    FocusTrack {
        track: TrackId,
    },
    FocusInsert {
        insert: Option<InsertAt>,
    },
    SetTheme {
        theme: Theme,
    },
    CancelGesture {
        gesture_id: GestureId,
    },
    Undo,
    Redo,
    AddInsert {
        chain: ChainAddress,
        module: String,
    },
    RemoveInsert {
        chain: ChainAddress,
        slot: u8,
    },
    MoveInsert {
        chain: ChainAddress,
        from: u8,
        to: u8,
    },
    SetInsertBypass {
        chain: ChainAddress,
        slot: u8,
        bypass: bool,
    },
    SetInsertWet {
        chain: ChainAddress,
        slot: u8,
        wet: f32,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    SetInsertSidechain {
        chain: ChainAddress,
        slot: u8,
        source: Option<TrackId>,
    },
    ApplyInsertPreset {
        chain: ChainAddress,
        slot: u8,
        preset: PresetId,
    },
    ExportAudio {
        song: SongId,
    },
    CancelExport,
    SetModSlot {
        instrument: InstrumentId,
        slot: u8,
        kind: Option<ModKind>,
    },
    SetModTarget {
        instrument: InstrumentId,
        slot: u8,
        target: ModTarget,
    },
    SetFill {
        held: bool,
    },
    SetStepParam {
        track: TrackId,
        row: RowId,
        step: u16,
        #[serde(default)]
        #[ts(optional)]
        to: Option<u16>,
        param: ParamId,
        value: f32,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    SetStepCondition {
        track: TrackId,
        row: RowId,
        step: u16,
        #[serde(default)]
        #[ts(optional)]
        to: Option<u16>,
        condition: lp_model::Condition,
    },
    SetStepInstrument {
        track: TrackId,
        step: u16,
        #[serde(default)]
        #[ts(optional)]
        to: Option<u16>,
        instrument: Option<InstrumentId>,
    },
    SetStepCommand {
        track: TrackId,
        row: RowId,
        step: u16,
        #[serde(default)]
        #[ts(optional)]
        to: Option<u16>,
        kind: CommandKind,
        param: ParamId,
        value: f32,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    ClearStepCommand {
        track: TrackId,
        row: RowId,
        step: u16,
        #[serde(default)]
        #[ts(optional)]
        to: Option<u16>,
        kind: CommandKind,
    },
    WriteLocks {
        track: TrackId,
        row: RowId,
        step: u16,
        to: u16,
        target: ParamTarget,
        param: ParamId,
        #[serde(default)]
        #[ts(optional)]
        from_value: Option<f32>,
        to_value: f32,
        mode: LockMode,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    ClearLocks {
        track: TrackId,
        row: RowId,
        step: u16,
        to: u16,
        target: ParamTarget,
        param: ParamId,
    },
    ShapeLock {
        track: TrackId,
        row: RowId,
        step: u16,
        target: ParamTarget,
        param: ParamId,
        ramp: bool,
        random: f32,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    ByAgent {
        turn: TurnId,
        action: Box<Action>,
    },
    Approve {
        request: RequestId,
    },
    Decline {
        request: RequestId,
    },
    AgentGone,
    Show {
        view: View,
    },
    MoreOffers {
        place: OfferPlace,
    },
    TakeOffer {
        place: OfferPlace,
        offer: OfferId,
    },
    ImportSample {
        instrument: InstrumentId,
    },
    UseSample {
        instrument: InstrumentId,
        sample: SampleId,
    },
    SetSampleMode {
        instrument: InstrumentId,
        mode: SampleMode,
    },
    SliceSample {
        instrument: InstrumentId,
        by: SliceBy,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    MoveSlice {
        instrument: InstrumentId,
        slice: u8,
        frame: u32,
        #[serde(default)]
        snap: bool,
        #[serde(default)]
        #[ts(optional)]
        gesture_id: Option<GestureId>,
    },
    AddSlice {
        instrument: InstrumentId,
        frame: u32,
        #[serde(default)]
        snap: bool,
    },
    RemoveSlice {
        instrument: InstrumentId,
        slice: u8,
    },
    ReverseSlice {
        instrument: InstrumentId,
        slice: u8,
        reversed: bool,
    },
    SliceToPattern {
        track: TrackId,
    },
    RemoveSample {
        sample: SampleId,
    },
    StartResampling {
        source: ResampleSource,
    },
    StopResampling,
    AddKit {
        kit: String,
    },
    ForgetSample {
        hash: String,
    },
    ToggleChordTone {
        step: u16,
        pitch: PitchClass,
    },
    SetChordBass {
        step: u16,
        bass: Option<PitchClass>,
    },
    UseKit {
        track: TrackId,
        kit: String,
    },
    SetChordQuality {
        step: u16,
        quality: ChordQuality,
    },
    RemoveKitRow {
        track: TrackId,
        row: RowId,
    },
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, JsonSchema,
)]
pub struct OfferId(pub u32);

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, JsonSchema,
)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OfferPlace {
    Chords,
    Scale,
    Bass { track: TrackId },
    Melody { track: TrackId },
    Drums { track: TrackId },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct KitView {
    pub kit: String,
    pub name: String,
    pub about: String,
    pub rows: Vec<KitSound>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct KitSound {
    pub name: String,
    pub purpose: Purpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResampleSource {
    Master,
    Track { track: TrackId },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum View {
    Home,
    Overview,
    KitEditor { track: TrackId },
    PitchEditor { track: TrackId },
    Chord { step: u16 },
    Section { row: u16 },
    Synth { track: TrackId, row: RowId, page: SynthPage },
    Effects { track: TrackId },
    Effect { chain: ChainAddress, slot: u8 },
    Eq { chain: ChainAddress },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SynthPage {
    Main,
    Named {
        name: String,
        #[serde(default)]
        #[ts(optional)]
        part: Option<u8>,
    },
    Slot {
        slot: u8,
    },
}

impl Action {
    #[must_use]
    #[expect(clippy::too_many_lines, reason = "one arm per action, as the contract has")]
    pub fn kind(&self) -> ActionKind {
        match self {
            Self::Start => ActionKind::Start,
            Self::EngineReady => ActionKind::EngineReady,
            Self::Save => ActionKind::Save,
            Self::Tick { .. } => ActionKind::Tick,
            Self::NewSong => ActionKind::NewSong,
            Self::OpenSong { .. } => ActionKind::OpenSong,
            Self::CloseSong => ActionKind::CloseSong,
            Self::DeleteSong { .. } => ActionKind::DeleteSong,
            Self::RenameSong { .. } => ActionKind::RenameSong,
            Self::PreviewSong { .. } => ActionKind::PreviewSong,
            Self::StopPreview => ActionKind::StopPreview,
            Self::ExportSong { .. } => ActionKind::ExportSong,
            Self::ImportSong => ActionKind::ImportSong,
            Self::Play => ActionKind::Play,
            Self::Stop => ActionKind::Stop,
            Self::SetTempo { .. } => ActionKind::SetTempo,
            Self::TapTempo { .. } => ActionKind::TapTempo,
            Self::SetScaleLock { .. } => ActionKind::SetScaleLock,
            Self::ShiftOctave { .. } => ActionKind::ShiftOctave,
            Self::ShiftPadBank { .. } => ActionKind::ShiftPadBank,
            Self::SetKey { .. } => ActionKind::SetKey,
            Self::SetParam { .. } => ActionKind::SetParam,
            Self::PutStep { .. } => ActionKind::PutStep,
            Self::ClearStep { .. } => ActionKind::ClearStep,
            Self::PutNote { .. } => ActionKind::PutNote,
            Self::RemoveNote { .. } => ActionKind::RemoveNote,
            Self::SetStepVelocity { .. } => ActionKind::SetStepVelocity,
            Self::ResizeNote { .. } => ActionKind::ResizeNote,
            Self::WriteLock { .. } => ActionKind::WriteLock,
            Self::ClearLock { .. } => ActionKind::ClearLock,
            Self::SetEngine { .. } => ActionKind::SetEngine,
            Self::ApplyPreset { .. } => ActionKind::ApplyPreset,
            Self::AddTrack { .. } => ActionKind::AddTrack,
            Self::RemoveTrack { .. } => ActionKind::RemoveTrack,
            Self::SetTrackMute { .. } => ActionKind::SetTrackMute,
            Self::SetTrackSolo { .. } => ActionKind::SetTrackSolo,
            Self::SelectPattern { .. } => ActionKind::SelectPattern,
            Self::NewPattern { .. } => ActionKind::NewPattern,
            Self::DuplicatePattern { .. } => ActionKind::DuplicatePattern,
            Self::MakeUnique { .. } => ActionKind::MakeUnique,
            Self::SetSwing { .. } => ActionKind::SetSwing,
            Self::ApplyPatternTemplate { .. } => ActionKind::ApplyPatternTemplate,
            Self::PutChord { .. } => ActionKind::PutChord,
            Self::RemoveChord { .. } => ActionKind::RemoveChord,
            Self::MoveChord { .. } => ActionKind::MoveChord,
            Self::SetChordPart { .. } => ActionKind::SetChordPart,
            Self::WriteChordNotes { .. } => ActionKind::WriteChordNotes,
            Self::AddSongRow { .. } => ActionKind::AddSongRow,
            Self::DuplicateSongRow { .. } => ActionKind::DuplicateSongRow,
            Self::RemoveSongRow { .. } => ActionKind::RemoveSongRow,
            Self::ShiftSongRepeats { .. } => ActionKind::ShiftSongRepeats,
            Self::ToggleSongMute { .. } => ActionKind::ToggleSongMute,
            Self::SelectSongRow { .. } => ActionKind::SelectSongRow,
            Self::PlaySong { .. } => ActionKind::PlaySong,
            Self::Audition { .. } => ActionKind::Audition,
            Self::StopAudition => ActionKind::StopAudition,
            Self::MidiController { .. } => ActionKind::MidiController,
            Self::SetRecordArm { .. } => ActionKind::SetRecordArm,
            Self::SetQuantise { .. } => ActionKind::SetQuantise,
            Self::SetOutputLatency { .. } => ActionKind::SetOutputLatency,
            Self::FocusTrack { .. } => ActionKind::FocusTrack,
            Self::FocusInsert { .. } => ActionKind::FocusInsert,
            Self::SetTheme { .. } => ActionKind::SetTheme,
            Self::CancelGesture { .. } => ActionKind::CancelGesture,
            Self::Undo => ActionKind::Undo,
            Self::Redo => ActionKind::Redo,
            Self::AddInsert { .. } => ActionKind::AddInsert,
            Self::RemoveInsert { .. } => ActionKind::RemoveInsert,
            Self::MoveInsert { .. } => ActionKind::MoveInsert,
            Self::SetInsertBypass { .. } => ActionKind::SetInsertBypass,
            Self::SetInsertWet { .. } => ActionKind::SetInsertWet,
            Self::SetInsertSidechain { .. } => ActionKind::SetInsertSidechain,
            Self::ApplyInsertPreset { .. } => ActionKind::ApplyInsertPreset,
            Self::ExportAudio { .. } => ActionKind::ExportAudio,
            Self::CancelExport => ActionKind::CancelExport,
            Self::SetModSlot { .. } => ActionKind::SetModSlot,
            Self::SetModTarget { .. } => ActionKind::SetModTarget,
            Self::SetFill { .. } => ActionKind::SetFill,
            Self::SetStepParam { .. } => ActionKind::SetStepParam,
            Self::SetStepCondition { .. } => ActionKind::SetStepCondition,
            Self::SetStepInstrument { .. } => ActionKind::SetStepInstrument,
            Self::SetStepCommand { .. } => ActionKind::SetStepCommand,
            Self::ClearStepCommand { .. } => ActionKind::ClearStepCommand,
            Self::WriteLocks { .. } => ActionKind::WriteLocks,
            Self::ClearLocks { .. } => ActionKind::ClearLocks,
            Self::ShapeLock { .. } => ActionKind::ShapeLock,
            Self::ByAgent { .. } => ActionKind::ByAgent,
            Self::Approve { .. } => ActionKind::Approve,
            Self::Decline { .. } => ActionKind::Decline,
            Self::AgentGone => ActionKind::AgentGone,
            Self::Show { .. } => ActionKind::Show,
            Self::MoreOffers { .. } => ActionKind::MoreOffers,
            Self::TakeOffer { .. } => ActionKind::TakeOffer,
            Self::ImportSample { .. } => ActionKind::ImportSample,
            Self::UseSample { .. } => ActionKind::UseSample,
            Self::SetSampleMode { .. } => ActionKind::SetSampleMode,
            Self::SliceSample { .. } => ActionKind::SliceSample,
            Self::MoveSlice { .. } => ActionKind::MoveSlice,
            Self::AddSlice { .. } => ActionKind::AddSlice,
            Self::RemoveSlice { .. } => ActionKind::RemoveSlice,
            Self::ReverseSlice { .. } => ActionKind::ReverseSlice,
            Self::SliceToPattern { .. } => ActionKind::SliceToPattern,
            Self::RemoveSample { .. } => ActionKind::RemoveSample,
            Self::StartResampling { .. } => ActionKind::StartResampling,
            Self::StopResampling => ActionKind::StopResampling,
            Self::AddKit { .. } => ActionKind::AddKit,
            Self::ForgetSample { .. } => ActionKind::ForgetSample,
            Self::ToggleChordTone { .. } => ActionKind::ToggleChordTone,
            Self::SetChordBass { .. } => ActionKind::SetChordBass,
            Self::UseKit { .. } => ActionKind::UseKit,
            Self::SetChordQuality { .. } => ActionKind::SetChordQuality,
            Self::RemoveKitRow { .. } => ActionKind::RemoveKitRow,
        }
    }

    #[must_use]
    pub fn turn(&self) -> Option<TurnId> {
        match self {
            Self::ByAgent { turn, .. } => Some(*turn),
            _ => None,
        }
    }

    #[must_use]
    pub fn is_suggestion(&self) -> bool {
        matches!(
            self,
            Self::ApplyPatternTemplate { .. }
                | Self::PutChord { .. }
                | Self::RemoveChord { .. }
                | Self::ToggleChordTone { .. }
                | Self::SetChordBass { .. }
                | Self::SetChordQuality { .. }
                | Self::SetKey { .. }
                | Self::ApplyPreset { .. }
                | Self::TakeOffer { .. }
                | Self::UseKit { .. }
        )
    }

    #[must_use]
    pub fn gesture(&self) -> Option<GestureId> {
        match self {
            Self::SetTempo { gesture_id, .. }
            | Self::SetParam { gesture_id, .. }
            | Self::PutStep { gesture_id, .. }
            | Self::ClearStep { gesture_id, .. }
            | Self::PutNote { gesture_id, .. }
            | Self::RemoveNote { gesture_id, .. }
            | Self::SetStepVelocity { gesture_id, .. }
            | Self::ResizeNote { gesture_id, .. }
            | Self::WriteLock { gesture_id, .. }
            | Self::SetSwing { gesture_id, .. }
            | Self::SetInsertWet { gesture_id, .. }
            | Self::SetStepParam { gesture_id, .. }
            | Self::SetStepCommand { gesture_id, .. }
            | Self::WriteLocks { gesture_id, .. }
            | Self::MoveSlice { gesture_id, .. }
            | Self::SliceSample { gesture_id, .. }
            | Self::ShapeLock { gesture_id, .. } => *gesture_id,
            Self::CancelGesture { gesture_id } => Some(*gesture_id),
            Self::ByAgent { action, .. } => action.gesture(),
            _ => None,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    Start,
    EngineReady,
    Save,
    Tick,
    NewSong,
    OpenSong,
    CloseSong,
    DeleteSong,
    RenameSong,
    PreviewSong,
    StopPreview,
    ExportSong,
    ImportSong,
    Play,
    Stop,
    SetTempo,
    TapTempo,
    SetScaleLock,
    ShiftOctave,
    ShiftPadBank,
    SetKey,
    SetParam,
    PutStep,
    ClearStep,
    PutNote,
    RemoveNote,
    SetStepVelocity,
    ResizeNote,
    WriteLock,
    ClearLock,
    SetEngine,
    ApplyPreset,
    AddTrack,
    RemoveTrack,
    SetTrackMute,
    SetTrackSolo,
    SelectPattern,
    NewPattern,
    DuplicatePattern,
    MakeUnique,
    SetSwing,
    ApplyPatternTemplate,
    PutChord,
    RemoveChord,
    MoveChord,
    SetChordPart,
    WriteChordNotes,
    AddSongRow,
    DuplicateSongRow,
    RemoveSongRow,
    ShiftSongRepeats,
    ToggleSongMute,
    SelectSongRow,
    PlaySong,
    Audition,
    StopAudition,
    MidiController,
    SetRecordArm,
    SetQuantise,
    SetOutputLatency,
    FocusTrack,
    FocusInsert,
    SetTheme,
    CancelGesture,
    Undo,
    Redo,
    AddInsert,
    RemoveInsert,
    MoveInsert,
    SetInsertBypass,
    SetInsertWet,
    SetInsertSidechain,
    ApplyInsertPreset,
    ExportAudio,
    CancelExport,
    SetModSlot,
    SetModTarget,
    SetFill,
    SetStepParam,
    SetStepCondition,
    SetStepInstrument,
    SetStepCommand,
    ClearStepCommand,
    WriteLocks,
    ClearLocks,
    ShapeLock,
    ByAgent,
    Approve,
    Decline,
    AgentGone,
    Show,
    MoreOffers,
    TakeOffer,
    ImportSample,
    UseSample,
    SetSampleMode,
    SliceSample,
    MoveSlice,
    AddSlice,
    RemoveSlice,
    ReverseSlice,
    SliceToPattern,
    RemoveSample,
    StartResampling,
    StopResampling,
    AddKit,
    ForgetSample,
    ToggleChordTone,
    SetChordBass,
    UseKit,
    SetChordQuality,
    RemoveKitRow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommandKind {
    Glide,
    Bend,
    Vibrato,
    Retrig,
    Arp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamAddress {
    InstrumentSource { instrument: InstrumentId, param: ParamId },
    InstrumentShell { instrument: InstrumentId, param: ParamId },
    TrackMix { track: TrackId, param: ParamId },
    TrackEq { track: TrackId, param: ParamId },
    TrackInsert { track: TrackId, slot: u8, param: ParamId },
    KitRowMix { track: TrackId, row: RowId, param: ParamId },
    BusEq { bus: u8, param: ParamId },
    BusInsert { bus: u8, slot: u8, param: ParamId },
    MasterEq { param: ParamId },
    MasterInsert { slot: u8, param: ParamId },
    InstrumentSlot { instrument: InstrumentId, slot: u8, param: ParamId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChainAddress {
    Track { track: TrackId },
    Bus { bus: u8 },
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct InsertAt {
    pub chain: ChainAddress,
    pub slot: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExportStatus {
    #[default]
    Idle,
    Rendering {
        song: SongId,
        percent: u8,
        ringing: bool,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Catalog(Box<Catalog>),
    Profile(Profile),
    SongList(SongList),
    SongOpened { song: SongId },
    SongClosed,
    ProjectMeta(ProjectMeta),
    Pitches(Pitches),
    PlaySurface(PlaySurface),
    Harmony(Harmony),
    Song(Song),
    PatternMeta(PatternMeta),
    Clip(ClipView),
    Instrument(InstrumentView),
    TrackMix(TrackMix),
    Bus(BusView),
    Master(MasterView),
    Transport(Transport),
    Rejected(Rejected),
    Export { status: ExportStatus },
    Approval { approval: Approval },
    Show { view: View },
    Offers(Offers),
    SampleMeta(SampleList),
    SampleBank(SampleBank),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS, JsonSchema)]
pub struct SampleBank {
    pub samples: Vec<BankSample>,
    pub budget: Budget,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct BankSample {
    pub hash: String,
    pub name: String,
    pub frames: u32,
    pub channels: u8,
    pub bytes: u32,
    pub songs: Vec<BankUse>,
    pub open: Option<SampleId>,
    pub instruments: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct BankUse {
    pub song: SongId,
    pub name: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct Budget {
    pub bank_bytes: u32,
    pub bank_room: Option<u32>,
    pub song_bytes: u32,
    pub song_most_bytes: u32,
    pub song_samples: u16,
    pub song_most_samples: u16,
    pub sample_most_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Offers {
    pub pattern: PatternId,
    pub lanes: Vec<OfferLane>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct OfferLane {
    pub place: OfferPlace,
    pub offers: Vec<OfferView>,
    pub crowded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Spice {
    Safe,
    Warm,
    Bold,
    Surprising,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct OfferView {
    pub offer: OfferId,
    pub technique: String,
    pub plain: String,
    pub spice: Spice,
    pub reason: String,
    pub summary: String,
    pub writes: OfferWrites,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OfferWrites {
    Chords { chords: Vec<OfferChord>, bars: u8 },
    Notes { track: TrackId, notes: Vec<OfferNote> },
    Key { key: Key, name: String },
    Hits { track: TrackId, hits: Vec<OfferHit> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct OfferChord {
    pub step: u16,
    pub name: String,
    pub pad: Option<u8>,
    pub guide: Vec<GuideRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GuideLevel {
    Root,
    Tone,
    Scale,
    Outside,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct GuideRow {
    pub class: PitchClass,
    pub level: GuideLevel,
    pub words: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChordNotes {
    One { step: u16 },
    All,
    Offer { offer: OfferId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct OfferNote {
    pub step: u16,
    pub pitch: u8,
    pub velocity: u8,
    pub gate_ticks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct OfferHit {
    pub row: RowId,
    pub step: u16,
    pub velocity: u8,
    pub change: HitChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HitChange {
    Added,
    AddedForFills,
    Removed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SampleWords {
    pub screen: SamplerWords,
    pub bank: BankWords,
    pub progress: ProgressWords,
    pub refused: RefusedWords,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SamplerWords {
    pub menu: String,
    pub none: String,
    pub import: String,
    pub import_note: String,
    pub welcome_title: String,
    pub welcome_note: String,
    pub welcome_import: String,
    pub welcome_kits: String,
    pub whole: String,
    pub whole_help: String,
    pub slices: String,
    pub slices_help: String,
    pub by_hits: String,
    pub by_hits_help: String,
    pub by_equal: String,
    pub by_equal_help: String,
    pub by_grid: String,
    pub by_grid_help: String,
    pub sensitivity: String,
    pub sensitivity_help: String,
    pub parts: String,
    pub grid_step: String,
    pub eighth: String,
    pub sixteenth: String,
    pub thirty_second: String,
    pub arrived_sliced: String,
    pub arrived_whole: String,
    pub slice_count: String,
    pub reverse: String,
    pub reverse_help: String,
    pub zoom_slice: String,
    pub zoom_whole: String,
    pub zoom_help: String,
    pub pad_bank: String,
    pub pads_back: String,
    pub pads_forward: String,
    pub slice_name: String,
    pub to_pattern: String,
    pub to_pattern_note: String,
    pub picture: String,
    pub picture_help: String,
    pub resample: String,
    pub resample_note: String,
    pub resample_stop: String,
    pub bank: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BankWords {
    pub title: String,
    pub held: String,
    pub held_unknown: String,
    pub song: String,
    pub seconds: String,
    pub megabytes: String,
    pub in_songs: String,
    pub in_no_song: String,
    pub delete: String,
    pub remove: String,
    pub remove_confirm: String,
    pub forget_confirm: String,
    pub confirm: String,
    pub keep: String,
    pub kits: String,
    pub take_kit: String,
    pub use_kit: String,
    pub use_kit_note: String,
    pub hear_kit: String,
    pub kit: String,
    pub tap_kit: String,
    pub kit_in_use: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProgressWords {
    pub reading: String,
    pub fetching: String,
    pub analysing: String,
    pub storing: String,
    pub uploading: String,
    pub cancel: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefusedWords {
    pub not_audio: String,
    pub too_long: String,
    pub too_many_channels: String,
    pub unusual_rate: String,
    pub silent: String,
    pub file_too_large: String,
    pub out_of_memory: String,
    pub decoder_failed: String,
    pub cancelled: String,
    pub storage_full: String,
    pub kit_unavailable: String,
    pub in_use: String,
    pub damaged: String,
    pub no_room_song: String,
    pub no_room_bank: String,
    pub no_room_storage: String,
    pub no_room_engine: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OfferWords {
    pub spice: SpiceWords,
    pub open: PlaceWords,
    pub titles: PlaceWords,
    pub waiting: PlaceWords,
    pub more: String,
    pub keep: String,
    pub taken: String,
    pub fills: String,
    pub crowded: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SpiceWords {
    pub safe: String,
    pub warm: String,
    pub bold: String,
    pub surprising: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceWords {
    pub chords: String,
    pub scale: String,
    pub bass: String,
    pub melody: String,
    pub drums: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS, JsonSchema)]
pub struct SampleList {
    pub samples: Vec<SampleView>,
    pub resampling: Option<ResampleSource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct SampleView {
    pub sample: SampleId,
    pub name: String,
    pub frames: u32,
    pub channels: u8,
    pub peaks: Vec<i8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct SampleUseView {
    pub sample: SampleId,
    pub mode: SampleMode,
    pub slices: Vec<u32>,
    pub cut: Option<SliceBy>,
    pub parts: Vec<SlicePart>,
    pub ways: CutWays,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct CutWays {
    pub whole: SampleMode,
    pub hits: SliceBy,
    pub equal: SliceBy,
    pub grid: SliceBy,
    pub part_counts: Vec<u8>,
    pub grid_steps: Vec<GridStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct GridStep {
    pub step: StepDiv,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct SlicePart {
    pub slice: u8,
    pub number: u8,
    pub pitch: u8,
    pub first: u32,
    pub end: u32,
    pub reversed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Approval {
    #[default]
    Idle,
    Pending {
        request: RequestId,
        turn: TurnId,
        action: Box<Action>,
        description: String,
        subject: Option<String>,
    },
    Answered {
        request: RequestId,
        turn: TurnId,
        answer: Answer,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Approved,
    Declined,
    Dropped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct AgentHelp {
    pub allows: String,
    pub asks: String,
    pub failed: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Catalog {
    pub modules: Vec<ModuleView>,
    pub shell: ModuleView,
    pub mix: ModuleView,
    pub eq: ModuleView,
    pub lfo: ModuleView,
    pub envelope: ModuleView,
    pub step: ModuleView,
    pub commands: Vec<CommandOption>,
    pub conditions: Vec<ConditionOption>,
    pub step_help: StepHelp,
    pub presets: Vec<PresetView>,
    pub kits: Vec<KitView>,
    pub purposes: Vec<PurposeView>,
    pub drum_loops: Vec<LoopGroup>,
    pub scales: Vec<ScaleView>,
    pub meters: Vec<Meter>,
    pub insert_slots: usize,
    pub load_near: f32,
    pub load_sheds_from: f32,
    pub slot_help: SlotHelp,
    pub control_hints: ControlHints,
    pub tempo_min_cbpm: u32,
    pub tempo_max_cbpm: u32,
    pub agent: AgentHelp,
    pub offer_words: OfferWords,
    pub loop_words: LoopWords,
    pub sample_words: SampleWords,
    pub roles: Vec<RoleView>,
    pub chord_words: ChordWords,
    pub screen_words: ScreenWords,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct RoleView {
    pub role: TrackRole,
    pub name: String,
    pub about: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChordWord {
    pub word: String,
    pub about: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChordFunctionWords {
    pub home: ChordWord,
    pub away: ChordWord,
    pub tense: ChordWord,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChordColourWords {
    pub seventh: ChordWord,
    pub ninth: ChordWord,
    pub sus2: ChordWord,
    pub sus4: ChordWord,
    pub third_in_bass: ChordWord,
    pub fifth_in_bass: ChordWord,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChordLaneWords {
    pub open: String,
    pub numeral: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChordPartWords {
    pub tab: String,
    pub register: ChordWord,
    pub spread: ChordWord,
    pub close: String,
    pub open: String,
    pub lower: String,
    pub higher: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GuideMemberWords {
    pub root: String,
    pub second: String,
    pub third: String,
    pub fourth: String,
    pub fifth: String,
    pub sixth: String,
    pub seventh: String,
    pub ninth: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GuideWords {
    pub root: String,
    pub member: String,
    pub bass: String,
    pub scale: String,
    pub members: GuideMemberWords,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoardWords {
    pub guide: String,
    pub write: String,
    pub write_all: String,
    pub split: String,
    pub remove: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShaperBelowWords {
    pub root: String,
    pub second: String,
    pub fourth: String,
    pub sixth: String,
    pub seventh: String,
    pub ninth: String,
    pub other: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaidOfQuality {
    pub major: String,
    pub minor: String,
    pub diminished: String,
    pub augmented: String,
    pub sus2: String,
    pub sus4: String,
    pub major7: String,
    pub minor7: String,
    pub dominant7: String,
    pub half_diminished7: String,
    pub diminished7: String,
    pub major9: String,
    pub minor9: String,
    pub dominant9: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaidOfAdded {
    pub flat_ninth: String,
    pub second: String,
    pub ninth: String,
    pub minor_third: String,
    pub sharp_ninth: String,
    pub major_third: String,
    pub fourth: String,
    pub flat_fifth: String,
    pub sharp_fourth: String,
    pub fifth: String,
    pub sharp_fifth: String,
    pub flat_sixth: String,
    pub sixth: String,
    pub flat_seventh: String,
    pub major_seventh: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaidOfRemoved {
    pub third: String,
    pub fifth: String,
    pub other: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaidOfBelow {
    pub third: String,
    pub fifth: String,
    pub seventh: String,
    pub tone: String,
    pub outside: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShaperSaidWords {
    pub quality: SaidOfQuality,
    pub added: SaidOfAdded,
    pub removed: SaidOfRemoved,
    pub below: SaidOfBelow,
    pub whole: SaidOfWhole,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaidOfWhole {
    pub shape: String,
    pub and: String,
    pub bare: String,
    pub base: SaidOfQuality,
    pub added: SaidOfAdded,
    pub removed: SaidOfRemoved,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShaperKindWords {
    pub major: ChordWord,
    pub minor: ChordWord,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShaperWords {
    pub notes: ChordWord,
    pub lowest: ChordWord,
    pub adding: String,
    pub removing: String,
    pub root_stays: String,
    pub added: String,
    pub outside_key: String,
    pub hear: String,
    pub back: ChordWord,
    pub instead: ChordWord,
    pub kind: ChordWord,
    pub becoming: String,
    pub kinds: ShaperKindWords,
    pub below: ShaperBelowWords,
    pub said: ShaperSaidWords,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChordWords {
    pub guide: GuideWords,
    pub board: BoardWords,
    pub part: ChordPartWords,
    pub functions: ChordFunctionWords,
    pub borrowed: ChordWord,
    pub colours: ChordColourWords,
    pub lane: ChordLaneWords,
    pub shaper: ShaperWords,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct NoteRange {
    pub low: u8,
    pub high: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct ModuleView {
    pub id: String,
    pub name: String,
    pub kind: ModuleKind,
    pub teaches: String,
    pub help: Option<HelpText>,
    pub one_shot: bool,
    pub sidechain: bool,
    pub cost: ModuleCost,
    pub pages: Vec<PageView>,
    pub params: Vec<ParamView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PageView {
    pub name: String,
    pub owner: PageOwner,
    pub params: Vec<ParamId>,
    pub part: u8,
    pub parts: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PageOwner {
    Module,
    Shell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModuleCost {
    Light,
    Medium,
    Heavy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModuleKind {
    Source,
    Effect,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct ParamView {
    pub param: ParamId,
    pub name: String,
    pub unit: ParamUnit,
    pub min: f32,
    pub max: f32,
    pub curve: ParamCurve,
    pub default: f32,
    pub steps: Option<u16>,
    pub labels: Vec<String>,
    pub main: bool,
    pub visual: ParamVisual,
    pub help: HelpText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParamUnit {
    None,
    Percent,
    Hertz,
    Seconds,
    Decibels,
    Semitones,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParamCurve {
    Linear,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParamVisual {
    Envelope,
    Response,
    Waveform,
    Modulation,
    Level,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct HelpText {
    pub what: String,
    pub listen: String,
    pub when: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct CommandOption {
    pub kind: CommandKind,
    pub module: ModuleView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct ConditionOption {
    pub condition: lp_model::Condition,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct StepHelp {
    pub condition: HelpText,
    pub gate: HelpText,
    pub instrument: HelpText,
    pub ramp: HelpText,
    pub random: HelpText,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct CommandView {
    pub kind: CommandKind,
    pub params: Vec<ParamValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct LockView {
    pub lock: Lock,
    pub shown: f32,
    pub name: String,
    pub owner: String,
    pub module: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ControlHints {
    pub turn: String,
    pub tempo: String,
    pub follow: String,
    pub bar: String,
    pub bars: String,
    pub pattern: String,
}

impl ControlHints {
    #[must_use]
    pub fn is_complete(&self) -> bool {
        [&self.turn, &self.tempo, &self.follow, &self.bar, &self.bars, &self.pattern]
            .into_iter()
            .all(|hint| !hint.is_empty())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScreenWords {
    pub track_menu: TrackMenuWords,
    pub here: HereWords,
    pub loop_menu: LoopMenuWords,
    pub pitch_window: PitchWindowWords,
    pub effects: EffectsWords,
}

impl ScreenWords {
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.track_menu
            .lines()
            .into_iter()
            .chain(self.here.lines())
            .chain(self.loop_menu.lines())
            .chain(self.pitch_window.lines())
            .chain(self.effects.lines())
            .all(|line| !line.is_empty())
            && self.effects.places.len() >= lp_model::limits::INSERTS
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HereWords {
    pub overview: String,
    pub kit_editor: String,
    pub pitch_editor: String,
    pub chords_track: String,
    pub chord_board: String,
    pub section: String,
    pub ideas: String,
    pub synth: String,
    pub sampler: String,
    pub effects: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LoopMenuWords {
    pub genres: String,
    pub all: String,
}

impl LoopMenuWords {
    fn lines(&self) -> [&String; 2] {
        [&self.genres, &self.all]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PitchWindowWords {
    pub higher: String,
    pub lower: String,
    pub higher_about: String,
    pub lower_about: String,
    pub notes_above: String,
    pub notes_below: String,
    pub range: String,
    pub range_about: String,
    pub shown: String,
}

impl PitchWindowWords {
    fn lines(&self) -> [&String; 9] {
        [
            &self.higher,
            &self.lower,
            &self.higher_about,
            &self.lower_about,
            &self.notes_above,
            &self.notes_below,
            &self.range,
            &self.range_about,
            &self.shown,
        ]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EffectsWords {
    pub named: String,
    pub places: Vec<String>,
    pub order: String,
    pub from_track: String,
    pub from_bus: String,
    pub from_master: String,
    pub to_eq: String,
    pub reorder: String,
    pub bypassed: String,
    pub quieter: String,
    pub louder: String,
    pub silent: String,
    pub starved: String,
    pub fully_wet: String,
    pub hot: String,
    pub mark_silent: String,
    pub mark_hot: String,
    pub source: String,
    pub eq: String,
    pub fader: String,
    pub send: String,
    pub row_send: String,
    pub bus_out: String,
    pub master_in: String,
    pub limiter: String,
    pub light: String,
    pub medium: String,
    pub heavy: String,
    pub cost: String,
    pub shared: String,
    pub load: String,
    pub load_about: String,
    pub load_near: String,
    pub load_unmeasured: String,
}

impl EffectsWords {
    fn lines(&self) -> Vec<&String> {
        let lines = [
            &self.named,
            &self.order,
            &self.from_track,
            &self.from_bus,
            &self.from_master,
            &self.to_eq,
            &self.reorder,
            &self.bypassed,
            &self.quieter,
            &self.louder,
            &self.silent,
            &self.starved,
            &self.fully_wet,
            &self.hot,
            &self.mark_silent,
            &self.mark_hot,
            &self.source,
            &self.eq,
            &self.fader,
            &self.send,
            &self.row_send,
            &self.bus_out,
            &self.master_in,
            &self.limiter,
            &self.light,
            &self.medium,
            &self.heavy,
            &self.cost,
            &self.shared,
            &self.load,
            &self.load_about,
            &self.load_near,
            &self.load_unmeasured,
        ];
        lines.into_iter().chain(&self.places).collect()
    }
}

impl HereWords {
    fn lines(&self) -> [&String; 10] {
        [
            &self.overview,
            &self.kit_editor,
            &self.pitch_editor,
            &self.chords_track,
            &self.chord_board,
            &self.section,
            &self.ideas,
            &self.synth,
            &self.sampler,
            &self.effects,
        ]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrackMenuWords {
    pub remove: String,
    pub removes: String,
    pub make_unique: String,
    pub shared: String,
    pub remove_row: String,
    pub removes_row: String,
    pub last_row: String,
}

impl TrackMenuWords {
    fn lines(&self) -> [&String; 7] {
        [
            &self.remove,
            &self.removes,
            &self.make_unique,
            &self.shared,
            &self.remove_row,
            &self.removes_row,
            &self.last_row,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct SlotHelp {
    pub wet: HelpText,
    pub bypass: HelpText,
    pub sidechain: HelpText,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PresetView {
    pub preset: PresetId,
    pub name: String,
    pub module: String,
    pub purpose: Option<Purpose>,
    pub about: String,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Bass,
    Keys,
    Pad,
    Lead,
    Pluck,
    Texture,
    Kick,
    Snare,
    Clap,
    ClosedHat,
    OpenHat,
    Percussion,
}

impl Purpose {
    pub const IN_ORDER_OF_LOOKING: [Self; 12] = [
        Self::Bass,
        Self::Keys,
        Self::Pad,
        Self::Lead,
        Self::Pluck,
        Self::Texture,
        Self::Kick,
        Self::Snare,
        Self::Clap,
        Self::ClosedHat,
        Self::OpenHat,
        Self::Percussion,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PurposeView {
    pub purpose: Purpose,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct LoopGroup {
    pub genre: String,
    pub loops: Vec<LoopView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct LoopView {
    pub template: TemplateId,
    pub name: String,
    pub kind: String,
    pub why: String,
    pub meter: Meter,
    pub meter_words: Option<String>,
    pub steps: u16,
    pub lanes: Vec<Vec<LoopStep>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct LoopStep {
    pub step: u16,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct LoopWords {
    pub elsewhere: String,
    pub replaces: String,
    pub replaced: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct ScaleView {
    pub scale: ScaleId,
    pub name: String,
    pub about: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Profile {
    pub theme: Theme,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct SongList {
    pub songs: Vec<SongEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct SongEntry {
    pub song: SongId,
    pub name: String,
    pub length_seconds: f64,
    pub status: SongStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SongStatus {
    Ready,
    Damaged,
    Newer,
    NewerModule,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct ProjectMeta {
    pub song: SongId,
    pub name: String,
    pub tempo_cbpm: u32,
    pub key: Key,
    pub key_name: String,
    pub current_pattern: PatternId,
    pub patterns: Vec<PatternId>,
    pub length_seconds: f64,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct Pitches {
    pub pitches: Vec<PitchView>,
    pub classes: Vec<PitchClassView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PitchClassView {
    pub class: PitchClass,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PitchView {
    pub name: String,
    pub class: PitchClass,
    pub in_scale: bool,
    pub tonic: bool,
    pub offered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PlaySurface {
    pub track: Option<TrackId>,
    pub kind: SurfaceKind,
    pub bank: Option<PadBank>,
    pub pads: Vec<PadView>,
    pub velocity: u8,
    pub scale_lock: bool,
    pub octave: i8,
    pub can_shift_down: bool,
    pub can_shift_up: bool,
    pub midi: Vec<MidiKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    Keys,
    KitPads,
    SlicePads,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PadBank {
    pub number: u8,
    pub banks: u8,
    pub first: u8,
    pub last: u8,
    pub can_back: bool,
    pub can_forward: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct MidiKey {
    pub note: u8,
    pub row: RowId,
    pub pitch: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Chip {
    pub name: String,
    pub detail: String,
    pub why: String,
    pub current: bool,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Harmony {
    pub pattern: PatternId,
    pub chords: Vec<ChordView>,
    pub openings: Vec<ChordOpening>,
    pub notes: Vec<NoteRoleView>,
    pub palette: Palette,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Palette {
    pub track: Option<TrackId>,
    pub pads: Vec<PalettePad>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChordFunction {
    Home,
    Away,
    Tense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChordColour {
    Plain,
    Seventh,
    Ninth,
    Sus2,
    Sus4,
    ThirdInBass,
    FifthInBass,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct PaletteChord {
    pub name: String,
    pub colour: ChordColour,
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: Option<PitchClass>,
    pub numeral: String,
    pub pitches: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct PalettePad {
    pub chord: PaletteChord,
    pub function: ChordFunction,
    pub borrowed: bool,
    pub colours: Vec<PaletteChord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct ChordView {
    pub step: u16,
    pub steps: u16,
    pub start_tick: u32,
    pub end_tick: u32,
    pub name: String,
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: Option<PitchClass>,
    pub numeral: String,
    pub tones: Vec<PitchClass>,
    pub guide: Vec<GuideRow>,
    pub motion: Option<TermView>,
    pub cadence: Option<TermView>,
    pub out: Vec<OutNote>,
    pub alternatives: Vec<Chip>,
    pub shape: Vec<ShapeTone>,
    pub inversions: Vec<ChordBass>,
    pub said: String,
    pub pitches: Vec<u8>,
    pub kinds: Vec<ChordKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct ChordKind {
    pub quality: ChordQuality,
    pub name: String,
    pub word: String,
    pub about: String,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct ShapeTone {
    pub pitch: PitchClass,
    pub name: String,
    pub sounds: bool,
    pub role: Option<String>,
    pub added: bool,
    pub in_key: bool,
    pub makes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct ChordBass {
    pub bass: PitchClass,
    pub note: String,
    pub name: String,
    pub word: String,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct ChordOpening {
    pub step: u16,
    pub start_tick: u32,
    pub end_tick: u32,
    pub alternatives: Vec<Chip>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct TermView {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct OutNote {
    pub track: TrackId,
    pub step: u16,
    pub pitch: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoleKind {
    ChordTone,
    Passing,
    Neighbour,
    Leap,
    Resolution,
    Colour,
    Outside,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct NoteRoleView {
    pub track: TrackId,
    pub step: u16,
    pub pitch: u8,
    pub kind: RoleKind,
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct Song {
    pub rows: Vec<SongRowView>,
    pub selected: Option<u16>,
    pub can_add: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct SongRowView {
    pub row: u16,
    pub pattern: PatternId,
    pub name: String,
    pub bars: u16,
    pub repeats: u8,
    pub length_ticks: u32,
    pub total_bars: u16,
    pub muted: Vec<TrackId>,
    pub can_repeat_less: bool,
    pub can_repeat_more: bool,
    pub can_remove: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PadView {
    pub row: RowId,
    pub slice: Option<u8>,
    pub pitch: u8,
    pub velocity: u8,
    pub name: String,
    pub in_scale: bool,
    pub tonic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct PatternMeta {
    pub pattern: PatternId,
    pub name: String,
    pub meter: Meter,
    pub bars: u8,
    pub bar_ticks: u32,
    pub length_ticks: u32,
    pub swing: Swing,
    pub swing_max_ticks: u16,
    pub swing_percent: u8,
    pub grids: Vec<TrackGrid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct TrackGrid {
    pub clip: Option<ClipId>,
    pub shared: bool,
    pub step: StepDiv,
    pub step_ticks: u16,
    pub steps: u16,
    pub steps_per_bar: u16,
    pub bar_starts: Vec<u16>,
    pub group_starts: Vec<u16>,
    pub columns: Vec<u16>,
    pub takes_any_meter: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct ClipView {
    pub clip: ClipId,
    pub steps: Vec<StepView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct StepView {
    pub row: RowId,
    pub step: u16,
    pub notes: Vec<NoteView>,
    pub instrument: Option<InstrumentId>,
    pub probability: u8,
    pub condition: lp_model::Condition,
    pub condition_text: String,
    pub params: Vec<ParamValue>,
    pub locks: Vec<LockView>,
    pub commands: Vec<CommandView>,
    pub strikes: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS, JsonSchema)]
pub struct NoteView {
    pub pitch: u8,
    pub velocity: u8,
    pub level: f32,
    pub gate_ticks: u32,
    pub gate_steps: f32,
    pub offset_ticks: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS, JsonSchema)]
pub struct ParamValue {
    pub param: ParamId,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct InstrumentView {
    pub instrument: InstrumentId,
    pub name: String,
    pub preset: Option<PresetId>,
    pub named_after: Option<PresetId>,
    pub module: String,
    pub available: bool,
    pub source: Vec<ParamValue>,
    pub shell: Vec<ParamValue>,
    pub slots: Vec<Option<SlotView>>,
    pub sample: Option<SampleUseView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct SlotView {
    pub kind: ModKind,
    pub name: String,
    pub target: Option<TargetView>,
    pub params: Vec<ParamValue>,
    pub targets: Vec<TargetView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct TargetView {
    pub target: ModTarget,
    pub name: String,
    pub owner: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct FxView {
    pub module: String,
    pub available: bool,
    pub bypass: bool,
    pub wet: f32,
    pub sidechain: Option<TrackId>,
    pub preset: Option<PresetId>,
    pub params: Vec<ParamValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct TrackMix {
    pub track: TrackId,
    pub name: String,
    pub kind: TrackKindView,
    pub role: Option<TrackRole>,
    pub range: Option<NoteRange>,
    pub mix: Vec<ParamValue>,
    pub eq: Vec<ParamValue>,
    pub inserts: Vec<FxView>,
    pub mute: bool,
    pub solo: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TrackKindView {
    Empty,
    Melodic { instrument: InstrumentId, line: Option<Line> },
    Kit { rows: Vec<KitRowView>, kits: Vec<String> },
    Chords { instrument: InstrumentId, part: ChordPart },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct KitRowView {
    pub name: String,
    pub instrument: InstrumentId,
    pub pitch: u8,
    pub mix: Vec<ParamValue>,
    pub choke_group: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct BusView {
    pub bus: u8,
    pub inserts: Vec<FxView>,
    pub eq: Vec<ParamValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct MasterView {
    pub inserts: Vec<FxView>,
    pub eq: Vec<ParamValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Transport {
    pub playing: bool,
    pub song: bool,
    pub audition: Option<Box<Action>>,
    pub armed: bool,
    pub quantise: u8,
    pub focus: Option<TrackId>,
    pub preview: Option<Preview>,
    pub fill: Fill,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    #[default]
    Released,
    Held,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Preview {
    Song { song: SongId },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct Rejected {
    pub reason: Reason,
    pub gesture_id: Option<GestureId>,
    pub turn: Option<TurnId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reason {
    NotReady,
    NoSongOpen,
    SongOpen,
    UnknownSong,
    SongDamaged { song: SongId },
    SongTooNew { song: SongId },
    SongUnavailable { song: SongId },
    ModuleTooNew { song: Option<SongId>, module: String },
    StorageUnavailable,
    UnknownTrack,
    UnknownRow,
    UnknownStep,
    UnknownNote,
    UnknownLock,
    UnknownCommand,
    UnknownPattern,
    UnknownInstrument,
    UnknownInsert,
    UnknownSlot,
    UnknownBus,
    UnknownParam,
    UnknownModule,
    UnknownPreset,
    UnknownTemplate,
    UnknownChord,
    UnknownSongRow,
    CannotAudition,
    WrongTrackKind,
    OutOfRange,
    LimitReached { limit: Limit },
    GestureCancelled,
    GestureEntangled,
    NothingToUndo,
    NothingToRedo,
    InvalidFile,
    StorageFailed,
    InvalidDocument,
    Unreadable,
    NoSidechain,
    Exporting,
    NotExporting,
    AgentMayNot,
    ApprovalPending,
    UnknownRequest,
    UnknownPage,
    UnknownOffer,
    StepsInTheWay,
    UnknownSample,
    UnknownSlice,
    NotASampler,
    NotResampling,
    AlreadyResampling,
    UnknownKit,
    SampleRefused { problem: SampleProblem },
    SampleInUse,
    SampleNoRoom { place: RoomPlace, sample_bytes: u32, held_bytes: u32, most_bytes: u32 },
    ChordKeepsItsRoot { root: String },
    KitKeepsARow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoomPlace {
    Song,
    Bank,
    Storage,
    Engine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SampleProblem {
    NotAudio,
    TooLong,
    TooManyChannels,
    UnusualRate,
    Silent,
    FileTooLarge,
    OutOfMemory,
    DecoderFailed,
    Cancelled,
    StorageFull,
    KitUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Limit {
    Songs,
    Tracks,
    Instruments,
    Clips,
    Patterns,
    SongRows,
    Notes,
    Locks,
    Commands,
    Inserts,
    FileSize,
    Samples,
    SampleMemory,
    SampleLength,
    Slices,
}

struct Declarations<'a> {
    config: &'a ts_rs::Config,
    seen: BTreeSet<TypeId>,
    exports: Vec<String>,
}

impl TypeVisitor for Declarations<'_> {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if T::output_path().is_some() && self.seen.insert(TypeId::of::<T>()) {
            self.exports.push(format!("export {}", T::decl(self.config)));
            T::visit_dependencies(self);
        } else if T::output_path().is_none() {
            T::visit_generics(self);
        }
    }
}

#[must_use]
pub fn typescript(config: &ts_rs::Config) -> Vec<String> {
    let mut out = Declarations { config, seen: BTreeSet::new(), exports: Vec::new() };
    out.visit::<Action>();
    out.visit::<Event>();
    out.visit::<ActionContract>();
    out.visit::<BridgeTexts>();
    out.visit::<BridgeMessage>();
    out.visit::<AppMessage>();
    out.exports.sort();
    out.exports
}
