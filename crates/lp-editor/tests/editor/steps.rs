use lp_editor::protocol::{
    Action, Catalog, CommandKind, Event, GestureId, Limit, Reason, StepView,
};
use lp_engine::command::{self as cmd, Command};
use lp_engine::params::{
    COMMAND_FIRST, COMMAND_SECOND, CUTOFF, MIX_LEVEL, MIX_PAN, STEP_CHANCE, STEP_NUDGE,
};
use lp_model::{
    ArpMode, Condition, InstrumentId, Lock, LockMode, ParamId, ParamTarget, RowId, Step,
    StepCommand, StepDiv, TrackId,
};

use crate::support::{Disk, Rig};

const KIT: TrackId = TrackId(0);
const BASS: TrackId = TrackId(1);
const MELODIC: RowId = RowId(0);
const HATS: RowId = RowId(2);

fn positions(rig: &Rig, clip: usize, lane: usize) -> Vec<u16> {
    rig.editor.project().expect("open").clips[clip].lanes[lane].keys().copied().collect()
}

fn bass_steps(rig: &Rig) -> Vec<u16> {
    positions(rig, 1, 0)
}

fn bass_step(rig: &Rig, at: u16) -> Step {
    rig.editor.project().expect("open").clips[1].lanes[0][&at].clone()
}

fn step_param(step: u16, to: Option<u16>, param: lp_module::ParamId, value: f32) -> Action {
    let (track, row, param) = (BASS, MELODIC, ParamId::from(param));
    Action::SetStepParam { track, row, step, to, param, value, gesture_id: None }
}

fn command(step: u16, kind: CommandKind, param: lp_module::ParamId, value: f32) -> Action {
    let (track, row, param) = (BASS, MELODIC, ParamId::from(param));
    Action::SetStepCommand { track, row, step, to: None, kind, param, value, gesture_id: None }
}

fn shown(events: &[Event], at: u16) -> StepView {
    let mut steps = events.iter().filter_map(|event| match event {
        Event::Clip(clip) => clip.steps.iter().find(|step| step.step == at && step.row == MELODIC),
        _ => None,
    });
    steps.next_back().expect("the step is sent again").clone()
}

fn sent_steps(commands: &[Command]) -> Vec<cmd::ClipStep> {
    let steps = commands.iter().filter_map(|command| match command {
        Command::ClipStep(step) => Some(*step),
        _ => None,
    });
    steps.collect()
}

#[test]
fn a_steps_chance_is_stored_played_and_shown() {
    let mut rig = Rig::house();
    let at = bass_steps(&rig)[0];
    let (events, commands) = rig.act(step_param(at, None, STEP_CHANCE, 0.5));
    assert_eq!(bass_step(&rig, at).probability, 51);
    let sent = sent_steps(&commands);
    let ours = sent.iter().find(|step| step.tick == i32::from(at) * 240).expect("sent");
    assert_eq!(ours.probability, 51);
    let view = shown(&events, at);
    assert_eq!(view.probability, 51);
    assert!((view.params[0].value - 50.0 / 99.0).abs() < 1.0e-6);
    for (value, percent) in [(0.0, 1), (1.0, 100)] {
        rig.act(step_param(at, None, STEP_CHANCE, value));
        assert_eq!(bass_step(&rig, at).probability, percent);
    }
    assert_eq!(rig.rejection(step_param(at, None, STEP_CHANCE, 1.5)), Some(Reason::OutOfRange));
    assert_eq!(
        rig.rejection(step_param(at, None, lp_module::ParamId(9), 0.5)),
        Some(Reason::UnknownParam)
    );
    assert_eq!(rig.rejection(step_param(127, None, STEP_CHANCE, 0.5)), Some(Reason::UnknownStep));
}

