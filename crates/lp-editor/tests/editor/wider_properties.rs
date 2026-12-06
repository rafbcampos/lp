use lp_editor::protocol::{Action, CommandKind, Event, ParamAddress, Reason, SongId};
use lp_engine::command::{self as cmd, ParamPlace, SetParam};
use lp_engine::reply::{ParamStamp, Reply, SongEnded};
use lp_model::{
    InstrumentId, LockMode, ModKind, ModTarget, ParamId, ParamTarget, PatternId, RowId, TrackId,
    from_json, to_json, validate,
};
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

use crate::properties::{self, Input, Mirror, lap_blocks, render, send, stopped_house};
use crate::support::{Rig, rejection};

#[derive(Debug, Clone)]
pub enum Fed {
    Known(Input),
    Turned { place: ParamPlace, param: u16, value: f32, tick: u64, pattern: u16 },
    Ended { run: u32 },
}

fn places() -> impl Strategy<Value = ParamPlace> {
    let instrument = || (0_u16..10).prop_map(cmd::InstrumentId);
    let track = || (0_u8..5).prop_map(cmd::TrackId);
    prop_oneof![
        3 => instrument().prop_map(ParamPlace::InstrumentShell),
        2 => instrument().prop_map(ParamPlace::InstrumentSource),
        3 => (instrument(), 0_u8..5)
            .prop_map(|(instrument, slot)| ParamPlace::InstrumentSlot(instrument, cmd::ModSlotId(slot))),
        2 => track().prop_map(ParamPlace::TrackMix),
        1 => track().prop_map(ParamPlace::TrackEq),
        1 => (track(), 0_u8..4).prop_map(|(track, slot)| ParamPlace::TrackInsert(track, cmd::SlotId(slot))),
        1 => (0_u8..2, 0_u8..4).prop_map(|(bus, slot)| ParamPlace::BusInsert(cmd::BusId(bus), cmd::SlotId(slot))),
        1 => (0_u8..4).prop_map(|slot| ParamPlace::MasterInsert(cmd::SlotId(slot))),
        1 => Just(ParamPlace::MasterEq),
    ]
}

fn values() -> impl Strategy<Value = f32> {
    prop_oneof![8 => 0.0_f32..=1.0, 1 => Just(f32::NAN), 1 => -2.0_f32..3.0]
}

fn sounds() -> impl Strategy<Value = InstrumentId> {
    prop_oneof![4 => (6_u16..9).prop_map(InstrumentId), 1 => (0_u16..12).prop_map(InstrumentId)]
}

fn melodic() -> impl Strategy<Value = TrackId> {
    prop_oneof![6 => (1_u8..4).prop_map(TrackId), 1 => (0_u8..6).prop_map(TrackId)]
}

fn slot_targets() -> impl Strategy<Value = ModTarget> {
    let param = || (0_u16..8).prop_map(ParamId);
    prop_oneof![
        param().prop_map(|param| ModTarget::Source { param }),
        param().prop_map(|param| ModTarget::Shell { param }),
        (0_u8..5, param()).prop_map(|(slot, param)| ModTarget::Slot { slot, param }),
    ]
}

fn command_kinds() -> impl Strategy<Value = CommandKind> {
    prop_oneof![
        Just(CommandKind::Glide),
        Just(CommandKind::Bend),
        Just(CommandKind::Vibrato),
        Just(CommandKind::Retrig),
        Just(CommandKind::Arp),
    ]
}

fn lock_targets() -> impl Strategy<Value = ParamTarget> {
    prop_oneof![
        4 => (0_u8..5).prop_map(|slot| ParamTarget::ModSlot { slot }),
        2 => Just(ParamTarget::Source),
        2 => Just(ParamTarget::Shell),
        1 => Just(ParamTarget::TrackMix),
        1 => Just(ParamTarget::TrackEq),
        1 => (0_u8..4).prop_map(|slot| ParamTarget::Insert { slot }),
        1 => (0_u8..2, 0_u8..4).prop_map(|(bus, slot)| ParamTarget::BusInsert { bus, slot }),
        1 => (0_u8..4).prop_map(|slot| ParamTarget::MasterInsert { slot }),
    ]
}

fn modes() -> impl Strategy<Value = LockMode> {
    prop_oneof![Just(LockMode::Absolute), Just(LockMode::Relative)]
}

