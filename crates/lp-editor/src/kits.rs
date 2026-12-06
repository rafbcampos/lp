use std::collections::BTreeMap;
use std::sync::Arc;

use lp_model::{
    ClipId, Instrument, InstrumentId, KitRow, Project, RowId, SampleId, SampleMeta, SampleMode,
    SampleUse, TrackId, TrackKind, limits,
};
use serde::Deserialize;

use crate::content::Content;
use crate::edit::{self, Edit};
use crate::protocol::{KitSound, KitView, Purpose, Reason};
use crate::roles::{Role, rows_playing};
use crate::samples;
use crate::slots::{free_instrument, instrument_is_played, put_instrument};

const CC0: &str = "CC0-1.0";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KitRowText {
    pub(crate) name: String,
    pub(crate) purpose: Purpose,
    pub(crate) file: String,
    pub(crate) hash: String,
    pub(crate) level_db: f32,
    pub(crate) pan: f32,
    pub(crate) choke_group: Option<u8>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct KitText {
    name: String,
    about: String,
    #[serde(rename = "row")]
    rows: Vec<KitRowText>,
}

#[derive(Debug, Clone)]
pub(crate) struct SampledKit {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) about: String,
    pub(crate) rows: Vec<KitRowText>,
}

#[derive(Debug, Deserialize)]
struct LicenceFile {
    file: Vec<LicensedFile>,
}

