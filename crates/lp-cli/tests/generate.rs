use lp_cli::generate::{self, ParamValue};
use lp_engine::params::{EQ, MIX, SHELL};

fn constant(name: &str) -> Option<u32> {
    let records = generate::records();
    let prefix = format!("export const {name} = ");
    let line = records.lines().find_map(|line| line.strip_prefix(&prefix))?.to_owned();
    line.trim_end_matches(';').parse().ok()
}

#[test]
fn the_host_converts_ticks_to_frames_as_the_engine_does() {
    assert_eq!(constant("TICK_RATE_DIVISOR"), Some(lp_engine::TICK_RATE_DIVISOR));
    let quarter_at_120 = 960 * lp_engine::TICK_RATE_DIVISOR / 12_000;
    assert_eq!(quarter_at_120, constant("SAMPLE_RATE").expect("a sample rate") / 2);
}

#[test]
fn the_host_can_write_every_insert_there_is() {
    let names = ["KIND", "BYTES", "CHAIN_OFFSET", "OWNER_OFFSET", "SLOT_OFFSET", "MODULE_OFFSET"];
    for name in names {
        assert!(constant(&format!("SET_INSERT_{name}")).is_some(), "{name}");
    }
    assert_eq!((constant("TRACKS"), constant("BUSES")), (Some(16), Some(2)));
    assert_eq!(constant("INSERT_SLOTS"), Some(4));
    let records = generate::records();
    for module in lp_engine::modules() {
        let number = lp_engine::module_number(module.id).expect("a number").0;
        assert!(records.contains(&format!("'{}': {number},", module.id)), "{}", module.id);
    }
}

#[test]
fn the_host_can_read_the_song_position_and_forward_the_end_of_a_song() {
    let song_row = constant("TELEMETRY_SONG_ROW_OFFSET").expect("an offset");
    assert_eq!(constant("TELEMETRY_METER_OFFSET"), Some(song_row + 2));
    assert_eq!(constant("NO_SONG_ROW"), Some(u32::from(u16::MAX)));
    assert_eq!((constant("SONG_ENDED_KIND"), constant("SONG_ENDED_BYTES")), (Some(4), Some(4)));
}

#[test]
fn the_host_can_read_the_meter_of_the_open_effect_and_whether_it_has_one() {
    let meter = constant("TELEMETRY_METER_OFFSET").expect("an offset");
    assert_eq!(constant("TELEMETRY_METERED_OFFSET"), Some(meter + 4));
    assert_eq!(constant("TELEMETRY_PLAYHEADS_OFFSET"), Some(meter + 5));
}

#[test]
fn the_host_can_read_where_each_sounding_voice_stands_and_whose_sound_it_plays() {
    let playheads = constant("TELEMETRY_PLAYHEADS_OFFSET").expect("an offset");
    let voices = constant("PLAYHEADS").expect("a count");
    let instrument = playheads + voices * 4;
    assert_eq!(constant("TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET"), Some(instrument));
    assert_eq!(constant("TELEMETRY_STAGES_TRACK_OFFSET"), Some(instrument + 2));
}

#[test]
fn the_host_can_read_the_level_after_every_stage_of_the_focused_track_the_buses_and_the_master() {
    let chain = constant("CHAIN_STAGES").expect("a count");
    assert_eq!(Some(chain), constant("INSERT_SLOTS").map(|inserts| inserts + 2));
    assert_eq!(constant("CHAIN_STAGE_IN"), Some(0));
    assert_eq!(constant("CHAIN_STAGE_EQ"), Some(chain - 1));
    let track = constant("TELEMETRY_STAGES_TRACK_OFFSET").expect("an offset");
    let fader = track + chain * 4;
    let buses = fader + 4;
    let master = buses + constant("BUSES").expect("a count") * chain * 4;
    assert_eq!(constant("TELEMETRY_STAGE_FADER_OFFSET"), Some(fader));
    assert_eq!(constant("TELEMETRY_STAGES_BUSES_OFFSET"), Some(buses));
    assert_eq!(constant("TELEMETRY_STAGES_MASTER_OFFSET"), Some(master));
    assert_eq!(constant("TELEMETRY_BYTES"), Some(master + chain * 4));
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0e-5 * a.abs().max(b.abs()).max(1.0)
}