fn new_edits() -> impl Strategy<Value = Action> {
    let step = || 0_u16..34;
    let to = || proptest::option::of(0_u16..34);
    let row = || (0_u8..7).prop_map(RowId);
    let any_track = || (0_u8..5).prop_map(TrackId);
    prop_oneof![
        4 => (sounds(), 0_u8..5, proptest::option::of(prop_oneof![Just(ModKind::Lfo), Just(ModKind::Envelope)]))
            .prop_map(|(instrument, slot, kind)| Action::SetModSlot { instrument, slot, kind }),
        3 => (sounds(), 0_u8..5, slot_targets())
            .prop_map(|(instrument, slot, target)| Action::SetModTarget { instrument, slot, target }),
        3 => (sounds(), 0_u8..5, 0_u16..8, values()).prop_map(|(instrument, slot, param, value)| {
            let address = ParamAddress::InstrumentSlot { instrument, slot, param: ParamId(param) };
            Action::SetParam { address, value, gesture_id: None }
        }),
        2 => (sounds(), 0_u16..8, values()).prop_map(|(instrument, param, value)| {
            let address = ParamAddress::InstrumentShell { instrument, param: ParamId(param) };
            Action::SetParam { address, value, gesture_id: None }
        }),
        4 => (any_track(), row(), step(), lock_targets(), 0_u16..8, values(), modes()).prop_map(
            |(track, row, step, target, param, value, mode)| Action::WriteLock {
                track, row, step, target, param: ParamId(param), value, mode, gesture_id: None,
            }
        ),
        3 => (any_track(), row(), step(), step(), lock_targets(), 0_u16..8, values(), values(), modes()).prop_map(
            |(track, row, step, to, target, param, from_value, to_value, mode)| Action::WriteLocks {
                track, row, step, to, target, param: ParamId(param), from_value: Some(from_value), to_value, mode,
                gesture_id: None,
            }
        ),
        2 => (any_track(), row(), step(), lock_targets(), 0_u16..8, any::<bool>(), values()).prop_map(
            |(track, row, step, target, param, ramp, random)| Action::ShapeLock {
                track, row, step, target, param: ParamId(param), ramp, random, gesture_id: None,
            }
        ),
        3 => (melodic(), step(), to(), proptest::option::of(sounds())).prop_map(
            |(track, step, to, instrument)| Action::SetStepInstrument { track, step, to, instrument }
        ),
        3 => (any_track(), row(), step(), to(), command_kinds(), 0_u16..3, values()).prop_map(
            |(track, row, step, to, kind, param, value)| Action::SetStepCommand {
                track, row, step, to, kind, param: ParamId(param), value, gesture_id: None,
            }
        ),
        1 => (any_track(), row(), step(), to(), command_kinds()).prop_map(
            |(track, row, step, to, kind)| Action::ClearStepCommand { track, row, step, to, kind }
        ),
        2 => (any_track(), row(), step(), to(), 0_u16..3, values()).prop_map(
            |(track, row, step, to, param, value)| Action::SetStepParam {
                track, row, step, to, param: ParamId(param), value, gesture_id: None,
            }
        ),
        1 => any::<bool>().prop_map(|held| Action::SetFill { held }),
        2 => (sounds(), prop_oneof![Just("lp.va"), Just("lp.drum")])
            .prop_map(|(instrument, module)| Action::SetEngine { instrument, module: module.to_owned() }),
        2 => (sounds(), prop_oneof![Just("va/plucky-bass"), Just("va/soft-square-lead"), Just("va/init"), Just("drum/rim")])
            .prop_map(|(instrument, preset)| Action::ApplyPreset {
                instrument,
                preset: lp_editor::protocol::PresetId(preset.to_owned()),
            }),
        2 => Just(Action::SetRecordArm { armed: true }),
        2 => Just(Action::Play),
        1 => Just(Action::PlaySong { row: 0 }),
        1 => Just(Action::Stop),
        2 => Just(Action::Undo),
        1 => Just(Action::Redo),
    ]
}

pub fn fed(with_endings: bool) -> impl Strategy<Value = Fed> {
    let turned = (places(), 0_u16..8, values(), 0_u64..9_000, 0_u16..3).prop_map(
        |(place, param, value, tick, pattern)| Fed::Turned { place, param, value, tick, pattern },
    );
    let ended = (0_u32..8).prop_map(|run| Fed::Ended { run });
    prop_oneof![
        4 => properties::inputs().prop_map(Fed::Known),
        8 => new_edits().prop_map(|action| Fed::Known(Input::Action(action))),
        3 => turned,
        u32::from(with_endings) => ended,
    ]
}

