use std::sync::Arc;

use lp_editor::protocol::{
    Action, Event, GestureId, Harmony, ParamAddress, PresetId, Reason, Song, SongId, TemplateId,
    Transport,
};
use lp_engine::command::{self, Command};
use lp_engine::params::{CUTOFF, MIX_LEVEL};
use lp_engine::reply::KIND_SONG_ENDED;
use lp_model::{
    ChordQuality, Key, ParamId, PatternId, PitchClass, Project, RowId, ScaleId, TrackId, TrackKind,
    validate,
};

use crate::support::{Rig, rejection};

const DRUMS: TrackId = TrackId(0);
const BASS: TrackId = TrackId(1);
const CHORDS: TrackId = TrackId(2);
const PLUCK: TrackId = TrackId(3);
const A: PatternId = PatternId(0);
const B: PatternId = PatternId(1);

fn doc(rig: &Rig) -> Arc<Project> {
    Arc::clone(rig.editor.project().expect("a song is open"))
}

fn latest<T>(events: Vec<Event>, pick: impl Fn(Event) -> Option<T>) -> T {
    events.into_iter().rev().find_map(pick).expect("the event was sent")
}

fn harmony(rig: &mut Rig) -> Harmony {
    latest(rig.events(Action::Start), |event| match event {
        Event::Harmony(harmony) => Some(harmony),
        _ => None,
    })
}

fn song(rig: &mut Rig) -> Song {
    latest(rig.events(Action::Start), |event| match event {
        Event::Song(song) => Some(song),
        _ => None,
    })
}

fn transport(rig: &mut Rig) -> Transport {
    latest(rig.events(Action::Start), |event| match event {
        Event::Transport(transport) => Some(transport),
        _ => None,
    })
}

fn accept(rig: &mut Rig, action: Action) {
    let described = format!("{action:?}");
    let refused = rejection(&rig.events(action));
    assert_eq!(refused, None, "{described}");
    assert_eq!(validate(&doc(rig)), Ok(()), "{described}");
}

fn put_chord(step: u16, root: PitchClass, quality: ChordQuality) -> Action {
    Action::PutChord { step, root, quality, bass: None }
}

fn with_chords() -> Rig {
    let mut rig = Rig::house();
    for (step, root, quality) in [
        (0, PitchClass::A, ChordQuality::Minor7),
        (8, PitchClass::D, ChordQuality::Minor7),
        (16, PitchClass::E, ChordQuality::Dominant7),
        (24, PitchClass::A, ChordQuality::Minor7),
    ] {
        accept(&mut rig, put_chord(step, root, quality));
    }
    rig
}

fn a_loop(name: &str) -> Action {
    Action::ApplyPatternTemplate { template: TemplateId(name.to_owned()), track: DRUMS }
}

fn played(commands: &[Command]) -> bool {
    commands.iter().any(|command| matches!(command, Command::Play(_)))
}

fn instrument_of(project: &Project, track: TrackId) -> lp_model::InstrumentId {
    let TrackKind::Melodic { instrument, .. } = project.tracks[track.index()].kind else {
        panic!("{track:?} is melodic")
    };
    instrument
}

#[test]
fn chord_edits_change_the_lane_and_never_the_notes() {
    let notes = doc(&Rig::house()).clips.clone();
    let mut rig = with_chords();
    assert_eq!(doc(&rig).clips, notes);
    accept(&mut rig, put_chord(8, PitchClass::Fs, ChordQuality::Major));
    accept(&mut rig, Action::RemoveChord { step: 16 });
    accept(&mut rig, Action::SetKey { key: Key { tonic: PitchClass::D, scale: ScaleId::Dorian } });
    assert_eq!(doc(&rig).clips, notes);
    assert_eq!(doc(&rig).patterns[0].chords.len(), 3);
}

#[test]
fn chords_can_be_removed_but_only_where_they_are() {
    let mut rig = with_chords();
    assert_eq!(rig.rejection(Action::RemoveChord { step: 3 }), Some(Reason::UnknownChord));
    accept(&mut rig, Action::RemoveChord { step: 8 });
    assert_eq!(doc(&rig).patterns[0].chords.len(), 3);
    assert_eq!(harmony(&mut rig).chords[0].steps, 16);
    let longest = put_chord(128, PitchClass::C, ChordQuality::Major);
    assert_eq!(rig.rejection(longest), Some(Reason::OutOfRange));
    assert_eq!(doc(&rig).patterns[0].bars, 2);
    accept(&mut rig, put_chord(32, PitchClass::C, ChordQuality::Major));
    assert_eq!(doc(&rig).patterns[0].bars, 3, "a chord past the end lengthens the pattern");
}