#[test]
fn a_nudge_moves_every_note_of_the_step_and_keeps_their_spacing() {
    let mut rig = Rig::house();
    let at = bass_steps(&rig)[0];
    let put = |pitch: u8| Action::PutNote {
        track: BASS,
        step: at,
        pitch,
        velocity: None,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(put(50)), None);
    let (events, _) = rig.act(step_param(at, None, STEP_NUDGE, 0.75));
    let offsets: Vec<i16> =
        bass_step(&rig, at).notes.iter().map(|note| note.offset_ticks).collect();
    assert!(offsets.iter().all(|offset| *offset == 60), "a quarter of a step late: {offsets:?}");
    assert!((shown(&events, at).params[1].value - 0.75).abs() < 1.0e-6);
    rig.act(step_param(at, None, STEP_NUDGE, 0.0));
    assert!(bass_step(&rig, at).notes.iter().all(|note| note.offset_ticks == -120));
}

#[test]
fn a_range_is_edited_as_one_and_undone_as_one() {
    let mut rig = Rig::house();
    let steps = bass_steps(&rig);
    let (first, last) = (steps[0], *steps.last().expect("steps"));
    assert_eq!(rig.rejection(step_param(first, Some(last), STEP_CHANCE, 0.25)), None);
    assert!(steps.iter().all(|at| bass_step(&rig, *at).probability == 26));
    assert_eq!(
        rig.rejection(step_param(last, Some(first), STEP_CHANCE, 0.5)),
        None,
        "either way round"
    );
    assert!(steps.iter().all(|at| bass_step(&rig, *at).probability == 51));
    rig.act(Action::Undo);
    assert!(steps.iter().all(|at| bass_step(&rig, *at).probability == 26));
    rig.act(Action::Undo);
    assert!(steps.iter().all(|at| bass_step(&rig, *at).probability == 100));
}

#[test]
fn a_condition_is_stored_played_and_said_in_plain_words() {
    let mut rig = Rig::house();
    let at = bass_steps(&rig)[0];
    let set = |condition| Action::SetStepCondition {
        track: BASS,
        row: MELODIC,
        step: at,
        to: None,
        condition,
    };
    let cases = [
        (Condition::Nth { play: 1, of: 4 }, "1 in 4 loops"),
        (Condition::Nth { play: 2, of: 4 }, "Loop 2 of every 4"),
        (Condition::First, "First loop only"),
        (Condition::Fill, "Only in a fill"),
        (Condition::Always, "Every loop"),
    ];
    for (condition, text) in cases {
        let (events, commands) = rig.act(set(condition));
        assert_eq!(bass_step(&rig, at).condition, condition);
        assert_eq!(shown(&events, at).condition_text, text);
        assert_eq!(sent_steps(&commands).len(), bass_steps(&rig).len());
        let steps = sent_steps(&commands);
        let ours = steps.iter().find(|step| step.tick == i32::from(at) * 240).expect("sent");
        let expected = match condition {
            Condition::Nth { play, of } => cmd::Condition::Nth { play, of },
            Condition::First => cmd::Condition::First,
            Condition::Fill => cmd::Condition::Fill,
            _ => cmd::Condition::Always,
        };
        assert_eq!(ours.condition, expected, "the engine is told");
    }
    for unplayable in [Condition::Nth { play: 0, of: 4 }, Condition::Nth { play: 5, of: 4 }] {
        assert_eq!(rig.rejection(set(unplayable)), Some(Reason::OutOfRange), "{unplayable:?}");
    }
}

#[test]
fn the_catalog_offers_conditions_and_commands_with_their_words() {
    let mut rig =
        Rig { editor: lp_editor::Editor::new(lp_editor::Entropy(0)), disk: Disk::default() };
    let events = rig.events(Action::Start);
    let catalog: &Catalog = events
        .iter()
        .find_map(|event| match event {
            Event::Catalog(catalog) => Some(catalog.as_ref()),
            _ => None,
        })
        .expect("a catalog");
    let texts: Vec<&str> = catalog.conditions.iter().map(|option| option.text.as_str()).collect();
    assert!(texts.contains(&"Every loop") && texts.contains(&"1 in 4 loops"), "{texts:?}");
    assert!(texts.iter().all(|text| !text.is_empty() && !text.contains('{')), "{texts:?}");
    let kinds: Vec<CommandKind> = catalog.commands.iter().map(|option| option.kind).collect();
    assert_eq!(
        kinds,
        [
            CommandKind::Glide,
            CommandKind::Bend,
            CommandKind::Vibrato,
            CommandKind::Retrig,
            CommandKind::Arp
        ]
    );
    let described = catalog.commands.iter().flat_map(|option| &option.module.params);
    let all_explained =
        described.chain(&catalog.step.params).all(|param| !param.help.what.is_empty());
    assert!(all_explained && !catalog.step_help.random.what.is_empty());
}

