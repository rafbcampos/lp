use lp_editor::protocol::{Action, GestureId, ParamAddress};
use lp_engine::command::{self as cmd, Command, ParamPlace, SetParam};
use lp_engine::params::CUTOFF;
use lp_engine::reply::{ParamStamp, Reply, SongEnded};
use lp_model::TrackRole;
use lp_model::{InstrumentId, Lock, LockMode, ParamId, ParamTarget, RowId, TrackId};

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

fn cutoff_address(rig: &Rig) -> (ParamPlace, ParamAddress) {
    let instrument = bass(rig);
    (
        ParamPlace::InstrumentShell(cmd::InstrumentId(instrument.0)),
        ParamAddress::InstrumentShell { instrument, param: CUTOFF.into() },
    )
}

fn stamp(rig: &mut Rig, place: ParamPlace, value: f32, tick: u64) -> Vec<Command> {
    let set = SetParam { place, param: CUTOFF, value };
    let stamp = ParamStamp::new(set, ROW_START + tick, ROW_START, cmd::PatternId(0));
    let mut record = Vec::new();
    Reply::ParamStamp(stamp).encode(&mut record);
    let output = rig.editor.engine_reply(&record);
    let commands = cmd::decode(&output.engine_commands).collect();
    rig.disk.serve(&mut rig.editor, output);
    commands
}

fn turn_cutoff(rig: &mut Rig, value: f32, tick: u64, gesture: Option<u32>) -> Vec<Command> {
    let (place, address) = cutoff_address(rig);
    let mut commands =
        rig.commands(Action::SetParam { address, value, gesture_id: gesture.map(GestureId) });
    commands.extend(stamp(rig, place, value, tick));
    commands
}

fn cutoffs(rig: &Rig, commands: &[Command]) -> Vec<f32> {
    let (place, _) = cutoff_address(rig);
    commands
        .iter()
        .filter_map(|command| match command {
            Command::SetParam(set) if set.place == place && set.param == CUTOFF => Some(set.value),
            _ => None,
        })
        .collect()
}

fn song_ended(rig: &mut Rig, run: u32) -> Vec<Command> {
    let mut record = Vec::new();
    Reply::SongEnded(SongEnded { run }).encode(&mut record);
    let output = rig.editor.engine_reply(&record);
    let commands = cmd::decode(&output.engine_commands).collect();
    rig.disk.serve(&mut rig.editor, output);
    commands
}

fn recording_the_song() -> (Rig, u32) {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    rig.act(Action::SetRecordArm { armed: true });
    let played = rig.commands(Action::PlaySong { row: 0 });
    let run = played
        .iter()
        .find_map(|command| match command {
            Command::PlaySong(play) => Some(play.run),
            _ => None,
        })
        .expect("the song is started");
    (rig, run)
}

#[test]
fn when_the_song_ends_by_itself_the_engine_goes_back_to_the_written_value() {
    let (mut rig, run) = recording_the_song();
    let before = cutoff_of(&rig);
    let turned = turn_cutoff(&mut rig, 0.3, 10, None);
    assert_eq!(cutoffs(&rig, &turned), [0.3], "the engine hears the turn during the take");
    let ended = song_ended(&mut rig, run);
    assert!(ended.iter().any(|command| matches!(command, Command::Stop)), "{ended:?}");
    assert_eq!(cutoff_of(&rig), before, "the document keeps the written value");
    assert_eq!(
        cutoffs(&rig, &ended),
        [before],
        "the take is over, so the engine must hear the written value again"
    );
}

#[test]
fn after_the_song_ends_by_itself_a_knob_turn_reaches_the_engine() {
    let (mut rig, run) = recording_the_song();
    turn_cutoff(&mut rig, 0.3, 10, None);
    song_ended(&mut rig, run);
    let (_, address) = cutoff_address(&rig);
    let later = rig.commands(Action::SetParam { address, value: 0.8, gesture_id: None });
    assert_eq!(cutoff_of(&rig), 0.8, "an ordinary knob turn, written to the document");
    assert_eq!(cutoffs(&rig, &later), [0.8], "and heard");
}