#[test]
fn every_chord_is_named_and_offers_alternatives_that_follow_from_the_chords_before_it() {
    let mut rig = with_chords();
    let view = harmony(&mut rig);
    assert_eq!(view.chords.len(), 4);
    for chord in view.chords {
        assert!(!chord.numeral.is_empty() && chord.motion.is_some());
        assert!(chord.alternatives.len() >= 4);
        for chip in chord.alternatives {
            assert!(!chip.current && chip.name != chord.name, "{} offers itself", chord.name);
            assert!(!chip.why.is_empty() && !chip.why.contains('{'), "{chip:?}");
            assert!(matches!(chip.action, Action::PutChord { step, .. } if step == chord.step));
        }
    }
}

#[test]
fn the_first_chord_of_a_loop_is_offered_chords_as_rich_as_the_rest() {
    let mut rig = with_chords();
    let offered = harmony(&mut rig).chords.swap_remove(0).alternatives;
    let rich = offered.iter().filter(|chip| chip.name.contains('7')).count();
    assert!(rich * 2 > offered.len(), "{:?}", offered.iter().map(|c| &c.name).collect::<Vec<_>>());
}

#[test]
fn a_pattern_without_chords_offers_one_at_each_bar() {
    let mut rig = Rig::house();
    let view = harmony(&mut rig);
    assert_eq!(view.chords, []);
    let starts: Vec<u16> = view.openings.iter().map(|opening| opening.step).collect();
    assert_eq!(starts, [0, 16]);
    let chip = view.openings[0].alternatives[0].clone();
    accept(&mut rig, chip.action);
    assert_eq!(doc(&rig).patterns[0].chords.len(), 1);
}

#[test]
fn changing_the_key_moves_the_chords_with_it() {
    let mut rig = with_chords();
    let intervals = |rig: &Rig| -> Vec<u8> {
        let project = doc(rig);
        project.patterns[0].chords.iter().map(|c| c.root.above(project.key.tonic)).collect()
    };
    let before = intervals(&rig);
    accept(
        &mut rig,
        Action::SetKey { key: Key { tonic: PitchClass::D, scale: ScaleId::NaturalMinor } },
    );
    assert_eq!(intervals(&rig), before);
    assert_eq!(doc(&rig).patterns[0].chords[0].root, PitchClass::D);
}

#[test]
fn notes_are_named_by_what_they_do_and_marked_when_they_leave_the_chord() {
    let mut rig = with_chords();
    let view = harmony(&mut rig);
    let named = view.notes.iter().filter(|note| note.track == PLUCK).count();
    assert!(named > 0);
    assert!(view.notes.iter().all(|note| !note.name.is_empty() && !note.text.contains('{')));
    accept(
        &mut rig,
        Action::PutNote { track: BASS, step: 9, pitch: 37, velocity: None, gesture_id: None },
    );
    let marked: Vec<_> = harmony(&mut rig).chords[1]
        .out
        .iter()
        .map(|note| (note.track, note.step, note.pitch))
        .collect();
    assert!(marked.contains(&(BASS, 9, 37)), "{marked:?}");
}

#[test]
fn reopening_a_song_gives_the_same_analysis() {
    let mut rig = with_chords();
    let before = harmony(&mut rig);
    rig.act(Action::CloseSong);
    let mut again = Rig::on(std::mem::take(&mut rig.disk));
    again.act(Action::OpenSong { song: SongId(1) });
    assert_eq!(harmony(&mut again), before);
}

#[test]
fn the_analysis_depends_only_on_the_song_however_its_sounds_were_reached() {
    let mut rig = with_chords();
    let instrument = instrument_of(&doc(&rig), BASS);
    let preset = PresetId("va/round-analog-bass".to_owned());
    let address = ParamAddress::InstrumentShell { instrument, param: CUTOFF.into() };
    let edits = [
        Action::ApplyPreset { instrument, preset },
        Action::SetParam { address, value: 0.111, gesture_id: None },
        Action::SetEngine { instrument, module: "lp.drum".to_owned() },
        Action::SetTempo { cbpm: 9_000, gesture_id: None },
    ];
    for edit in edits {
        accept(&mut rig, edit);
        let live = harmony(&mut rig);
        rig.act(Action::CloseSong);
        let mut again = Rig::on(std::mem::take(&mut rig.disk));
        again.act(Action::EngineReady);
        again.act(Action::OpenSong { song: SongId(1) });
        assert_eq!(harmony(&mut again), live);
        rig = again;
    }
}

