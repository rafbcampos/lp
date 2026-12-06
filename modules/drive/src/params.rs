use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

use crate::saturator;

pub(crate) const PARAMS: usize = 4;

pub(crate) const TYPE: Param = Param {
    id: ParamId(5),
    name: "Type",
    unit: Unit::None,
    range: Range { min: 0.0, max: 2.0 },
    curve: Curve::Linear,
    default: 0.0,
    steps: Some(3),
    labels: &["Tape", "Tube", "Console"],
    page: 0,
    main: true,
    visual: Visual::Waveform,
    help: "type",
};

pub(crate) const DRIVE: Param = Param {
    id: ParamId(0),
    name: "Drive",
    unit: Unit::Percent,
    range: Range { min: 0.0, max: 100.0 },
    curve: Curve::Linear,
    default: 0.4,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Waveform,
    help: "drive",
};

pub(crate) const TONE: Param = Param {
    id: ParamId(2),
    name: "Tone",
    unit: Unit::Hertz,
    range: Range { min: 800.0, max: 18_000.0 },
    curve: Curve::Exponential,
    default: 1.0,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Response,
    help: "tone",
};

pub(crate) const OUTPUT: Param = Param {
    id: ParamId(3),
    name: "Output",
    unit: Unit::Decibels,
    range: Range { min: -24.0, max: 12.0 },
    curve: Curve::Linear,
    default: 2.0 / 3.0,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Level,
    help: "output",
};

const DROPPED_AFTER_FIRST: [ParamId; 2] = [ParamId(1), ParamId(4)];
const FIRST_DRIVE_DEFAULT: f32 = 0.35;
const FIRST_DRIVE_DB: (f32, f32) = (0.0, 36.0);
const FIRST_TONE_DEFAULT: f32 = 0.9;

fn from_first_version(values: &mut dyn StoredValues) {
    let first_drive = values.get(DRIVE.id).unwrap_or(FIRST_DRIVE_DEFAULT).clamp(0.0, 1.0);
    let pushed_db = math::lerp(FIRST_DRIVE_DB.0, FIRST_DRIVE_DB.1, first_drive);
    values.set(DRIVE.id, saturator::drive_for_tape_input_db(pushed_db));
    let tone = values.get(TONE.id).unwrap_or(FIRST_TONE_DEFAULT);
    values.set(TONE.id, tone.clamp(0.0, 1.0));
    for dropped in DROPPED_AFTER_FIRST {
        values.remove(dropped);
    }
}

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.drive",
    name: "Drive",
    kind: Kind::Effect,
    version: 2,
    migrations: &[Migration { from: 1, apply: from_first_version }],
    teaches: "warmth from tape, tubes and a pushed mixing desk",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Saturation" }],
    params: &[TYPE, DRIVE, TONE, OUTPUT],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Character {
    Tape,
    Tube,
    Console,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) character: Character,
    pub(crate) drive: f32,
    pub(crate) tone_hz: f32,
    pub(crate) level: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let values: &[f32; PARAMS] = values.try_into().ok()?;
        let &[kind, drive, tone, output] = values;
        Some(Self {
            character: match TYPE.position(kind) {
                0 => Character::Tape,
                1 => Character::Tube,
                _ => Character::Console,
            },
            drive: drive.clamp(0.0, 1.0),
            tone_hz: math::exponential(tone.clamp(0.0, 1.0), TONE.range.min, TONE.range.max),
            level: math::db_to_gain(OUTPUT.linear_value(output.clamp(0.0, 1.0))),
        })
    }
}
