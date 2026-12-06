use lp_editor::protocol::{
    Action, Event, InstrumentView, ParamAddress, PresetId, Reason, SlotView,
};
use lp_engine::command::{self as cmd, Command, ParamPlace};
use lp_engine::params::{CUTOFF, ENV_AMOUNT, FILTER_MODE, LFO_AMOUNT, LFO_RATE, LFO_SHAPE};
use lp_model::{
    InstrumentId, LockMode, ModKind, ModSlot, ModTarget, ParamId, ParamTarget, RowId, TrackId,
};

use crate::support::Rig;

const BASS: TrackId = TrackId(1);

fn bass(rig: &Rig) -> InstrumentId {
    rig.editor.project().expect("open").tracks[BASS.index()].instrument(0).expect("a bass")
}

fn slots(rig: &Rig) -> [Option<ModSlot>; 4] {
    let project = rig.editor.project().expect("open");
    project.instrument(bass(rig)).expect("the bass").slots.clone()
}

fn fill(rig: &mut Rig, slot: u8, kind: ModKind) -> Vec<Command> {
    let instrument = bass(rig);
    let (events, commands) = rig.act(Action::SetModSlot { instrument, slot, kind: Some(kind) });
    assert_eq!(crate::support::rejection(&events), None);
    commands
}

fn aim(rig: &mut Rig, slot: u8, target: ModTarget) -> Option<Reason> {
    let instrument = bass(rig);
    rig.rejection(Action::SetModTarget { instrument, slot, target })
}

fn turn(rig: &mut Rig, slot: u8, param: lp_module::ParamId, value: f32) -> Action {
    let address = ParamAddress::InstrumentSlot { instrument: bass(rig), slot, param: param.into() };
    Action::SetParam { address, value, gesture_id: None }
}

fn shown(events: &[Event], instrument: InstrumentId) -> InstrumentView {
    let mut views = events.iter().filter_map(|event| match event {
        Event::Instrument(view) if view.instrument == instrument => Some(view.clone()),
        _ => None,
    });
    views.next_back().expect("the instrument is sent again")
}

fn slot_commands(commands: &[Command]) -> Vec<cmd::SetModSlot> {
    let slots = commands.iter().filter_map(|command| match command {
        Command::SetModSlot(set) => Some(*set),
        _ => None,
    });
    slots.collect()
}

#[test]
fn a_song_saved_before_slots_existed_opens_with_every_socket_open() {
    let mut rig = Rig::with_house_stored();
    rig.act(Action::EngineReady);
    let commands = rig.commands(Action::OpenSong { song: lp_editor::protocol::SongId(1) });
    assert_eq!(slots(&rig), [const { None }; 4]);
    let song_sounds = rig.editor.project().map_or(0, |project| project.instruments.len());
    let own: Vec<cmd::SetModSlot> = slot_commands(&commands)
        .into_iter()
        .filter(|set| usize::from(set.instrument.0) < song_sounds)
        .collect();
    assert_eq!(own, []);
}

#[test]
fn filling_a_socket_reaches_the_engine_and_the_screen_and_is_one_undo() {
    let mut rig = Rig::house();
    let instrument = bass(&rig);
    let action = Action::SetModSlot { instrument, slot: 0, kind: Some(ModKind::Envelope) };
    let (events, commands) = rig.act(action);
    let engine_instrument = cmd::InstrumentId(instrument.0);
    assert_eq!(
        slot_commands(&commands),
        [cmd::SetModSlot {
            instrument: engine_instrument,
            slot: cmd::ModSlotId(0),
            kind: cmd::ModKind::Envelope,
            target: cmd::ModTarget::Shell(CUTOFF),
        }]
    );
    let place = ParamPlace::InstrumentSlot(engine_instrument, cmd::ModSlotId(0));
    let sent = commands
        .iter()
        .filter(|command| matches!(command, Command::SetParam(set) if set.place == place));
    assert_eq!(sent.count(), 5, "every parameter of a fresh slot is sent");
    let view = shown(&events, instrument);
    let Some(SlotView { kind, name, target, params, targets }) = &view.slots[0] else {
        panic!("the first socket is filled")
    };
    assert_eq!((*kind, name.as_str()), (ModKind::Envelope, "Envelope 1"));
    let target = target.as_ref().expect("a fresh slot is aimed");
    assert_eq!((target.name.as_str(), target.owner.as_str()), ("Cutoff", "Shape"));
    assert_eq!(params.len(), 5);
    assert!(targets.iter().any(|target| target.name == "Resonance"));
    assert_eq!(view.slots[1..], [None, None, None]);

    let undone = rig.commands(Action::Undo);
    assert_eq!(
        slot_commands(&undone).iter().map(|set| set.kind).collect::<Vec<_>>(),
        [cmd::ModKind::None]
    );
    assert_eq!(slots(&rig), [const { None }; 4]);
}