#[test]
fn playing_the_song_sends_its_rows_and_its_end_stops_the_transport() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicateSongRow { row: 0 });
    rig.act(Action::DuplicateSongRow { row: 0 });
    let commands = rig.commands(Action::PlaySong { row: 2 });
    let run = commands.iter().find_map(|command| match command {
        Command::PlaySong(play) => {
            assert_eq!({ play.row }, 2);
            Some({ play.run })
        }
        _ => None,
    });
    assert!(transport(&mut rig).song);
    let ended = |run: u32| {
        let mut record = Vec::new();
        record.extend(KIND_SONG_ENDED.to_le_bytes());
        record.extend(4_u16.to_le_bytes());
        record.extend(run.to_le_bytes());
        record
    };
    let run = run.expect("the song starts");
    rig.editor.engine_reply(&ended(run.wrapping_sub(1)));
    assert!(transport(&mut rig).playing, "an older run's end is not this one's");
    rig.editor.engine_reply(&ended(run));
    assert!(!transport(&mut rig).playing);
    assert!(rig.commands(Action::Play).iter().any(|c| matches!(c, Command::Play(_))));
    assert!(!transport(&mut rig).song);
    assert_eq!(rig.rejection(Action::PlaySong { row: 99 }), Some(Reason::UnknownSongRow));
}

#[test]
fn choosing_a_pattern_during_the_song_goes_back_to_looping_it() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicatePattern { pattern: A });
    rig.act(Action::PlaySong { row: 0 });
    let commands = rig.commands(Action::SelectPattern { pattern: A });
    assert!(commands.iter().any(|c| matches!(c, Command::QueuePattern(_))), "{commands:?}");
    assert!(!transport(&mut rig).song);
}

#[test]
fn song_rows_can_be_added_repeated_muted_copied_and_removed() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicatePattern { pattern: A });
    accept(&mut rig, Action::AddSongRow { pattern: B, at: 1 });
    accept(&mut rig, Action::ShiftSongRepeats { row: 1, by: 2 });
    accept(&mut rig, Action::ToggleSongMute { row: 1, track: BASS });
    accept(&mut rig, Action::DuplicateSongRow { row: 1 });
    let rows: Vec<_> =
        doc(&rig).song.iter().map(|r| (r.pattern, r.repeats, r.muted_tracks)).collect();
    assert_eq!(rows, [(A, 1, 0), (B, 3, 2), (B, 3, 2)]);
    accept(&mut rig, Action::ToggleSongMute { row: 1, track: BASS });
    accept(&mut rig, Action::RemoveSongRow { row: 0 });
    assert_eq!(doc(&rig).song[0].muted_tracks, 0);
    accept(&mut rig, Action::RemoveSongRow { row: 0 });
    let last = rig.rejection(Action::RemoveSongRow { row: 0 });
    assert_eq!(last, Some(Reason::OutOfRange), "a song keeps at least one row");
    for (action, reason) in [
        (Action::ShiftSongRepeats { row: 0, by: -100 }, Reason::OutOfRange),
        (Action::ShiftSongRepeats { row: 7, by: 1 }, Reason::UnknownSongRow),
        (Action::DuplicateSongRow { row: 7 }, Reason::UnknownSongRow),
        (Action::AddSongRow { pattern: PatternId(9), at: 0 }, Reason::UnknownPattern),
        (Action::AddSongRow { pattern: A, at: 9 }, Reason::OutOfRange),
        (Action::ToggleSongMute { row: 0, track: TrackId(9) }, Reason::UnknownTrack),
    ] {
        assert_eq!(rig.rejection(action), Some(reason));
    }
}

