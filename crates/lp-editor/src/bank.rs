use std::collections::{BTreeMap, BTreeSet};

use lp_model::{Project, SampleMeta, limits};

use crate::protocol::{BankSample, BankUse, Budget, SampleBank, SongId};
use crate::samples::blob_key;

pub(crate) const BANK_MOST_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const STORAGE_WAV_HEADER_BYTES: u64 = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Estimate {
    pub(crate) usage: u64,
    pub(crate) quota: u64,
}

fn narrow(bytes: u64) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

pub(crate) fn blob_bytes(meta: &SampleMeta) -> u64 {
    meta.pcm_bytes() + STORAGE_WAV_HEADER_BYTES
}

pub(crate) fn keys<'a>(projects: impl IntoIterator<Item = &'a Project>) -> BTreeSet<String> {
    projects
        .into_iter()
        .flat_map(|project| project.samples.iter().map(|(_, meta)| blob_key(&meta.hash)))
        .collect()
}

pub(crate) struct Songs<'a> {
    pub(crate) stored: Vec<(SongId, &'a Project)>,
    pub(crate) open: Option<(SongId, &'a Project)>,
}

impl Songs<'_> {
    fn each(&self) -> impl Iterator<Item = (SongId, &Project)> {
        let open = self.open.map(|(song, _)| song);
        self.stored.iter().copied().filter(move |(song, _)| Some(*song) != open).chain(self.open)
    }
}

pub(crate) fn held_bytes(songs: &Songs<'_>, blobs: &BTreeSet<String>) -> u64 {
    let mut sized: BTreeMap<String, u64> = BTreeMap::new();
    for (_, project) in songs.each() {
        for (_, meta) in project.samples.iter() {
            sized.insert(blob_key(&meta.hash), blob_bytes(meta));
        }
    }
    sized.iter().filter(|(key, _)| blobs.contains(*key)).map(|(_, bytes)| bytes).sum()
}

pub(crate) fn granted(estimate: Option<Estimate>) -> Option<u64> {
    let estimate =
        estimate.filter(|estimate| estimate.quota > 0 && estimate.usage <= estimate.quota)?;
    Some(estimate.quota - estimate.usage)
}

pub(crate) fn room(held: u64, estimate: Option<Estimate>) -> Option<u64> {
    granted(estimate).map(|granted| granted.min(BANK_MOST_BYTES.saturating_sub(held)))
}

pub(crate) fn bank(
    songs: &Songs<'_>,
    blobs: &BTreeSet<String>,
    estimate: Option<Estimate>,
) -> SampleBank {
    let mut samples: BTreeMap<String, BankSample> = BTreeMap::new();
    for (song, project) in songs.each() {
        let is_open = songs.open.is_some_and(|(open, _)| open == song);
        for (sample, meta) in project.samples.iter() {
            let key = blob_key(&meta.hash);
            if !blobs.contains(&key) {
                continue;
            }
            let entry = samples.entry(key).or_insert_with(|| BankSample {
                hash: meta.hash.clone(),
                name: meta.name.clone(),
                frames: meta.frames,
                channels: meta.channels,
                bytes: narrow(blob_bytes(meta)),
                songs: Vec::new(),
                open: None,
                instruments: 0,
            });
            entry.songs.push(BankUse { song, name: project.meta.name.clone() });
            if is_open {
                entry.open = Some(sample);
                let playing = project
                    .instruments
                    .iter()
                    .filter(|instrument| {
                        instrument.sample.as_ref().is_some_and(|used| used.sample == sample)
                    })
                    .count();
                entry.instruments = u8::try_from(playing).unwrap_or(u8::MAX);
            }
        }
    }
    let held = held_bytes(songs, blobs);
    let open = songs.open.map(|(_, project)| project);
    let budget = Budget {
        bank_bytes: narrow(held),
        bank_room: room(held, estimate).map(narrow),
        song_bytes: narrow(open.map_or(0, |project| project.samples.pcm_bytes())),
        song_most_bytes: narrow(limits::SAMPLE_POOL_BYTES),
        song_samples: open
            .map_or(0, |project| u16::try_from(project.samples.count()).unwrap_or(u16::MAX)),
        song_most_samples: u16::try_from(limits::SAMPLES).unwrap_or(u16::MAX),
        sample_most_frames: limits::SAMPLE_FRAMES,
    };
    SampleBank { samples: samples.into_values().collect(), budget }
}
