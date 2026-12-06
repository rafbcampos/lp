use std::fmt::Write as _;
use std::fs;
use std::mem::{offset_of, size_of};
use std::path::Path;

use lp_editor::agent::{AppMessage, BridgeMessage, bridge_texts};
use lp_editor::contract::action_contracts;
use lp_editor::protocol::{Action, Event};
use lp_editor::{Editor, Entropy};
use lp_engine::Limits;
use lp_engine::command::{
    CHAIN_BUS, CHAIN_MASTER, CHAIN_TRACK, InsertRecord, KIND_LIVE_NOTE_OFF, KIND_LIVE_NOTE_ON,
    KIND_NOTE_OFF, KIND_NOTE_ON, KIND_SAMPLE_BEGIN, KIND_SAMPLE_CHUNK, KIND_SAMPLE_READY,
    KIND_SET_INSERT, LiveNoteOff, LiveNoteOn, NoteOff, NoteOn, PatternId, SAMPLE_CHUNK_FRAMES,
    SAMPLE_CHUNK_HEADER_BYTES, SampleBegin, SampleChunkHeader, SampleReady,
};
use lp_engine::params::{EQ, MIX, SHELL, real_value};
use lp_engine::reply::{
    KIND_LOST, KIND_NOTE_STAMP, KIND_PARAM_STAMP, KIND_SCOPE, KIND_SONG_ENDED, KIND_TELEMETRY,
    Lost, NO_SONG_ROW, NoteStamp, ParamStamp, SCOPE_CHUNK, SCOPE_FRAMES, Scope, SongEnded,
    TELEMETRY_INTERVAL, Telemetry,
};
use lp_module::{Curve, Param, Range};
use schemars::SchemaGenerator;
use ts_rs::TS;

use crate::{Error, acknowledgements, laws};

pub const HEADER: &str = "// Generated from the Rust core by `lp-cli generate`. Do not edit.\n";

pub const TYPES_FILE: &str = "protocol.ts";
pub const SCHEMA_FILE: &str = "schema.ts";
pub const RECORDS_FILE: &str = "records.ts";
pub const ACKNOWLEDGEMENTS_FILE: &str = "acknowledgements.ts";
pub const PARAM_VALUES_FILE: &str = "param-values.ts";
pub const AGENT_FILE: &str = "agent.ts";
pub const CATALOG_FILE: &str = "catalog.ts";
pub const LAWS_FILE: &str = "laws.ts";
pub const SHAPES_FILE: &str = "shapes.ts";
pub const SCHEMA_ID: &str = "protocol";

pub fn types() -> Result<String, Error> {
    let config = ts_rs::Config::new();
    let mut out = String::from(HEADER);
    for declaration in lp_editor::protocol::typescript(&config) {
        out.push('\n');
        out.push_str(&declaration);
        out.push('\n');
    }
    writeln!(out, "\nexport {}", Telemetry::decl(&config))?;
    Ok(out)
}

pub fn schema() -> Result<String, Error> {
    let mut generator = SchemaGenerator::default();
    let checked = [
        ("Action", generator.subschema_for::<Action>()),
        ("Event", generator.subschema_for::<Event>()),
        ("Telemetry", generator.subschema_for::<Telemetry>()),
        ("BridgeMessage", generator.subschema_for::<BridgeMessage>()),
        ("AppMessage", generator.subschema_for::<AppMessage>()),
    ];
    let mut definitions = generator.take_definitions(true);
    for (name, schema) in &checked {
        if !definitions.contains_key(*name) {
            definitions.insert((*name).to_owned(), serde_json::to_value(schema)?);
        }
    }
    let names: Vec<&str> = checked.iter().map(|(name, _)| *name).collect();
    let names = serde_json::to_string(&names)?;
    let schema = serde_json::json!({ "$id": SCHEMA_ID, "$defs": definitions });
    let json = serde_json::to_string_pretty(&schema)?;
    Ok(format!(
        "{HEADER}\nexport const checked = {names} as const;\n\nexport const schema = {json};\n"
    ))
}