#[test]
fn rows_added_before_the_sounding_one_tell_the_engine_where_it_went() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicatePattern { pattern: A });
    rig.act(Action::AddSongRow { pattern: B, at: 1 });
    rig.act(Action::PlaySong { row: 1 });
    let shift = |commands: Vec<Command>| {
        commands.into_iter().find_map(|command| match command {
            Command::ShiftSongRows(shift) => Some(({ shift.from }, { shift.by })),
            _ => None,
        })
    };
    let added = rig.commands(Action::AddSongRow { pattern: B, at: 0 });
    assert_eq!(shift(added), Some((0, 1)));
    let removed = rig.commands(Action::RemoveSongRow { row: 0 });
    assert_eq!(shift(removed), Some((1, -1)));
    assert_eq!(shift(rig.commands(Action::Undo)), Some((0, 1)));
    assert_eq!(shift(rig.commands(Action::ShiftSongRepeats { row: 0, by: 1 })), None);
    assert_eq!(shift(rig.commands(Action::AddSongRow { pattern: A, at: 3 })), None);
}

#[test]
fn the_selected_section_follows_what_is_done_to_it() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicatePattern { pattern: A });
    accept(&mut rig, Action::AddSongRow { pattern: B, at: 1 });
    assert_eq!(song(&mut rig).selected, Some(1));
    accept(&mut rig, Action::DuplicateSongRow { row: 0 });
    assert_eq!(song(&mut rig).selected, Some(1));
    rig.act(Action::SelectSongRow { row: Some(2) });
    let meta = latest(rig.events(Action::Start), |event| match event {
        Event::ProjectMeta(meta) => Some(meta),
        _ => None,
    });
    assert_eq!(meta.current_pattern, B, "the grid shows the section's pattern");
    accept(&mut rig, Action::RemoveSongRow { row: 2 });
    assert_eq!(song(&mut rig).selected, None);
    rig.act(Action::SelectSongRow { row: Some(1) });
    rig.act(Action::Undo);
    rig.act(Action::SelectSongRow { row: Some(2) });
    rig.act(Action::Redo);
    assert_eq!(song(&mut rig).selected, None, "its row is gone");
    let unknown = Action::SelectSongRow { row: Some(9) };
    assert_eq!(rig.rejection(unknown), Some(Reason::UnknownSongRow));
}

#[test]
fn looking_at_a_section_leaves_the_song_playing() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicatePattern { pattern: A });
    rig.act(Action::AddSongRow { pattern: B, at: 1 });
    rig.act(Action::PlaySong { row: 0 });
    let commands = rig.commands(Action::SelectSongRow { row: Some(1) });
    assert!(commands.is_empty(), "{commands:?}");
    assert!(transport(&mut rig).song);
}

#[test]
fn a_section_says_what_can_be_done_to_it() {
    let mut rig = Rig::house();
    let row = song(&mut rig).rows.swap_remove(0);
    assert!(!row.can_remove && !row.can_repeat_less && row.can_repeat_more);
    accept(&mut rig, Action::ShiftSongRepeats { row: 0, by: 127 });
    accept(&mut rig, Action::ShiftSongRepeats { row: 0, by: 127 });
    let full = song(&mut rig).rows.swap_remove(0);
    assert!(!full.can_repeat_more && full.can_repeat_less);
    assert_eq!(full.total_bars, 510);
    let more = Action::ShiftSongRepeats { row: 0, by: 1 };
    assert_eq!(rig.rejection(more), Some(Reason::OutOfRange));
    while song(&mut rig).can_add {
        rig.act(Action::DuplicateSongRow { row: 0 });
    }
    assert_eq!(song(&mut rig).rows.len(), 256);
    rig.act(Action::SelectSongRow { row: Some(10) });
    rig.act(Action::DuplicateSongRow { row: 10 });
    assert_eq!(song(&mut rig).selected, Some(10), "nothing was added");
}

#[test]
fn an_audition_is_heard_without_touching_the_song() {
    let mut rig = Rig::house();
    rig.act(Action::Stop);
    let before = doc(&rig);
    let wanted = a_loop("house/jacking");
    let heard = rig.commands(Action::Audition { action: Box::new(wanted.clone()) });
    assert!(played(&heard), "it starts playing to be heard");
    assert!(heard.iter().any(|c| matches!(c, Command::ClipNote(_))));
    assert_eq!(doc(&rig), before);
    assert_eq!(transport(&mut rig).audition, Some(Box::new(wanted.clone())));
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
    let other = rig.commands(Action::Audition { action: Box::new(a_loop("house/bare-bones")) });
    assert!(!played(&other), "it goes on under the next one");
    let ended = rig.commands(Action::StopAudition);
    assert!(ended.iter().any(|c| matches!(c, Command::Stop)), "it stops what it started");
    assert_eq!(doc(&rig), before);
    rig.act(Action::Audition { action: Box::new(wanted.clone()) });
    let taken = rig.commands(wanted);
    assert!(
        !taken.iter().any(|c| matches!(c, Command::Stop | Command::Play(_))),
        "taking it goes on playing"
    );
    assert_ne!(doc(&rig), before);
    assert_eq!(transport(&mut rig).audition, None);
}

