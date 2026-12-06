use lp_model::TrackRole;
use std::sync::Arc;

use lp_editor::protocol::{Action, Event, GestureId, ParamAddress, Reason};
use lp_model::{LockMode, ParamId, ParamTarget, Project, RowId, TrackId};

use crate::support::{Rig, rejection};

const DRUMS: TrackId = TrackId(0);
const BASS: TrackId = TrackId(1);
const KICK: RowId = RowId(0);

fn doc(rig: &Rig) -> Arc<Project> {
    rig.editor.project().cloned().expect("a song is open")
}

fn cancel(gesture: u32) -> Action {
    Action::CancelGesture { gesture_id: GestureId(gesture) }
}

fn erase(step: u16, gesture: u32) -> Action {
    Action::ClearStep { track: DRUMS, row: KICK, step, gesture_id: Some(GestureId(gesture)) }
}

fn paint(step: u16, gesture: u32) -> Action {
    Action::PutStep {
        track: DRUMS,
        row: KICK,
        step,
        velocity: None,
        gesture_id: Some(GestureId(gesture)),
    }
}

fn accent(step: u16, velocity: f32, gesture: u32) -> Action {
    Action::SetStepVelocity {
        track: DRUMS,
        row: KICK,
        step,
        pitch: None,
        velocity,
        gesture_id: Some(GestureId(gesture)),
    }
}

fn pan(value: f32, gesture: u32) -> Action {
    Action::SetParam {
        address: ParamAddress::TrackMix { track: BASS, param: ParamId(1) },
        value,
        gesture_id: Some(GestureId(gesture)),
    }
}

fn lock(step: u16) -> Action {
    Action::WriteLock {
        track: DRUMS,
        row: KICK,
        step,
        target: ParamTarget::Shell,
        param: ParamId(1),
        value: 0.5,
        mode: LockMode::Absolute,
        gesture_id: None,
    }
}

#[test]
fn cancelling_the_newest_gesture_restores_everything_it_touched() {
    let mut rig = Rig::house();
    rig.act(lock(4));
    let before = doc(&rig);
    for step in [4, 8] {
        rig.act(erase(step, 1));
    }
    let (events, commands) = rig.act(cancel(1));
    assert_eq!(doc(&rig), before, "the lock is back too");
    assert!(events.iter().any(|event| matches!(event, Event::Clip(_))));
    assert_ne!(commands, []);
    assert_eq!(rig.rejection(Action::Redo), Some(Reason::NothingToRedo));
    rig.act(Action::Undo);
    assert_ne!(doc(&rig), before, "undo reaches the edit before the gesture");
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
}

#[test]
fn a_cancelled_gesture_does_nothing_more() {
    let mut rig = Rig::house();
    rig.act(pan(0.2, 1));
    rig.act(cancel(1));
    let after = doc(&rig);
    let late = pan(0.3, 1);
    assert_eq!(rig.editor.fast_path(&late), b"");
    assert_eq!(rig.rejection(late), Some(Reason::GestureCancelled));
    assert_eq!(rig.rejection(cancel(1)), None);
    assert!(Arc::ptr_eq(&doc(&rig), &after));
    rig.act(cancel(2));
    assert_eq!(rig.rejection(pan(0.3, 2)), Some(Reason::GestureCancelled), "even before it began");
}

#[test]
fn cancelling_an_unknown_gesture_changes_nothing_and_is_not_refused() {
    let mut rig = Rig::house();
    rig.act(pan(0.2, 1));
    let before = doc(&rig);
    assert_eq!(rig.rejection(cancel(99)), None);
    assert!(Arc::ptr_eq(&doc(&rig), &before));
    let mut home = Rig::new();
    assert_eq!(home.rejection(cancel(99)), None);
}

#[test]
fn cancelling_one_of_several_gestures_at_once_keeps_all_of_the_others() {
    let interleaved = |rig: &mut Rig| {
        for (step, value) in [(1, 0.2), (2, 0.3), (3, 0.4)] {
            rig.act(paint(step, 1));
            rig.act(pan(value, 2));
            rig.act(accent(8, value, 3));
        }
    };
    for cancelled in 1..=3 {
        let mut rig = Rig::house();
        let start = doc(&rig);
        interleaved(&mut rig);
        assert_eq!(rig.rejection(cancel(cancelled)), None);
        let mut others = Rig::house();
        for (step, value) in [(1, 0.2), (2, 0.3), (3, 0.4)] {
            let actions = [paint(step, 1), pan(value, 2), accent(8, value, 3)];
            for (action, gesture) in actions.into_iter().zip(1..) {
                if gesture != cancelled {
                    others.act(action);
                }
            }
        }
        assert_eq!(doc(&rig), doc(&others), "{cancelled}");
        rig.act(Action::Undo);
        others.act(Action::Undo);
        assert_eq!(doc(&rig), doc(&others), "{cancelled}");
        rig.act(Action::Undo);
        assert_eq!(doc(&rig), start, "{cancelled}");
        assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
    }
}

