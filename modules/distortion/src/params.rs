use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

use crate::shaper;

pub(crate) const PARAMS: usize = 4;

pub(crate) const TYPE: Param = Param {
    id: ParamId(0),
    name: "Type",
    unit: Unit::None,
    range: Range { min: 0.0, max: 3.0 },
    curve: Curve::Linear,
    default: 0.0,
    steps: Some(4),
    labels: &["Overdrive", "Fold", "Rate", "Bits"],
    page: 0,
    main: true,
    visual: Visual::Waveform,
    help: "type",
};

pub(crate) const AMOUNT: Param = Param {
    id: ParamId(1),
    name: "Amount",
    unit: Unit::Percent,
    range: Range { min: 0.0, max: 100.0 },
    curve: Curve::Linear,
    default: 0.4,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Waveform,
    help: "amount",
};

pub(crate) const TONE: Param = Param {
    id: ParamId(2),
    name: "Tone",
    unit: Unit::Hertz,
    range: Range { min: 400.0, max: 18_000.0 },
    curve: Curve::Exponential,
    default: 0.8,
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

const DROPPED_AFTER_FIRST: [ParamId; 2] = [ParamId(4), ParamId(5)];
const FIRST_LEVEL_DEFAULT: f32 = 0.6;

fn from_first_version(values: &mut dyn StoredValues) {
    let level = values.get(OUTPUT.id).unwrap_or(FIRST_LEVEL_DEFAULT);
    values.set(OUTPUT.id, level.clamp(0.0, 1.0));
    for dropped in DROPPED_AFTER_FIRST {
        values.remove(dropped);
    }
}

const SECOND_VERSION_TYPES: [Shape; 3] = [Shape::Overdrive, Shape::Fold, Shape::Rate];
const SECOND_VERSION_CRUSH_OCTAVES_DOWN: f32 = 4.0;
const SECOND_VERSION_AMOUNT_DEFAULT: f32 = 0.4;

fn from_second_version(values: &mut dyn StoredValues) {
    let Some(kind) = values.get(TYPE.id) else { return };
    let last = SECOND_VERSION_TYPES.len() - 1;
    let place = math::to_usize(kind.clamp(0.0, 1.0) * math::from_usize(last) + 0.5).min(last);
    let shape = SECOND_VERSION_TYPES.get(place).copied().unwrap_or(Shape::Overdrive);
    values.set(TYPE.id, shape.stored());
    if shape == Shape::Rate {
        let amount = values.get(AMOUNT.id).unwrap_or(SECOND_VERSION_AMOUNT_DEFAULT).clamp(0.0, 1.0);
        let octaves = SECOND_VERSION_CRUSH_OCTAVES_DOWN * amount;
        values.set(AMOUNT.id, shaper::rate_amount_for_octaves_down(octaves));
    }
}

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.distortion",
    name: "Distortion",
    kind: Kind::Effect,
    version: 3,
    migrations: &[
        Migration { from: 1, apply: from_first_version },
        Migration { from: 2, apply: from_second_version },
    ],
    teaches: "new harmonics from an overdriven, folded or reduced waveform",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Distortion" }],
    params: &[TYPE, AMOUNT, TONE, OUTPUT],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Overdrive,
    Fold,
    Rate,
    Bits,
}

const SHAPES: [Shape; 4] = [Shape::Overdrive, Shape::Fold, Shape::Rate, Shape::Bits];

impl Shape {
    fn at(position: u16) -> Self {
        SHAPES.get(usize::from(position)).copied().unwrap_or(Self::Bits)
    }

    fn stored(self) -> f32 {
        let place = SHAPES.iter().position(|shape| *shape == self).unwrap_or(0);
        math::from_usize(place) / math::from_usize(SHAPES.len() - 1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) shape: Shape,
    pub(crate) amount: f32,
    pub(crate) tone_hz: f32,
    pub(crate) level: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let values: &[f32; PARAMS] = values.try_into().ok()?;
        let &[kind, amount, tone, output] = values;
        Some(Self {
            shape: Shape::at(TYPE.position(kind)),
            amount: amount.clamp(0.0, 1.0),
            tone_hz: math::exponential(tone.clamp(0.0, 1.0), TONE.range.min, TONE.range.max),
            level: math::db_to_gain(OUTPUT.linear_value(output.clamp(0.0, 1.0))),
        })
    }
}
