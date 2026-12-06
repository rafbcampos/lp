use lp_editor::host::{HostRequest, HostResponse, ListOutcome, ReadOutcome};
use lp_editor::protocol::{Action, Event, Reason, SongEntry, SongId, SongStatus, Theme};
use lp_model::from_json;

use crate::support::{Disk, Rig, rejection};

const SONG_1: &str = "song-1.json";

fn tempo(cbpm: u32) -> Action {
    Action::SetTempo { cbpm, gesture_id: None }
}

fn stored_tempo(rig: &Rig) -> u32 {
    let bytes = rig.disk.files.get(SONG_1).expect("song 1 is stored");
    from_json(bytes).expect("song 1 is valid").tempo_cbpm
}

fn list(events: &[Event]) -> Vec<SongEntry> {
    events
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::SongList(list) => Some(list.songs.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn restart(rig: Rig) -> (Rig, Vec<Event>) {
    let mut restarted =
        Rig { editor: lp_editor::Editor::new(lp_editor::Entropy(0)), disk: rig.disk };
    let events = restarted.events(Action::Start);
    (restarted, events)
}

#[test]
fn a_change_is_saved_at_once_and_a_run_of_changes_four_times_a_second() {
    let mut rig = Rig::house();
    rig.act(Action::Tick { now_ms: 1_000 });
    rig.act(tempo(13_000));
    assert_eq!(stored_tempo(&rig), 13_000, "the first change does not wait");
    rig.act(Action::Tick { now_ms: 1_100 });
    rig.act(tempo(13_100));
    rig.act(Action::Tick { now_ms: 1_200 });
    rig.act(tempo(13_200));
    assert_eq!(stored_tempo(&rig), 13_000, "more changes wait their turn");
    rig.act(Action::Tick { now_ms: 1_250 });
    assert_eq!(stored_tempo(&rig), 13_200);
    let output = rig.editor.dispatch(Action::Tick { now_ms: 9_000 });
    assert_eq!(output.host_requests, [], "nothing changed since");
}

#[test]
fn a_change_put_back_before_its_save_is_due_is_not_written_again() {
    let mut rig = Rig::house();
    rig.act(Action::Tick { now_ms: 1_000 });
    rig.act(tempo(13_000));
    rig.act(Action::Tick { now_ms: 1_100 });
    rig.act(tempo(13_100));
    rig.act(tempo(13_000));
    let due = rig.editor.dispatch(Action::Tick { now_ms: 1_250 });
    assert_eq!(due.host_requests, [], "the stored song already says this");
    rig.act(tempo(13_300));
    assert_eq!(stored_tempo(&rig), 13_300, "a real change is still saved");
}

#[test]
fn saving_writes_at_once_and_only_when_something_changed() {
    let mut rig = Rig::house();
    rig.act(tempo(12_900));
    rig.act(tempo(13_000));
    assert_eq!(stored_tempo(&rig), 12_900);
    rig.act(Action::Save);
    assert_eq!(stored_tempo(&rig), 13_000);
    assert_eq!(rig.editor.dispatch(Action::Save).host_requests, []);
    let mut idle = Rig::new();
    assert_eq!(idle.rejection(Action::Save), None, "nothing is open, nothing to save");
}

#[test]
fn endless_changes_are_still_saved() {
    let mut rig = Rig::house();
    for second in 0..=20_u32 {
        rig.act(tempo(13_000 + second));
        rig.act(Action::Tick { now_ms: u64::from(second) * 500 });
    }
    assert!(stored_tempo(&rig) >= 13_000);
}

#[test]
fn closing_saves_and_a_restart_brings_everything_back() {
    let mut rig = Rig::house();
    rig.act(tempo(12_000));
    let before = rig.editor.project().cloned();
    let events = rig.events(Action::CloseSong);
    assert!(events.contains(&Event::SongClosed));
    rig.act(Action::SetTheme { theme: Theme::Dark });
    let (mut rig, events) = restart(rig);
    let songs = list(&events);
    let [song] = &songs[..] else { panic!("{songs:?}") };
    assert_eq!((song.song, song.status), (SongId(1), SongStatus::Ready));
    assert!((song.length_seconds - 4.0).abs() < 1.0e-9, "two bars at 120");
    assert!(events.iter().any(|e| matches!(e, Event::Profile(p) if p.theme == Theme::Dark)));
    rig.act(Action::OpenSong { song: SongId(1) });
    assert_eq!(rig.editor.project().cloned(), before);
}

#[test]
fn a_write_cut_short_never_reaches_the_song() {
    let mut disk = Disk::default();
    disk.files.insert(format!("{SONG_1}.tmp"), b"{\"schema_ver".to_vec());
    disk.files.insert("profile.json.tmp".to_owned(), Vec::new());
    disk.files.insert("somebody-elses.tmp".to_owned(), Vec::new());
    let mut rig = Rig::on(disk);
    let left: Vec<&String> = rig.disk.files.keys().collect();
    assert_eq!(left, ["somebody-elses.tmp"]);
    assert_eq!(rig.rejection(Action::NewSong), None);
}

#[test]
fn damaged_and_newer_songs_are_listed_and_never_overwritten() {
    let mut disk = Disk::default();
    let newer = br#"{"schema_version":99,"project":{}}"#.to_vec();
    disk.files.insert(SONG_1.to_owned(), b"garbage".to_vec());
    disk.files.insert("song-4.json".to_owned(), newer.clone());
    let mut rig = Rig { editor: lp_editor::Editor::new(lp_editor::Entropy(0)), disk };
    let events = rig.events(Action::Start);
    let statuses: Vec<(SongId, SongStatus)> =
        list(&events).iter().map(|entry| (entry.song, entry.status)).collect();
    assert_eq!(statuses, [(SongId(4), SongStatus::Newer), (SongId(1), SongStatus::Damaged)]);
    assert_eq!(rejection(&events), Some(Reason::SongDamaged { song: SongId(1) }));
    for song in [SongId(1), SongId(4)] {
        assert!(rig.rejection(Action::OpenSong { song }).is_some());
        assert!(rig.rejection(Action::RenameSong { song, name: "x".to_owned() }).is_some());
    }
    rig.act(Action::NewSong);
    rig.act(Action::CloseSong);
    assert_eq!(rig.disk.files.get(SONG_1), Some(&b"garbage".to_vec()));
    assert_eq!(rig.disk.files.get("song-4.json"), Some(&newer));
    assert!(rig.disk.files.contains_key("song-5.json"));
}

#[test]
fn a_damaged_profile_falls_back_to_defaults() {
    let mut disk = Disk::default();
    disk.files.insert("profile.json".to_owned(), b"?".to_vec());
    let mut rig = Rig { editor: lp_editor::Editor::new(lp_editor::Entropy(0)), disk };
    let events = rig.events(Action::Start);
    assert!(events.iter().any(|e| matches!(e, Event::Profile(p) if p.theme == Theme::System)));
}

#[test]
fn a_failed_write_is_reported_and_tried_again() {
    let mut rig = Rig::house();
    let output = rig.editor.dispatch(tempo(13_000));
    let [HostRequest::Journal { .. }, HostRequest::Write { key, .. }] = &output.host_requests[..]
    else {
        panic!("{:?}", output.host_requests)
    };
    let failed = rig.editor.host_response(HostResponse::Written { key: key.clone(), ok: false });
    assert_eq!(rejection(&failed.events), Some(Reason::StorageFailed));
    rig.act(Action::Tick { now_ms: 3_000 });
    assert_eq!(stored_tempo(&rig), 13_000);
}

#[test]
fn songs_are_not_created_before_storage_has_been_read() {
    let mut editor = lp_editor::Editor::new(lp_editor::Entropy(0));
    editor.dispatch(Action::Start);
    let output = editor.dispatch(Action::NewSong);
    assert_eq!(rejection(&output.events), Some(Reason::NotReady));
}

#[test]
fn renaming_works_open_and_closed_and_is_undoable_when_open() {
    let rename = |name: &str| Action::RenameSong { song: SongId(1), name: name.to_owned() };
    let name = |rig: &Rig| rig.editor.project().map(|project| project.meta.name.clone());
    let mut rig = Rig::house();
    let original = name(&rig);
    rig.act(rename("  Night bus "));
    assert_eq!(name(&rig).as_deref(), Some("Night bus"));
    rig.act(Action::Undo);
    assert_eq!(name(&rig), original);
    rig.act(Action::CloseSong);
    let events = rig.events(rename("Day bus"));
    assert_eq!(list(&events)[0].name, "Day bus");
    assert_eq!(rig.rejection(rename("   ")), Some(Reason::OutOfRange));
    assert_eq!(rig.rejection(rename(&"x".repeat(81))), Some(Reason::OutOfRange));
}

#[test]
fn deleting_removes_the_file_but_not_an_open_song() {
    let mut rig = Rig::house();
    let delete = Action::DeleteSong { song: SongId(1) };
    assert_eq!(rig.rejection(delete.clone()), Some(Reason::SongOpen));
    rig.act(Action::CloseSong);
    assert_eq!(rig.rejection(delete.clone()), None);
    assert!(rig.disk.files.is_empty());
    assert_eq!(rig.rejection(delete), Some(Reason::UnknownSong));
    rig.act(Action::NewSong);
    assert!(rig.disk.files.contains_key("song-2.json"), "ids are not reused");
}

#[test]
fn an_exported_song_imports_as_an_equal_new_song() {
    let mut rig = Rig::house();
    rig.act(tempo(11_111));
    rig.act(Action::ExportSong { song: SongId(1) });
    assert_eq!(rig.disk.saved[0].0, "House 1.lnp");
    let exported = rig.editor.project().cloned();
    rig.act(Action::ImportSong);
    rig.act(Action::OpenSong { song: SongId(2) });
    assert_eq!(rig.editor.project().cloned(), exported);
    let refused =
        rig.editor.host_response(HostResponse::FilePicked { bytes: b"not a zip".to_vec() });
    assert_eq!(rejection(&refused.events), Some(Reason::InvalidFile));
}

#[test]
fn a_ui_that_starts_again_gets_everything_again() {
    let mut rig = Rig::house();
    let events = rig.events(Action::Start);
    assert!(events.iter().any(|event| matches!(event, Event::Catalog(_))));
    assert!(events.iter().any(|event| matches!(event, Event::SongOpened { .. })));
    assert!(events.iter().any(|event| matches!(event, Event::Clip(_))));
}

#[test]
fn a_song_that_could_not_be_read_is_kept_and_never_overwritten() {
    let mut before = Rig::house();
    before.act(Action::CloseSong);
    let mut disk = before.disk;
    let stored = disk.files.get(SONG_1).cloned();
    disk.stuck.insert(SONG_1.to_owned());
    let mut rig = Rig { editor: lp_editor::Editor::new(lp_editor::Entropy(0)), disk };
    let events = rig.events(Action::Start);
    assert_eq!(list(&events)[0].status, SongStatus::Unavailable);
    let unavailable = Some(Reason::SongUnavailable { song: SongId(1) });
    assert_eq!(rejection(&events), unavailable);
    assert_eq!(rig.rejection(Action::OpenSong { song: SongId(1) }), unavailable);
    let rename = Action::RenameSong { song: SongId(1), name: "x".to_owned() };
    assert_eq!(rig.rejection(rename), unavailable);
    rig.act(Action::NewSong);
    assert_eq!(rig.disk.files.get(SONG_1).cloned(), stored);
    assert!(rig.disk.files.contains_key("song-2.json"));
}

#[test]
fn a_listed_song_that_turns_out_missing_is_not_a_damaged_song() {
    let mut editor = lp_editor::Editor::new(lp_editor::Entropy(0));
    editor.dispatch(Action::Start);
    let keys = vec!["song-7.json".to_owned()];
    editor.host_response(HostResponse::Listed { outcome: ListOutcome::Keys(keys) });
    let output = editor.host_response(HostResponse::Read {
        key: "song-7.json".to_owned(),
        outcome: ReadOutcome::Missing,
    });
    assert_eq!(rejection(&output.events), None);
    assert!(output.events.iter().any(|e| matches!(e, Event::SongList(l) if l.songs.is_empty())));
}

#[test]
fn a_delete_that_failed_is_reported_and_the_song_stays_listed() {
    let mut rig = Rig::house();
    rig.act(Action::CloseSong);
    rig.disk.stuck.insert(SONG_1.to_owned());
    let events = rig.events(Action::DeleteSong { song: SongId(1) });
    assert_eq!(rejection(&events), Some(Reason::StorageFailed));
    assert_eq!(list(&events).len(), 1);
    rig.disk.stuck.clear();
    assert_eq!(rig.rejection(Action::DeleteSong { song: SongId(1) }), None);
    assert!(rig.disk.files.is_empty());
}

#[test]
fn storage_that_cannot_be_listed_is_reported_and_nothing_is_written_until_it_can() {
    let mut rig = Rig::new();
    rig.act(Action::NewSong);
    let disk = Disk { unlistable: true, ..rig.disk };
    let stored = disk.files.clone();
    let mut rig = Rig { editor: lp_editor::Editor::new(lp_editor::Entropy(0)), disk };
    let events = rig.events(Action::Start);
    assert_eq!(rejection(&events), Some(Reason::StorageUnavailable));
    assert_eq!(rig.rejection(Action::NewSong), Some(Reason::NotReady));
    assert_eq!(rig.rejection(Action::SetTheme { theme: Theme::Dark }), Some(Reason::NotReady));
    assert_eq!(rig.disk.files, stored);
    rig.disk.unlistable = false;
    let events = rig.events(Action::Start);
    assert_eq!(list(&events).len(), 1);
}

#[test]
fn a_profile_says_which_version_wrote_it() {
    let mut rig = Rig::new();
    rig.act(Action::SetTheme { theme: Theme::Dark });
    let stored = rig.disk.files.get("profile.json").expect("stored");
    let stored: serde_json::Value = serde_json::from_slice(stored).expect("json");
    assert_eq!(stored, serde_json::json!({"schema_version": 1, "theme": "dark"}));
}

#[test]
fn a_profile_from_before_versions_still_loads() {
    let mut disk = Disk::default();
    disk.files.insert("profile.json".to_owned(), br#"{"theme":"light"}"#.to_vec());
    let mut rig = Rig { editor: lp_editor::Editor::new(lp_editor::Entropy(0)), disk };
    let events = rig.events(Action::Start);
    assert!(events.iter().any(|e| matches!(e, Event::Profile(p) if p.theme == Theme::Light)));
}

#[test]
fn a_newer_or_unreadable_profile_is_never_overwritten() {
    let newer = br#"{"schema_version":9,"theme":"dark","more":1}"#.to_vec();
    for stuck in [false, true] {
        let mut disk = Disk::default();
        disk.files.insert("profile.json".to_owned(), newer.clone());
        if stuck {
            disk.stuck.insert("profile.json".to_owned());
        }
        let mut rig = Rig { editor: lp_editor::Editor::new(lp_editor::Entropy(0)), disk };
        let events = rig.events(Action::Start);
        let theme = |events: &[Event]| {
            events.iter().find_map(|event| match event {
                Event::Profile(profile) => Some(profile.theme),
                _ => None,
            })
        };
        assert_eq!(theme(&events), Some(Theme::System));
        let events = rig.events(Action::SetTheme { theme: Theme::Light });
        assert_eq!(theme(&events), Some(Theme::Light), "it still changes for now");
        assert_eq!(rig.disk.files.get("profile.json"), Some(&newer));
    }
}

#[test]
fn a_save_during_a_write_is_journaled_at_once() {
    let mut rig = Rig::house();
    let first = rig.editor.dispatch(tempo(13_000));
    assert!(first.host_requests.iter().any(|r| matches!(r, HostRequest::Write { .. })));
    rig.editor.dispatch(tempo(13_100));
    let saved = rig.editor.dispatch(Action::Save);
    let [HostRequest::Journal { key, bytes }] = &saved.host_requests[..] else {
        panic!("{:?}", saved.host_requests)
    };
    assert_eq!(key, SONG_1);
    assert_eq!(from_json(bytes).expect("a song").tempo_cbpm, 13_100);
    rig.disk.serve(&mut rig.editor, first);
    assert_eq!(stored_tempo(&rig), 13_100);
    assert!(rig.disk.journal.is_empty(), "nothing is left to recover");
}
