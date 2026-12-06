use lp_editor::protocol::{Action, GestureId, ParamAddress, Reason};
use lp_engine::command::{self as cmd, ParamPlace, SetParam};
use lp_engine::params::{CUTOFF, MIX_PAN};
use lp_engine::reply::{ParamStamp, Reply};
use lp_model::{InstrumentId, Lock, LockMode, ParamId, ParamTarget, TrackId};

use crate::support::Rig;

const BASS: TrackId = TrackId(1);
const ROW_START: u64 = 1_000_000;

fn recording() -> Rig {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    rig.act(Action::SetRecordArm { armed: true });
    rig
}

fn bass(rig: &Rig) -> InstrumentId {
    rig.editor.project().expect("open").tracks[BASS.index()].instrument(0).expect("a bass")
}

fn bass_steps(rig: &Rig) -> Vec<u16> {
    rig.editor.project().expect("open").clips[1].lanes[0].keys().copied().collect()
}

fn cutoff_of(rig: &Rig) -> f32 {
    let project = rig.editor.project().expect("open");
    let shell = &project.instrument(bass(rig)).expect("the bass").shell;
    shell.get(&ParamId::from(CUTOFF)).copied().unwrap_or(1.0)
}

fn locks(rig: &Rig, clip: usize) -> Vec<(u16, Lock)> {
    let project = rig.editor.project().expect("open");
    let lanes = project.clips[clip].lanes.iter();
    let mut found: Vec<(u16, Lock)> = lanes
        .flat_map(|lane| {
            lane.iter().flat_map(|(at, step)| step.locks.iter().map(|lock| (*at, *lock)))
        })
        .collect();
    found.sort_by_key(|(at, _)| *at);
    found
}

fn turn(rig: &mut Rig, place: ParamPlace, address: ParamAddress, value: f32, tick: u64) {
    rig.act(Action::SetParam { address, value, gesture_id: Some(GestureId(7)) });
    let set = SetParam { place, param: param_of(address), value };
    let stamp = ParamStamp::new(set, ROW_START + tick, ROW_START, cmd::PatternId(0));
    let mut record = Vec::new();
    Reply::ParamStamp(stamp).encode(&mut record);
    let output = rig.editor.engine_reply(&record);
    rig.disk.serve(&mut rig.editor, output);
}

fn param_of(address: ParamAddress) -> lp_module::ParamId {
    match address {
        ParamAddress::InstrumentShell { param, .. }
        | ParamAddress::TrackMix { param, .. }
        | ParamAddress::MasterEq { param } => param.into(),
        _ => lp_module::ParamId(0),
    }
}

fn turn_cutoff(rig: &mut Rig, value: f32, tick: u64) {
    let instrument = bass(rig);
    let place = ParamPlace::InstrumentShell(cmd::InstrumentId(instrument.0));
    let address = ParamAddress::InstrumentShell { instrument, param: CUTOFF.into() };
    turn(rig, place, address, value, tick);
}

fn tick_of(step: u16) -> u64 {
    u64::from(step) * 240
}

#[test]
fn a_knob_turned_while_recording_leaves_gliding_locks_on_the_steps_it_passed() {
    let mut rig = recording();
    let steps = bass_steps(&rig);
    assert!(steps.len() >= 3, "the house bass has steps");
    let before = cutoff_of(&rig);
    turn_cutoff(&mut rig, 0.30, tick_of(steps[0]) + 10);
    turn_cutoff(&mut rig, 0.35, tick_of(steps[0]) + 100);
    turn_cutoff(&mut rig, 0.50, tick_of(steps[1]) + 110);
    turn_cutoff(&mut rig, 0.70, tick_of(steps[2]) + 5);
    let written: Vec<(u16, f32, bool)> =
        locks(&rig, 1).iter().map(|(at, lock)| (*at, lock.value, lock.ramp)).collect();
    assert_eq!(
        written,
        [(steps[0], 0.30, true), (steps[1], 0.50, true), (steps[2], 0.70, false)],
        "each step keeps the value the knob had when the song reached it, and glides to the next"
    );
    let (_, lock) = locks(&rig, 1)[0];
    assert_eq!((lock.target, lock.mode), (ParamTarget::Shell, LockMode::Absolute));
    assert_eq!(cutoff_of(&rig), before, "the knob's own value is not what was recorded");

    rig.act(Action::Undo);
    assert_eq!(locks(&rig, 1), [], "one take is one undo");
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo), "and it was the only one");
}

