use lp_model::TrackRole;
use std::sync::Arc;

use crate::support::Rig;
use lp_editor::protocol::{
    Action, ChainAddress, ClipView, Event, GestureId, Limit, PageOwner, ParamAddress, PlaySurface,
    PresetId, Preview, ProjectMeta, Reason, SongId, TrackKindView, TrackMix, Transport,
};
use lp_engine::command::{
    self, ClipBegin, Command, ParamPlace, QueuePattern, SetFocus, SetParam, SetTempo,
};
use lp_model::{
    InstrumentId, Key, LockMode, Meter, ParamId, ParamTarget, PatternId, PitchClass, Project,
    RowId, ScaleId, TrackId, TrackKind,
};

const DRUMS: TrackId = TrackId(0);
const BASS: TrackId = TrackId(1);
const KICK: RowId = RowId(0);
const CUTOFF: ParamId = ParamId(1);

fn doc(rig: &Rig) -> Arc<Project> {
    rig.editor.project().cloned().expect("a song is open")
}

fn meta(events: &[Event]) -> Option<&ProjectMeta> {
    events.iter().find_map(|event| match event {
        Event::ProjectMeta(meta) => Some(meta),
        _ => None,
    })
}

fn transport(events: &[Event]) -> Option<&Transport> {
    events.iter().find_map(|event| match event {
        Event::Transport(transport) => Some(transport),
        _ => None,
    })
}

fn share(velocity: u8) -> f32 {
    f32::from(velocity) / 127.0
}

fn kick(step: u16, velocity: u8, gesture: Option<u32>) -> Action {
    Action::PutStep {
        track: DRUMS,
        row: KICK,
        step,
        velocity: Some(share(velocity)),
        gesture_id: gesture.map(GestureId),
    }
}

fn bass_cutoff(rig: &Rig) -> ParamAddress {
    let TrackKind::Melodic { instrument, .. } = doc(rig).tracks[1].kind else {
        panic!("track 1 is melodic")
    };
    ParamAddress::InstrumentShell { instrument, param: CUTOFF }
}

fn turn(address: ParamAddress, value: f32, gesture: u32) -> Action {
    Action::SetParam { address, value, gesture_id: Some(GestureId(gesture)) }
}

fn undo_steps(rig: &mut Rig) -> usize {
    let mut steps = 0;
    while rig.rejection(Action::Undo).is_none() {
        steps += 1;
    }
    steps
}

#[test]
fn a_new_song_opens_with_every_entity_the_screens_need() {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    let (events, commands) = rig.act(Action::NewSong);
    assert_eq!(meta(&events).map(|meta| meta.tempo_cbpm), Some(12_000));
    assert_eq!(meta(&events).map(|meta| meta.key_name.as_str()), Some("C major"));
    assert!(transport(&events).is_some_and(|transport| !transport.playing));
    let count = |matches: fn(&Event) -> bool| events.iter().filter(|e| matches(e)).count();
    assert_eq!(count(|e| matches!(e, Event::TrackMix(_))), 16);
    assert_eq!(count(|e| matches!(e, Event::Bus(_))), 2);
    assert_eq!(count(|e| matches!(e, Event::Clip(_))), 0);
    assert_eq!(count(|e| matches!(e, Event::PatternMeta(_))), 1);
    assert_eq!(count(|e| matches!(e, Event::Instrument(_))), 8);
    assert!(!commands.iter().any(|c| matches!(c, Command::Play(_))));
    assert!(commands.iter().any(|c| matches!(c, Command::SetTempo(t) if { t.cbpm } == 12_000)));
}

#[test]
fn kit_rows_say_which_pitch_their_steps_use() {
    let mut rig = Rig::house();
    rig.act(kick(1, 90, None));
    let events = rig.events(Action::SetTrackMute { track: DRUMS, mute: true });
    let pitches = events.iter().find_map(|event| match event {
        Event::TrackMix(TrackMix { kind: TrackKindView::Kit { rows, .. }, .. }) => {
            Some(rows.iter().map(|row| row.pitch).collect::<Vec<u8>>())
        }
        _ => None,
    });
    assert_eq!(pitches, Some(vec![36; 6]));
    let project = doc(&rig);
    let clip = project.patterns[0].clips[0].and_then(|id| project.clip(id));
    let written: Vec<u8> = clip
        .iter()
        .flat_map(|clip| clip.lanes.iter().flat_map(|lane| lane.values()))
        .flat_map(|step| step.notes.iter().map(|note| note.pitch))
        .collect();
    assert!(written.len() > 40 && written.iter().all(|pitch| *pitch == 36));
}

#[test]
fn a_new_song_is_one_silent_bar_with_a_kit_to_fill() {
    let mut rig = Rig::new();
    let events = rig.events(Action::NewSong);
    let grid = events.iter().find_map(|event| match event {
        Event::PatternMeta(pattern) => {
            Some((pattern.bars, pattern.meter.clone(), pattern.grids.len()))
        }
        _ => None,
    });
    assert_eq!(grid, Some((1, Meter::four_four(), 16)));
    let project = doc(&rig);
    assert!(matches!(project.tracks[0].kind, TrackKind::Kit { .. }));
    assert!(project.tracks[1..].iter().all(|track| track.kind == TrackKind::Empty));
    assert!(project.clips.is_empty(), "no step is written for the user");
    assert!(transport(&events).is_some_and(|transport| !transport.playing), "nothing plays yet");
}

#[test]
fn putting_a_hit_sends_only_the_clip_it_changed() {
    let mut rig = Rig::house();
    let (events, commands) = rig.act(kick(1, 90, None));
    let clips = events.iter().filter(|e| matches!(e, Event::Clip(_))).count();
    assert_eq!(clips, 1);
    assert!(meta(&events).is_some_and(|meta| meta.can_undo));
    assert!(matches!(commands.first(), Some(Command::ClipBegin(ClipBegin { .. }))));
    assert!(matches!(commands.last(), Some(Command::ClipEnd)));
    let hit = commands.iter().any(|command| {
        matches!(command, Command::ClipNote(note)
            if { note.tick } == 240 && note.lane.0 == 0 && note.velocity == 90)
    });
    assert!(hit);
}

#[test]
fn a_tracks_first_step_creates_its_clip() {
    let mut rig = Rig::new();
    rig.act(Action::NewSong);
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    assert_eq!(doc(&rig).patterns[0].clips[1], None);
    let put = |step| Action::PutNote {
        track: TrackId(1),
        step,
        pitch: 60,
        velocity: None,
        gesture_id: None,
    };
    let events = rig.events(put(15));
    assert!(doc(&rig).patterns[0].clips[1].is_some());
    assert!(events.iter().any(|event| matches!(event, Event::PatternMeta(_))));
    assert_eq!(rig.rejection(put(16)), Some(Reason::UnknownStep));
}

#[test]
fn one_drag_is_one_undo_and_separate_drags_are_separate() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    for step in 1..4 {
        rig.act(kick(step, 100, Some(7)));
    }
    let first_drag = doc(&rig);
    rig.act(kick(5, 100, Some(8)));
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), first_drag);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
}

#[test]
fn controls_moved_at_once_add_one_undo_entry_each() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    let cutoff = bass_cutoff(&rig);
    let pan = ParamAddress::TrackMix { track: BASS, param: ParamId(1) };
    for value in [0.1, 0.2, 0.3, 0.4] {
        rig.act(turn(cutoff, value, 1));
        rig.act(turn(pan, value, 2));
    }
    rig.act(turn(cutoff, 0.5, 1));
    let mut cutoff_only = Rig::house();
    cutoff_only.act(turn(cutoff, 0.5, 1));
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), doc(&cutoff_only));
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    assert_eq!(undo_steps(&mut rig), 0);
}

