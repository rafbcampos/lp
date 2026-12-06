use lp_editor::protocol::{
    Action, Event, GestureId, ParamAddress, Reason, Rejected, SongId, typescript,
};
use lp_model::{InstrumentId, ParamId};
use serde_json::json;

use crate::support::Rig;

#[test]
fn actions_are_tagged_and_the_gesture_may_be_left_out() {
    let json = r#"{"type":"set_param","value":0.5,
        "address":{"type":"instrument_shell","instrument":3,"param":1}}"#;
    let action: Action = serde_json::from_str(json).expect("parses");
    let address = ParamAddress::InstrumentShell { instrument: InstrumentId(3), param: ParamId(1) };
    assert_eq!(action, Action::SetParam { address, value: 0.5, gesture_id: None });
    assert!(serde_json::from_str::<Action>(r#"{"type":"nothing"}"#).is_err());
}

#[test]
fn events_carry_their_fields_beside_the_tag() {
    let event =
        Event::Rejected(Rejected { reason: Reason::OutOfRange, gesture_id: None, turn: None });
    let expected = json!({"type": "rejected", "reason": {"type": "out_of_range"}, "gesture_id": null, "turn": null});
    assert_eq!(serde_json::to_value(event).ok(), Some(expected));
}

#[test]
fn the_state_of_an_export_stands_beside_the_tag() {
    let mut rig = Rig::house();
    let output = rig.editor.dispatch(Action::ExportAudio { song: SongId(1) });
    let sent = output.events.iter().find_map(|event| {
        let text = serde_json::to_string(event).ok()?;
        text.contains("rendering").then_some(text)
    });
    let status = r#"{"type":"rendering","song":1,"percent":0,"ringing":false}"#;
    assert_eq!(sent, Some(format!(r#"{{"type":"export","status":{status}}}"#)));
}

#[test]
fn every_type_is_declared_once_and_precisely() {
    let declarations = typescript(&ts_rs::Config::new());
    let text: String = declarations.iter().map(|text| without_comments(text)).collect();
    for name in ["Action", "Event", "ParamAddress", "StepView", "Meter", "Condition", "NoteView"] {
        let heads = [format!("export type {name} ="), format!("export interface {name} ")];
        let count = declarations.iter().filter(|d| heads.iter().any(|h| d.starts_with(h))).count();
        assert_eq!(count, 1, "{name}");
    }
    for vague in ["any", "unknown", "bigint", "object"] {
        let found =
            text.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|word| word == vague);
        assert!(!found, "{vague}");
    }
}

fn without_comments(text: &str) -> String {
    let mut parts = text.split("/*");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.filter_map(|part| part.split_once("*/")).fold(first, |kept, (_, rest)| kept + rest)
}

#[test]
fn an_action_that_cannot_be_read_is_rejected_with_its_gesture() {
    let rejected = |json: &str| {
        let mut rig = Rig::house();
        let before = rig.editor.project().cloned();
        let output = rig.editor.dispatch_json(json);
        assert_eq!(rig.editor.project().cloned(), before);
        match &output.events[..] {
            [Event::Rejected(rejected)] => rejected.clone(),
            events => panic!("{events:?}"),
        }
    };
    let not_a_number = r#"{"type":"set_param","value":null,"gesture_id":7,
        "address":{"type":"instrument_shell","instrument":0,"param":1}}"#;
    let expected =
        Rejected { reason: Reason::Unreadable, gesture_id: Some(GestureId(7)), turn: None };
    assert_eq!(rejected(not_a_number), expected);
    for json in ["", "{", "[]", r#"{"type":"nothing"}"#, r#"{"gesture_id":"x"}"#] {
        let expected = Rejected { reason: Reason::Unreadable, gesture_id: None, turn: None };
        assert_eq!(rejected(json), expected, "{json}");
    }
}

#[test]
fn a_readable_action_takes_the_same_path_as_json() {
    let mut rig = Rig::house();
    let output = rig.editor.dispatch_json(r#"{"type":"set_tempo","cbpm":13000}"#);
    assert!(output.events.iter().any(|event| matches!(event, Event::ProjectMeta(_))));
    assert_eq!(rig.editor.project().map(|project| project.tempo_cbpm), Some(13_000));
}
