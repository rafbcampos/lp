use std::collections::BTreeMap;

use lp_editor::protocol::{Action, Event, GestureId, ParamAddress, Reason};
use lp_editor::{Editor, Output, Paced};
use lp_engine::command::{self, Command, SetParam};
use lp_model::{ParamId, RowId, TrackId, TrackKind};
use proptest::prelude::*;

use crate::support::{Rig, rejection};

const DRUMS: TrackId = TrackId(0);
const BASS: TrackId = TrackId(1);
const CUTOFF: ParamId = ParamId(1);
const RESONANCE: ParamId = ParamId(2);

fn house() -> Editor {
    Rig::house().editor
}

fn shell(editor: &Editor, param: ParamId) -> ParamAddress {
    let project = editor.project().expect("a song is open");
    let TrackKind::Melodic { instrument, .. } = project.tracks[BASS.index()].kind else {
        panic!("the bass is melodic")
    };
    ParamAddress::InstrumentShell { instrument, param }
}

fn turn(address: ParamAddress, value: f32, gesture: u32) -> Action {
    Action::SetParam { address, value, gesture_id: Some(GestureId(gesture)) }
}

fn kick(step: u16) -> Action {
    Action::PutStep { track: DRUMS, row: RowId(0), step, velocity: None, gesture_id: None }
}

fn joined(pieces: Vec<Output>) -> Output {
    let mut whole = Output::default();
    for mut piece in pieces {
        whole.events.append(&mut piece.events);
        whole.engine_commands.append(&mut piece.engine_commands);
        whole.host_requests.append(&mut piece.host_requests);
    }
    whole
}

fn pieces(paced: &mut Paced, action: Action) -> Vec<Output> {
    let mut delivered = Vec::new();
    paced.dispatch(action, &mut |output| delivered.push(output));
    delivered.retain(|output| *output != Output::default());
    delivered
}

fn act(paced: &mut Paced, action: Action) -> Output {
    joined(pieces(paced, action))
}

fn read(paced: &mut Paced, json: &str) -> Output {
    let mut delivered = Vec::new();
    paced.dispatch_json(json, &mut |output| delivered.push(output));
    joined(delivered)
}

fn heard(output: &Output) -> Vec<f32> {
    command::decode(&output.engine_commands)
        .filter_map(|command| match command {
            Command::SetParam(SetParam { value, .. }) => Some(value),
            _ => None,
        })
        .collect()
}

fn stored(editor: &Editor, param: ParamId) -> Option<f32> {
    let project = editor.project()?;
    let TrackKind::Melodic { instrument, .. } = project.tracks[BASS.index()].kind else {
        return None;
    };
    project.instrument(instrument)?.shell.get(&param).copied()
}

fn shows_the_sound(output: &Output) -> bool {
    output.events.iter().any(|event| matches!(event, Event::Instrument(_)))
}

#[test]
fn every_turn_is_heard_at_once_and_only_the_newest_waiting_one_is_applied() {
    let mut paced = Paced::new(house());
    let cutoff = shell(paced.editor(), CUTOFF);
    let depth = paced.editor().history_depth();
    for value in [0.2, 0.4, 0.6] {
        let output = act(&mut paced, turn(cutoff, value, 1));
        assert_eq!(heard(&output), [value], "the engine hears it before anything is worked out");
        assert_eq!(output.events, [], "nothing else is worked out yet");
        assert!(paced.is_waiting());
    }
    let settled = paced.settle();
    assert!(!paced.is_waiting());
    assert_eq!(heard(&settled), Vec::<f32>::new(), "the engine already has the value");
    assert!(shows_the_sound(&settled));
    assert_eq!(stored(paced.editor(), CUTOFF), Some(0.6));
    let undo_steps = |depth: Option<(usize, usize)>| depth.map(|(undo, _)| undo);
    assert_eq!(
        undo_steps(paced.editor().history_depth()),
        undo_steps(depth).map(|steps| steps + 1),
        "the whole gesture is one step back"
    );
    assert_eq!(paced.settle(), Output::default(), "there is nothing left to apply");
}