#[test]
fn undoing_one_of_two_gestures_at_once_keeps_all_of_the_other() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    let cutoff = bass_cutoff(&rig);
    let pan = ParamAddress::TrackMix { track: BASS, param: ParamId(1) };
    for value in [0.1, 0.2, 0.3] {
        rig.act(turn(cutoff, value, 1));
        rig.act(turn(pan, value, 2));
    }
    rig.act(turn(cutoff, 0.45, 1));
    let both = doc(&rig);

    rig.act(Action::Undo);
    let mut only_first = Rig::house();
    only_first.act(turn(cutoff, 0.45, 1));
    assert_eq!(doc(&rig), doc(&only_first), "the second gesture alone is taken back");

    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    rig.act(Action::Redo);
    assert_eq!(doc(&rig), doc(&only_first));
    rig.act(Action::Redo);
    assert_eq!(doc(&rig), both);
}

#[test]
fn undoing_the_last_of_three_painting_fingers_keeps_the_other_two() {
    let mut rig = Rig::house();
    for step in [1, 2, 3] {
        rig.act(kick(step, 100, Some(1)));
        rig.act(kick(step + 8, 90, Some(2)));
        rig.act(kick(step + 16, 80, Some(3)));
    }
    rig.act(kick(5, 100, Some(1)));
    rig.act(kick(13, 90, Some(2)));
    rig.act(Action::Undo);
    let mut two = Rig::house();
    for step in [1, 2, 3, 5] {
        two.act(kick(step, 100, None));
    }
    for step in [9, 10, 11, 13] {
        two.act(kick(step, 90, None));
    }
    assert_eq!(doc(&rig), doc(&two));
}

#[test]
fn a_gesture_that_changes_only_what_lies_under_another_is_still_kept_by_undo() {
    let mut rig = Rig::house();
    let tempo = |cbpm, gesture| Action::SetTempo { cbpm, gesture_id: Some(GestureId(gesture)) };
    rig.act(tempo(11_000, 1));
    rig.act(tempo(12_000, 2));
    rig.act(tempo(12_000, 1));
    rig.act(Action::Undo);
    assert_eq!(doc(&rig).tempo_cbpm, 12_000);
}

#[test]
fn interleaved_gestures_do_not_flush_older_history() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    rig.act(kick(1, 100, None));
    for round in 0..150_u8 {
        rig.act(kick(2, 1 + round % 100, Some(1)));
        rig.act(kick(3, 1 + round % 100, Some(2)));
    }
    let mut first_finger = Rig::house();
    first_finger.act(kick(1, 100, None));
    let first_edit = doc(&first_finger);
    first_finger.act(kick(2, 50, Some(1)));
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), doc(&first_finger));
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), first_edit);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    assert_eq!(undo_steps(&mut rig), 0);
}

#[test]
fn an_edit_outside_any_gesture_ends_collapsing() {
    let mut rig = Rig::house();
    let mut passed = vec![doc(&rig)];
    for action in [kick(1, 50, Some(1)), kick(2, 50, Some(2)), kick(5, 50, None)] {
        rig.act(action);
        passed.push(doc(&rig));
    }
    rig.act(kick(1, 60, Some(1)));
    for earlier in passed.into_iter().rev() {
        rig.act(Action::Undo);
        assert_eq!(doc(&rig), earlier);
    }
    assert_eq!(undo_steps(&mut rig), 0);
}

#[test]
fn redo_restores_what_undo_took_back_until_something_else_is_edited() {
    let mut rig = Rig::house();
    rig.act(kick(1, 100, None));
    let edited = doc(&rig);
    rig.act(Action::Undo);
    rig.act(Action::Redo);
    assert_eq!(doc(&rig), edited);
    rig.act(Action::Undo);
    rig.act(kick(2, 100, None));
    assert_eq!(rig.rejection(Action::Redo), Some(Reason::NothingToRedo));
}

#[test]
fn undo_reaches_back_two_hundred_edits() {
    let mut rig = Rig::house();
    for edit in 0..250 {
        rig.act(Action::SetTempo { cbpm: 5_000 + edit, gesture_id: None });
    }
    for left in (5_049..5_249).rev() {
        rig.act(Action::Undo);
        assert_eq!(doc(&rig).tempo_cbpm, left);
    }
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
}

#[test]
fn undo_does_not_stop_playback() {
    let mut rig = Rig::house();
    rig.act(kick(1, 100, None));
    let (events, commands) = rig.act(Action::Undo);
    assert_eq!(transport(&events), None);
    assert!(!commands.iter().any(|c| matches!(c, Command::Stop | Command::Play(_))));
}

#[test]
fn undoing_the_pattern_being_played_moves_playback_to_one_that_exists() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicatePattern { pattern: PatternId(0) });
    let (events, commands) = rig.act(Action::Undo);
    assert_eq!(meta(&events).map(|meta| meta.current_pattern), Some(PatternId(0)));
    let play = commands.iter().position(|c| matches!(c, Command::Play(p) if { p.pattern }.0 == 0));
    let removed =
        commands.iter().position(|c| matches!(c, Command::SetPattern(p) if { p.pattern }.0 == 1));
    assert!(play.is_some() && play < removed, "{commands:?}");
}

#[test]
fn the_fast_path_sends_a_gesture_once() {
    let mut rig = Rig::house();
    let action = turn(bass_cutoff(&rig), 0.25, 1);
    let sent: Vec<Command> = command::decode(&rig.editor.fast_path(&action)).collect();
    let [Command::SetParam(SetParam { place, param, value })] = sent[..] else {
        panic!("{sent:?}")
    };
    assert!(matches!(place, ParamPlace::InstrumentShell(_)), "{place:?}");
    assert_eq!(param, lp_engine::params::CUTOFF);
    assert!((value - 0.25).abs() < f32::EPSILON);
    let (events, commands) = rig.act(action);
    assert_eq!(commands, []);
    assert!(events.iter().any(|event| matches!(event, Event::Instrument(_))));
    rig.act(Action::Undo);
    assert!(matches!(rig.act(Action::Redo).1[..], [Command::SetParam(_)]));
}

#[test]
fn the_fast_path_is_silent_for_what_would_be_rejected_or_is_not_continuous() {
    let mut rig = Rig::house();
    let address = bass_cutoff(&rig);
    for value in [f32::NAN, -0.1, 1.1] {
        let action = turn(address, value, 1);
        assert_eq!(rig.editor.fast_path(&action), b"");
        assert_eq!(rig.rejection(action), Some(Reason::OutOfRange));
    }
    assert_eq!(rig.editor.fast_path(&kick(1, 100, None)), b"");
    let tempo = Action::SetTempo { cbpm: 13_000, gesture_id: None };
    let sent: Vec<Command> = command::decode(&rig.editor.fast_path(&tempo)).collect();
    assert_eq!(sent, [Command::SetTempo(SetTempo { cbpm: 13_000 })]);
    assert_eq!(rig.commands(tempo), []);
}

