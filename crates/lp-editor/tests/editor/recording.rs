use lp_editor::Output;
use lp_editor::protocol::{Action, Event};
use lp_engine::command::{self, Command, SetRecord};
use lp_engine::reply::NoteStamp;
use lp_model::TrackRole;
use lp_model::{Note, PatternId};

use crate::support::{Rig, note_stamp_record};

const KIT: u8 = 0;
const SYNTH: u8 = 1;
const BAR: u64 = 3_840;

fn armed(quantise: u8) -> Rig {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig.act(Action::NewSong);
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    rig.act(Action::SetQuantise { amount: quantise });
    rig.act(Action::SetRecordArm { armed: true });
    rig.act(Action::Play);
    rig
}

fn stamp(track: u8, pitch: u8, velocity: u8, tick: u64) -> NoteStamp {
    NoteStamp {
        track: command::TrackId(track),
        row: command::RowId(0),
        pitch,
        velocity,
        tick: tick + 1_000_000,
        row_start: 1_000_000,
        pattern: command::PatternId(0),
        playing: 1,
    }
}

fn send(rig: &mut Rig, stamps: &[NoteStamp]) -> Output {
    let records: Vec<u8> = stamps.iter().flat_map(note_stamp_record).collect();
    rig.editor.engine_reply(&records)
}

fn notes(rig: &Rig, track: usize) -> Vec<(u16, Note)> {
    let Some(doc) = rig.editor.project() else { return Vec::new() };
    let Some(clip) = doc.patterns[0].clips[track].and_then(|id| doc.clip(id)) else {
        return Vec::new();
    };
    clip.lanes[0]
        .iter()
        .flat_map(|(step, at)| at.notes.iter().map(move |note| (*step, *note)))
        .collect()
}

fn hit(rig: &Rig) -> Option<(u16, i16, u8)> {
    notes(rig, 0).first().map(|(step, note)| (*step, note.offset_ticks, note.velocity))
}

#[test]
fn kit_hits_land_by_quantise_amount() {
    let cases = [
        (0, 250, (1, 10)),
        (50, 250, (1, 5)),
        (100, 250, (1, 0)),
        (0, 470, (2, -10)),
        (25, 440, (2, -30)),
        (100, 3_830, (0, 0)),
        (0, 3_830, (0, -10)),
        (100, BAR + 490, (2, 0)),
    ];
    for (amount, tick, (step, offset)) in cases {
        let mut rig = armed(amount);
        send(&mut rig, &[stamp(KIT, 36, 77, tick)]);
        assert_eq!(hit(&rig), Some((step, offset, 77)), "{amount}% at {tick}");
    }
}

#[test]
fn a_recorded_hit_reaches_the_ui_the_engine_and_undo() {
    let mut rig = armed(100);
    let output = send(&mut rig, &[stamp(KIT, 36, 100, 0)]);
    assert!(output.events.iter().any(|event| matches!(event, Event::Clip(_))));
    assert_ne!(output.engine_commands, b"");
    rig.act(Action::Undo);
    assert_eq!(hit(&rig), None);
}

#[test]
fn melodic_notes_are_written_on_release_with_the_length_they_were_held() {
    let mut rig = armed(100);
    send(&mut rig, &[stamp(SYNTH, 60, 90, 10), stamp(SYNTH, 64, 80, 20)]);
    assert_eq!(notes(&rig, 1), []);
    send(&mut rig, &[stamp(SYNTH, 64, 0, 520)]);
    send(&mut rig, &[stamp(SYNTH, 60, 0, 1_210)]);
    let held: Vec<(u16, u8, u8, u32)> = notes(&rig, 1)
        .into_iter()
        .map(|(step, n)| (step, n.pitch, n.velocity, n.gate_ticks))
        .collect();
    assert_eq!(held, [(0, 64, 80, 500), (0, 60, 90, 1_200)]);
}