#[test]
fn a_change_that_cannot_wait_is_still_heard_before_it_is_worked_out() {
    let mut paced = Paced::new(house());
    let address = shell(paced.editor(), CUTOFF);
    let delivered = pieces(&mut paced, Action::SetParam { address, value: 0.7, gesture_id: None });
    let [first, second] = &delivered[..] else { panic!("{delivered:?}") };
    assert_eq!((heard(first), &first.events[..]), (vec![0.7], &[][..]));
    assert!(shows_the_sound(second));
    assert_eq!(heard(second), Vec::<f32>::new(), "it is not sent twice");
    assert!(!paced.is_waiting());
}

#[test]
fn a_waiting_turn_is_applied_before_anything_that_is_not_the_same_knob_in_the_same_gesture() {
    let others = |editor: &Editor| {
        [
            kick(1),
            turn(shell(editor, RESONANCE), 0.5, 1),
            turn(shell(editor, CUTOFF), 0.5, 2),
            Action::SetParam { address: shell(editor, CUTOFF), value: 0.5, gesture_id: None },
            Action::Undo,
            Action::Tick { now_ms: 5 },
        ]
    };
    for index in 0..others(&house()).len() {
        let mut paced = Paced::new(house());
        let cutoff = shell(paced.editor(), CUTOFF);
        let next = others(paced.editor())[index].clone();
        act(&mut paced, turn(cutoff, 0.3, 1));
        let output = act(&mut paced, next.clone());
        assert!(shows_the_sound(&output), "the turn is applied first: {next:?}");
        let mut plain = house();
        plain.dispatch(turn(cutoff, 0.3, 1));
        plain.dispatch(next.clone());
        paced.settle();
        assert_eq!(paced.editor().project(), plain.project(), "{next:?}");
        assert_eq!(paced.editor().history_depth(), plain.history_depth(), "{next:?}");
    }
}

#[test]
fn replies_and_answers_from_the_host_find_the_waiting_turn_already_applied() {
    let mut paced = Paced::new(house());
    let cutoff = shell(paced.editor(), CUTOFF);
    act(&mut paced, turn(cutoff, 0.3, 1));
    assert!(shows_the_sound(&paced.engine_reply(&[])));
    assert!(!paced.is_waiting());
    act(&mut paced, turn(cutoff, 0.4, 1));
    let (applied, state) = paced.state();
    assert!(shows_the_sound(&applied));
    assert!(state.iter().any(|event| matches!(event, Event::Instrument(_))));
    assert_eq!(stored(paced.editor(), CUTOFF), Some(0.4));
}

#[test]
fn a_cancelled_gesture_takes_back_its_waiting_turn_too() {
    let mut paced = Paced::new(house());
    let cutoff = shell(paced.editor(), CUTOFF);
    let before = stored(paced.editor(), CUTOFF);
    act(&mut paced, turn(cutoff, 0.2, 7));
    act(&mut paced, turn(cutoff, 0.9, 7));
    act(&mut paced, Action::CancelGesture { gesture_id: GestureId(7) });
    assert!(!paced.is_waiting());
    assert_eq!(stored(paced.editor(), CUTOFF), before);
    let mut plain = house();
    for action in [turn(cutoff, 0.9, 7), Action::CancelGesture { gesture_id: GestureId(7) }] {
        plain.dispatch(action);
    }
    assert_eq!(paced.editor().project(), plain.project());
    let late = act(&mut paced, turn(cutoff, 0.5, 7));
    assert_eq!(rejection(&late.events), Some(Reason::GestureCancelled));
    assert_eq!(heard(&late), Vec::<f32>::new(), "a cancelled gesture is not heard again");
}