#[derive(Debug, Deserialize)]
struct LicensedFile {
    path: String,
    licence: String,
    source_url: String,
    source_file: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KitWords {
    pub(crate) kit: String,
    pub(crate) name: String,
    pub(crate) about: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct KitsFile {
    pub(crate) synthesised: KitWords,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sound {
    pub(crate) name: String,
    pub(crate) role: Role,
    pub(crate) instrument: Instrument,
    pub(crate) recording: Option<SampleMeta>,
    pub(crate) level: f32,
    pub(crate) pan: f32,
    pub(crate) sends: [f32; limits::BUSES],
    pub(crate) choke_group: Option<u8>,
}

impl Sound {
    fn played_in(&self, project: &mut Project) -> Result<Instrument, Reason> {
        let mut instrument = self.instrument.clone();
        if let Some(recording) = &self.recording {
            let sample = samples::add(project, recording.clone())?;
            instrument.sample = Some(SampleUse {
                sample,
                mode: SampleMode::Sliced,
                slices: Vec::new(),
                cut: None,
                reversed: Vec::new(),
            });
        }
        Ok(instrument)
    }

    fn row(&self, instrument: InstrumentId) -> KitRow {
        KitRow {
            name: self.name.clone(),
            instrument,
            level: self.level,
            pan: self.pan,
            sends: self.sends,
            choke_group: self.choke_group,
        }
    }
}

fn rows_of(project: &Project, track: TrackId) -> Result<&[KitRow], Reason> {
    edit::require_kit(project, track, true)?;
    match project.track(track).map(|track| &track.kind) {
        Some(TrackKind::Kit { rows }) => Ok(rows),
        _ => Err(Reason::WrongTrackKind),
    }
}

fn rows_mut(project: &mut Project, track: TrackId) -> Result<&mut Vec<KitRow>, Reason> {
    match project.tracks.get_mut(track.index()).map(|track| &mut track.kind) {
        Some(TrackKind::Kit { rows }) => Ok(rows),
        _ => Err(Reason::WrongTrackKind),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Played<'a> {
    Module(&'a str),
    Recording(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Voice<'a> {
    pub(crate) name: &'a str,
    pub(crate) role: Role,
    pub(crate) played: Played<'a>,
}

fn plays(project: &Project, row: &KitRow, played: Played) -> bool {
    let Some(instrument) = project.instrument(row.instrument) else { return false };
    let recording = instrument.sample.as_ref().and_then(|used| project.samples.get(used.sample));
    match played {
        Played::Module(module) => instrument.sample.is_none() && instrument.source.module == module,
        Played::Recording(hash) => recording.is_some_and(|recording| recording.hash == hash),
    }
}

pub(crate) fn is_in_use(
    content: &Content,
    project: &Project,
    track: TrackId,
    voices: &[Voice],
) -> bool {
    let Some(TrackKind::Kit { rows }) = project.track(track).map(|track| &track.kind) else {
        return false;
    };
    let playing = rows_playing(content, project, track);
    let offered: Vec<(Role, &str)> = voices.iter().map(|voice| (voice.role, voice.name)).collect();
    let taken = sounds_for_rows(rows, &playing, &offered);
    let given =
        || rows.iter().zip(&taken).filter_map(|(row, voice)| Some((row, voices.get((*voice)?)?)));
    let no_sound_is_left_out = given().count() == voices.len() || rows.len() >= limits::KIT_ROWS;
    given().next().is_some()
        && no_sound_is_left_out
        && given().all(|(row, voice)| plays(project, row, voice.played))
}

fn sounds_for_rows(
    rows: &[KitRow],
    playing: &[Role],
    sounds: &[(Role, &str)],
) -> Vec<Option<usize>> {
    let mut taken: Vec<Option<usize>> = vec![None; rows.len()];
    for named_alike in [true, false] {
        for (index, (row, role)) in rows.iter().zip(playing).enumerate() {
            if taken.get(index).is_some_and(Option::is_some) {
                continue;
            }
            let fits = |(sound_role, name): &(Role, &str)| {
                sound_role == role && (!named_alike || name.eq_ignore_ascii_case(&row.name))
            };
            let found = sounds
                .iter()
                .enumerate()
                .position(|(sound, known)| fits(known) && !taken.contains(&Some(sound)));
            if let (Some(place), Some(found)) = (taken.get_mut(index), found) {
                *place = Some(found);
            }
        }
    }
    taken
}

fn let_recordings_go(project: &mut Project, rows: &[&KitRow]) {
    let mut let_go: Vec<SampleId> = Vec::new();
    for row in rows {
        let instrument = project.instruments.get_mut(row.instrument.index());
        let playing = instrument.filter(|instrument| instrument.sample.is_some());
        let used = playing.and_then(|instrument| Arc::make_mut(instrument).sample.take());
        let_go.extend(used.map(|used| used.sample));
    }
    for sample in let_go {
        let still_played = project
            .instruments
            .iter()
            .any(|instrument| instrument.sample.as_ref().is_some_and(|used| used.sample == sample));
        if !still_played {
            project.samples.remove(sample);
        }
    }
}

fn widen_clips(project: &mut Project, track: TrackId, lanes: usize) {
    let clips: Vec<ClipId> = project
        .patterns
        .iter()
        .filter_map(|pattern| pattern.clips.get(track.index()).copied().flatten())
        .collect();
    for clip in clips {
        let narrow = project.clips.get_mut(clip.index()).filter(|clip| clip.lanes.len() < lanes);
        if let Some(clip) = narrow {
            Arc::make_mut(clip).lanes.resize(lanes, BTreeMap::new());
        }
    }
}

pub(crate) fn swap(
    content: &Content,
    project: &mut Project,
    track: TrackId,
    sounds: &[Sound],
) -> Edit {
    let rows = rows_of(project, track)?.to_vec();
    let playing = rows_playing(content, project, track);
    let offered: Vec<(Role, &str)> =
        sounds.iter().map(|sound| (sound.role, sound.name.as_str())).collect();
    let taken = sounds_for_rows(&rows, &playing, &offered);
    let given = || rows.iter().zip(&taken).filter(|(_, sound)| sound.is_some());
    let replaced: Vec<&KitRow> = given().map(|(row, _)| row).collect();
    let_recordings_go(project, &replaced);
    for (index, (row, sound)) in rows.iter().zip(&taken).enumerate() {
        let Some(sound) = sound.and_then(|sound| sounds.get(sound)) else { continue };
        let instrument = sound.played_in(project)?;
        edit::apply_instrument(project, row.instrument, instrument)?;
        if let Some(row) = rows_mut(project, track)?.get_mut(index) {
            row.name.clone_from(&sound.name);
        }
    }
    let left_over = sounds.iter().enumerate().filter(|(index, _)| !taken.contains(&Some(*index)));
    for (_, sound) in left_over {
        if rows_of(project, track)?.len() >= limits::KIT_ROWS {
            break;
        }
        let Some(id) = free_instrument(project) else { break };
        let instrument = sound.played_in(project)?;
        put_instrument(project, id, instrument);
        rows_mut(project, track)?.push(sound.row(id));
    }
    let lanes = rows_of(project, track)?.len();
    widen_clips(project, track, lanes);
    Ok(())
}

fn clips_of(project: &Project, track: TrackId) -> Vec<ClipId> {
    let mut clips: Vec<ClipId> = project
        .patterns
        .iter()
        .filter_map(|pattern| pattern.clips.get(track.index()).copied().flatten())
        .collect();
    clips.sort_unstable();
    clips.dedup();
    clips
}

pub(crate) fn remove_row(project: &mut Project, track: TrackId, row: RowId) -> Edit {
    let rows = rows_of(project, track)?;
    let removed = rows.get(row.index()).ok_or(Reason::UnknownRow)?.clone();
    if rows.len() < 2 {
        return Err(Reason::KitKeepsARow);
    }
    rows_mut(project, track)?.remove(row.index());
    for clip in clips_of(project, track) {
        let holds_the_lane =
            project.clips.get_mut(clip.index()).filter(|clip| clip.lanes.len() > row.index());
        if let Some(clip) = holds_the_lane {
            Arc::make_mut(clip).lanes.remove(row.index());
        }
    }
    if !instrument_is_played(project, removed.instrument) {
        let_recordings_go(project, &[&removed]);
    }
    Ok(())
}

pub(crate) fn recordings_used<'a>(
    project: &'a Project,
    sounds: &'a [Sound],
) -> impl Iterator<Item = &'a SampleMeta> + 'a {
    sounds
        .iter()
        .filter_map(|sound| sound.recording.as_ref())
        .filter(|recording| project.samples.find(&recording.hash).is_some())
}

impl SampledKit {
    pub(crate) fn path(&self, row: &KitRowText) -> String {
        format!("{}/{}", self.id, row.file)
    }

    pub(crate) fn files(&self) -> Vec<String> {
        self.rows.iter().map(|row| self.path(row)).collect()
    }

    pub(crate) fn voices(&self) -> Vec<Voice<'_>> {
        self.rows
            .iter()
            .map(|row| Voice {
                name: &row.name,
                role: row.purpose.drum_role().unwrap_or(Role::Percussion),
                played: Played::Recording(&row.hash),
            })
            .collect()
    }

    pub(crate) fn view(&self) -> KitView {
        KitView {
            kit: self.id.clone(),
            name: self.name.clone(),
            about: self.about.clone(),
            rows: self
                .rows
                .iter()
                .map(|row| KitSound { name: row.name.clone(), purpose: row.purpose })
                .collect(),
        }
    }
}

pub(crate) fn parse(id: &str, text: &str, licences: &str) -> Result<SampledKit, String> {
    let kit: KitText = toml::from_str(text).map_err(|error| error.to_string())?;
    let licences: LicenceFile = toml::from_str(licences).map_err(|error| error.to_string())?;
    if kit.rows.is_empty() || kit.rows.len() > lp_model::limits::KIT_ROWS {
        return Err(format!("{id} has {} rows", kit.rows.len()));
    }
    let kit = SampledKit { id: id.to_owned(), name: kit.name, about: kit.about, rows: kit.rows };
    for path in kit.files() {
        let listed = licences.file.iter().find(|file| file.path == path);
        let free = listed.is_some_and(|file| {
            file.licence == CC0 && !file.source_url.is_empty() && !file.source_file.is_empty()
        });
        if !free {
            return Err(format!("{path} is not listed as CC0 with its source"));
        }
    }
    if kit.rows.iter().any(|row| {
        row.choke_group.is_some_and(|group| usize::from(group) >= lp_model::limits::CHOKE_GROUPS)
    }) {
        return Err(format!("{id} names a choke group past the last"));
    }
    Ok(kit)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LICENCES: &str = r#"
[[file]]
path = "k/kick.wav"
licence = "CC0-1.0"
source = "s"
source_url = "https://example.org"
source_file = "kick.flac"
"#;

    #[test]
    fn a_kit_names_only_files_listed_as_cc0_with_their_source() {
        let kit = "name = \"K\"\nabout = \"A kit.\"\n[[row]]\nname = \"Kick\"\npurpose = \"kick\"\nfile = \"kick.wav\"\nhash = \"00\"\nlevel_db = 0.0\npan = 0.0\n";
        let parsed = parse("k", kit, LICENCES).expect("a kit");
        assert_eq!(parsed.files(), ["k/kick.wav"]);
        let unlisted = kit.replace("kick.wav", "snare.wav");
        assert!(parse("k", &unlisted, LICENCES).is_err());
        let not_free = LICENCES.replace("CC0-1.0", "CC-BY-4.0");
        assert!(parse("k", kit, &not_free).is_err());
    }

    #[test]
    fn every_file_shipped_in_the_kits_folder_is_listed_with_its_licence_and_nothing_else_is() {
        let kits = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits");
        let mut shipped = Vec::new();
        for kit in std::fs::read_dir(&kits).expect("the kits folder") {
            let kit = kit.expect("an entry").path();
            let Ok(files) = std::fs::read_dir(&kit) else { continue };
            for file in files {
                let file = file.expect("an entry").path();
                if file.extension().is_some_and(|extension| extension == "wav") {
                    let relative =
                        file.strip_prefix(&kits).expect("inside").to_string_lossy().into_owned();
                    shipped.push(relative);
                }
            }
        }
        shipped.sort();
        let licences: LicenceFile =
            toml::from_str(&std::fs::read_to_string(kits.join("LICENSES.toml")).expect("licences"))
                .expect("a licence file");
        let mut listed: Vec<String> = licences.file.into_iter().map(|file| file.path).collect();
        listed.sort();
        assert_eq!(shipped, listed);
    }

    #[test]
    fn every_kit_names_each_recording_by_the_hash_its_file_is_stored_under() {
        let kits = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits");
        let content = Content::load();
        let mut named = Vec::new();
        let mut heard = Vec::new();
        for kit in ["acoustic", "percussion"] {
            let kit = content.kit(kit).expect("a factory kit");
            for row in &kit.rows {
                let bytes = std::fs::read(kits.join(kit.path(row))).expect("a kit file");
                let audio = lp_analysis::import(&bytes).expect("audio");
                named.push((kit.path(row), row.hash.clone()));
                heard.push((kit.path(row), lp_analysis::hash(&audio)));
            }
        }
        assert_eq!(named, heard);
    }
}