#[must_use]
pub fn records() -> String {
    let constants = [
        ("SAMPLE_RATE", size(lp_module::SAMPLE_RATE)),
        ("SAMPLE_FILE_MOST_BYTES", lp_editor::samples::MAX_FILE_BYTES),
        ("TICK_RATE_DIVISOR", size(lp_engine::TICK_RATE_DIVISOR)),
        ("RECORD_HEADER_BYTES", lp_engine::HEADER_BYTES),
        ("RECORD_KIND_OFFSET", 0),
        ("RECORD_LENGTH_OFFSET", 2),
        ("NOTE_ON_KIND", usize::from(KIND_NOTE_ON)),
        ("NOTE_ON_BYTES", size_of::<NoteOn>()),
        ("NOTE_ON_PITCH_OFFSET", offset_of!(NoteOn, pitch)),
        ("NOTE_ON_VELOCITY_OFFSET", offset_of!(NoteOn, velocity)),
        ("NOTE_OFF_KIND", usize::from(KIND_NOTE_OFF)),
        ("NOTE_OFF_BYTES", size_of::<NoteOff>()),
        ("NOTE_OFF_PITCH_OFFSET", offset_of!(NoteOff, pitch)),
        ("NO_SONG_ROW", usize::from(NO_SONG_ROW)),
        ("SONG_ENDED_KIND", usize::from(KIND_SONG_ENDED)),
        ("SONG_ENDED_BYTES", size_of::<SongEnded>()),
        ("PARAM_STAMP_KIND", usize::from(KIND_PARAM_STAMP)),
        ("PARAM_STAMP_BYTES", size_of::<ParamStamp>()),
        ("LOST_KIND", usize::from(KIND_LOST)),
        ("LOST_BYTES", size_of::<Lost>()),
        ("LOST_STAMPS_OFFSET", offset_of!(Lost, stamps)),
        ("LOST_COMMAND_BATCHES_OFFSET", offset_of!(Lost, command_batches)),
        ("TRACKS", lp_engine::command::TRACKS),
        ("MOD_SLOTS", lp_engine::MOD_SLOTS),
        ("BUSES", usize::from(Limits::FULL.buses)),
        ("INSERT_SLOTS", usize::from(Limits::FULL.inserts)),
        ("CHAIN_TRACK", usize::from(CHAIN_TRACK)),
        ("CHAIN_BUS", usize::from(CHAIN_BUS)),
        ("CHAIN_MASTER", usize::from(CHAIN_MASTER)),
        ("SET_INSERT_KIND", usize::from(KIND_SET_INSERT)),
        ("SET_INSERT_BYTES", size_of::<InsertRecord>()),
        ("SET_INSERT_CHAIN_OFFSET", offset_of!(InsertRecord, chain)),
        ("SET_INSERT_OWNER_OFFSET", offset_of!(InsertRecord, owner)),
        ("SET_INSERT_SLOT_OFFSET", offset_of!(InsertRecord, slot)),
        ("SET_INSERT_MODULE_OFFSET", offset_of!(InsertRecord, module)),
        ("NO_PATTERN", usize::from(PatternId::NONE.0)),
        ("LIVE_NOTE_ON_KIND", usize::from(KIND_LIVE_NOTE_ON)),
        ("LIVE_NOTE_ON_BYTES", size_of::<LiveNoteOn>()),
        ("LIVE_NOTE_ON_TRACK_OFFSET", offset_of!(LiveNoteOn, track)),
        ("LIVE_NOTE_ON_ROW_OFFSET", offset_of!(LiveNoteOn, row)),
        ("LIVE_NOTE_ON_PITCH_OFFSET", offset_of!(LiveNoteOn, pitch)),
        ("LIVE_NOTE_ON_VELOCITY_OFFSET", offset_of!(LiveNoteOn, velocity)),
        ("LIVE_NOTE_OFF_KIND", usize::from(KIND_LIVE_NOTE_OFF)),
        ("LIVE_NOTE_OFF_BYTES", size_of::<LiveNoteOff>()),
        ("LIVE_NOTE_OFF_TRACK_OFFSET", offset_of!(LiveNoteOff, track)),
        ("LIVE_NOTE_OFF_ROW_OFFSET", offset_of!(LiveNoteOff, row)),
        ("LIVE_NOTE_OFF_PITCH_OFFSET", offset_of!(LiveNoteOff, pitch)),
        ("NOTE_STAMP_KIND", usize::from(KIND_NOTE_STAMP)),
        ("NOTE_STAMP_BYTES", size_of::<NoteStamp>()),
        ("SCOPE_KIND", usize::from(KIND_SCOPE)),
        ("SCOPE_BYTES", size_of::<Scope>()),
        ("SCOPE_SAMPLES_OFFSET", offset_of!(Scope, frames)),
        ("SCOPE_FIRST_OFFSET", offset_of!(Scope, first)),
        ("SCOPE_FRAMES", SCOPE_FRAMES),
        ("SCOPE_CHUNK", SCOPE_CHUNK),
        ("TELEMETRY_INTERVAL_FRAMES", size(TELEMETRY_INTERVAL)),
        ("SAMPLE_BEGIN_KIND", usize::from(KIND_SAMPLE_BEGIN)),
        ("SAMPLE_BEGIN_BYTES", size_of::<SampleBegin>()),
        ("SAMPLE_BEGIN_SAMPLE_OFFSET", offset_of!(SampleBegin, sample)),
        ("SAMPLE_BEGIN_FRAMES_OFFSET", offset_of!(SampleBegin, frames)),
        ("SAMPLE_BEGIN_CHANNELS_OFFSET", offset_of!(SampleBegin, channels)),
        ("SAMPLE_CHUNK_KIND", usize::from(KIND_SAMPLE_CHUNK)),
        ("SAMPLE_CHUNK_HEADER_BYTES", SAMPLE_CHUNK_HEADER_BYTES),
        ("SAMPLE_CHUNK_SAMPLE_OFFSET", offset_of!(SampleChunkHeader, sample)),
        ("SAMPLE_CHUNK_FIRST_FRAME_OFFSET", offset_of!(SampleChunkHeader, first_frame)),
        ("SAMPLE_CHUNK_FRAMES", SAMPLE_CHUNK_FRAMES),
        ("SAMPLE_READY_KIND", usize::from(KIND_SAMPLE_READY)),
        ("SAMPLE_READY_BYTES", size_of::<SampleReady>()),
    ];
    let mut out = String::from(HEADER);
    out.push_str("// Records are little-endian: kind u16, length u16, payload.\n\n");
    for (name, value) in constants.into_iter().chain(telemetry_fields()) {
        let _ = writeln!(out, "export const {name} = {value};");
    }
    out.push_str("\nexport const moduleNumbers = {\n");
    for module in lp_engine::modules() {
        if let Some(number) = lp_engine::module_number(module.id) {
            let _ = writeln!(out, "  '{}': {},", module.id, number.0);
        }
    }
    out.push_str("} as const;\n");
    out
}