fn reply_of(fed: &Fed) -> Option<Vec<u8>> {
    let mut record = Vec::new();
    match *fed {
        Fed::Known(_) => return None,
        Fed::Turned { place, param, value, tick, pattern } => {
            let set = SetParam { place, param: lp_module::ParamId(param), value };
            let stamp = ParamStamp::new(set, tick, 0, cmd::PatternId(pattern));
            Reply::ParamStamp(stamp).encode(&mut record);
        }
        Fed::Ended { run } => Reply::SongEnded(SongEnded { run }).encode(&mut record),
    }
    Some(record)
}

pub fn feed(rig: &mut Rig, fed: Fed) -> (Vec<Event>, Vec<u8>) {
    if let Some(record) = reply_of(&fed) {
        let output = rig.editor.engine_reply(&record);
        let sent = output.engine_commands.clone();
        return (rig.disk.serve(&mut rig.editor, output), sent);
    }
    let Fed::Known(input) = fed else { return (Vec::new(), Vec::new()) };
    match input {
        Input::Action(action) => {
            let mut sent = match action.gesture() {
                Some(_) => rig.editor.fast_path(&action),
                None => Vec::new(),
            };
            let output = rig.editor.dispatch(action);
            sent.extend(&output.engine_commands);
            (rig.disk.serve(&mut rig.editor, output), sent)
        }
        Input::Stamp { track, row, pitch, velocity, tick } => {
            let record = properties::live_stamp(track, row, pitch, velocity, tick);
            let output = rig.editor.engine_reply(&record);
            let sent = output.engine_commands.clone();
            (rig.disk.serve(&mut rig.editor, output), sent)
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn whatever_is_fed_the_document_stays_valid_and_saves_to_a_file_that_loads(
        inputs in prop::collection::vec(fed(true), 1..60),
    ) {
        let (mut rig, _) = stopped_house();
        for input in inputs {
            let (events, _) = feed(&mut rig, input.clone());
            prop_assert_ne!(rejection(&events), Some(Reason::InvalidDocument), "{:?}", input);
            let Some(project) = rig.editor.project().cloned() else { continue };
            prop_assert_eq!(validate(&project), Ok(()), "{:?}", input);
            let json = to_json(&project).ok();
            let loaded = json.and_then(|json| from_json(&json).ok());
            prop_assert_eq!(loaded.as_ref(), Some(&*project), "{:?}", input);
        }
    }

    #[test]
    fn whatever_is_fed_undo_then_redo_comes_back_to_the_same_document(
        inputs in prop::collection::vec(fed(true), 1..60),
    ) {
        let (mut rig, _) = stopped_house();
        for input in inputs {
            feed(&mut rig, input);
        }
        let now = rig.editor.project().cloned();
        if rig.rejection(Action::Undo).is_none() {
            prop_assert_eq!(rig.rejection(Action::Redo), None);
            prop_assert_eq!(rig.editor.project().cloned(), now);
        }
    }

    #[test]
    fn whatever_is_fed_the_screen_shows_what_a_fresh_start_would(
        inputs in prop::collection::vec(fed(true), 1..50),
    ) {
        let (mut rig, _) = stopped_house();
        let mut mirror = Mirror::default();
        mirror.apply(rig.events(Action::Start));
        for input in inputs {
            mirror.apply(feed(&mut rig, input).0);
        }
        let mut fresh = Mirror::default();
        fresh.apply(rig.events(Action::Start));
        for (key, value) in fresh.entities {
            prop_assert_eq!(mirror.entities.get(&key), Some(&value), "{}", key);
        }
    }
}

fn replay_matches_reload(inputs: Vec<Fed>) -> Result<(), TestCaseError> {
    let (mut rig, mut edited) = stopped_house();
    for input in inputs {
        edited.extend(feed(&mut rig, input).1);
    }
    for action in [Action::StopPreview, Action::OpenSong { song: SongId(1) }, Action::Stop] {
        edited.extend(send(&mut rig, action));
    }
    edited.extend(send(&mut rig, Action::SetFill { held: false }));
    edited.extend(send(&mut rig, Action::SelectPattern { pattern: PatternId(0) }));
    let reloaded = send(&mut rig, Action::EngineReady);
    let play = send(&mut rig, Action::Play);
    let lap = lap_blocks(&rig);
    prop_assert!(render(&edited, &play, lap) == render(&reloaded, &play, lap));
    Ok(())
}

fn replay(with_endings: bool, cases: u32) -> Option<String> {
    let config = ProptestConfig { cases, failure_persistence: None, ..ProptestConfig::default() };
    TestRunner::new(config)
        .run(&prop::collection::vec(fed(with_endings), 1..80), replay_matches_reload)
        .err()
        .map(|failure| failure.to_string())
}

#[test]
fn replaying_what_was_fed_renders_the_same_as_reloading() {
    assert_eq!(replay(false, cases()), None);
}

#[test]
fn replaying_what_was_fed_with_songs_ending_renders_the_same_as_reloading() {
    assert_eq!(replay(true, cases()), None);
}

fn cases() -> u32 {
    std::env::var("REVIEW_CASES").ok().and_then(|cases| cases.parse().ok()).unwrap_or(48)
}

fn slot_edits() -> impl Strategy<Value = Action> {
    let instrument = InstrumentId(6);
    let kinds = || {
        proptest::option::weighted(0.8, prop_oneof![Just(ModKind::Lfo), Just(ModKind::Envelope)])
    };
    let loud = || prop_oneof![Just(0.0_f32), Just(1.0_f32), 0.0_f32..=1.0];
    let aims = || {
        let param = || (0_u16..6).prop_map(ParamId);
        prop_oneof![
            2 => (1_u16..4).prop_map(|param| ModTarget::Shell { param: ParamId(param) }),
            1 => param().prop_map(|param| ModTarget::Source { param }),
            4 => (0_u8..4, param()).prop_map(|(slot, param)| ModTarget::Slot { slot, param }),
        ]
    };
    prop_oneof![
        4 => (0_u8..4, kinds()).prop_map(move |(slot, kind)| Action::SetModSlot { instrument, slot, kind }),
        4 => (0_u8..4, aims()).prop_map(move |(slot, target)| Action::SetModTarget { instrument, slot, target }),
        6 => (0_u8..4, 0_u16..6, loud()).prop_map(move |(slot, param, value)| Action::SetParam {
            address: ParamAddress::InstrumentSlot { instrument, slot, param: ParamId(param) },
            value,
            gesture_id: None,
        }),
        1 => prop_oneof![Just("va/plucky-bass"), Just("va/soft-square-lead"), Just("va/init")].prop_map(
            move |preset| Action::ApplyPreset {
                instrument,
                preset: lp_editor::protocol::PresetId(preset.to_owned()),
            }
        ),
        1 => prop_oneof![Just("lp.va"), Just("lp.drum")]
            .prop_map(move |module| Action::SetEngine { instrument, module: module.to_owned() }),
        2 => (1_u16..4, 0_u8..4, 0_u16..6, loud()).prop_map(|(step, slot, param, value)| Action::WriteLock {
            track: TrackId(1),
            row: RowId(0),
            step: step * 3,
            target: ParamTarget::ModSlot { slot },
            param: ParamId(param),
            value,
            mode: LockMode::Absolute,
            gesture_id: None,
        }),
        2 => Just(Action::Undo),
        1 => Just(Action::Redo),
    ]
}

fn aims_forward(rig: &Rig) -> bool {
    let Some(project) = rig.editor.project() else { return false };
    project.instruments.iter().any(|instrument| {
        instrument.slots.iter().enumerate().any(|(index, slot)| {
            slot.as_ref().is_some_and(|slot| {
                matches!(slot.target, ModTarget::Slot { slot: aimed, .. } if usize::from(aimed) > index)
            })
        })
    })
}

fn slot_replay_matches_reload(actions: Vec<Action>) -> Result<(), TestCaseError> {
    let (mut rig, mut edited) = stopped_house();
    for action in actions {
        edited.extend(send(&mut rig, action));
    }
    prop_assume!(!aims_forward(&rig));
    edited.extend(send(&mut rig, Action::Stop));
    let reloaded = send(&mut rig, Action::EngineReady);
    let play = send(&mut rig, Action::Play);
    let lap = lap_blocks(&rig);
    prop_assert!(render(&edited, &play, lap) == render(&reloaded, &play, lap));
    Ok(())
}

#[test]
fn replaying_slot_edits_renders_the_same_as_reloading_when_no_slot_aims_forward() {
    let config =
        ProptestConfig { cases: cases(), failure_persistence: None, ..ProptestConfig::default() };
    let failure = TestRunner::new(config)
        .run(&prop::collection::vec(slot_edits(), 1..30), slot_replay_matches_reload)
        .err()
        .map(|failure| failure.to_string());
    assert_eq!(failure, None);
}
