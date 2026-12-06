use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

pub(crate) const PARAMS: usize = 5;

const FIRST_VERSION_LAST_TYPE: f32 = 3.0;
const LAST_TYPE: f32 = 4.0;
const LADDER_RESONANCE_REACH: f32 = 0.9;

pub(crate) const TYPE: Param = Param {
    id: ParamId(0),
    name: "Type",
    unit: Unit::None,
    range: Range { min: 0.0, max: LAST_TYPE },
    curve: Curve::Linear,
    default: 0.0,
    steps: Some(5),
    labels: &["Low-pass", "High-pass", "Band-pass", "Notch", "Ladder low-pass"],
    page: 0,
    main: true,
    visual: Visual::Response,
    help: "type",
};

pub(crate) const CUTOFF: Param = Param {
    id: ParamId(1),
    name: "Cutoff",
    unit: Unit::Hertz,
    range: Range { min: 20.0, max: 20_000.0 },
    curve: Curve::Exponential,
    default: 0.75,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Response,
    help: "cutoff",
};

pub(crate) const RESONANCE: Param = Param {
    id: ParamId(2),
    name: "Resonance",
    unit: Unit::Percent,
    range: Range { min: 0.0, max: 100.0 },
    curve: Curve::Linear,
    default: 0.15,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Response,
    help: "resonance",
};

pub(crate) const DRIVE: Param = Param {
    id: ParamId(3),
    name: "Drive",
    unit: Unit::Percent,
    range: Range { min: 0.0, max: 100.0 },
    curve: Curve::Linear,
    default: 0.0,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Waveform,
    help: "drive",
};

pub(crate) const SLOPE: Param = Param {
    id: ParamId(4),
    name: "Slope",
    unit: Unit::None,
    range: Range { min: 0.0, max: 1.0 },
    curve: Curve::Linear,
    default: 1.0,
    steps: Some(2),
    labels: &["12 dB per octave", "24 dB per octave"],
    page: 1,
    main: false,
    visual: Visual::Response,
    help: "slope",
};

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.filter",
    name: "Filter",
    kind: Kind::Effect,
    version: 2,
    migrations: &[Migration { from: 1, apply: the_ladder_joins_the_types }],
    teaches: "carving sound with a resonant cutoff",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Medium,
    pages: &[Page { name: "Cutoff" }, Page { name: "Slope" }],
    params: &[TYPE, CUTOFF, RESONANCE, DRIVE, SLOPE],
};

fn the_ladder_joins_the_types(values: &mut dyn StoredValues) {
    if let Some(kind) = values.get(TYPE.id) {
        values.set(TYPE.id, kind * FIRST_VERSION_LAST_TYPE / LAST_TYPE);
    }
}

fn real(param: &Param, value: f32) -> f32 {
    match param.curve {
        Curve::Linear => param.linear_value(value),
        Curve::Exponential => math::exponential(value, param.range.min, param.range.max),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Weights {
    pub(crate) low: f32,
    pub(crate) high: f32,
    pub(crate) band: f32,
    pub(crate) steep: f32,
    pub(crate) ladder: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) weights: Weights,
    pub(crate) hz: f32,
    pub(crate) resonance: f32,
    pub(crate) ladder_resonance: f32,
    pub(crate) drive: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let values: &[f32; PARAMS] = values.try_into().ok()?;
        let &[kind, cutoff, resonance, drive, slope] = values;
        let (low, high, band, ladder) = match TYPE.position(kind) {
            0 => (1.0, 0.0, 0.0, 0.0),
            1 => (0.0, 1.0, 0.0, 0.0),
            2 => (0.0, 0.0, 1.0, 0.0),
            3 => (1.0, 1.0, 0.0, 0.0),
            _ => (0.0, 0.0, 0.0, 1.0),
        };
        let steep = f32::from(SLOPE.position(slope));
        let resonance = resonance.clamp(0.0, 1.0);
        Some(Self {
            weights: Weights { low, high, band, steep, ladder },
            hz: real(&CUTOFF, cutoff),
            resonance,
            ladder_resonance: resonance * LADDER_RESONANCE_REACH,
            drive: drive.clamp(0.0, 1.0),
        })
    }
}
