use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{RELEASE, SUSTAIN};

fn ringing() -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[shell(0, RELEASE, 0.9), shell(0, SUSTAIN, 1.0)]);
    rig.run(256);
    rig
}

fn voices(rig: &mut Rig) -> u32 {
    rig.run(4_800);
    rig.last().active_voices
}

fn play_and_let_go(rig: &mut Rig, pitches: &[u8], velocity: u8) {
    for pitch in pitches {
        let note = LiveNoteOn { track: TrackId(0), row: RowId(0), pitch: *pitch, velocity };
        rig.send(&[Command::LiveNoteOn(note)]);
    }
    rig.run(2_400);
    for pitch in pitches {
        rig.send(&[live_off(0, 0, *pitch)]);
    }
}

#[test]
fn the_load_the_host_measures_is_reported_and_nothing_is_culled_below_the_limit() {
    let mut rig = ringing();
    play_and_let_go(&mut rig, &[40, 44, 47], 100);
    rig.send(&[live_on(0, 0, 60)]);
    rig.audio.set_load(0.55);
    assert_eq!(voices(&mut rig), 4);
    assert!(({ rig.last().load } - 0.55).abs() < 1.0e-6);
    for nonsense in [f32::NAN, f32::INFINITY, -1.0] {
        rig.audio.set_load(nonsense);
        rig.run(64);
    }
    assert_eq!(voices(&mut rig), 4);
}

#[test]
fn an_overloaded_engine_lets_released_voices_go_quietest_first() {
    let mut rig = ringing();
    play_and_let_go(&mut rig, &[40], 127);
    play_and_let_go(&mut rig, &[47], 20);
    assert_eq!(voices(&mut rig), 2);
    let before = loudness(&rig.run(2_400));
    rig.audio.set_load(0.9);
    rig.run(256);
    rig.audio.set_load(0.5);
    assert_eq!(voices(&mut rig), 1, "one report over the limit lets one voice go");
    let after = loudness(&rig.run(2_400));
    assert!(after > 0.7 * before, "the loud one is still ringing: {before} then {after}");
}

#[test]
fn held_voices_stay_while_the_load_is_only_high() {
    let mut rig = ringing();
    play_and_let_go(&mut rig, &[40, 47], 100);
    rig.send(&[live_on(0, 0, 60), live_on(0, 0, 64)]);
    assert_eq!(voices(&mut rig), 4);
    for _ in 0..80 {
        rig.audio.set_load(0.95);
        rig.run(128);
    }
    assert_eq!(voices(&mut rig), 2);
}

#[test]
fn past_full_load_held_voices_go_too_oldest_first_and_only_now_and_then() {
    let mut rig = ringing();
    for pitch in [48, 52, 55, 59] {
        rig.send(&[live_on(0, 0, pitch)]);
        rig.run(1_200);
    }
    rig.audio.set_load(1.2);
    rig.run(128);
    rig.audio.set_load(1.2);
    rig.run(128);
    rig.audio.set_load(0.3);
    assert_eq!(voices(&mut rig), 3, "two reports close together cost one voice");
    for _ in 0..400 {
        rig.audio.set_load(1.2);
        rig.run(128);
    }
    rig.audio.set_load(0.3);
    assert_eq!(voices(&mut rig), 0, "an engine that stays over full sheds everything");
}

#[test]
fn an_engine_that_is_never_told_its_load_never_culls() {
    let mut rig = ringing();
    play_and_let_go(&mut rig, &[40, 44, 47, 52], 100);
    assert_eq!(voices(&mut rig), 4);
    assert_eq!({ rig.last().load }, 0.0);
}
