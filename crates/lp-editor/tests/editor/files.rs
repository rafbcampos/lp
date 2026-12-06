use lp_editor::protocol::{Action, CommandKind, Reason, SongId};
use lp_engine::params::{COMMAND_SECOND, CUTOFF, FILTER_MODE, LFO_RATE, LFO_SHAPE};
use lp_model::{
    Lock, LockMode, ModKind, ModSlot, ModTarget, ParamId, ParamTarget, Project, RowId, StepCommand,
    TrackId,
};
use serde_json::{Value, json};

use crate::support::{Disk, Rig};

const BASS: TrackId = TrackId(1);
const BASS_INSTRUMENT: usize = 6;
const BASS_CLIP: usize = 1;

fn house() -> Project {
    let rig = Rig::house();
    Project::clone(rig.editor.project().expect("open"))
}

fn stored(project: &Value) -> Rig {
    let file = json!({ "schema_version": 3, "project": project });
    let mut disk = Disk::default();
    disk.files.insert("song-1.json".to_owned(), serde_json::to_vec(&file).expect("json"));
    let mut rig = Rig::on(disk);
    rig.act(Action::EngineReady);
    rig
}

fn stored_project(project: &Project) -> Rig {
    stored(&serde_json::to_value(project).expect("json"))
}

fn open(rig: &mut Rig) -> Option<Reason> {
    rig.rejection(Action::OpenSong { song: SongId(1) })
}

fn slot(kind: ModKind, target: ModTarget) -> Option<ModSlot> {
    let params = std::collections::BTreeMap::new();
    [ModSlot { kind, target, params }].into_iter().next()
}

fn with_slots(slots: [Option<ModSlot>; 4]) -> Project {
    let mut project = house();
    std::sync::Arc::make_mut(&mut project.instruments[BASS_INSTRUMENT]).slots = slots;
    project
}

fn the_editor_would_write_every_slot_target(rig: &mut Rig) -> Result<(), String> {
    let project = Project::clone(rig.editor.project().expect("open"));
    for (index, instrument) in project.instruments.iter().enumerate() {
        for (number, slot) in instrument.slots.iter().enumerate() {
            let Some(slot) = slot else { continue };
            let action = Action::SetModTarget {
                instrument: lp_model::InstrumentId(u16::try_from(index).expect("few")),
                slot: u8::try_from(number).expect("four"),
                target: slot.target,
            };
            if let Some(reason) = rig.rejection(action) {
                return Err(format!("slot {number} keeps {:?}: {reason:?}", slot.target));
            }
        }
    }
    Ok(())
}

#[test]
fn a_file_whose_slot_aims_at_a_stepped_parameter_is_refused_or_re_aimed() {
    let stepped = ModTarget::Shell { param: FILTER_MODE.into() };
    let project = with_slots([slot(ModKind::Lfo, stepped), None, None, None]);
    let mut rig = stored_project(&project);
    if open(&mut rig).is_none() {
        assert_eq!(the_editor_would_write_every_slot_target(&mut rig), Ok(()));
    }
}

#[test]
fn a_file_whose_slot_aims_at_a_parameter_the_engine_lacks_is_refused_or_re_aimed() {
    let unknown = ModTarget::Source { param: ParamId(60_000) };
    let project = with_slots([slot(ModKind::Envelope, unknown), None, None, None]);
    let mut rig = stored_project(&project);
    if open(&mut rig).is_none() {
        assert_eq!(the_editor_would_write_every_slot_target(&mut rig), Ok(()));
    }
}

#[test]
fn a_file_whose_slot_aims_at_another_slots_stepped_parameter_is_refused_or_re_aimed() {
    let shape = ModTarget::Slot { slot: 1, param: LFO_SHAPE.into() };
    let cutoff = ModTarget::Shell { param: CUTOFF.into() };
    let project =
        with_slots([slot(ModKind::Envelope, shape), slot(ModKind::Lfo, cutoff), None, None]);
    let mut rig = stored_project(&project);
    if open(&mut rig).is_none() {
        assert_eq!(the_editor_would_write_every_slot_target(&mut rig), Ok(()));
    }
}

#[test]
fn a_file_whose_slot_aims_at_itself_or_at_an_empty_slot_is_refused() {
    let itself = ModTarget::Slot { slot: 0, param: LFO_RATE.into() };
    let mut rig = stored_project(&with_slots([slot(ModKind::Lfo, itself), None, None, None]));
    assert_eq!(open(&mut rig), Some(Reason::SongDamaged { song: SongId(1) }));
    let empty = ModTarget::Slot { slot: 3, param: LFO_RATE.into() };
    let mut rig = stored_project(&with_slots([slot(ModKind::Lfo, empty), None, None, None]));
    assert_eq!(open(&mut rig), Some(Reason::SongDamaged { song: SongId(1) }));
}

