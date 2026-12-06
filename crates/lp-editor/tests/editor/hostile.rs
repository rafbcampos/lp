use std::io::{Cursor, Write};

use lp_editor::host::HostResponse;
use lp_editor::protocol::{Action, Event, Reason, SongId};
use lp_engine::module;
use lp_model::{Project, validate};
use proptest::prelude::*;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::samples::{float_wav, hits, pick, sampled_house};
use crate::support::{Rig, rejection};

fn sampled_archive() -> &'static [u8] {
    static ARCHIVE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    ARCHIVE.get_or_init(|| {
        let mut rig = sampled_house();
        pick(&mut rig, "hits.wav", float_wav(48_000, 2, &hits(24_000, &[0, 9_000], 3)));
        rig.act(Action::ExportSong { song: IMPORTED });
        rig.disk.saved.last().map(|(_, bytes)| bytes.clone()).expect("an archive")
    })
}

fn sampled_project_json() -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(sampled_archive())).expect("an archive");
    let mut json = Vec::new();
    std::io::Read::read_to_end(&mut zip.by_name("project.json").expect("a project"), &mut json)
        .expect("read");
    json
}

fn repacked(project_json: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(sampled_archive())).expect("an archive");
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..zip.len() {
        let mut file = zip.by_index(index).expect("a file");
        let name = file.name().expect("a name").to_string();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut bytes).expect("read");
        out.start_file(name.as_str(), stored).expect("starts");
        out.write_all(if name == "project.json" { project_json } else { &bytes }).expect("writes");
    }
    out.finish().expect("finishes").into_inner()
}

fn with_samples(sample: impl Fn(&str, Vec<u8>) -> Option<(String, Vec<u8>)>) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(sampled_archive())).expect("an archive");
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..zip.len() {
        let mut file = zip.by_index(index).expect("a file");
        let name = file.name().expect("a name").to_string();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut bytes).expect("read");
        let kept = if name == "project.json" { Some((name, bytes)) } else { sample(&name, bytes) };
        if let Some((name, bytes)) = kept {
            out.start_file(name.as_str(), stored).expect("starts");
            out.write_all(&bytes).expect("writes");
        }
    }
    out.finish().expect("finishes").into_inner()
}

#[test]
fn an_archive_whose_samples_are_missing_misnamed_oversized_or_not_audio_is_refused_whole() {
    let other_hash = format!("samples/{}.wav", "ab".repeat(32));
    let cases: [(&str, Vec<u8>); 4] = [
        ("missing", with_samples(|_, _| None)),
        ("named by another hash", with_samples(|_, bytes| Some((other_hash.clone(), bytes)))),
        (
            "larger than any sample",
            with_samples(|name, mut bytes| {
                bytes.resize(60 * 48_000 * 2 * 4 + 4_096, 0);
                Some((name.to_owned(), bytes))
            }),
        ),
        ("not audio", with_samples(|name, _| Some((name.to_owned(), b"RIFF not audio".repeat(9))))),
    ];
    for (name, archive) in cases {
        let mut rig = ready();
        assert_eq!(rejection(&import(&mut rig, archive)), Some(Reason::InvalidFile), "{name}");
        assert!(rig.disk.files.keys().all(|key| !key.starts_with("blobs/")), "{name}");
        assert!(rig.disk.files.keys().all(|key| !key.starts_with("song-")), "{name}");
    }
}

const WRITTEN_BY_THE_SONG_FLOW: &[u8] = include_bytes!("../fixtures/house-loop.json");
const IMPORTED: SongId = SongId(1);

fn packed(project_json: &[u8]) -> Vec<u8> {
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("project.json", stored).expect("starts");
    zip.write_all(project_json).expect("writes");
    zip.finish().expect("finishes").into_inner()
}

fn ready() -> Rig {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig
}

fn import(rig: &mut Rig, bytes: Vec<u8>) -> Vec<Event> {
    let output = rig.editor.host_response(HostResponse::FilePicked { bytes });
    rig.disk.serve(&mut rig.editor, output)
}

fn every_place(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(members) => {
            for (key, member) in members {
                every_place(member, &format!("{at}/{key}"), out);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                every_place(item, &format!("{at}/{index}"), out);
            }
        }
        _ => {}
    }
    out.push(at.to_owned());
}

fn hostile_values() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        Just(json!(true)),
        Just(json!(-1)),
        Just(json!(0)),
        Just(json!(0.5)),
        Just(json!(16)),
        Just(json!(255)),
        Just(json!(65_536)),
        Just(json!(u64::MAX)),
        Just(json!(-1.0e30)),
        Just(json!(1.0e30)),
        Just(json!("")),
        Just(json!("lp.nothing")),
        Just(json!([])),
        Just(json!([0, 0, 0])),
        Just(json!({})),
        Just(json!({ "type": "kit", "rows": [] })),
    ]
}

fn opens_sound(rig: &mut Rig) -> Result<(), TestCaseError> {
    prop_assert_eq!(rig.rejection(Action::OpenSong { song: IMPORTED }), None);
    let project: &Project = rig.editor.project().expect("the song is open");
    prop_assert_eq!(validate(project), Ok(()));
    for action in [Action::Play, Action::Undo, Action::Stop, Action::CloseSong] {
        rig.act(action);
    }
    Ok(())
}