fn telemetry_fields() -> [(&'static str, usize); 30] {
    [
        ("TELEMETRY_KIND", usize::from(KIND_TELEMETRY)),
        ("TELEMETRY_BYTES", size_of::<Telemetry>()),
        ("TELEMETRY_FRAME_OFFSET", offset_of!(Telemetry, frame)),
        ("TELEMETRY_PEAK_LEFT_OFFSET", offset_of!(Telemetry, peak_left)),
        ("TELEMETRY_PEAK_RIGHT_OFFSET", offset_of!(Telemetry, peak_right)),
        ("TELEMETRY_ACTIVE_VOICES_OFFSET", offset_of!(Telemetry, active_voices)),
        ("TELEMETRY_TEMPO_OFFSET", offset_of!(Telemetry, tempo_cbpm)),
        ("TELEMETRY_TICK_OFFSET", offset_of!(Telemetry, tick)),
        ("TELEMETRY_ROW_START_OFFSET", offset_of!(Telemetry, row_start)),
        ("TELEMETRY_PATTERN_OFFSET", offset_of!(Telemetry, pattern)),
        ("TELEMETRY_QUEUED_OFFSET", offset_of!(Telemetry, queued)),
        ("TELEMETRY_PLAYING_OFFSET", offset_of!(Telemetry, playing)),
        ("TELEMETRY_TRACK_PEAKS_OFFSET", offset_of!(Telemetry, track_peaks)),
        ("TELEMETRY_MOD_SLOTS_OFFSET", offset_of!(Telemetry, mod_slots)),
        ("TELEMETRY_MOD_INSTRUMENT_OFFSET", offset_of!(Telemetry, mod_instrument)),
        ("TELEMETRY_LOAD_OFFSET", offset_of!(Telemetry, load)),
        ("TELEMETRY_SONG_ROW_OFFSET", offset_of!(Telemetry, song_row)),
        ("TELEMETRY_METER_OFFSET", offset_of!(Telemetry, meter)),
        ("TELEMETRY_METERED_OFFSET", offset_of!(Telemetry, metered)),
        ("TELEMETRY_PLAYHEADS_OFFSET", offset_of!(Telemetry, playheads)),
        ("TELEMETRY_PLAYHEAD_INSTRUMENT_OFFSET", offset_of!(Telemetry, playhead_instrument)),
        ("TELEMETRY_STAGES_TRACK_OFFSET", offset_of!(Telemetry, stages_track)),
        ("TELEMETRY_STAGE_FADER_OFFSET", offset_of!(Telemetry, stage_fader)),
        ("TELEMETRY_STAGES_BUSES_OFFSET", offset_of!(Telemetry, stages_buses)),
        ("TELEMETRY_STAGES_MASTER_OFFSET", offset_of!(Telemetry, stages_master)),
        ("CHAIN_STAGES", lp_engine::reply::CHAIN_STAGES),
        ("CHAIN_STAGE_IN", lp_engine::reply::CHAIN_STAGE_IN),
        ("CHAIN_STAGE_EQ", lp_engine::reply::CHAIN_STAGE_EQ),
        ("PLAYHEADS", lp_engine::reply::PLAYHEADS),
        ("NO_PLAYHEAD", usize::try_from(lp_engine::reply::NO_PLAYHEAD).unwrap_or(usize::MAX)),
    ]
}

fn size(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamValue {
    pub min: f32,
    pub max: f32,
    pub curve: &'static str,
    pub steps: Option<u16>,
    pub normalised: f32,
    pub real: f32,
}

const POINTS: [f32; 9] = [0.0, 0.1, 0.25, 0.333, 0.5, 0.501, 0.75, 0.9, 1.0];

const EDGES: [(Curve, Option<u16>, Range); 10] = [
    (Curve::Linear, None, Range { min: -20.0, max: -5.0 }),
    (Curve::Linear, None, Range { min: 0.0, max: 1.0e-4 }),
    (Curve::Linear, None, Range { min: -1.0e6, max: 1.0e6 }),
    (Curve::Linear, Some(2), Range { min: -1.0, max: 1.0 }),
    (Curve::Linear, Some(128), Range { min: 0.0, max: 127.0 }),
    (Curve::Exponential, None, Range { min: 1.0e-4, max: 1.0e4 }),
    (Curve::Exponential, None, Range { min: 1.0, max: 1.001 }),
    (Curve::Exponential, None, Range { min: 20.0, max: 20_000.0 }),
    (Curve::Exponential, Some(2), Range { min: 0.5, max: 2.0 }),
    (Curve::Exponential, Some(11), Range { min: 1.0, max: 1024.0 }),
];

fn curve_name(curve: Curve) -> &'static str {
    match curve {
        Curve::Linear => "linear",
        Curve::Exponential => "exponential",
    }
}

#[must_use]
pub fn param_values() -> Vec<ParamValue> {
    let built_in = [&SHELL, &MIX, &EQ];
    let descriptors = lp_engine::modules().iter().copied().chain(built_in);
    let params: Vec<Param> =
        descriptors.flat_map(|descriptor| descriptor.params).copied().collect();
    let edges = EDGES.iter().filter_map(|(curve, steps, range)| {
        params.first().map(|param| Param {
            curve: *curve,
            steps: *steps,
            range: *range,
            default: 0.5,
            ..*param
        })
    });
    let mut values: Vec<ParamValue> = Vec::new();
    for param in params.iter().copied().chain(edges) {
        for normalised in POINTS.into_iter().chain([param.default]) {
            let value = ParamValue {
                min: param.range.min,
                max: param.range.max,
                curve: curve_name(param.curve),
                steps: param.steps,
                normalised,
                real: real_value(&param, normalised),
            };
            if !values.contains(&value) {
                values.push(value);
            }
        }
    }
    values
}

#[must_use]
pub fn param_values_table() -> String {
    let mut out = format!(
        "{HEADER}\nimport type {{ ParamCurve }} from './protocol.ts';\n\n\
         export interface ParamValue {{\n  readonly min: number;\n  readonly max: number;\n  \
         readonly curve: ParamCurve;\n  readonly steps: number | null;\n  \
         readonly normalised: number;\n  readonly real: number;\n}}\n\n\
         export const paramValues: readonly ParamValue[] = [\n"
    );
    for value in param_values() {
        let steps = value.steps.map_or_else(|| "null".to_owned(), |steps| steps.to_string());
        let _ = writeln!(
            out,
            "  {{ min: {}, max: {}, curve: '{}', steps: {steps}, normalised: {}, real: {} }},",
            value.min, value.max, value.curve, value.normalised, value.real
        );
    }
    out.push_str("];\n");
    out
}

pub fn acknowledgements_list() -> Result<String, Error> {
    let json = serde_json::to_string_pretty(&acknowledgements::all()?)?;
    Ok(format!(
        "{HEADER}\nexport interface Acknowledgement {{\n  readonly name: string;\n  \
         readonly licence: string;\n  readonly authors: readonly string[];\n  \
         readonly notice: string;\n}}\n\n\
         export const acknowledgements: readonly Acknowledgement[] = {json};\n"
    ))
}

pub fn agent() -> Result<String, Error> {
    let contracts = serde_json::to_string(&action_contracts())?;
    let texts = serde_json::to_string(&bridge_texts())?;
    Ok(format!(
        "{HEADER}\nimport type {{ ActionContract, BridgeTexts }} from './protocol.ts';\n\n\
         export const actionContracts: readonly ActionContract[] = {contracts};\n\n\
         export const bridgeTexts: BridgeTexts = {texts};\n"
    ))
}

pub fn catalog() -> Result<String, Error> {
    let catalog = Editor::new(Entropy(0))
        .state()
        .into_iter()
        .find_map(|event| match event {
            Event::Catalog(catalog) => Some(catalog),
            _ => None,
        })
        .ok_or("the editor sends no catalog")?;
    let modules = serde_json::to_string_pretty(&catalog.modules)?;
    let shell = serde_json::to_string_pretty(&catalog.shell)?;
    Ok(format!(
        "{HEADER}\nimport type {{ ModuleView }} from './protocol.ts';\n\n\
         export const catalogModules: readonly ModuleView[] = {modules};\n\n\
         export const catalogShell: ModuleView = {shell};\n"
    ))
}

pub fn write_all(dir: &Path) -> Result<(), Error> {
    fs::create_dir_all(dir)?;
    fs::write(dir.join(CATALOG_FILE), catalog()?)?;
    fs::write(dir.join(LAWS_FILE), laws::laws_table()?)?;
    fs::write(dir.join(SHAPES_FILE), laws::shapes_table()?)?;
    fs::write(dir.join(AGENT_FILE), agent()?)?;
    fs::write(dir.join(TYPES_FILE), types()?)?;
    fs::write(dir.join(SCHEMA_FILE), schema()?)?;
    fs::write(dir.join(RECORDS_FILE), records())?;
    fs::write(dir.join(ACKNOWLEDGEMENTS_FILE), acknowledgements_list()?)?;
    fs::write(dir.join(PARAM_VALUES_FILE), param_values_table())?;
    Ok(())
}