#[test]
fn an_audition_over_a_playing_song_leaves_it_playing() {
    let mut rig = Rig::house();
    let start = rig.commands(Action::Audition { action: Box::new(a_loop("house/jacking")) });
    assert!(!played(&start));
    let end = rig.commands(Action::StopAudition);
    assert!(!end.iter().any(|c| matches!(c, Command::Stop)));
    assert!(transport(&mut rig).playing);
}

#[test]
fn only_suggestions_can_be_auditioned_and_any_edit_ends_one() {
    let mut rig = Rig::house();
    for action in [
        Action::Play,
        Action::Undo,
        Action::DeleteSong { song: SongId(1) },
        Action::Audition { action: Box::new(Action::Stop) },
    ] {
        let refused = rig.rejection(Action::Audition { action: Box::new(action) });
        assert_eq!(refused, Some(Reason::CannotAudition));
    }
    let unknown = Action::Audition { action: Box::new(a_loop("x")) };
    assert_eq!(rig.rejection(unknown), Some(Reason::UnknownTemplate));
    rig.act(Action::Audition { action: Box::new(a_loop("house/jacking")) });
    rig.act(Action::PutStep {
        track: DRUMS,
        row: RowId(0),
        step: 2,
        velocity: None,
        gesture_id: None,
    });
    assert_eq!(transport(&mut rig).audition, None);
}

#[test]
fn a_knob_turned_during_an_audition_reaches_the_sound_it_ends_with() {
    let mut rig = Rig::house();
    let instrument = instrument_of(&doc(&rig), BASS);
    let swap = Action::ApplyPreset { instrument, preset: PresetId("drum/rim".to_owned()) };
    rig.act(Action::Audition { action: Box::new(swap) });
    let address = ParamAddress::InstrumentSource { instrument, param: ParamId(1) };
    let turn = Action::SetParam { address, value: 0.9, gesture_id: Some(GestureId(9)) };
    assert_eq!(rig.editor.fast_path(&turn), [0_u8; 0]);
    let commands = rig.commands(turn);
    let turned = commands
        .iter()
        .any(|c| matches!(c, Command::SetParam(set) if (set.value - 0.9).abs() < 1.0e-6));
    assert!(turned, "{commands:?}");
}

#[test]
fn an_audition_gives_the_transport_back() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicateSongRow { row: 0 });
    rig.act(Action::PlaySong { row: 1 });
    let wanted = || Action::Audition { action: Box::new(a_loop("house/jacking")) };
    rig.act(wanted());
    assert!(!transport(&mut rig).song);
    let back = rig.commands(Action::StopAudition);
    assert!(back.iter().any(|c| matches!(c, Command::PlaySong(play) if { play.row } == 1)));
    rig.act(Action::Stop);
    rig.act(wanted());
    rig.act(Action::Play);
    rig.act(Action::StopAudition);
    assert!(transport(&mut rig).playing, "playing was asked for during the audition");
}

#[test]
fn keeping_a_tried_suggestion_lets_the_song_go_on() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicateSongRow { row: 0 });
    rig.act(Action::PlaySong { row: 1 });
    let wanted = a_loop("house/jacking");
    rig.act(Action::Audition { action: Box::new(wanted.clone()) });
    let kept = rig.commands(wanted);
    assert!(kept.iter().any(|c| matches!(c, Command::PlaySong(play) if { play.row } == 1)));
    assert!(transport(&mut rig).song);
    rig.act(Action::Audition { action: Box::new(a_loop("house/bare-bones")) });
    rig.act(Action::Undo);
    assert!(transport(&mut rig).song, "undo ends a try the same way");
}

