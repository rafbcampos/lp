use std::fs;
use std::path::PathBuf;

use lp_editor::host::HostResponse;
use lp_editor::protocol::{Action, Reason, SongId};
use lp_engine::modules;
use lp_model::{ModuleRef, Project, from_json};
use lp_module::{Descriptor, Kind};
use serde_json::{Value, json};

use crate::support::{Disk, Rig, rejection};

const SONG: SongId = SongId(1);
const KEY: &str = "song-1.json";

fn fixture(module: &Descriptor, version: u16) -> Vec<u8> {
    let name = format!("tests/fixtures/modules/{}-v{version}.json", module.id);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name);
    fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn used<'a>(project: &'a Project, module: &Descriptor) -> &'a ModuleRef {
    match module.kind {
        Kind::Source => &project.instruments[0].source,
        Kind::Effect => &project.master.inserts[0].module,
    }
}

fn stored(bytes: Vec<u8>) -> Disk {
    let mut disk = Disk::default();
    disk.files.insert(KEY.to_owned(), bytes);
    disk
}

fn edit_module(bytes: &[u8], module: &Descriptor, change: impl Fn(&mut Value)) -> Vec<u8> {
    let mut file: Value = serde_json::from_slice(bytes).expect("json");
    let place = match module.kind {
        Kind::Source => "/project/instruments/0/source",
        Kind::Effect => "/project/master/inserts/0/module",
    };
    change(file.pointer_mut(place).expect("the module"));
    serde_json::to_vec(&file).expect("json")
}

#[test]
fn songs_of_every_version_of_every_module_open_at_the_current_version() {
    for module in modules() {
        for version in 1..=module.version {
            let bytes = fixture(module, version);
            let before = from_json(&bytes).expect("a valid song");
            let mut rig = Rig::on(stored(bytes));
            assert_eq!(rig.rejection(Action::OpenSong { song: SONG }), None, "{}", module.id);
            let project = rig.editor.project().expect("open");
            let now = used(project, module);
            assert_eq!((now.module.as_str(), now.version), (module.id, module.version));
            for param in now.params.keys() {
                let known = module.params.iter().any(|known| known.id.0 == param.0);
                assert!(known, "{} has no parameter {}", module.id, param.0);
            }
            if version == module.version {
                assert_eq!(now, used(&before, module));
                assert_eq!(now.params.len(), module.params.len(), "every parameter is covered");
            }
        }
    }
}

#[test]
fn a_first_version_subtractive_song_keeps_what_has_an_equivalent_and_drops_the_rest() {
    use lp_model::{LockMode, ParamId, ParamTarget};
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/modules/lp.va-v1-locks.json");
    let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut rig = Rig::on(stored(bytes));
    assert_eq!(rig.rejection(Action::OpenSong { song: SONG }), None);
    let project = rig.editor.project().expect("open");

    let source = &project.instruments[1].source;
    assert_eq!((source.module.as_str(), source.version), ("lp.va", 2));
    let value = |id: u16| source.params.get(&ParamId(id)).copied();
    assert_eq!(value(2), None, "pulse width lives inside the shape now");
    let shape = value(0).expect("a stored shape");
    assert!((0.66..1.0).contains(&shape), "a narrow pulse stays narrower than a square: {shape}");
    let second = value(1).expect("a stored second shape");
    assert!((0.5..0.8).contains(&second), "between a saw and the hollowest: {second}");
    for (id, kept) in [(3, 0.5), (4, 0.6), (5, 0.3), (12, 0.9), (13, 0.2)] {
        assert_eq!(value(id), Some(kept), "parameter {id}");
    }

    let step = &project.clips[1].lanes[0][&0];
    let locks: Vec<(ParamTarget, u16, LockMode)> =
        step.locks.iter().map(|lock| (lock.target, lock.param.0, lock.mode)).collect();
    assert_eq!(
        locks,
        [
            (ParamTarget::Source, 0, LockMode::Absolute),
            (ParamTarget::Source, 1, LockMode::Absolute),
            (ParamTarget::Source, 4, LockMode::Relative),
            (ParamTarget::Shell, 1, LockMode::Absolute),
        ],
        "a pulse-width lock has no equivalent of its own and is dropped"
    );
}