#[test]
fn the_other_gestures_go_on_after_one_is_cancelled() {
    let mut rig = Rig::house();
    let start = doc(&rig);
    rig.act(paint(1, 1));
    rig.act(pan(0.2, 2));
    rig.act(cancel(1));
    rig.act(pan(0.3, 2));
    rig.act(pan(0.4, 2));
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), start, "still one entry");
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
}

#[test]
fn a_gesture_is_taken_back_from_under_later_edits_of_any_kind() {
    let mut rig = Rig::house();
    rig.act(paint(1, 1));
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    rig.act(Action::DuplicatePattern { pattern: lp_model::PatternId(0) });
    assert_eq!(rig.rejection(cancel(1)), None);
    let mut without = Rig::house();
    without.act(Action::AddTrack { role: TrackRole::Lead });
    without.act(Action::DuplicatePattern { pattern: lp_model::PatternId(0) });
    assert_eq!(doc(&rig), doc(&without));
}

#[test]
fn a_gesture_split_by_another_edit_is_taken_back_whole() {
    let mut rig = Rig::house();
    rig.act(pan(0.2, 1));
    rig.act(Action::SetTempo { cbpm: 9_000, gesture_id: None });
    rig.act(pan(0.3, 1));
    assert_eq!(rig.rejection(cancel(1)), None);
    let mut without = Rig::house();
    without.act(Action::SetTempo { cbpm: 9_000, gesture_id: None });
    assert_eq!(doc(&rig), doc(&without));
}

#[test]
fn a_gesture_later_edits_build_on_is_refused_and_everything_stays() {
    let mut rig = Rig::house();
    rig.act(paint(1, 1));
    rig.act(lock(1));
    let before = doc(&rig);
    let events = rig.events(cancel(1));
    assert_eq!(rejection(&events), Some(Reason::GestureEntangled));
    let named = events.iter().any(|event| {
        matches!(event, Event::Rejected(refused) if refused.gesture_id == Some(GestureId(1)))
    });
    assert!(named);
    assert!(Arc::ptr_eq(&doc(&rig), &before));
    rig.act(Action::Undo);
    assert_eq!(rig.rejection(cancel(1)), None, "with the lock undone it is free");
}

#[test]
fn a_gesture_whose_beginning_is_no_longer_remembered_is_refused() {
    let mut rig = Rig::house();
    rig.act(pan(0.2, 1));
    for edit in 0..200 {
        rig.act(Action::SetTempo { cbpm: 5_000 + edit, gesture_id: None });
    }
    assert_eq!(rig.rejection(cancel(1)), Some(Reason::GestureEntangled));
}

#[test]
fn notes_recorded_during_a_cancelled_gesture_stay() {
    let mut rig = Rig::house();
    rig.act(Action::SetRecordArm { armed: true });
    rig.act(pan(0.2, 1));
    let stamp = lp_engine::reply::NoteStamp {
        track: lp_engine::command::TrackId(0),
        row: lp_engine::command::RowId(0),
        pitch: 36,
        velocity: 90,
        tick: 240,
        row_start: 0,
        pattern: lp_engine::command::PatternId(0),
        playing: 1,
    };
    let start = doc(&Rig::house());
    rig.editor.engine_reply(&crate::support::note_stamp_record(&stamp));
    let with_both = doc(&rig);
    rig.act(cancel(1));
    let after = doc(&rig);
    assert_eq!(after.clips, with_both.clips);
    assert_eq!(after.tracks, start.tracks);
}

#[test]
fn a_gesture_older_than_the_history_still_goes_on_under_newer_ones() {
    let mut rig = Rig::house();
    rig.act(paint(1, 1));
    for gesture in 2..210 {
        rig.act(pan(f32::from(u8::try_from(gesture).unwrap_or(0)) / 255.0, gesture));
    }
    rig.act(paint(3, 1));
    let painted = |rig: &Rig| {
        let project = doc(rig);
        let clip = project.patterns[0].clips[0].and_then(|id| project.clip(id)).cloned();
        clip.is_some_and(|clip| clip.lanes[0].contains_key(&3))
    };
    for _ in 0..200 {
        rig.act(Action::Undo);
        assert!(painted(&rig));
    }
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
    assert_eq!(rig.rejection(cancel(1)), Some(Reason::GestureEntangled));
}
