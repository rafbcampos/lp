use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

use crate::protocol::ActionKind;

include!(concat!(env!("OUT_DIR"), "/actions.rs"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    Anyone,
    HostOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    NothingStored,
    Song,
    Library,
    LeavesApp,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reversal {
    Undo,
    Action,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    Refuse,
    Apply,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct Contract {
    pub reach: Reach,
    pub effect: Effect,
    pub reversal: Reversal,
}

impl Contract {
    const fn new(reach: Reach, effect: Effect, reversal: Reversal) -> Self {
        Self { reach, effect, reversal }
    }

    #[must_use]
    pub fn for_agent(self) -> Policy {
        if self.reach == Reach::HostOnly {
            Policy::Refuse
        } else if self.reversal == Reversal::None || self.effect == Effect::LeavesApp {
            Policy::Ask
        } else {
            Policy::Apply
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub struct ActionContract {
    pub kind: ActionKind,
    pub contract: Contract,
    pub agent: Policy,
    pub description: String,
}

#[must_use]
pub fn action_contracts() -> Vec<ActionContract> {
    ActionKind::ALL
        .iter()
        .map(|kind| ActionContract {
            kind: *kind,
            contract: kind.contract(),
            agent: kind.contract().for_agent(),
            description: kind.description().to_owned(),
        })
        .collect()
}

impl ActionKind {
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "the contract table is one exhaustive match, so a new Action does not compile until its contract is decided"
    )]
    pub const fn contract(self) -> Contract {
        use Effect::{LeavesApp, Library, NothingStored, Settings, Song};
        use Reach::{Anyone, HostOnly};
        use Reversal::{Action, None, Undo};
        match self {
            Self::Start
            | Self::EngineReady
            | Self::Tick
            | Self::ByAgent
            | Self::Decline
            | Self::AgentGone => Contract::new(HostOnly, NothingStored, None),
            Self::Save | Self::Approve => Contract::new(HostOnly, Library, None),
            Self::ImportSong => Contract::new(HostOnly, Library, Action),
            Self::SetOutputLatency => Contract::new(HostOnly, Settings, Action),
            Self::TapTempo | Self::MidiController | Self::ImportSample => {
                Contract::new(HostOnly, Song, Undo)
            }
            Self::CancelGesture => Contract::new(HostOnly, Song, None),
            Self::NewSong | Self::OpenSong | Self::CloseSong | Self::RenameSong => {
                Contract::new(Anyone, Library, Action)
            }
            Self::DeleteSong | Self::ForgetSample => Contract::new(Anyone, Library, None),
            Self::ExportSong | Self::ExportAudio => Contract::new(Anyone, LeavesApp, None),
            Self::PreviewSong
            | Self::StopPreview
            | Self::CancelExport
            | Self::Play
            | Self::Stop
            | Self::PlaySong
            | Self::SetFill
            | Self::SelectPattern
            | Self::SelectSongRow
            | Self::FocusTrack
            | Self::FocusInsert
            | Self::Audition
            | Self::StopAudition
            | Self::MoreOffers
            | Self::StartResampling
            | Self::Show => Contract::new(Anyone, NothingStored, Action),
            Self::SetScaleLock
            | Self::ShiftOctave
            | Self::ShiftPadBank
            | Self::SetRecordArm
            | Self::SetQuantise
            | Self::SetTheme => Contract::new(Anyone, Settings, Action),
            Self::Undo | Self::Redo => Contract::new(Anyone, Song, Action),
            Self::SetTempo
            | Self::SetKey
            | Self::SetParam
            | Self::PutStep
            | Self::ClearStep
            | Self::PutNote
            | Self::RemoveNote
            | Self::SetStepVelocity
            | Self::ResizeNote
            | Self::WriteLock
            | Self::ClearLock
            | Self::SetEngine
            | Self::ApplyPreset
            | Self::AddTrack
            | Self::RemoveTrack
            | Self::SetTrackMute
            | Self::SetTrackSolo
            | Self::NewPattern
            | Self::DuplicatePattern
            | Self::MakeUnique
            | Self::SetSwing
            | Self::ApplyPatternTemplate
            | Self::PutChord
            | Self::RemoveChord
            | Self::MoveChord
            | Self::SetChordPart
            | Self::WriteChordNotes
            | Self::AddSongRow
            | Self::DuplicateSongRow
            | Self::RemoveSongRow
            | Self::ShiftSongRepeats
            | Self::ToggleSongMute
            | Self::AddInsert
            | Self::RemoveInsert
            | Self::MoveInsert
            | Self::SetInsertBypass
            | Self::SetInsertWet
            | Self::SetInsertSidechain
            | Self::ApplyInsertPreset
            | Self::SetModSlot
            | Self::SetModTarget
            | Self::SetStepParam
            | Self::SetStepCondition
            | Self::SetStepInstrument
            | Self::SetStepCommand
            | Self::ClearStepCommand
            | Self::WriteLocks
            | Self::ShapeLock
            | Self::ClearLocks
            | Self::TakeOffer
            | Self::UseSample
            | Self::SetSampleMode
            | Self::SliceSample
            | Self::MoveSlice
            | Self::AddSlice
            | Self::RemoveSlice
            | Self::ReverseSlice
            | Self::SliceToPattern
            | Self::RemoveSample
            | Self::StopResampling
            | Self::AddKit
            | Self::ToggleChordTone
            | Self::SetChordBass
            | Self::UseKit
            | Self::SetChordQuality
            | Self::RemoveKitRow => Contract::new(Anyone, Song, Undo),
        }
    }
}
