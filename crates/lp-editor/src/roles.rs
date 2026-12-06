use lp_model::{Instrument, Project, TrackId, TrackKind};
use serde::{Deserialize, Serialize};

use crate::content::Content;
use crate::protocol::Purpose;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    Kick,
    Snare,
    Clap,
    ClosedHat,
    OpenHat,
    Percussion,
}

impl Role {
    pub(crate) fn stand_in(self) -> Option<Self> {
        match self {
            Self::Snare => Some(Self::Clap),
            Self::Clap => Some(Self::Snare),
            Self::OpenHat => Some(Self::ClosedHat),
            Self::ClosedHat => Some(Self::OpenHat),
            Self::Kick | Self::Percussion => None,
        }
    }
}

impl Purpose {
    #[must_use]
    pub fn is_drum(self) -> bool {
        self.drum_role().is_some()
    }

    pub(crate) fn drum_role(self) -> Option<Role> {
        match self {
            Self::Kick => Some(Role::Kick),
            Self::Snare => Some(Role::Snare),
            Self::Clap => Some(Role::Clap),
            Self::ClosedHat => Some(Role::ClosedHat),
            Self::OpenHat => Some(Role::OpenHat),
            Self::Percussion => Some(Role::Percussion),
            Self::Bass | Self::Keys | Self::Pad | Self::Lead | Self::Pluck | Self::Texture => None,
        }
    }
}

fn role_of(content: &Content, project: &Project, instrument: &Instrument) -> Option<Role> {
    let recording = instrument.sample.as_ref().and_then(|used| project.samples.get(used.sample));
    recording
        .and_then(|recording| content.role_of_kit_sound(&recording.name))
        .or_else(|| content.preset_named(instrument).and_then(|preset| preset.role))
}

pub(crate) fn rows_playing(content: &Content, project: &Project, track: TrackId) -> Vec<Role> {
    let Some(TrackKind::Kit { rows }) = project.track(track).map(|track| &track.kind) else {
        return Vec::new();
    };
    rows.iter()
        .map(|row| {
            project
                .instrument(row.instrument)
                .and_then(|instrument| role_of(content, project, instrument))
                .unwrap_or(Role::Percussion)
        })
        .collect()
}