#[test]
fn every_kind_of_parameter_address_reaches_the_document_and_the_engine() {
    let mut rig = Rig::house();
    let param = ParamId(1);
    let addresses = [
        ParamAddress::InstrumentSource { instrument: InstrumentId(0), param },
        ParamAddress::InstrumentShell { instrument: InstrumentId(0), param },
        ParamAddress::TrackMix { track: BASS, param },
        ParamAddress::TrackEq { track: BASS, param },
        ParamAddress::KitRowMix { track: DRUMS, row: RowId(2), param },
        ParamAddress::BusEq { bus: 1, param },
        ParamAddress::BusInsert { bus: 1, slot: 0, param },
        ParamAddress::MasterEq { param },
    ];
    for address in addresses {
        let action = Action::SetParam { address, value: 0.123, gesture_id: None };
        let before = doc(&rig);
        let fast: Vec<Command> = command::decode(&rig.editor.fast_path(&action)).collect();
        assert_eq!(fast.len(), 1, "{address:?}");
        assert_eq!(rig.commands(action.clone()), [], "{address:?}");
        assert_ne!(doc(&rig), before, "{address:?}");
        rig.act(Action::Undo);
        assert_eq!(rig.commands(action), fast, "diff and fast path agree for {address:?}");
    }
    let missing = [
        (ParamAddress::TrackInsert { track: BASS, slot: 0, param }, Reason::UnknownInsert),
        (ParamAddress::TrackMix { track: TrackId(9), param }, Reason::UnknownTrack),
        (ParamAddress::TrackMix { track: TrackId(99), param }, Reason::UnknownTrack),
        (ParamAddress::KitRowMix { track: BASS, row: KICK, param }, Reason::WrongTrackKind),
        (ParamAddress::KitRowMix { track: DRUMS, row: RowId(9), param }, Reason::UnknownRow),
        (ParamAddress::BusEq { bus: 2, param }, Reason::UnknownBus),
        (ParamAddress::MasterInsert { slot: 0, param }, Reason::UnknownInsert),
        (ParamAddress::MasterEq { param: ParamId(99) }, Reason::UnknownParam),
        (
            ParamAddress::InstrumentShell { instrument: InstrumentId(60), param },
            Reason::UnknownInstrument,
        ),
    ];
    for (address, reason) in missing {
        let action = Action::SetParam { address, value: 0.5, gesture_id: None };
        assert_eq!(rig.rejection(action), Some(reason));
    }
}

#[test]
fn a_rejected_action_changes_nothing_and_names_its_gesture() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    let events = rig.events(turn(ParamAddress::MasterEq { param: ParamId(50) }, 0.5, 42));
    let [Event::Rejected(rejected)] = &events[..] else { panic!("{events:?}") };
    assert_eq!(rejected.gesture_id, Some(GestureId(42)));
    assert!(Arc::ptr_eq(&doc(&rig), &before));
}

#[test]
fn notes_are_added_resized_and_removed() {
    let mut rig = Rig::house();
    let put = |pitch, velocity| Action::PutNote {
        track: BASS,
        step: 1,
        pitch,
        velocity,
        gesture_id: None,
    };
    for pitch in [40, 43, 47, 50, 54, 57] {
        assert_eq!(rig.rejection(put(pitch, None)), None);
    }
    assert_eq!(rig.rejection(put(60, None)), Some(Reason::LimitReached { limit: Limit::Notes }));
    let notes = |rig: &Rig| {
        let doc = doc(rig);
        let clip = doc.patterns[0].clips[1].and_then(|id| doc.clip(id)).cloned();
        clip.and_then(|clip| clip.lanes[0].get(&1).map(|step| step.notes.clone()))
            .unwrap_or_default()
    };
    assert_eq!(notes(&rig).len(), 6);
    assert_eq!((notes(&rig)[0].velocity, notes(&rig)[0].gate_ticks), (100, 240));
    let resize = |pitch, length_steps| Action::ResizeNote {
        track: BASS,
        row: RowId(0),
        step: 1,
        pitch,
        length_steps,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(resize(Some(43), 2.1)), None);
    let gates: Vec<u32> = notes(&rig).iter().map(|note| note.gate_ticks).collect();
    assert_eq!(gates[..3], [240, 480, 240]);
    assert_eq!(rig.rejection(resize(Some(99), 1.0)), Some(Reason::UnknownNote));
    assert_eq!(rig.rejection(put(43, Some(0.5))), None);
    assert_eq!(notes(&rig).len(), 6, "the same pitch is kept, with its new velocity");
    assert_eq!((notes(&rig)[1].velocity, notes(&rig)[1].gate_ticks), (64, 480));
    let remove = |pitch| Action::RemoveNote { track: BASS, step: 1, pitch, gesture_id: None };
    for pitch in [40, 43, 47, 50, 54, 57] {
        assert_eq!(rig.rejection(remove(pitch)), None);
    }
    assert_eq!(rig.rejection(remove(57)), Some(Reason::UnknownStep));
}

#[test]
fn a_dragged_length_snaps_to_quarter_steps_and_never_vanishes() {
    let mut rig = Rig::house();
    let resize = |length_steps| Action::ResizeNote {
        track: BASS,
        row: RowId(0),
        step: 0,
        pitch: None,
        length_steps,
        gesture_id: None,
    };
    let cases = [
        (-3.0, 60),
        (0.0, 60),
        (0.36, 60),
        (0.4, 120),
        (1.0, 240),
        (1.13, 300),
        (3.0, 720),
        (1.0e9, 61_440),
    ];
    for (length, gate) in cases {
        assert_eq!(rig.rejection(resize(length)), None);
        let project = doc(&rig);
        let clip = project.patterns[0].clips[1].and_then(|id| project.clip(id)).expect("clip");
        assert_eq!(clip.lanes[0][&0].notes[0].gate_ticks, gate, "{length}");
    }
    for length in [f32::NAN, f32::INFINITY] {
        assert_eq!(rig.rejection(resize(length)), Some(Reason::OutOfRange));
    }
}

#[test]
fn a_dragged_velocity_maps_onto_the_full_range_and_stops_at_its_ends() {
    let mut rig = Rig::house();
    let drag = |velocity| Action::SetStepVelocity {
        track: DRUMS,
        row: KICK,
        step: 0,
        pitch: None,
        velocity,
        gesture_id: None,
    };
    let cases = [(-1.0, 1), (0.0, 1), (0.5, 64), (100.0 / 127.0, 100), (1.0, 127), (7.0, 127)];
    for (share, velocity) in cases {
        let events = rig.events(drag(share));
        assert!(rig.editor.project().is_some());
        let project = doc(&rig);
        let clip = project.patterns[0].clips[0].and_then(|id| project.clip(id)).expect("clip");
        assert_eq!(clip.lanes[0][&0].notes[0].velocity, velocity, "{share}");
        let level = events.iter().find_map(|event| match event {
            Event::Clip(clip) => clip.steps.first().map(|step| step.notes[0].level),
            _ => None,
        });
        assert!(level.is_none_or(|level| (level - self::share(velocity)).abs() < 1.0e-6));
    }
    assert_eq!(rig.rejection(drag(f32::NAN)), Some(Reason::OutOfRange));
}

#[test]
fn putting_a_hit_without_a_velocity_keeps_the_one_already_there() {
    let mut rig = Rig::house();
    let put =
        |step| Action::PutStep { track: DRUMS, row: KICK, step, velocity: None, gesture_id: None };
    let before = doc(&rig);
    rig.act(put(4));
    assert_eq!(doc(&rig), before);
    rig.act(put(5));
    let project = doc(&rig);
    let clip = project.patterns[0].clips[0].and_then(|id| project.clip(id)).expect("clip");
    let hit = clip.lanes[0][&5].notes[0];
    assert_eq!((hit.pitch, hit.velocity, hit.gate_ticks), (36, 100, 240));
}