#[test]
fn a_file_with_five_slots_or_an_unknown_kind_is_refused() {
    let mut five = serde_json::to_value(house()).expect("json");
    five["instruments"][BASS_INSTRUMENT]["slots"] = json!([null, null, null, null, null]);
    assert_eq!(open(&mut stored(&five)), Some(Reason::SongDamaged { song: SongId(1) }));
    let mut three = serde_json::to_value(house()).expect("json");
    three["instruments"][BASS_INSTRUMENT]["slots"] = json!([null, null, null]);
    assert_eq!(open(&mut stored(&three)), Some(Reason::SongDamaged { song: SongId(1) }));
    let mut unknown = serde_json::to_value(house()).expect("json");
    unknown["instruments"][BASS_INSTRUMENT]["slots"][0] =
        json!({"kind": "follower", "target": {"type": "shell", "param": 1}, "params": {}});
    assert_eq!(open(&mut stored(&unknown)), Some(Reason::SongDamaged { song: SongId(1) }));
}

#[test]
fn a_file_with_a_lock_on_an_empty_slot_is_refused_or_loses_the_lock() {
    let mut project = house();
    let clip = std::sync::Arc::make_mut(&mut project.clips[BASS_CLIP]);
    let (at, step) = clip.lanes[0].iter_mut().next().expect("a bass step");
    let at = *at;
    let lock = Lock {
        target: ParamTarget::ModSlot { slot: 2 },
        param: LFO_RATE.into(),
        value: 0.5,
        mode: LockMode::Absolute,
        ramp: false,
        random: 0.0,
    };
    step.locks.push(lock);
    let mut rig = stored_project(&project);
    if open(&mut rig).is_some() {
        return;
    }
    let kept = rig.editor.project().expect("open").clips[BASS_CLIP].lanes[0][&at].locks.clone();
    let again = Action::WriteLock {
        track: BASS,
        row: RowId(0),
        step: at,
        target: lock.target,
        param: lock.param,
        value: lock.value,
        mode: lock.mode,
        gesture_id: None,
    };
    assert!(
        kept.is_empty() || rig.rejection(again).is_none(),
        "the song opens holding a lock the Editor itself refuses to write: {kept:?}"
    );
}

fn bass_commands(rig: &Rig, at: u16) -> Vec<StepCommand> {
    rig.editor.project().expect("open").clips[BASS_CLIP].lanes[0][&at].commands.clone()
}

#[test]
fn turning_the_curve_of_a_bend_wider_than_the_knob_leaves_its_distance_alone() {
    let mut project = house();
    let clip = std::sync::Arc::make_mut(&mut project.clips[BASS_CLIP]);
    let (at, step) = clip.lanes[0].iter_mut().next().expect("a bass step");
    let at = *at;
    step.commands.push(StepCommand::Bend { semitones: 36.0, shape: 0.5 });
    let mut rig = stored_project(&project);
    assert_eq!(open(&mut rig), None, "36 semitones is inside the 48 the document allows");
    let curve = Action::SetStepCommand {
        track: BASS,
        row: RowId(0),
        step: at,
        to: None,
        kind: CommandKind::Bend,
        param: COMMAND_SECOND.into(),
        value: 0.8,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(curve), None);
    assert_eq!(bass_commands(&rig, at), [StepCommand::Bend { semitones: 36.0, shape: 0.8 }]);
}

#[test]
fn turning_the_curve_of_a_bend_between_semitones_leaves_its_distance_alone() {
    let mut project = house();
    let clip = std::sync::Arc::make_mut(&mut project.clips[BASS_CLIP]);
    let (at, step) = clip.lanes[0].iter_mut().next().expect("a bass step");
    let at = *at;
    step.commands.push(StepCommand::Bend { semitones: 0.4, shape: 0.5 });
    let mut rig = stored_project(&project);
    assert_eq!(open(&mut rig), None);
    let curve = Action::SetStepCommand {
        track: BASS,
        row: RowId(0),
        step: at,
        to: None,
        kind: CommandKind::Bend,
        param: COMMAND_SECOND.into(),
        value: 0.8,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(curve), None);
    assert_eq!(bass_commands(&rig, at), [StepCommand::Bend { semitones: 0.4, shape: 0.8 }]);
}

fn bass_locks(rig: &Rig, at: u16) -> Vec<Lock> {
    rig.editor.project().expect("open").clips[BASS_CLIP].lanes[0][&at].locks.clone()
}

#[test]
fn moving_a_locks_value_keeps_the_ramp_and_random_it_was_given() {
    let mut rig = Rig::house();
    let (target, param) = (ParamTarget::Shell, ParamId::from(CUTOFF));
    let write = |value: f32| Action::WriteLock {
        track: BASS,
        row: RowId(0),
        step: 0,
        target,
        param,
        value,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(write(0.4)), None);
    let shape = Action::ShapeLock {
        track: BASS,
        row: RowId(0),
        step: 0,
        target,
        param,
        ramp: true,
        random: 0.25,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(shape), None);
    assert_eq!(rig.rejection(write(0.6)), None);
    let [lock] = bass_locks(&rig, 0)[..] else { panic!("one lock") };
    assert_eq!((lock.value, lock.ramp, lock.random), (0.6, true, 0.25));
}