#[test]
fn a_note_held_across_the_loop_keeps_its_real_length() {
    let mut rig = armed(100);
    send(&mut rig, &[stamp(SYNTH, 60, 90, BAR - 240), stamp(SYNTH, 60, 0, BAR + 240)]);
    let written: Vec<(u16, u32)> =
        notes(&rig, 1).into_iter().map(|(step, n)| (step, n.gate_ticks)).collect();
    assert_eq!(written, [(15, 480)]);
}

#[test]
fn striking_a_held_note_again_ends_the_first_one() {
    let mut rig = armed(100);
    send(&mut rig, &[stamp(SYNTH, 60, 90, 0), stamp(SYNTH, 60, 91, 480), stamp(SYNTH, 60, 0, 720)]);
    let written: Vec<(u16, u8, u32)> =
        notes(&rig, 1).into_iter().map(|(step, n)| (step, n.velocity, n.gate_ticks)).collect();
    assert_eq!(written, [(0, 90, 480), (2, 91, 240)]);
}

#[test]
fn output_latency_is_taken_off() {
    let mut rig = armed(100);
    rig.act(Action::SetOutputLatency { frames: 4_800 });
    send(&mut rig, &[stamp(KIT, 36, 100, 480 + 192)]);
    assert_eq!(hit(&rig), Some((2, 0, 100)));
    let mut rig = armed(0);
    rig.act(Action::SetOutputLatency { frames: 4_800 });
    send(&mut rig, &[stamp(KIT, 36, 100, 100)]);
    assert_eq!(hit(&rig), Some((0, -92, 100)), "played before the first beat");
}

#[test]
fn playing_along_with_swing_lands_on_the_grid() {
    let mut rig = armed(0);
    rig.act(Action::SetSwing { pattern: PatternId(0), percent: 67, gesture_id: None });
    send(&mut rig, &[stamp(KIT, 36, 100, 320), stamp(SYNTH, 60, 100, 320)]);
    send(&mut rig, &[stamp(SYNTH, 60, 0, 480)]);
    assert_eq!(hit(&rig), Some((1, 0, 100)));
    let gates: Vec<u32> = notes(&rig, 1).iter().map(|(_, n)| n.gate_ticks).collect();
    assert_eq!(gates, [240], "the engine swings the end of the note too");
}

#[test]
fn nothing_is_recorded_unless_armed_and_playing_in_a_known_pattern() {
    let mut rig = armed(100);
    let stopped = NoteStamp { playing: 0, ..stamp(KIT, 36, 100, 0) };
    let elsewhere = NoteStamp { pattern: command::PatternId(9), ..stamp(KIT, 36, 100, 0) };
    let no_row = NoteStamp { row: command::RowId(15), ..stamp(KIT, 36, 100, 0) };
    let no_track = NoteStamp { track: command::TrackId(200), ..stamp(KIT, 36, 100, 0) };
    let absurd = NoteStamp { tick: u64::MAX, row_start: 0, ..stamp(KIT, 36, 100, 0) };
    send(&mut rig, &[stopped, elsewhere, no_row, no_track, absurd]);
    rig.act(Action::SetRecordArm { armed: false });
    send(&mut rig, &[stamp(KIT, 36, 100, 0)]);
    assert_eq!(hit(&rig), None);
}

#[test]
fn arming_tells_the_engine_to_hold_back_what_was_just_played() {
    let mut rig = armed(100);
    let commands = rig.commands(Action::SetRecordArm { armed: false });
    assert_eq!(commands, [Command::SetRecord(SetRecord { armed: 0, window: 240 })]);
}

#[test]
fn stamps_from_anywhere_in_time_never_stop_the_editor() {
    let ends = [0, 1, 1 << 62, (1 << 63) - 1, 1 << 63, u64::MAX];
    for row_start in ends {
        for on in ends {
            for off in ends {
                let mut rig = armed(50);
                rig.act(Action::SetSwing { pattern: PatternId(0), percent: 100, gesture_id: None });
                let at =
                    |tick, velocity| NoteStamp { tick, row_start, ..stamp(SYNTH, 60, velocity, 0) };
                send(&mut rig, &[at(on, 100), at(off, 0)]);
                let gates = notes(&rig, 1).into_iter().map(|(_, note)| note.gate_ticks);
                assert!(gates.into_iter().all(|gate| gate > 0));
            }
        }
    }
}