#[test]
fn kit_and_melodic_edits_do_not_cross() {
    let mut rig = Rig::house();
    let note_on_kit =
        Action::PutNote { track: DRUMS, step: 0, pitch: 60, velocity: None, gesture_id: None };
    assert_eq!(rig.rejection(note_on_kit), Some(Reason::WrongTrackKind));
    let hit_on_melodic =
        Action::PutStep { track: BASS, row: KICK, step: 0, velocity: None, gesture_id: None };
    assert_eq!(rig.rejection(hit_on_melodic), Some(Reason::WrongTrackKind));
    let past_rows =
        Action::PutStep { track: DRUMS, row: RowId(6), step: 0, velocity: None, gesture_id: None };
    assert_eq!(rig.rejection(past_rows), Some(Reason::UnknownRow));
    let unmeasurable = Action::PutStep {
        track: DRUMS,
        row: KICK,
        step: 0,
        velocity: Some(f32::NAN),
        gesture_id: None,
    };
    assert_eq!(rig.rejection(unmeasurable), Some(Reason::OutOfRange));
}

fn lock(step: u16, target: ParamTarget, param: ParamId, value: f32) -> Action {
    Action::WriteLock {
        track: DRUMS,
        row: KICK,
        step,
        target,
        param,
        value,
        mode: LockMode::Absolute,
        gesture_id: None,
    }
}

#[test]
fn a_lock_follows_its_note_to_the_engine_and_can_be_cleared() {
    let mut rig = Rig::house();
    let commands = rig.commands(lock(4, ParamTarget::Shell, CUTOFF, 0.5));
    let at = commands.iter().position(|c| matches!(c, Command::ClipLock(_)));
    let before = at.and_then(|at| commands.get(at.checked_sub(1)?));
    assert!(
        matches!(before, Some(Command::ClipNote(n)) if { n.tick } == 960 && n.lane.0 == 0),
        "{before:?}"
    );
    rig.act(lock(4, ParamTarget::Shell, CUTOFF, 0.6));
    let clear = Action::ClearLock {
        track: DRUMS,
        row: KICK,
        step: 4,
        target: ParamTarget::Shell,
        param: CUTOFF,
    };
    assert_eq!(rig.rejection(clear.clone()), None);
    assert_eq!(rig.rejection(clear), Some(Reason::UnknownLock));
}

#[test]
fn locks_are_checked_against_what_they_lock() {
    let mut rig = Rig::house();
    let cases = [
        (lock(1, ParamTarget::Shell, CUTOFF, 0.5), Reason::UnknownStep),
        (lock(4, ParamTarget::Shell, ParamId(13), 0.5), Reason::UnknownParam),
        (lock(4, ParamTarget::Source, ParamId(60), 0.5), Reason::UnknownParam),
        (lock(4, ParamTarget::Insert { slot: 0 }, CUTOFF, 0.5), Reason::UnknownInsert),
        (lock(4, ParamTarget::BusInsert { bus: 7, slot: 0 }, CUTOFF, 0.5), Reason::UnknownBus),
        (lock(4, ParamTarget::Shell, CUTOFF, -0.5), Reason::OutOfRange),
        (lock(4, ParamTarget::Shell, CUTOFF, f32::INFINITY), Reason::OutOfRange),
    ];
    for (action, reason) in cases {
        assert_eq!(rig.rejection(action), Some(reason));
    }
    for param in 0..8 {
        assert_eq!(rig.rejection(lock(4, ParamTarget::Shell, ParamId(param), 0.5)), None);
    }
    assert_eq!(
        rig.rejection(lock(4, ParamTarget::Shell, ParamId(8), 0.5)),
        Some(Reason::LimitReached { limit: Limit::Locks })
    );
}

#[test]
fn changing_an_instruments_engine_drops_the_locks_that_no_longer_mean_anything() {
    let mut rig = Rig::house();
    rig.act(lock(4, ParamTarget::Source, ParamId(1), 0.5));
    rig.act(lock(4, ParamTarget::Shell, CUTOFF, 0.5));
    let TrackKind::Kit { rows } = &doc(&rig).tracks[0].kind else { panic!("kit") };
    let instrument = rows[0].instrument;
    rig.act(Action::SetEngine { instrument, module: "lp.va".to_owned() });
    let after = doc(&rig);
    let clip = after.patterns[0].clips[0].and_then(|id| after.clip(id)).expect("kit clip");
    let targets: Vec<ParamTarget> = clip.lanes[0][&4].locks.iter().map(|l| l.target).collect();
    assert_eq!(targets, [ParamTarget::Shell]);
    assert!(after.instruments[instrument.index()].source.params.is_empty());
    let effect = Action::SetEngine { instrument, module: "lp.reverb".to_owned() };
    assert_eq!(rig.rejection(effect), Some(Reason::UnknownModule));
}

#[test]
fn a_preset_replaces_the_whole_instrument_and_the_engine_hears_every_value() {
    let mut rig = Rig::house();
    let preset = |id: &str| Action::ApplyPreset {
        instrument: InstrumentId(6),
        preset: PresetId(id.to_owned()),
    };
    let (events, commands) = rig.act(preset("drum/deep-house-kick"));
    let named = events.iter().any(|event| {
        matches!(event, Event::Instrument(view) if view.name == "Deep House Kick"
            && view.module == "lp.drum" && view.available)
    });
    assert!(named);
    assert!(matches!(commands.first(), Some(Command::SetInstrument(_))));
    assert_eq!(rig.rejection(preset("reverb/init")), Some(Reason::UnknownPreset));
    assert_eq!(rig.rejection(preset("nothing")), Some(Reason::UnknownPreset));
}

#[test]
fn tracks_can_be_added_until_all_are_used_and_removed_with_their_clips() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicatePattern { pattern: PatternId(0) });
    for _ in 4..16 {
        assert_eq!(rig.rejection(Action::AddTrack { role: TrackRole::Lead }), None);
    }
    assert_eq!(
        rig.rejection(Action::AddTrack { role: TrackRole::Drums }),
        Some(Reason::LimitReached { limit: Limit::Tracks })
    );
    rig.act(Action::RemoveTrack { track: DRUMS });
    assert!(doc(&rig).patterns.iter().all(|pattern| pattern.clips[0].is_none()));
    assert_eq!(rig.rejection(Action::RemoveTrack { track: DRUMS }), Some(Reason::UnknownTrack));
    assert_eq!(rig.rejection(Action::AddTrack { role: TrackRole::Drums }), None);
    assert!(matches!(doc(&rig).tracks[0].kind, TrackKind::Kit { .. }));
    assert!(doc(&rig).instruments.len() <= 64);
}

fn clip_shown(events: &[Event], clip: lp_model::ClipId) -> Option<&ClipView> {
    events.iter().find_map(|event| match event {
        Event::Clip(view) if view.clip == clip => Some(view),
        _ => None,
    })
}

#[test]
fn a_removed_track_leaves_its_locked_clip_shown_as_a_fresh_start_shows_it() {
    let mut rig = Rig::house();
    let project = doc(&rig);
    let clip = project.patterns[0].clips[usize::from(BASS.0)].expect("the bass has a clip");
    let step = *project.clip(clip).and_then(|clip| clip.lanes[0].keys().next()).expect("a step");
    rig.act(Action::WriteLock {
        track: BASS,
        row: RowId(0),
        step,
        target: ParamTarget::Source,
        param: ParamId(0),
        value: 0.0,
        mode: LockMode::Absolute,
        gesture_id: None,
    });
    let removed = rig.events(Action::RemoveTrack { track: BASS });
    let fresh = rig.events(Action::Start);
    let shown = clip_shown(&fresh, clip).expect("a fresh start shows every clip");
    assert!(shown.steps.iter().any(|view| view.locks.iter().any(|lock| lock.module.is_empty())));
    assert_eq!(clip_shown(&removed, clip), Some(shown));
}