#[test]
fn a_knob_turned_while_recording_a_track_with_no_steps_is_not_thrown_away() {
    let mut rig = Rig::house();
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    let track = TrackId(4);
    assert_eq!(rig.rejection(Action::FocusTrack { track }), None);
    rig.act(Action::SetRecordArm { armed: true });
    let project = rig.editor.project().expect("open");
    let instrument = project.tracks[track.index()].instrument(0).expect("the new track's sound");
    let place = ParamPlace::InstrumentShell(cmd::InstrumentId(instrument.0));
    let address = ParamAddress::InstrumentShell { instrument, param: CUTOFF.into() };
    assert_eq!(rig.rejection(Action::SetParam { address, value: 0.3, gesture_id: None }), None);
    stamp(&mut rig, place, 0.3, 10);
    rig.act(Action::Stop);
    let project = rig.editor.project().expect("open");
    let shell = &project.instrument(instrument).expect("the sound").shell;
    let written_as_lock = project
        .clips
        .iter()
        .any(|clip| clip.lanes.iter().any(|lane| lane.values().any(|step| !step.locks.is_empty())));
    let kept = shell.get(&ParamId::from(CUTOFF)).copied() == Some(0.3);
    assert!(
        kept || written_as_lock,
        "no step can hold it, so it is turned as usual: the turn must survive the take"
    );
}

#[test]
fn cancelling_a_knob_gesture_made_while_recording_takes_its_locks_back_or_is_refused() {
    let mut rig = recording();
    turn_cutoff(&mut rig, 0.3, 10, Some(7));
    assert_eq!(locks(&rig, 1).len(), 1, "the turn was recorded");
    let refused = rig.rejection(Action::CancelGesture { gesture_id: GestureId(7) });
    assert!(
        refused.is_some() || locks(&rig, 1).is_empty(),
        "cancel_gesture takes back the gesture's work or is refused; it did neither: {:?}",
        locks(&rig, 1)
    );
}

#[test]
fn a_knob_gesture_cancelled_while_recording_stops_being_heard() {
    let mut rig = recording();
    let before = cutoff_of(&rig);
    turn_cutoff(&mut rig, 0.3, 10, Some(7));
    let cancelled = rig.commands(Action::CancelGesture { gesture_id: GestureId(7) });
    assert_eq!(cutoffs(&rig, &cancelled), [before], "the control snaps back, so must the sound");
}

#[test]
fn write_locks_runs_from_the_first_value_at_the_step_named_first() {
    let mut rig = Rig::house();
    let write = Action::WriteLocks {
        track: BASS,
        row: RowId(0),
        step: 6,
        to: 0,
        target: ParamTarget::Shell,
        param: CUTOFF.into(),
        from_value: Some(0.1),
        to_value: 0.9,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(write), None);
    let written: Vec<(u16, f32)> =
        locks(&rig, 1).iter().map(|(at, lock)| (*at, lock.value)).collect();
    let (Some((first, low)), Some((last, high))) = (written.first(), written.last()) else {
        panic!("locks were written");
    };
    assert!(*last == 6 && (high - 0.1).abs() < 1.0e-6, "`step` is where `from_value` belongs");
    assert!(*first == 0 && (low - 0.9).abs() < 1.0e-6, "`to` is where `to_value` belongs");
}

#[test]
fn undoing_during_a_take_does_not_record_the_undone_value_as_a_lock() {
    let mut rig = Rig::house();
    rig.act(Action::FocusTrack { track: BASS });
    let (place, address) = cutoff_address(&rig);
    let before = cutoff_of(&rig);
    rig.act(Action::SetParam { address, value: 0.3, gesture_id: None });
    rig.act(Action::SetRecordArm { armed: true });
    let undone = rig.commands(Action::Undo);
    assert_eq!(cutoffs(&rig, &undone), [before], "undo tells the engine the old value");
    stamp(&mut rig, place, before, 10);
    assert_eq!(locks(&rig, 1), [], "the engine's stamp of an undo is not a knob the user turned");
}