#[test]
fn a_fresh_slot_moves_nothing_until_its_amount_is_turned() {
    let mut rig = Rig::house();
    for (slot, kind, amount) in [(0, ModKind::Envelope, ENV_AMOUNT), (1, ModKind::Lfo, LFO_AMOUNT)]
    {
        let place =
            ParamPlace::InstrumentSlot(cmd::InstrumentId(bass(&rig).0), cmd::ModSlotId(slot));
        let commands = fill(&mut rig, slot, kind);
        let sent = commands.iter().find_map(|command| match command {
            Command::SetParam(set) if set.place == place && set.param == amount => Some(set.value),
            _ => None,
        });
        assert_eq!(sent, Some(0.5), "{kind:?}");
    }
}

#[test]
fn a_slots_parameters_turn_like_any_knob() {
    let mut rig = Rig::house();
    let open = turn(&mut rig, 2, LFO_RATE, 0.3);
    assert_eq!(rig.rejection(open), Some(Reason::UnknownSlot));
    fill(&mut rig, 2, ModKind::Lfo);
    let action = turn(&mut rig, 2, LFO_RATE, 0.3);
    let commands = rig.commands(action);
    let place = ParamPlace::InstrumentSlot(cmd::InstrumentId(bass(&rig).0), cmd::ModSlotId(2));
    assert_eq!(commands, [Command::SetParam(cmd::SetParam { place, param: LFO_RATE, value: 0.3 })]);
    let unknown = turn(&mut rig, 2, lp_module::ParamId(9), 0.3);
    assert_eq!(rig.rejection(unknown), Some(Reason::UnknownParam));
    let slot = slots(&rig)[2].clone().expect("filled");
    assert_eq!(slot.params[&ParamId::from(LFO_RATE)], 0.3);
}

#[test]
fn a_slot_aims_only_at_a_continuous_parameter_that_is_not_its_own() {
    let mut rig = Rig::house();
    let cutoff = ModTarget::Shell { param: CUTOFF.into() };
    assert_eq!(aim(&mut rig, 0, cutoff), Some(Reason::UnknownSlot));
    fill(&mut rig, 0, ModKind::Envelope);
    fill(&mut rig, 1, ModKind::Lfo);
    let refused = [
        ModTarget::Shell { param: FILTER_MODE.into() },
        ModTarget::Shell { param: ParamId(99) },
        ModTarget::Source { param: ParamId(99) },
        ModTarget::Slot { slot: 0, param: ENV_AMOUNT.into() },
        ModTarget::Slot { slot: 1, param: LFO_SHAPE.into() },
        ModTarget::Slot { slot: 3, param: LFO_RATE.into() },
    ];
    for target in refused {
        assert_eq!(aim(&mut rig, 0, target), Some(Reason::UnknownParam), "{target:?}");
    }
    let rate = ModTarget::Slot { slot: 1, param: LFO_RATE.into() };
    let instrument = bass(&rig);
    let (events, commands) = rig.act(Action::SetModTarget { instrument, slot: 0, target: rate });
    assert_eq!(
        slot_commands(&commands)[0].target,
        cmd::ModTarget::Slot(cmd::ModSlotId(1), LFO_RATE)
    );
    let view = shown(&events, instrument);
    let slot = view.slots[0].as_ref().expect("filled");
    let target = slot.target.as_ref().expect("aimed");
    assert_eq!((target.owner.as_str(), target.name.as_str()), ("LFO 2", "Rate"));
    assert!(slot.targets.iter().all(|offered| !refused.contains(&offered.target)));
}