#[test]
fn a_preset_under_a_relative_lock_leaves_the_lock_shown_as_a_fresh_start_shows_it() {
    let mut rig = Rig::house();
    let project = doc(&rig);
    let clip = project.patterns[0].clips[usize::from(BASS.0)].expect("the bass has a clip");
    let step = *project.clip(clip).and_then(|clip| clip.lanes[0].keys().next()).expect("a step");
    let TrackKind::Melodic { instrument, .. } = project.tracks[usize::from(BASS.0)].kind else {
        panic!("the bass is melodic")
    };
    let shown_after = |events: &[Event], on_screen: Option<ClipView>| {
        clip_shown(events, clip).cloned().or(on_screen)
    };
    let locked = rig.events(Action::WriteLock {
        track: BASS,
        row: RowId(0),
        step,
        target: ParamTarget::Source,
        param: ParamId(0),
        value: 0.25,
        mode: LockMode::Relative,
        gesture_id: None,
    });
    let mut on_screen = shown_after(&locked, None);
    for preset in ["va/plucky-bass", "va/soft-square-lead", "va/init"] {
        let preset = PresetId(preset.to_owned());
        on_screen = shown_after(&rig.events(Action::ApplyPreset { instrument, preset }), on_screen);
        let fresh = rig.events(Action::Start);
        assert_eq!(on_screen.as_ref(), clip_shown(&fresh, clip));
    }
}

struct Leaning {
    track: TrackId,
    target: ParamTarget,
    effect_on: Option<ChainAddress>,
    moved: fn(&Project) -> ParamAddress,
}

fn sound_of(project: &Project, track: TrackId) -> InstrumentId {
    project.tracks[track.index()].instrument(0).expect("the track has a sound")
}

#[test]
fn a_relative_lock_is_shown_as_a_fresh_start_shows_it_when_what_it_leans_on_moves() {
    let param = ParamId(0);
    let cases = [
        Leaning {
            track: BASS,
            target: ParamTarget::TrackMix,
            effect_on: None,
            moved: |_| ParamAddress::TrackMix { track: BASS, param: ParamId(0) },
        },
        Leaning {
            track: BASS,
            target: ParamTarget::TrackEq,
            effect_on: None,
            moved: |_| ParamAddress::TrackEq { track: BASS, param: ParamId(0) },
        },
        Leaning {
            track: BASS,
            target: ParamTarget::Insert { slot: 0 },
            effect_on: Some(ChainAddress::Track { track: BASS }),
            moved: |_| ParamAddress::TrackInsert { track: BASS, slot: 0, param: ParamId(0) },
        },
        Leaning {
            track: BASS,
            target: ParamTarget::BusInsert { bus: 1, slot: 0 },
            effect_on: Some(ChainAddress::Bus { bus: 1 }),
            moved: |_| ParamAddress::BusInsert { bus: 1, slot: 0, param: ParamId(0) },
        },
        Leaning {
            track: BASS,
            target: ParamTarget::MasterInsert { slot: 0 },
            effect_on: Some(ChainAddress::Master),
            moved: |_| ParamAddress::MasterInsert { slot: 0, param: ParamId(0) },
        },
        Leaning {
            track: BASS,
            target: ParamTarget::Source,
            effect_on: None,
            moved: |project| ParamAddress::InstrumentSource {
                instrument: sound_of(project, BASS),
                param: ParamId(0),
            },
        },
        Leaning {
            track: DRUMS,
            target: ParamTarget::Shell,
            effect_on: None,
            moved: |project| ParamAddress::InstrumentShell {
                instrument: sound_of(project, DRUMS),
                param: ParamId(0),
            },
        },
    ];
    for Leaning { track, target, effect_on, moved } in cases {
        let mut rig = Rig::house();
        if let Some(chain) = effect_on {
            let effect = Action::AddInsert { chain, module: "lp.delay".to_owned() };
            assert_eq!(rig.rejection(effect), None, "{target:?}");
        }
        let project = doc(&rig);
        let clip = project.patterns[0].clips[track.index()].expect("the track has a clip");
        let step = *project.clip(clip).and_then(|clip| clip.lanes[0].keys().next()).expect("step");
        let locked = Action::WriteLock {
            track,
            row: RowId(0),
            step,
            target,
            param,
            value: 0.5,
            mode: LockMode::Relative,
            gesture_id: None,
        };
        assert_eq!(rig.rejection(locked), None, "{target:?}");
        for value in [0.15, 0.65] {
            let address = moved(&project);
            let turned = rig.events(Action::SetParam { address, value, gesture_id: None });
            let fresh = rig.events(Action::Start);
            let shown = clip_shown(&fresh, clip);
            assert!(shown.is_some(), "{target:?}");
            assert_eq!(clip_shown(&turned, clip), shown, "{target:?} at {value}");
        }
    }
}

#[test]
fn a_lock_on_a_step_that_plays_another_sound_is_shown_leaning_on_that_sound() {
    let mut rig = Rig::house();
    let project = doc(&rig);
    let clip = project.patterns[0].clips[BASS.index()].expect("the bass has a clip");
    let step = *project.clip(clip).and_then(|clip| clip.lanes[0].keys().next()).expect("a step");
    let borrowed = sound_of(&project, TrackId(2));
    let borrow =
        Action::SetStepInstrument { track: BASS, step, to: None, instrument: Some(borrowed) };
    assert_eq!(rig.rejection(borrow), None);
    let locked = Action::WriteLock {
        track: BASS,
        row: RowId(0),
        step,
        target: ParamTarget::Shell,
        param: ParamId(0),
        value: 0.5,
        mode: LockMode::Relative,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(locked), None);
    for value in [0.15, 0.65] {
        let address = ParamAddress::InstrumentShell { instrument: borrowed, param: ParamId(0) };
        let turned = rig.events(Action::SetParam { address, value, gesture_id: None });
        let fresh = rig.events(Action::Start);
        let shown = clip_shown(&fresh, clip);
        assert!(shown.is_some());
        assert_eq!(clip_shown(&turned, clip), shown, "at {value}");
    }
}

#[test]
fn a_new_track_takes_the_focus_and_a_removed_one_gives_it_up() {
    let mut rig = Rig::house();
    let (events, commands) = rig.act(Action::AddTrack { role: TrackRole::Lead });
    assert_eq!(transport(&events).and_then(|t| t.focus), Some(TrackId(4)));
    assert!(
        commands
            .contains(&Command::SetFocus(SetFocus { track: command::TrackId(4), insert: None }))
    );
    let events = rig.events(Action::RemoveTrack { track: TrackId(4) });
    assert_eq!(transport(&events).and_then(|t| t.focus), Some(DRUMS));
    assert_eq!(rig.rejection(Action::FocusTrack { track: TrackId(4) }), Some(Reason::UnknownTrack));
}