#[test]
fn a_refused_turn_leaves_the_last_good_one_applied_and_says_so() {
    let mut paced = Paced::new(house());
    let cutoff = shell(paced.editor(), CUTOFF);
    assert_eq!(heard(&act(&mut paced, turn(cutoff, 0.3, 1))), [0.3]);
    let refused = act(&mut paced, turn(cutoff, 1.5, 1));
    assert!(shows_the_sound(&refused), "the mirror is given the value to snap back to");
    assert_eq!(rejection(&refused.events), Some(Reason::OutOfRange));
    assert!(!paced.is_waiting());
    assert_eq!(stored(paced.editor(), CUTOFF), Some(0.3), "what the engine last heard");
}

#[test]
fn unreadable_input_is_refused_after_the_waiting_turn_is_applied() {
    let mut paced = Paced::new(house());
    let cutoff = shell(paced.editor(), CUTOFF);
    act(&mut paced, turn(cutoff, 0.3, 1));
    let output = read(&mut paced, "{");
    assert!(shows_the_sound(&output));
    assert_eq!(rejection(&output.events), Some(Reason::Unreadable));
}

#[derive(Debug, Clone)]
enum Input {
    Turn { resonance: bool, value: f32, gesture: u32 },
    Kick(u16),
    Undo,
    Redo,
    Cancel(u32),
    Reply,
    Settle,
}

fn input() -> impl Strategy<Value = Input> {
    let value = prop_oneof![8 => 0.0_f32..=1.0, 1 => Just(1.5_f32)];
    prop_oneof![
        12 => (any::<bool>(), value, 1_u32..4)
            .prop_map(|(resonance, value, gesture)| Input::Turn { resonance, value, gesture }),
        2 => (1_u16..4).prop_map(Input::Kick),
        1 => Just(Input::Undo),
        1 => Just(Input::Redo),
        1 => (1_u32..4).prop_map(Input::Cancel),
        1 => Just(Input::Reply),
        2 => Just(Input::Settle),
    ]
}

fn action(editor: &Editor, input: &Input) -> Option<Action> {
    match *input {
        Input::Turn { resonance, value, gesture } => {
            let param = if resonance { RESONANCE } else { CUTOFF };
            Some(turn(shell(editor, param), value, gesture))
        }
        Input::Kick(step) => Some(kick(step)),
        Input::Undo => Some(Action::Undo),
        Input::Redo => Some(Action::Redo),
        Input::Cancel(gesture) => Some(Action::CancelGesture { gesture_id: GestureId(gesture) }),
        Input::Reply | Input::Settle => None,
    }
}

type Knobs = BTreeMap<String, u32>;

fn listen(knobs: &mut Knobs, output: &Output) {
    for command in command::decode(&output.engine_commands) {
        if let Command::SetParam(SetParam { place, param, value }) = command {
            knobs.insert(format!("{place:?} {param:?}"), value.to_bits());
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn pacing_ends_with_the_song_the_history_and_the_engine_an_unpaced_editor_has(
        inputs in prop::collection::vec(input(), 1..40),
    ) {
        let mut paced = Paced::new(house());
        let mut plain = house();
        let (mut paced_knobs, mut plain_knobs) = (Knobs::new(), Knobs::new());
        for input in &inputs {
            match action(&plain, input) {
                Some(action) => {
                    listen(&mut plain_knobs, &Output {
                        engine_commands: plain.fast_path(&action),
                        ..Output::default()
                    });
                    listen(&mut plain_knobs, &plain.dispatch(action.clone()));
                    listen(&mut paced_knobs, &act(&mut paced, action));
                }
                None if matches!(input, Input::Reply) => {
                    listen(&mut plain_knobs, &plain.engine_reply(&[]));
                    listen(&mut paced_knobs, &paced.engine_reply(&[]));
                }
                None => listen(&mut paced_knobs, &paced.settle()),
            }
        }
        listen(&mut paced_knobs, &paced.settle());
        prop_assert_eq!(paced.editor().project(), plain.project());
        prop_assert_eq!(paced.editor().history_depth(), plain.history_depth());
        prop_assert_eq!(paced_knobs, plain_knobs);
        let mirror = |events: Vec<Event>| serde_json::to_string(&events).ok();
        let (_, state) = paced.state();
        prop_assert_eq!(mirror(state), mirror(plain.state()));
    }
}