#[test]
fn emptying_a_slot_takes_its_locks_and_re_aims_the_slot_that_moved_it() {
    let mut rig = Rig::house();
    fill(&mut rig, 0, ModKind::Envelope);
    fill(&mut rig, 1, ModKind::Lfo);
    let amount = ModTarget::Slot { slot: 1, param: LFO_AMOUNT.into() };
    assert_eq!(aim(&mut rig, 0, amount), None);
    let action = turn(&mut rig, 0, ENV_AMOUNT, 0.9);
    rig.act(action);
    let step =
        *rig.editor.project().expect("open").clips[1].lanes[0].keys().next().expect("a step");
    let lock = |slot: u8, param: lp_module::ParamId| Action::WriteLock {
        track: BASS,
        row: RowId(0),
        step,
        target: ParamTarget::ModSlot { slot },
        param: param.into(),
        value: 0.2,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(lock(1, LFO_RATE)), None);
    assert_eq!(rig.rejection(lock(0, ENV_AMOUNT)), None);
    assert_eq!(rig.rejection(lock(2, LFO_RATE)), Some(Reason::UnknownSlot));
    assert_eq!(rig.rejection(lock(1, lp_module::ParamId(9))), Some(Reason::UnknownParam));

    let instrument = bass(&rig);
    assert_eq!(rig.rejection(Action::SetModSlot { instrument, slot: 1, kind: None }), None);
    let [Some(envelope), None, None, None] = slots(&rig) else {
        panic!("only the envelope is left")
    };
    assert_eq!(envelope.target, ModTarget::Shell { param: CUTOFF.into() });
    assert!(envelope.params.is_empty(), "back to moving nothing");
    let locks = &rig.editor.project().expect("open").clips[1].lanes[0][&step].locks;
    let targets: Vec<ParamTarget> = locks.iter().map(|lock| lock.target).collect();
    assert_eq!(targets, [ParamTarget::ModSlot { slot: 0 }]);
}

#[test]
fn a_slot_aimed_at_the_engine_is_re_aimed_when_the_engine_changes() {
    let mut rig = Rig::house();
    fill(&mut rig, 0, ModKind::Lfo);
    let instrument = bass(&rig);
    let before = slots(&rig)[0].clone().expect("filled").target;
    assert!(matches!(before, ModTarget::Source { .. }), "an LFO starts on the engine's first knob");
    let other =
        if rig.editor.project().expect("open").instrument(instrument).expect("bass").source.module
            == "lp.va"
        {
            "lp.drum"
        } else {
            "lp.va"
        };
    assert_eq!(rig.rejection(Action::SetEngine { instrument, module: other.to_owned() }), None);
    let after = slots(&rig)[0].clone().expect("still filled");
    let descriptor = lp_engine::module(other).expect("compiled in");
    let ModTarget::Source { param } = after.target else { panic!("still on the engine") };
    let aimed = descriptor.params.iter().find(|known| ParamId::from(known.id) == param);
    assert!(aimed.is_some_and(|param| param.steps.is_none() && param.main));
}

#[test]
fn a_preset_brings_an_envelope_and_an_lfo_and_leaves_two_sockets_open() {
    let mut rig = Rig::house();
    let instrument = bass(&rig);
    for preset in ["va/init", "va/warm-slow-pad", "drum/init"] {
        let apply = Action::ApplyPreset { instrument, preset: PresetId(preset.to_owned()) };
        assert_eq!(rig.rejection(apply), None);
        let kinds = slots(&rig).map(|slot| slot.map(|slot| slot.kind));
        assert_eq!(kinds, [Some(ModKind::Envelope), Some(ModKind::Lfo), None, None], "{preset}");
    }
}

#[test]
fn a_preset_brings_the_slots_it_declares_with_their_aims_and_values() {
    let mut rig = Rig::house();
    let instrument = bass(&rig);
    let apply = Action::ApplyPreset { instrument, preset: PresetId("va/plucky-bass".to_owned()) };
    assert_eq!(rig.rejection(apply), None);
    let [Some(envelope), Some(lfo), None, None] = slots(&rig) else { panic!("two slots") };
    assert_eq!(envelope.target, ModTarget::Shell { param: CUTOFF.into() });
    assert_eq!(envelope.params[&ParamId::from(ENV_AMOUNT)], 0.65);
    assert_eq!(lfo.target, ModTarget::Slot { slot: 0, param: ENV_AMOUNT.into() });
    assert_eq!(lfo.params[&ParamId::from(LFO_SHAPE)], 0.25);
    assert_eq!(lfo.params[&ParamId::from(LFO_AMOUNT)], 0.56);
}