#[test]
fn a_duplicated_pattern_shares_clips_until_made_unique() {
    let mut rig = Rig::house();
    let (events, commands) = rig.act(Action::DuplicatePattern { pattern: PatternId(0) });
    assert_eq!(meta(&events).map(|meta| meta.current_pattern), Some(PatternId(1)));
    assert!(
        commands.contains(&Command::QueuePattern(QueuePattern { pattern: command::PatternId(1) }))
    );
    let shared = events.iter().filter(
        |event| matches!(event, Event::PatternMeta(p) if p.grids[0].shared && !p.grids[9].shared),
    );
    assert_eq!(shared.count(), 2, "both patterns now show the clip as shared");
    rig.act(kick(1, 99, None));
    let hit = |rig: &Rig, pattern: usize| {
        let doc = doc(rig);
        let clip = doc.patterns[pattern].clips[0].and_then(|id| doc.clip(id)).cloned();
        clip.is_some_and(|clip| clip.lanes[0].contains_key(&1))
    };
    assert!(hit(&rig, 0) && hit(&rig, 1));
    rig.act(Action::MakeUnique { pattern: PatternId(1), track: DRUMS });
    rig.act(Action::ClearStep { track: DRUMS, row: KICK, step: 1, gesture_id: None });
    assert!(hit(&rig, 0) && !hit(&rig, 1));
}

#[test]
fn a_new_pattern_must_fit_the_grid() {
    let mut rig = Rig::house();
    let pattern = |numerator, denominator, grouping: &[u8], bars| Action::NewPattern {
        meter: Meter { numerator, denominator, grouping: grouping.to_vec() },
        bars,
    };
    assert_eq!(rig.rejection(pattern(7, 8, &[2, 2, 3], 2)), None);
    assert_eq!(doc(&rig).patterns[1].length_ticks(), 6_720);
    assert_eq!(doc(&rig).patterns[1].name, "B");
    for action in [
        pattern(4, 4, &[2, 1], 1),
        pattern(4, 4, &[4], 0),
        pattern(4, 4, &[4], 9),
        pattern(4, 3, &[4], 1),
    ] {
        assert_eq!(rig.rejection(action), Some(Reason::OutOfRange));
    }
}

#[test]
fn selecting_a_pattern_queues_it_while_playing_and_is_not_an_edit() {
    let mut rig = Rig::house();
    rig.act(Action::DuplicatePattern { pattern: PatternId(0) });
    let commands = rig.commands(Action::SelectPattern { pattern: PatternId(0) });
    assert_eq!(commands, [Command::QueuePattern(QueuePattern { pattern: command::PatternId(0) })]);
    rig.act(Action::Stop);
    assert_eq!(rig.commands(Action::SelectPattern { pattern: PatternId(1) }), []);
    let play = rig.commands(Action::Play);
    assert!(matches!(play[..], [Command::Play(p)] if { p.pattern }.0 == 1));
    assert_eq!(undo_steps(&mut rig), 1);
}

#[test]
fn the_key_tells_the_ui_which_pitches_belong() {
    let mut rig = Rig::house();
    let key = Key { tonic: PitchClass::D, scale: ScaleId::MinorPentatonic };
    let events = rig.events(Action::SetKey { key });
    let pitches = events.iter().find_map(|event| match event {
        Event::Pitches(pitches) => Some(&pitches.pitches),
        _ => None,
    });
    let pitches = pitches.expect("the key changed");
    assert_eq!(pitches.len(), 128);
    let in_scale: Vec<&str> =
        pitches[60..72].iter().filter(|p| p.in_scale).map(|p| p.name.as_str()).collect();
    assert_eq!(in_scale, ["C4", "D4", "F4", "G4", "A4"]);
    let tempo = rig.events(Action::SetTempo { cbpm: 9_000, gesture_id: None });
    assert!(!tempo.iter().any(|event| matches!(event, Event::Pitches(_))));
}

#[test]
fn swing_is_checked_and_sent() {
    let mut rig = Rig::house();
    let swing = |percent| Action::SetSwing { pattern: PatternId(0), percent, gesture_id: None };
    let (events, commands) = rig.act(swing(50));
    let shown = |events: &[Event]| {
        events.iter().find_map(|event| match event {
            Event::PatternMeta(pattern) => Some((pattern.swing_percent, pattern.swing_max_ticks)),
            _ => None,
        })
    };
    assert_eq!(shown(&events), Some((50, 120)));
    assert!(matches!(commands[..], [Command::SetPattern(p)] if { p.swing_delay } == 60));
    for percent in 0..=100 {
        let events = rig.events(swing(percent));
        let reported = shown(&events).map(|(reported, _)| reported);
        assert!(reported.is_none_or(|reported| reported == percent), "{percent}");
    }
    assert_eq!(rig.rejection(swing(101)), Some(Reason::OutOfRange));
}

#[test]
fn a_fresh_engine_gets_everything_and_resumes() {
    let mut rig = Rig::house();
    rig.act(Action::SetRecordArm { armed: true });
    let commands = rig.commands(Action::EngineReady);
    assert!(matches!(commands.last(), Some(Command::Play(_))));
    let count = |matches: fn(&Command) -> bool| commands.iter().filter(|c| matches(c)).count();
    let song_sounds = doc(&rig).instruments.len();
    assert_eq!(song_sounds, 9);
    assert_eq!(
        count(|c| matches!(c, Command::SetInstrument(_))),
        song_sounds + 1,
        "every sound of the song, and the chords sound that stands ready for a song with none"
    );
    assert_eq!(count(|c| matches!(c, Command::ClipEnd)), 4);
    assert_eq!(count(|c| matches!(c, Command::SetRecord(r) if r.armed == 1)), 1);
}

#[test]
fn a_preview_plays_without_opening_and_a_new_song_ends_it() {
    let mut rig = Rig::with_house_stored();
    rig.act(Action::EngineReady);
    let (events, commands) = rig.act(Action::PreviewSong { song: SongId(1) });
    assert_eq!(
        transport(&events).and_then(|t| t.preview.clone()),
        Some(Preview::Song { song: SongId(1) })
    );
    assert!(meta(&events).is_none() && rig.editor.project().is_none());
    assert!(matches!(commands.last(), Some(Command::Play(_))));
    let (events, commands) = rig.act(Action::NewSong);
    assert!(commands.iter().any(|c| matches!(c, Command::Stop)));
    assert!(transport(&events).is_some_and(|t| !t.playing && t.preview.is_none()));
    assert_eq!(rig.rejection(Action::PreviewSong { song: SongId(1) }), Some(Reason::SongOpen));
}

#[test]
fn switching_previews_stops_one_song_before_starting_the_next() {
    let mut rig = Rig::house();
    rig.act(Action::CloseSong);
    rig.act(Action::NewSong);
    rig.act(Action::CloseSong);
    rig.act(Action::PreviewSong { song: SongId(1) });
    let commands = rig.commands(Action::PreviewSong { song: SongId(2) });
    assert!(matches!(commands.first(), Some(Command::Stop)));
    assert_eq!(commands.iter().filter(|c| matches!(c, Command::Play(_))).count(), 1);
    assert_eq!(rig.commands(Action::StopPreview), [Command::Stop]);
}

#[test]
fn editing_without_a_song_is_refused() {
    let mut rig = Rig::new();
    for action in [kick(0, 1, None), Action::Play, Action::Undo, Action::CloseSong] {
        assert_eq!(rig.rejection(action), Some(Reason::NoSongOpen));
    }
}

fn surface(events: &[Event]) -> Option<&PlaySurface> {
    events.iter().rev().find_map(|event| match event {
        Event::PlaySurface(surface) => Some(surface),
        _ => None,
    })
}