#[test]
fn one_step_of_a_melodic_track_can_play_another_sound() {
    let mut rig = Rig::house();
    let at = bass_steps(&rig)[0];
    let lock = Action::WriteLock {
        track: BASS,
        row: MELODIC,
        step: at,
        target: ParamTarget::Source,
        param: ParamId(0),
        value: 0.3,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(lock), None);
    let chords = rig.editor.project().expect("open").tracks[2].instrument(0).expect("chords");
    let set =
        |track, instrument| Action::SetStepInstrument { track, step: at, to: None, instrument };
    let commands = rig.commands(set(BASS, Some(chords)));
    let step = bass_step(&rig, at);
    assert_eq!(
        (step.instrument, step.locks.len()),
        (Some(chords), 0),
        "its locks were for the old sound"
    );
    let note = commands.iter().find_map(|command| match command {
        Command::ClipNote(note) if note.tick == i32::from(at) * 240 => Some(note.instrument),
        _ => None,
    });
    assert_eq!(note, Some(cmd::InstrumentId(chords.0)));
    assert_eq!(rig.rejection(set(BASS, Some(InstrumentId(60)))), Some(Reason::UnknownInstrument));
    assert_eq!(rig.rejection(set(KIT, Some(chords))), Some(Reason::WrongTrackKind));
    rig.act(set(BASS, None));
    assert_eq!(bass_step(&rig, at).instrument, None);
}

#[test]
fn a_step_command_is_made_by_turning_one_of_its_controls() {
    let mut rig = Rig::house();
    let at = bass_steps(&rig)[0];
    let (events, commands) = rig.act(command(at, CommandKind::Bend, COMMAND_FIRST, 55.0 / 96.0));
    assert_eq!(bass_step(&rig, at).commands, [StepCommand::Bend { semitones: 7.0, shape: 0.5 }]);
    assert!(
        commands
            .contains(&Command::ClipCommand(cmd::StepCommand::Bend { semitones: 7.0, shape: 0.5 }))
    );
    let view = shown(&events, at);
    assert_eq!(view.commands[0].kind, CommandKind::Bend);
    assert!((view.commands[0].params[0].value - 55.0 / 96.0).abs() < 1.0e-6);
    rig.act(command(at, CommandKind::Bend, COMMAND_SECOND, 0.9));
    assert_eq!(bass_step(&rig, at).commands, [StepCommand::Bend { semitones: 7.0, shape: 0.9 }]);

    rig.act(command(at, CommandKind::Retrig, COMMAND_FIRST, 2.0 / 15.0));
    rig.act(command(at, CommandKind::Arp, COMMAND_SECOND, 1.0));
    let stored = bass_step(&rig, at).commands;
    assert_eq!(stored[1], StepCommand::Retrig { count: 3, velocity_ramp: 0.0 });
    assert_eq!(stored[2], StepCommand::Arp { mode: ArpMode::Up, rate: StepDiv::ThirtySecond });
    let fourth = rig.rejection(command(at, CommandKind::Glide, COMMAND_FIRST, 0.2));
    assert_eq!(fourth, Some(Reason::LimitReached { limit: Limit::Commands }));

    let clear =
        |kind| Action::ClearStepCommand { track: BASS, row: MELODIC, step: at, to: None, kind };
    assert_eq!(rig.rejection(clear(CommandKind::Vibrato)), Some(Reason::UnknownCommand));
    assert_eq!(rig.rejection(clear(CommandKind::Bend)), None);
    assert_eq!(bass_step(&rig, at).commands.len(), 2);
    assert_eq!(rig.rejection(command(at, CommandKind::Glide, COMMAND_FIRST, 0.2)), None);
    assert_eq!(
        rig.rejection(command(at, CommandKind::Glide, COMMAND_SECOND, 0.2)),
        Some(Reason::UnknownParam)
    );
}