#[test]
fn a_knob_turned_between_steps_lands_on_the_step_still_in_force() {
    let mut rig = recording();
    let steps = bass_steps(&rig);
    turn_cutoff(&mut rig, 0.4, tick_of(steps[1]) - 1);
    assert_eq!(locks(&rig, 1)[0].0, steps[0]);
    let mut early = recording();
    if steps[0] > 0 {
        turn_cutoff(&mut early, 0.4, 0);
        let last = *steps.last().expect("steps");
        assert_eq!(locks(&early, 1)[0].0, last, "before the first step, the last one still sounds");
    }
}

#[test]
fn nothing_is_written_unless_recording() {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    turn_cutoff(&mut rig, 0.3, 10);
    assert_eq!(locks(&rig, 1), []);
    assert_eq!(cutoff_of(&rig), 0.3, "it is an ordinary knob turn");
}

#[test]
fn a_mix_knob_writes_on_whichever_step_of_the_track_sounded_last() {
    let mut rig = recording();
    let address = ParamAddress::TrackMix { track: TrackId(0), param: MIX_PAN.into() };
    turn(&mut rig, ParamPlace::TrackMix(cmd::TrackId(0)), address, 0.2, 4 * 240 + 3);
    let written = locks(&rig, 0);
    let [(at, lock)] = written[..] else { panic!("one lock: {written:?}") };
    assert!(at <= 4, "a step at or before the fifth sixteenth");
    assert_eq!((lock.target, lock.value), (ParamTarget::TrackMix, 0.2));
}

#[test]
fn a_knob_no_step_can_hold_is_only_turned() {
    let mut rig = recording();
    let address = ParamAddress::MasterEq { param: ParamId(1) };
    turn(&mut rig, ParamPlace::MasterEq, address, 0.9, 10);
    assert_eq!(locks(&rig, 0), []);
    assert_eq!(locks(&rig, 1), []);
}

#[test]
fn the_sound_is_placed_where_it_was_heard_not_where_it_was_sent() {
    let mut rig = recording();
    let steps = bass_steps(&rig);
    rig.act(Action::SetOutputLatency { frames: 4_800 });
    turn_cutoff(&mut rig, 0.4, tick_of(steps[1]) + 100);
    assert_eq!(locks(&rig, 1)[0].0, steps[0], "a tenth of a second is 192 ticks at 120");
}

#[test]
fn the_engine_hears_the_turned_knob_until_the_take_ends_then_the_written_value() {
    let mut rig = recording();
    let before = cutoff_of(&rig);
    let instrument = bass(&rig);
    let place = ParamPlace::InstrumentShell(cmd::InstrumentId(instrument.0));
    let address = ParamAddress::InstrumentShell { instrument, param: CUTOFF.into() };
    let cutoffs = |commands: &[cmd::Command]| -> Vec<f32> {
        let sets = commands.iter().filter_map(|command| match command {
            cmd::Command::SetParam(set) if set.place == place && set.param == CUTOFF => {
                Some(set.value)
            }
            _ => None,
        });
        sets.collect()
    };
    let turned = rig.commands(Action::SetParam { address, value: 0.3, gesture_id: None });
    assert_eq!(cutoffs(&turned), [0.3]);
    let stopped = rig.commands(Action::Stop);
    assert_eq!(cutoffs(&stopped), [before]);
    assert_eq!(cutoff_of(&rig), before);
}

#[test]
fn a_turn_on_a_swung_step_lands_on_the_step_that_is_sounding() {
    let mut rig = recording();
    let steps = bass_steps(&rig);
    let project = rig.editor.project().expect("open");
    let delay = u64::from(project.patterns[0].swing.delay_ticks);
    let swung = steps.iter().copied().find(|step| step % 2 == 1).expect("an off-beat bass step");
    assert!(delay > 20, "the house loop swings");
    turn_cutoff(&mut rig, 0.4, tick_of(swung) + delay / 2);
    let before = locks(&rig, 1)[0].0;
    assert!(before < swung, "half way through the delay the step has not sounded yet");
    let mut later = recording();
    turn_cutoff(&mut later, 0.4, tick_of(swung) + delay + 2);
    assert_eq!(locks(&later, 1)[0].0, swung, "once it sounds, it holds the lock");
}