#[test]
fn the_play_surface_offers_kit_rows_or_the_keys_of_the_scale() {
    let mut rig = Rig::house();
    let events = rig.events(Action::Start);
    let pads = surface(&events).map(|surface| &surface.pads).expect("a surface");
    let shown: Vec<(u8, u8, &str)> =
        pads.iter().map(|pad| (pad.row.0, pad.pitch, pad.name.as_str())).collect();
    assert_eq!(shown[..2], [(0, 36, "Kick"), (1, 36, "Clap")]);
    assert!(pads.iter().all(|pad| pad.velocity == 100));

    let events = rig.events(Action::FocusTrack { track: BASS });
    let keys = surface(&events).expect("a surface");
    let names: Vec<&str> = keys.pads.iter().map(|pad| pad.name.as_str()).collect();
    assert_eq!(names[..8], ["A0", "B0", "C1", "D1", "E1", "F1", "G1", "A1"]);
    assert_eq!(names.len(), 16);
    assert!(keys.pads.iter().all(|pad| pad.in_scale && pad.row == RowId(0)));
}

fn first_key(events: &[Event]) -> Option<u8> {
    surface(events).and_then(|surface| surface.pads.first()).map(|pad| pad.pitch)
}

#[test]
fn the_keys_open_at_the_tonic_below_the_lowest_note_of_the_focused_track() {
    let mut rig = Rig::house();
    let lowest_bass_note = 31;
    let events = rig.events(Action::FocusTrack { track: BASS });
    let first = first_key(&events).expect("keys");
    assert!(first <= lowest_bass_note && lowest_bass_note - first < 12, "{first}");
    let chords = TrackId(2);
    let events = rig.events(Action::FocusTrack { track: chords });
    let first = first_key(&events).expect("keys");
    assert!(first <= 59 && 59 - first < 12, "{first}");
}

#[test]
fn an_empty_track_opens_its_keys_in_its_roles_range_or_else_where_its_sound_is_meant_to_play() {
    let mut rig = Rig::new();
    rig.act(Action::NewSong);
    let events = rig.events(Action::AddTrack { role: TrackRole::Bass });
    assert_eq!(first_key(&events), Some(24), "a Bass track opens at the C below its 28");
    let events = rig.events(Action::AddTrack { role: TrackRole::Lead });
    assert_eq!(first_key(&events), Some(60), "a Lead track opens at the C of its 60");
    let lead = TrackId(2);
    let instrument = doc(&rig).track(lead).and_then(|track| track.instrument(0)).expect("a sound");
    let bass = PresetId("va/plucky-bass".to_owned());
    let events = rig.events(Action::ApplyPreset { instrument, preset: bass.clone() });
    assert_eq!(first_key(&events).or(Some(60)), Some(60), "the role decides, not the sound");

    let mut older = lp_model::Project::clone(&doc(&rig));
    for track in &mut older.tracks {
        if let TrackKind::Melodic { line, .. } = &mut track.kind {
            *line = None;
        }
    }
    let renamed = Arc::make_mut(older.instruments.get_mut(instrument.index()).expect("kept"));
    "Not a preset".clone_into(&mut renamed.name);
    let mut disk = crate::support::Disk::default();
    disk.files.insert("song-1.json".to_owned(), lp_model::to_json(&older).expect("saves"));
    let mut reopened = Rig::on(disk);
    reopened.act(Action::OpenSong { song: lp_editor::protocol::SongId(1) });
    reopened.act(Action::FocusTrack { track: lead });
    let events = reopened.events(Action::ApplyPreset { instrument, preset: bass });
    let first = first_key(&events).expect("keys");
    assert!((24..36).contains(&first), "a track with no role opens by its sound: {first}");
    let hollow = PresetId("fm/hollow-lead".to_owned());
    let events = reopened.events(Action::ApplyPreset { instrument, preset: hollow });
    let first = first_key(&events).expect("keys");
    assert!((60..72).contains(&first), "a lead sound opens high, not at {first}");
}

#[test]
fn an_octave_the_person_chose_stays_until_another_track_is_focused() {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    let events = rig.events(Action::ShiftOctave { by: 2 });
    let chosen = first_key(&events);
    let events = rig.events(Action::PutNote {
        track: BASS,
        step: 2,
        pitch: 24,
        velocity: None,
        gesture_id: None,
    });
    assert_eq!(first_key(&events).or(chosen), chosen);
    rig.act(Action::FocusTrack { track: DRUMS });
    let events = rig.events(Action::FocusTrack { track: BASS });
    assert_ne!(first_key(&events), chosen);
}

#[test]
fn turning_the_scale_lock_off_offers_every_note_everywhere() {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    let events = rig.events(Action::SetScaleLock { on: false });
    let keys = surface(&events).expect("a surface");
    let pitches: Vec<u8> = keys.pads.iter().map(|pad| pad.pitch).collect();
    assert_eq!(pitches, (21..37).collect::<Vec<u8>>());
    assert!(!keys.scale_lock && !keys.pads[1].in_scale);
    let offered = events.iter().find_map(|event| match event {
        Event::Pitches(pitches) => Some(pitches.pitches.iter().filter(|p| p.offered).count()),
        _ => None,
    });
    assert_eq!(offered, Some(128));
    assert_eq!(undo_steps(&mut rig), 0, "not an edit");
}

#[test]
fn the_octave_moves_the_keys_and_stops_at_the_ends() {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    let events = rig.events(Action::ShiftOctave { by: 1 });
    let first = surface(&events).and_then(|surface| surface.pads.first()).map(|pad| pad.pitch);
    assert_eq!(first, Some(33));
    let events = rig.events(Action::ShiftOctave { by: 100 });
    let top = surface(&events).expect("a surface");
    assert_eq!((top.octave, top.can_shift_up, top.can_shift_down), (4, false, true));
    assert_ne!(top.pads, []);
    let events = rig.events(Action::ShiftOctave { by: -128 });
    let bottom = surface(&events).expect("a surface");
    assert_eq!((bottom.octave, bottom.can_shift_up, bottom.can_shift_down), (-3, true, false));
    rig.act(Action::CloseSong);
    let events = rig.events(Action::OpenSong { song: SongId(1) });
    assert_eq!(surface(&events).map(|surface| surface.octave), Some(0));
}

#[test]
fn a_run_of_taps_sets_the_tempo_as_one_edit() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    let tap = |at_ms| Action::TapTempo { at_ms };
    rig.act(tap(1_000.0));
    assert_eq!(doc(&rig), before);
    rig.act(tap(1_500.0));
    assert_eq!(doc(&rig).tempo_cbpm, 12_000);
    rig.act(tap(1_990.0));
    rig.act(tap(2_480.0));
    let first_run = doc(&rig);
    assert_ne!(first_run.tempo_cbpm, 12_000);
    rig.act(tap(90_000.0));
    rig.act(tap(90_400.0));
    assert_eq!(doc(&rig).tempo_cbpm, 15_000);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), first_run);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    assert_eq!(rig.rejection(tap(f64::NAN)), Some(Reason::OutOfRange));
}

#[test]
fn an_instrument_names_its_preset_until_it_is_changed() {
    let mut rig = Rig::house();
    let preset = |events: &[Event]| {
        events.iter().rev().find_map(|event| match event {
            Event::Instrument(view) => Some(view.preset.clone()),
            _ => None,
        })
    };
    let instrument = InstrumentId(6);
    let warm = PresetId("va/warm-slow-pad".to_owned());
    let events = rig.events(Action::ApplyPreset { instrument, preset: warm.clone() });
    assert_eq!(preset(&events), Some(Some(warm.clone())));
    let address = ParamAddress::InstrumentShell { instrument, param: CUTOFF };
    let events = rig.events(turn(address, 0.123, 1));
    assert_eq!(preset(&events), Some(None));
    let events = rig.events(Action::Undo);
    assert_eq!(preset(&events), Some(Some(warm)));
}