#[test]
fn every_command_survives_being_turned_to_each_end_of_its_controls() {
    let mut rig = Rig::house();
    let at = bass_steps(&rig)[0];
    let kinds = [
        CommandKind::Glide,
        CommandKind::Bend,
        CommandKind::Vibrato,
        CommandKind::Retrig,
        CommandKind::Arp,
    ];
    for kind in kinds {
        for value in [0.0, 1.0] {
            for param in [COMMAND_FIRST, COMMAND_SECOND] {
                let turned = rig.rejection(command(at, kind, param, value));
                assert!(matches!(turned, None | Some(Reason::UnknownParam)), "{kind:?} {turned:?}");
                let events = rig.events(Action::Undo);
                assert_eq!(crate::support::rejection(&events), None);
                rig.act(Action::Redo);
                rig.act(Action::ClearStepCommand {
                    track: BASS,
                    row: MELODIC,
                    step: at,
                    to: None,
                    kind,
                });
            }
        }
    }
    assert_eq!(lp_model::validate(rig.editor.project().expect("open")), Ok(()));
}

fn locks_of(rig: &Rig, clip: usize, lane: usize) -> Vec<(u16, Lock)> {
    let project = rig.editor.project().expect("open");
    let lane = &project.clips[clip].lanes[lane];
    lane.iter().flat_map(|(at, step)| step.locks.iter().map(|lock| (*at, *lock))).collect()
}

#[test]
fn a_range_of_locks_is_a_ramp_from_one_value_to_another() {
    let mut rig = Rig::house();
    let steps = positions(&rig, 0, HATS.index());
    assert!(steps.len() >= 3, "the house loop has hats");
    let (first, last) = (steps[0], *steps.last().expect("hats"));
    let write = |from_value: Option<f32>, to_value: f32, mode| Action::WriteLocks {
        track: KIT,
        row: HATS,
        step: first,
        to: last,
        target: ParamTarget::TrackMix,
        param: MIX_PAN.into(),
        from_value,
        to_value,
        mode,
        gesture_id: Some(GestureId(1)),
    };
    let commands = rig.commands(write(Some(0.2), 0.8, LockMode::Absolute));
    let written = locks_of(&rig, 0, HATS.index());
    assert_eq!(written.len(), steps.len());
    let span = f32::from(last - first);
    for (at, lock) in &written {
        let expected = 0.2 + 0.6 * f32::from(at - first) / span;
        assert!((lock.value - expected).abs() < 1.0e-6, "step {at}: {}", lock.value);
        assert_eq!(lock.ramp, *at != last, "every lock glides to the next; the last stays");
    }
    let sent: Vec<bool> = commands
        .iter()
        .filter_map(|command| match command {
            Command::ClipLock(lock) => Some(lock.ramp),
            _ => None,
        })
        .collect();
    assert_eq!(sent.iter().filter(|ramp| **ramp).count(), steps.len() - 1);

    rig.act(write(None, 0.3, LockMode::Relative));
    let relative = locks_of(&rig, 0, HATS.index());
    assert!(relative.iter().all(|(_, lock)| lock.mode == LockMode::Relative && !lock.ramp));
    assert!(
        relative.iter().all(|(_, lock)| (lock.value + 0.2).abs() < 1.0e-6),
        "a knob turned from the centre to 0.3 moves every step 0.2 down: {relative:?}"
    );
    rig.act(Action::Undo);
    assert_eq!(locks_of(&rig, 0, HATS.index()), [], "one gesture, one undo");

    rig.act(Action::Redo);
    let clear = |param: lp_module::ParamId| Action::ClearLocks {
        track: KIT,
        row: HATS,
        step: last,
        to: first,
        target: ParamTarget::TrackMix,
        param: param.into(),
    };
    assert_eq!(rig.rejection(clear(MIX_LEVEL)), Some(Reason::UnknownLock));
    assert_eq!(rig.rejection(clear(MIX_PAN)), None);
    assert_eq!(locks_of(&rig, 0, HATS.index()), [], "the whole range is cleared");
    rig.act(Action::Undo);
    assert_eq!(locks_of(&rig, 0, HATS.index()).len(), steps.len(), "and comes back as one");
}

