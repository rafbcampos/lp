use std::collections::BTreeMap;
use std::sync::Arc;

use lp_engine::module;
use lp_model::{LoadError, Project, from_json, validate};

use crate::host::ReadOutcome;
use crate::migrate;
use crate::protocol::{Reason, SongEntry, SongId, SongStatus};
use crate::view::length_seconds;

pub(crate) const PROFILE_KEY: &str = "profile.json";

const PREFIX: &str = "song-";
const SUFFIX: &str = ".json";

pub(crate) fn key(song: SongId) -> String {
    format!("{PREFIX}{}{SUFFIX}", song.0)
}

pub(crate) fn song_of(key: &str) -> Option<SongId> {
    let song = SongId(key.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?.parse().ok()?);
    (self::key(song) == key).then_some(song)
}

#[derive(Debug, Clone)]
pub(crate) enum Stored {
    Ready(Arc<Project>),
    Damaged,
    Newer,
    NewerModule(String),
    Unavailable,
}

impl Stored {
    pub(crate) fn read(outcome: ReadOutcome) -> Option<Self> {
        match outcome {
            ReadOutcome::Stored(bytes) => Some(Self::parse(&bytes)),
            ReadOutcome::Missing => None,
            ReadOutcome::Failed => Some(Self::Unavailable),
        }
    }

    fn parse(bytes: &[u8]) -> Self {
        match load(bytes) {
            Ok(project) => Self::Ready(Arc::new(project)),
            Err(Unloadable::Newer) => Self::Newer,
            Err(Unloadable::NewerModule(module)) => Self::NewerModule(module),
            Err(Unloadable::Damaged) => Self::Damaged,
        }
    }

    pub(crate) fn unreadable(&self, song: SongId) -> Option<Reason> {
        match self {
            Self::Ready(_) => None,
            Self::Damaged => Some(Reason::SongDamaged { song }),
            Self::Newer => Some(Reason::SongTooNew { song }),
            Self::NewerModule(module) => {
                Some(Reason::ModuleTooNew { song: Some(song), module: module.clone() })
            }
            Self::Unavailable => Some(Reason::SongUnavailable { song }),
        }
    }

    fn status(&self) -> SongStatus {
        match self {
            Self::Ready(_) => SongStatus::Ready,
            Self::Damaged => SongStatus::Damaged,
            Self::Newer => SongStatus::Newer,
            Self::NewerModule(_) => SongStatus::NewerModule,
            Self::Unavailable => SongStatus::Unavailable,
        }
    }

    fn entry(&self, song: SongId) -> SongEntry {
        let (name, length_seconds) = match self {
            Self::Ready(project) => (project.meta.name.clone(), length_seconds(project)),
            Self::Damaged | Self::Newer | Self::NewerModule(_) | Self::Unavailable => {
                (String::new(), 0.0)
            }
        };
        SongEntry { song, name, length_seconds, status: self.status() }
    }
}

#[derive(Debug)]
pub(crate) enum Unloadable {
    Damaged,
    Newer,
    NewerModule(String),
}

pub(crate) fn load(bytes: &[u8]) -> Result<Project, Unloadable> {
    let mut project = from_json(bytes).map_err(|error| match error {
        LoadError::NewerSchema { .. } => Unloadable::Newer,
        LoadError::Malformed(_) | LoadError::Invalid(_) => Unloadable::Damaged,
    })?;
    migrate::modules(&mut project, module).map_err(Unloadable::NewerModule)?;
    crate::modulation::repair(&mut project);
    validate(&project).map_err(|_| Unloadable::Damaged)?;
    Ok(project)
}

#[derive(Debug, Default)]
pub(crate) struct Songs {
    stored: BTreeMap<SongId, Stored>,
    leaving: BTreeMap<SongId, Stored>,
    highest: u32,
}

impl Songs {
    pub(crate) fn reserve(&mut self, song: SongId) {
        self.highest = self.highest.max(song.0);
    }

    pub(crate) fn next(&mut self) -> Option<SongId> {
        self.highest = self.highest.checked_add(1)?;
        Some(SongId(self.highest))
    }

    pub(crate) fn put(&mut self, song: SongId, stored: Stored) {
        self.reserve(song);
        self.stored.insert(song, stored);
    }

    pub(crate) fn holds(&self, song: SongId) -> bool {
        self.stored.contains_key(&song)
    }

    pub(crate) fn remove(&mut self, song: SongId) -> bool {
        let Some(stored) = self.stored.remove(&song) else { return false };
        self.leaving.insert(song, stored);
        true
    }

    pub(crate) fn finish_removal(&mut self, song: SongId, gone: bool) {
        if let Some(stored) = self.leaving.remove(&song)
            && !gone
        {
            self.stored.insert(song, stored);
        }
    }

    pub(crate) fn project(&self, song: SongId) -> Result<&Arc<Project>, Reason> {
        match self.stored.get(&song) {
            Some(Stored::Ready(project)) => Ok(project),
            Some(stored) => Err(stored.unreadable(song).unwrap_or(Reason::UnknownSong)),
            None => Err(Reason::UnknownSong),
        }
    }

    pub(crate) fn ready(&self) -> impl Iterator<Item = (SongId, &Arc<Project>)> {
        self.stored.iter().chain(&self.leaving).filter_map(|(song, stored)| match stored {
            Stored::Ready(project) => Some((*song, project)),
            _ => None,
        })
    }

    pub(crate) fn every_song_read(&self) -> bool {
        self.stored
            .values()
            .chain(self.leaving.values())
            .all(|stored| matches!(stored, Stored::Ready(_)))
    }

    pub(crate) fn entries(&self) -> Vec<SongEntry> {
        self.stored.iter().rev().map(|(song, stored)| stored.entry(*song)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_the_editor_would_write_name_a_song() {
        assert_eq!(song_of("song-12.json"), Some(SongId(12)));
        for key in ["song-12.json.tmp", "song-012.json", "song-+1.json", "song-.json", "a.json"] {
            assert_eq!(song_of(key), None, "{key}");
        }
    }
}