#[test]
fn a_note_still_held_when_recording_ends_is_not_recorded() {
    let endings: [&[Action]; 4] = [
        &[Action::Stop],
        &[Action::SetRecordArm { armed: false }],
        &[Action::Stop, Action::Play],
        &[Action::SetRecordArm { armed: false }, Action::SetRecordArm { armed: true }],
    ];
    for ending in endings {
        let mut rig = armed(100);
        send(&mut rig, &[stamp(SYNTH, 60, 90, 0)]);
        for action in ending {
            rig.act(action.clone());
        }
        send(&mut rig, &[stamp(SYNTH, 60, 0, 500_000)]);
        assert_eq!(notes(&rig, 1), [], "{ending:?}");
    }
    let mut rig = armed(100);
    send(&mut rig, &[stamp(SYNTH, 60, 90, 0)]);
    let stopped = NoteStamp { playing: 0, ..stamp(SYNTH, 60, 0, 500) };
    send(&mut rig, &[stopped]);
    assert_eq!(notes(&rig, 1), [], "the engine had already stopped");
}

#[test]
fn one_take_is_one_undo_entry_and_the_next_take_another() {
    let mut rig = armed(100);
    let empty = rig.editor.project().cloned();
    for step in 0..4 {
        send(&mut rig, &[stamp(KIT, 36, 100, step * 240)]);
    }
    let first_take = rig.editor.project().cloned();
    rig.act(Action::Stop);
    rig.act(Action::Play);
    for step in 4..8 {
        send(&mut rig, &[stamp(KIT, 36, 100, step * 240)]);
    }
    assert_eq!(notes(&rig, 0).len(), 8);
    rig.act(Action::Undo);
    assert_eq!(rig.editor.project().cloned(), first_take);
    rig.act(Action::Undo);
    assert_eq!(rig.editor.project().cloned(), empty);
    rig.act(Action::Redo);
    assert_eq!(rig.editor.project().cloned(), first_take);
}

#[test]
fn edits_made_during_a_take_undo_on_their_own_and_leave_the_take_whole() {
    let mut rig = armed(100);
    let empty = rig.editor.project().cloned();
    send(&mut rig, &[stamp(KIT, 36, 100, 0)]);
    rig.act(Action::SetTempo { cbpm: 9_000, gesture_id: None });
    send(&mut rig, &[stamp(KIT, 36, 100, 240)]);
    rig.act(Action::SetTempo { cbpm: 8_000, gesture_id: None });
    send(&mut rig, &[stamp(KIT, 36, 100, 480)]);
    let tempo = |rig: &Rig| rig.editor.project().map(|project| project.tempo_cbpm);
    rig.act(Action::Undo);
    assert_eq!((tempo(&rig), notes(&rig, 0).len()), (Some(9_000), 3));
    rig.act(Action::Undo);
    assert_eq!((tempo(&rig), notes(&rig, 0).len()), (Some(12_000), 3));
    rig.act(Action::Undo);
    assert_eq!(rig.editor.project().cloned(), empty);
}

#[test]
fn notes_recorded_after_undoing_a_later_edit_still_belong_to_the_take() {
    let mut rig = armed(100);
    let empty = rig.editor.project().cloned();
    send(&mut rig, &[stamp(KIT, 36, 100, 0)]);
    rig.act(Action::SetTempo { cbpm: 9_000, gesture_id: None });
    rig.act(Action::Undo);
    send(&mut rig, &[stamp(KIT, 36, 100, 240)]);
    assert_eq!(notes(&rig, 0).len(), 2);
    rig.act(Action::Undo);
    assert_eq!(rig.editor.project().cloned(), empty);
}