#[test]
fn a_lock_can_be_told_to_glide_and_to_wander() {
    let mut rig = Rig::house();
    let at = bass_steps(&rig)[0];
    let (target, param) = (ParamTarget::Shell, ParamId::from(CUTOFF));
    let shape = |ramp: bool, random: f32| Action::ShapeLock {
        track: BASS,
        row: MELODIC,
        step: at,
        target,
        param,
        ramp,
        random,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(shape(true, 0.2)), Some(Reason::UnknownLock));
    let write = Action::WriteLock {
        track: BASS,
        row: MELODIC,
        step: at,
        target,
        param,
        value: 0.4,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    rig.act(write);
    let commands = rig.commands(shape(true, 0.25));
    let lock = bass_step(&rig, at).locks[0];
    assert_eq!((lock.ramp, lock.random, lock.value), (true, 0.25, 0.4));
    let sent = commands.iter().find_map(|command| match command {
        Command::ClipLock(lock) => Some((lock.ramp, lock.random)),
        _ => None,
    });
    assert_eq!(sent, Some((true, 0.25)));
    assert_eq!(rig.rejection(shape(true, 1.5)), Some(Reason::OutOfRange));
}

#[test]
fn a_lock_is_shown_with_the_name_of_what_it_holds() {
    let mut rig = Rig::house();
    let at = bass_steps(&rig)[0];
    let write = |target, param: lp_module::ParamId| Action::WriteLock {
        track: BASS,
        row: MELODIC,
        step: at,
        target,
        param: param.into(),
        value: 0.4,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    rig.act(write(ParamTarget::Shell, CUTOFF));
    let events = rig.events(write(ParamTarget::TrackMix, MIX_PAN));
    let named: Vec<(String, String, String)> = shown(&events, at)
        .locks
        .into_iter()
        .map(|lock| (lock.owner, lock.name, lock.module))
        .collect();
    let expected = [("Shape", "Cutoff", "lp.shell"), ("Mix", "Pan", "lp.mix")]
        .map(|(owner, name, module)| (owner.to_owned(), name.to_owned(), module.to_owned()));
    assert_eq!(named, expected);
}

#[test]
fn a_ramp_with_no_start_begins_where_its_first_step_stands_and_locks_say_what_is_heard() {
    let mut rig = Rig::house();
    let steps = positions(&rig, 0, HATS.index());
    let (first, last) = (steps[0], *steps.last().expect("hats"));
    let ramp = Action::WriteLocks {
        track: KIT,
        row: HATS,
        step: first,
        to: last,
        target: ParamTarget::TrackMix,
        param: MIX_PAN.into(),
        from_value: None,
        to_value: 0.9,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(ramp), None);
    let written = locks_of(&rig, 0, HATS.index());
    assert!((written[0].1.value - 0.5).abs() < 1.0e-6, "the pan stood in the centre");
    assert!((written.last().expect("locks").1.value - 0.9).abs() < 1.0e-6);

    let relative = Action::WriteLock {
        track: KIT,
        row: HATS,
        step: first,
        target: ParamTarget::TrackMix,
        param: MIX_PAN.into(),
        value: 0.7,
        mode: LockMode::Relative,
        gesture_id: None,
    };
    let events = rig.events(relative);
    let shown = events.iter().find_map(|event| match event {
        Event::Clip(clip) => clip.steps.iter().find(|step| step.step == first && step.row == HATS),
        _ => None,
    });
    let lock = &shown.expect("the step is sent again").locks[0];
    assert!(
        (lock.shown - 1.0).abs() < 1.0e-6,
        "0.5 and 0.7 more is held at the top: {}",
        lock.shown
    );
}
