use serde::{Deserialize, Serialize};

use crate::host::ReadOutcome;
use crate::protocol::{Profile, Theme};

const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    #[serde(default = "first_version")]
    schema_version: u32,
    theme: Theme,
}

#[derive(Deserialize)]
struct Version {
    #[serde(default = "first_version")]
    schema_version: u32,
}

fn first_version() -> u32 {
    1
}

#[derive(Debug)]
pub(crate) enum ProfileState {
    Unread,
    Stored(Profile),
    Untouchable(Profile),
}

impl ProfileState {
    pub(crate) fn read(outcome: ReadOutcome) -> Self {
        match outcome {
            ReadOutcome::Failed => Self::Untouchable(Profile::default()),
            ReadOutcome::Missing => Self::Stored(Profile::default()),
            ReadOutcome::Stored(bytes) => Self::parse(&bytes),
        }
    }

    fn parse(bytes: &[u8]) -> Self {
        let version = serde_json::from_slice::<Version>(bytes);
        if version.is_ok_and(|version| version.schema_version > SCHEMA_VERSION) {
            return Self::Untouchable(Profile::default());
        }
        let file = serde_json::from_slice::<File>(bytes);
        Self::Stored(file.map_or_else(|_| Profile::default(), |file| Profile { theme: file.theme }))
    }

    pub(crate) fn shown(&self) -> Option<&Profile> {
        match self {
            Self::Unread => None,
            Self::Stored(profile) | Self::Untouchable(profile) => Some(profile),
        }
    }
}

pub(crate) fn to_json(profile: &Profile) -> Option<Vec<u8>> {
    let file = File { schema_version: SCHEMA_VERSION, theme: profile.theme };
    serde_json::to_vec(&file).ok()
}