fn of(values: &[ParamValue], curve: &str, stepped: bool) -> Vec<ParamValue> {
    let wanted = |value: &&ParamValue| value.curve == curve && value.steps.is_some() == stepped;
    values.iter().filter(wanted).copied().collect()
}

#[test]
fn the_table_covers_every_curve_with_and_without_steps() {
    let values = generate::param_values();
    for curve in ["linear", "exponential"] {
        for stepped in [false, true] {
            let group = of(&values, curve, stepped);
            assert!(group.iter().any(|v| v.normalised <= 0.0 && close(v.real, v.min)));
            assert!(group.iter().any(|v| v.normalised >= 1.0 && close(v.real, v.max)));
            assert!(group.iter().any(|v| v.normalised > 0.0 && v.normalised < 1.0));
        }
    }
    assert!(values.iter().any(|v| v.min < 0.0 && v.max < 0.0), "an all negative range");
    assert!(values.iter().any(|v| v.max / v.min > 1.0e6), "a very wide range");
}

#[test]
fn the_table_holds_every_real_parameter_at_its_ends_and_default() {
    let values = generate::param_values();
    let built_in = [&SHELL, &MIX, &EQ];
    for descriptor in lp_engine::modules().iter().copied().chain(built_in) {
        for param in descriptor.params {
            for normalised in [0.0, param.default, 1.0] {
                let found = values.iter().any(|value| {
                    (value.min, value.max, value.steps)
                        == (param.range.min, param.range.max, param.steps)
                        && value.normalised.to_bits() == normalised.to_bits()
                });
                assert!(found, "{} {} at {normalised}", descriptor.id, param.name);
            }
        }
    }
}

#[test]
fn every_row_is_the_mapping_the_descriptors_state() {
    for value in generate::param_values() {
        let at = match value.steps {
            None => value.normalised,
            Some(steps) => {
                let last = f32::from(steps - 1);
                (value.normalised * last + 0.5).floor() / last
            }
        };
        let expected = match value.curve {
            "linear" => value.min + at * (value.max - value.min),
            _ => value.min * (value.max / value.min).powf(at),
        };
        assert!(close(value.real, expected), "{value:?} should be {expected}");
    }
}

fn declared(types: &str, name: &str) -> bool {
    [format!("export type {name} ="), format!("export interface {name} ")]
        .iter()
        .any(|head| types.contains(head.as_str()))
}

#[test]
fn the_bridge_and_the_link_get_their_messages_typed_and_checked() {
    let types = generate::types().expect("types");
    for name in ["BridgeMessage", "AppMessage", "ActionContract", "BridgeTexts", "View", "Approval"]
    {
        assert!(declared(&types, name), "{name}");
    }
    let schema = generate::schema().expect("schemas");
    for name in ["Action", "Event", "BridgeMessage", "AppMessage"] {
        assert!(schema.contains(&format!("\"{name}\": {{")), "{name}");
    }
}

#[test]
fn the_bridge_is_given_every_contract_and_the_words_for_its_tools() {
    let agent = generate::agent().expect("the agent table");
    let head = "export const actionContracts: readonly ActionContract[] = ";
    let table: serde_json::Value = agent
        .lines()
        .find_map(|line| line.strip_prefix(head))
        .and_then(|json| serde_json::from_str(json.trim_end_matches(';')).ok())
        .expect("a table of contracts");
    let row = |kind: &str| {
        let rows = table.as_array().expect("rows");
        rows.iter().find(|row| row["kind"] == kind).cloned().expect("a row")
    };
    assert_eq!(table.as_array().map(Vec::len), Some(lp_editor::protocol::ActionKind::ALL.len()));
    assert_eq!(row("put_step")["agent"], "apply");
    assert_eq!(row("put_step")["contract"]["reversal"], "undo");
    assert_eq!(row("delete_song")["agent"], "ask");
    assert_eq!(row("tick")["agent"], "refuse");
    for tool in ["status", "describe_actions", "read_state", "act", "show"] {
        assert!(agent.contains(&format!("\"tool\":\"{tool}\"")), "{tool}");
    }
}