#[test]
fn a_song_written_before_the_redirect_imports_opens_and_plays_at_todays_versions() {
    let mut rig = ready();
    assert_eq!(rejection(&import(&mut rig, packed(WRITTEN_BY_THE_SONG_FLOW))), None);
    assert_eq!(rig.rejection(Action::OpenSong { song: IMPORTED }), None);
    let project = rig.editor.project().expect("the song is open");
    assert_eq!(validate(project), Ok(()));
    let tracks = project.tracks.iter().flat_map(|track| &track.inserts);
    let buses = project.buses.iter().flat_map(|bus| &bus.inserts);
    let effects = tracks.chain(buses).chain(&project.master.inserts).map(|fx| &fx.module);
    let sources = project.instruments.iter().map(|instrument| &instrument.source);
    for used in sources.chain(effects) {
        let current = module(&used.module).map(|descriptor| descriptor.version);
        assert_eq!(Some(used.version), current, "{}", used.module);
    }
    assert_eq!(rig.rejection(Action::Play), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn a_tampered_song_file_is_refused_or_opens_sound(
        changes in prop::collection::vec((any::<prop::sample::Index>(), hostile_values()), 1..4)
    ) {
        let mut file: Value = serde_json::from_slice(WRITTEN_BY_THE_SONG_FLOW).expect("json");
        for (index, value) in changes {
            let mut places = Vec::new();
            every_place(&file, "", &mut places);
            let place = index.get(&places).clone();
            match file.pointer_mut(&place) {
                Some(slot) => *slot = value,
                None => file = value,
            }
        }
        let mut rig = ready();
        let bytes = serde_json::to_vec(&file).expect("json");
        match rejection(&import(&mut rig, packed(&bytes))) {
            None => opens_sound(&mut rig)?,
            Some(Reason::InvalidFile | Reason::ModuleTooNew { .. }) => {}
            Some(other) => prop_assert!(false, "refused as {other:?}"),
        }
    }

    #[test]
    fn a_tampered_song_with_samples_is_refused_or_opens_sound(
        changes in prop::collection::vec((any::<prop::sample::Index>(), hostile_values()), 1..4)
    ) {
        let mut file: Value = serde_json::from_slice(&sampled_project_json()).expect("json");
        let samples_and_their_use = |place: &String| place.contains("sample");
        for (index, value) in changes {
            let mut places = Vec::new();
            every_place(&file, "", &mut places);
            places.retain(samples_and_their_use);
            let place = index.get(&places).clone();
            if let Some(slot) = file.pointer_mut(&place) {
                *slot = value;
            }
        }
        let mut rig = ready();
        let bytes = serde_json::to_vec(&file).expect("json");
        match rejection(&import(&mut rig, repacked(&bytes))) {
            None => opens_sound(&mut rig)?,
            Some(Reason::InvalidFile | Reason::ModuleTooNew { .. }) => {}
            Some(other) => prop_assert!(false, "refused as {other:?}"),
        }
    }

    #[test]
    fn a_cut_or_scrambled_archive_with_samples_is_refused_or_opens_sound(
        cut in any::<prop::sample::Index>(),
        flips in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..8),
    ) {
        let mut bytes = sampled_archive().to_vec();
        for (place, value) in flips {
            *place.get_mut(&mut bytes) = value;
        }
        bytes.truncate(bytes.len() - cut.index(bytes.len() / 4 + 1));
        let mut rig = ready();
        match rejection(&import(&mut rig, bytes)) {
            None => opens_sound(&mut rig)?,
            Some(Reason::InvalidFile | Reason::ModuleTooNew { .. }) => {}
            Some(other) => prop_assert!(false, "refused as {other:?}"),
        }
    }

    #[test]
    fn a_stored_sample_changed_in_any_byte_is_never_taken_for_the_one_saved(
        flips in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..6),
        cut in any::<prop::sample::Index>(),
    ) {
        let analysed = lp_editor::samples::analyse("hits.wav", &float_wav(48_000, 1, &hits(4_800, &[0, 1_200], 5)))
            .expect("audio");
        let meta = analysed.meta;
        let mut stored = analysed.wav.clone();
        for (place, value) in flips {
            *place.get_mut(&mut stored) = value;
        }
        stored.truncate(stored.len() - cut.index(stored.len() / 8 + 1));
        let matches = lp_editor::samples::stored_matches(&stored, &meta.hash, meta.frames, meta.channels);
        prop_assert_eq!(matches, stored == analysed.wav);
    }

    #[test]
    fn a_cut_or_scrambled_archive_is_refused_as_not_a_song(
        cut in any::<prop::sample::Index>(),
        flips in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..8),
    ) {
        let mut bytes = packed(WRITTEN_BY_THE_SONG_FLOW);
        for (place, value) in flips {
            *place.get_mut(&mut bytes) = value;
        }
        bytes.truncate(cut.index(bytes.len() + 1));
        let mut rig = ready();
        match rejection(&import(&mut rig, bytes)) {
            None => opens_sound(&mut rig)?,
            Some(Reason::InvalidFile | Reason::ModuleTooNew { .. }) => {}
            Some(other) => prop_assert!(false, "refused as {other:?}"),
        }
    }
}