fn instrument_view(events: &[Event]) -> Option<&lp_editor::protocol::InstrumentView> {
    events.iter().rev().find_map(|event| match event {
        Event::Instrument(view) => Some(view),
        _ => None,
    })
}

#[test]
fn a_new_engine_drops_the_old_presets_name_and_starts_from_its_own() {
    let mut rig = Rig::house();
    let instrument = InstrumentId(6);
    let plucky = PresetId("va/plucky-bass".to_owned());
    let events = rig.events(Action::ApplyPreset { instrument, preset: plucky.clone() });
    let view = instrument_view(&events).expect("the instrument");
    assert_eq!((view.name.as_str(), view.named_after.as_ref()), ("Plucky Bass", Some(&plucky)));

    let events = rig.events(Action::SetEngine { instrument, module: "lp.fm".to_owned() });
    let view = instrument_view(&events).expect("the instrument");
    assert_eq!(view.name, "Init");
    assert_eq!(view.named_after, Some(PresetId("fm/init".to_owned())));
    rig.act(Action::Undo);
    assert_eq!(
        rig.editor.project().map(|doc| doc.instruments[6].name.clone()),
        Some("Plucky Bass".to_owned())
    );
}

#[test]
fn a_changed_sound_still_names_the_preset_it_came_from() {
    let mut rig = Rig::house();
    let instrument = InstrumentId(6);
    let warm = PresetId("va/warm-slow-pad".to_owned());
    rig.act(Action::ApplyPreset { instrument, preset: warm.clone() });
    let address = ParamAddress::InstrumentShell { instrument, param: CUTOFF };
    let events = rig.events(turn(address, 0.123, 1));
    let view = instrument_view(&events).expect("the instrument");
    assert_eq!((view.preset.as_ref(), view.named_after.as_ref()), (None, Some(&warm)));
}

#[test]
fn the_catalog_lists_the_pages_that_apply_to_each_engine() {
    let mut rig = Rig::new();
    let events = rig.events(Action::Start);
    let catalog = events.iter().find_map(|event| match event {
        Event::Catalog(catalog) => Some(catalog),
        _ => None,
    });
    let catalog = catalog.expect("a catalog");
    let pages = |id: &str| -> Vec<(String, PageOwner)> {
        let module = catalog.modules.iter().find(|module| module.id == id);
        module.map_or_else(Vec::new, |module| {
            module.pages.iter().map(|page| (page.name.clone(), page.owner)).collect()
        })
    };
    let shell = |id: &str| -> Vec<String> {
        let mut names: Vec<String> = pages(id)
            .into_iter()
            .filter(|(_, owner)| *owner == PageOwner::Shell)
            .map(|(name, _)| name)
            .collect();
        names.dedup();
        names
    };
    assert_eq!(shell("lp.va"), ["Filter", "Envelope", "Voice"]);
    assert_eq!(shell("lp.drum"), ["Filter", "Voice"], "a drum shapes its own loudness");
    assert_eq!(shell("lp.reverb"), Vec::<String>::new());
    assert_eq!(pages("lp.drum")[0], ("Hit".to_owned(), PageOwner::Module));
}

#[test]
fn every_parameter_is_reached_through_pages_of_at_most_four_controls() {
    let mut rig = Rig::new();
    let events = rig.events(Action::Start);
    let catalog = events.iter().find_map(|event| match event {
        Event::Catalog(catalog) => Some(catalog),
        _ => None,
    });
    let catalog = catalog.expect("a catalog");
    let built_in = [&catalog.eq, &catalog.lfo, &catalog.envelope];
    for module in catalog.modules.iter().chain(built_in) {
        let mut reached: Vec<ParamId> =
            module.params.iter().filter(|param| param.main).map(|param| param.param).collect();
        assert!(reached.len() <= 4, "{} has at most four main controls", module.id);
        for page in module.pages.iter().filter(|page| page.owner == PageOwner::Module) {
            assert!(
                (1..=4).contains(&page.params.len()),
                "{} page {} part {} holds one to four controls",
                module.id,
                page.name,
                page.part
            );
            reached.extend(&page.params);
        }
        reached.sort_unstable();
        let mut all: Vec<ParamId> = module.params.iter().map(|param| param.param).collect();
        all.sort_unstable();
        assert_eq!(reached, all, "every parameter of {} is on exactly one page", module.id);
    }
    for page in catalog.modules.iter().flat_map(|module| &module.pages) {
        assert!((1..=4).contains(&page.params.len()), "shell page {} fits four", page.name);
    }
}

#[test]
fn a_stage_too_large_for_one_page_is_split_into_balanced_parts_in_order() {
    let mut rig = Rig::new();
    let events = rig.events(Action::Start);
    let catalog = events.iter().find_map(|event| match event {
        Event::Catalog(catalog) => Some(catalog),
        _ => None,
    });
    let catalog = catalog.expect("a catalog");
    let va = catalog.modules.iter().find(|module| module.id == "lp.va").expect("lp.va");
    let filter: Vec<(u8, u8, Vec<String>)> = va
        .pages
        .iter()
        .filter(|page| page.name == "Filter")
        .map(|page| {
            let names = page.params.iter().map(|id| {
                let param = catalog.shell.params.iter().find(|param| param.param == *id);
                param.map_or_else(String::new, |param| param.name.clone())
            });
            (page.part, page.parts, names.collect())
        })
        .collect();
    assert_eq!(
        filter,
        [
            (0, 2, vec!["Filter".to_owned(), "Cutoff".to_owned(), "Resonance".to_owned()]),
            (1, 2, vec!["Key track".to_owned(), "Drive".to_owned()]),
        ]
    );
    let oscillators = va.pages.iter().find(|page| page.name == "Oscillators").expect("a page");
    let main_on_it = oscillators
        .params
        .iter()
        .any(|id| va.params.iter().any(|param| param.param == *id && param.main));
    assert!(!main_on_it, "the first page's controls are not repeated on a further page");
}

#[test]
fn a_track_that_does_not_fit_says_what_is_full() {
    let mut rig = Rig::house();
    for _ in 0..6 {
        assert_eq!(rig.rejection(Action::AddTrack { role: TrackRole::Drums }), None);
    }
    assert!(doc(&rig).instruments.len() < 64);
    assert_eq!(
        rig.rejection(Action::AddTrack { role: TrackRole::Drums }),
        Some(Reason::LimitReached { limit: Limit::Instruments })
    );
}

#[test]
fn the_play_surface_is_empty_without_a_focused_track() {
    let mut rig = Rig::new();
    let events = rig.events(Action::Start);
    let home = surface(&events).expect("a surface");
    assert_eq!((home.track, home.pads.len()), (None, 0));
    rig.act(Action::NewSong);
    let events = rig.events(Action::Start);
    let new = surface(&events).expect("a surface");
    assert_eq!((new.track, new.pads.len()), (Some(TrackId(0)), 8));
    let events = rig.events(Action::RemoveTrack { track: TrackId(0) });
    assert!(
        surface(&events).is_some_and(|surface| surface.track.is_none() && surface.pads.is_empty())
    );
    let events = rig.events(Action::AddTrack { role: TrackRole::Drums });
    assert!(surface(&events).is_some_and(|surface| surface.pads.len() == 8));
}