#[test]
fn a_second_version_drum_turns_off_only_the_noise_its_model_never_played() {
    use lp_model::ParamId;
    let drum = *modules().iter().find(|module| module.id == "lp.drum").expect("the drum");
    let opened = |bytes: Vec<u8>| {
        let mut rig = Rig::on(stored(bytes));
        assert_eq!(rig.rejection(Action::OpenSong { song: SONG }), None);
        let project = rig.editor.project().expect("open");
        used(project, drum).params.clone()
    };
    let synth_kick = fixture(drum, 2);
    let stored_params = used(&from_json(&synth_kick).expect("a valid song"), drum).params.clone();
    assert_eq!(opened(synth_kick.clone()), stored_params, "the synth kick played its noise");

    let analog_snare = edit_module(&synth_kick, drum, |stored| {
        stored["params"]["0"] = json!(2.0 / 7.0);
    });
    let now = opened(analog_snare);
    assert_eq!(now.get(&ParamId(6)), Some(&0.0), "the analog snare had no noise to play");
    for (param, value) in &stored_params {
        if param.0 != 0 && param.0 != 6 {
            assert_eq!(now.get(param), Some(value), "parameter {}", param.0);
        }
    }
}

#[test]
fn a_song_from_a_newer_module_is_refused_by_name_and_kept() {
    for module in modules() {
        let newer = edit_module(&fixture(module, module.version), module, |stored| {
            stored["version"] = json!(module.version + 1);
        });
        let mut rig = Rig::on(stored(newer.clone()));
        let refused = Reason::ModuleTooNew { song: Some(SONG), module: module.id.to_owned() };
        assert_eq!(rig.rejection(Action::OpenSong { song: SONG }), Some(refused));
        rig.act(Action::NewSong);
        rig.act(Action::CloseSong);
        assert_eq!(rig.disk.files.get(KEY), Some(&newer));
    }
}

#[test]
fn importing_a_song_from_a_newer_module_names_the_module() {
    let module = modules()[0];
    let mut rig = Rig::on(stored(fixture(module, module.version)));
    rig.act(Action::ExportSong { song: SONG });
    let (_, packed) = rig.disk.saved.remove(0);
    let version = format!("\"version\":{}", module.version);
    let newer = packed_with(&packed, &version, "\"version\":9");
    let output = rig.editor.host_response(HostResponse::FilePicked { bytes: newer });
    let refused = Reason::ModuleTooNew { song: None, module: module.id.to_owned() };
    assert_eq!(rejection(&output.events), Some(refused));
}

#[test]
fn a_song_with_an_unknown_module_opens_and_keeps_its_data() {
    let module = modules()[0];
    let unknown = edit_module(&fixture(module, 1), module, |stored| {
        stored["module"] = json!("someone.else");
        stored["version"] = json!(77);
    });
    let mut rig = Rig::on(stored(unknown.clone()));
    assert_eq!(rig.rejection(Action::OpenSong { song: SONG }), None);
    let expected = from_json(&unknown).expect("a valid song");
    assert_eq!(
        rig.editor.project().map(|project| used(project, module).clone()),
        Some(used(&expected, module).clone())
    );
}

fn packed_with(packed: &[u8], from: &str, to: &str) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut archive = zip::ZipArchive::new(Cursor::new(packed)).expect("an archive");
    let mut text = String::new();
    let mut file = archive.by_name("project.json").expect("a project");
    file.read_to_string(&mut text).expect("text");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    out.start_file("project.json", stored).expect("starts");
    out.write_all(text.replace(from, to).as_bytes()).expect("writes");
    out.finish().expect("finishes").into_inner()
}