#[test]
fn nothing_is_recorded_into_what_is_only_being_tried() {
    let mut rig = Rig::house();
    rig.act(Action::SetRecordArm { armed: true });
    let wanted = Action::Audition { action: Box::new(a_loop("house/jacking")) };
    rig.act(wanted.clone());
    assert!(!transport(&mut rig).armed);
    rig.act(Action::SetRecordArm { armed: true });
    assert_eq!(transport(&mut rig).audition, None);
    rig.act(Action::SetRecordArm { armed: false });
    rig.act(wanted);
    rig.act(Action::RenameSong { song: SongId(1), name: "New".to_owned() });
    let cbpm = doc(&rig).tempo_cbpm;
    rig.act(Action::SetTempo { cbpm, gesture_id: None });
    assert!(transport(&mut rig).audition.is_some(), "nothing it plays has changed");
}

#[test]
fn midi_notes_reach_the_pads_or_the_keys_of_the_focused_track() {
    let mut rig = Rig::house();
    let surface = |rig: &mut Rig| {
        latest(rig.events(Action::Start), |event| match event {
            Event::PlaySurface(surface) => Some(surface),
            _ => None,
        })
    };
    let pads = surface(&mut rig);
    let kick = pads.midi.iter().find(|key| key.note == 36).expect("a pad");
    assert_eq!(kick.row, RowId(0));
    assert!(pads.midi.iter().all(|key| key.note >= 36));
    rig.act(Action::FocusTrack { track: BASS });
    let keys = surface(&mut rig);
    assert_eq!(keys.midi.len(), 128);
    assert!(
        keys.midi.iter().all(|key| lp_theory::key::contains(doc(&rig).key, key.pitch)),
        "the scale lock holds"
    );
    rig.act(Action::SetScaleLock { on: false });
    assert!(surface(&mut rig).midi.iter().all(|key| key.pitch == key.note));
}

#[test]
fn a_midi_controller_turns_the_focused_sound_as_one_undoable_run() {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    let before = doc(&rig);
    let instrument = instrument_of(&before, BASS);
    let turn = |value, at_ms| Action::MidiController { controller: 74, value, at_ms };
    let first = turn(10, 0.0);
    let fast = rig.editor.fast_path(&first);
    let sent: Vec<Command> = command::decode(&fast).collect();
    assert!(matches!(sent[..], [Command::SetParam(_)]), "{sent:?}");
    rig.act(first);
    rig.act(turn(127, 20.0));
    let cutoff = doc(&rig).instruments[instrument.index()].shell[&CUTOFF.into()];
    assert!((cutoff - 1.0).abs() < 1.0e-6);
    rig.act(turn(0, 9_000.0));
    rig.act(Action::Undo);
    assert!((doc(&rig).instruments[instrument.index()].shell[&CUTOFF.into()] - 1.0).abs() < 1.0e-6);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    rig.act(Action::MidiController { controller: 7, value: 64, at_ms: 20_000.0 });
    let level = doc(&rig).tracks[BASS.index()].level;
    assert!((level - 64.0 / 127.0).abs() < 1.0e-6);
    assert_eq!(rig.rejection(Action::MidiController { controller: 3, value: 1, at_ms: 0.0 }), None);
    assert_eq!(
        rig.rejection(Action::MidiController { controller: 7, value: 200, at_ms: 0.0 }),
        Some(Reason::OutOfRange)
    );
    let address = ParamAddress::TrackMix { track: BASS, param: MIX_LEVEL.into() };
    accept(&mut rig, Action::SetParam { address, value: 0.5, gesture_id: None });
}

#[test]
fn two_knobs_turned_together_are_one_undo_each_and_tracks_are_kept_apart() {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    let before = doc(&rig);
    for turn in 0_u8..20 {
        let at_ms = f64::from(turn) * 20.0;
        rig.act(Action::MidiController { controller: 74, value: turn, at_ms });
        rig.act(Action::MidiController { controller: 71, value: turn, at_ms });
    }
    rig.act(Action::Undo);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    rig.act(Action::MidiController { controller: 7, value: 3, at_ms: 1_000.0 });
    rig.act(Action::FocusTrack { track: CHORDS });
    rig.act(Action::MidiController { controller: 7, value: 4, at_ms: 1_100.0 });
    rig.act(Action::Undo);
    assert!((doc(&rig).tracks[BASS.index()].level - 3.0 / 127.0).abs() < 1.0e-6);
    assert!(
        (doc(&rig).tracks[CHORDS.index()].level - before.tracks[CHORDS.index()].level).abs()
            < 1.0e-6
    );
}
