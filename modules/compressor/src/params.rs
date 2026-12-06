use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

pub(crate) const DEEPEST_THRESHOLD_DB: f32 = -40.0;
const AUTO_FAST_SHARE: f32 = 0.2;

pub(crate) const AMOUNT: Param = Param {
    id: ParamId(0),
    name: "Amount",
    unit: Unit::Percent,
    range: Range { min: 0.0, max: 100.0 },
    curve: Curve::Linear,
    default: 0.35,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Level,
    help: "amount",
};

pub(crate) const ATTACK: Param = Param {
    id: ParamId(2),
    name: "Attack",
    unit: Unit::Seconds,
    range: Range { min: 0.0001, max: 0.1 },
    curve: Curve::Exponential,
    default: 0.6667,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Envelope,
    help: "attack",
};

pub(crate) const RELEASE: Param = Param {
    id: ParamId(3),
    name: "Release",
    unit: Unit::Seconds,
    range: Range { min: 0.05, max: 1.5 },
    curve: Curve::Exponential,
    default: 0.5268,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Envelope,
    help: "release",
};

pub(crate) const RATIO: Param = Param {
    id: ParamId(1),
    name: "Ratio",
    unit: Unit::None,
    range: Range { min: 1.0, max: 20.0 },
    curve: Curve::Exponential,
    default: 0.3667,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Level,
    help: "ratio",
};

pub(crate) const CHARACTER: Param = Param {
    id: ParamId(7),
    name: "Character",
    unit: Unit::None,
    range: Range { min: 0.0, max: 1.0 },
    curve: Curve::Linear,
    default: 1.0,
    steps: Some(2),
    labels: &["Clean", "Glue"],
    page: 1,
    main: false,
    visual: Visual::Waveform,
    help: "character",
};

pub(crate) const LOW_CUT: Param = Param {
    id: ParamId(6),
    name: "Low cut",
    unit: Unit::Hertz,
    range: Range { min: 20.0, max: 500.0 },
    curve: Curve::Exponential,
    default: 0.0,
    steps: None,
    labels: &[],
    page: 1,
    main: false,
    visual: Visual::Response,
    help: "low_cut",
};

pub(crate) const AUTO_RELEASE: Param = Param {
    id: ParamId(8),
    name: "Auto release",
    unit: Unit::None,
    range: Range { min: 0.0, max: 1.0 },
    curve: Curve::Linear,
    default: 1.0,
    steps: Some(2),
    labels: &["Off", "On"],
    page: 1,
    main: false,
    visual: Visual::Envelope,
    help: "auto_release",
};

pub(crate) const KNEE: Param = Param {
    id: ParamId(4),
    name: "Knee",
    unit: Unit::Decibels,
    range: Range { min: 0.0, max: 24.0 },
    curve: Curve::Linear,
    default: 0.25,
    steps: None,
    labels: &[],
    page: 1,
    main: false,
    visual: Visual::Level,
    help: "knee",
};

pub(crate) const AVERAGE: Param = Param {
    id: ParamId(10),
    name: "Average",
    unit: Unit::Percent,
    range: Range { min: 0.0, max: 100.0 },
    curve: Curve::Linear,
    default: 0.3,
    steps: None,
    labels: &[],
    page: 1,
    main: false,
    visual: Visual::Level,
    help: "average",
};

pub(crate) const MAKEUP: Param = Param {
    id: ParamId(9),
    name: "Make-up",
    unit: Unit::Decibels,
    range: Range { min: -12.0, max: 12.0 },
    curve: Curve::Linear,
    default: 0.5,
    steps: None,
    labels: &[],
    page: 1,
    main: false,
    visual: Visual::Level,
    help: "makeup",
};

pub(crate) const PARAMS: [Param; 10] =
    [AMOUNT, ATTACK, RELEASE, RATIO, CHARACTER, LOW_CUT, AUTO_RELEASE, KNEE, AVERAGE, MAKEUP];

const OLD_THRESHOLD: Range = Range { min: -60.0, max: 0.0 };
const OLD_RELEASE: Range = Range { min: 0.01, max: 1.0 };
const OLD_MAKEUP: ParamId = ParamId(5);

fn from_version_1(values: &mut dyn StoredValues) {
    if let Some(threshold) = values.get(AMOUNT.id) {
        let db = math::lerp(OLD_THRESHOLD.min, OLD_THRESHOLD.max, threshold);
        values.set(AMOUNT.id, (db / DEEPEST_THRESHOLD_DB).clamp(0.0, 1.0));
    }
    if let Some(release) = values.get(RELEASE.id) {
        let seconds = math::exponential(release, OLD_RELEASE.min, OLD_RELEASE.max);
        values.set(RELEASE.id, position_of(&RELEASE, seconds));
    }
    values.remove(OLD_MAKEUP);
}

fn position_of(param: &Param, real: f32) -> f32 {
    let Range { min, max } = param.range;
    (math::log2(real / min) / math::log2(max / min)).clamp(0.0, 1.0)
}

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.compressor",
    name: "Compressor",
    kind: Kind::Effect,
    version: 2,
    migrations: &[Migration { from: 1, apply: from_version_1 }],
    teaches: "controlling loudness over time",
    flags: Flags::SIDECHAIN,
    gain: 1.0,
    cost: lp_module::Cost::Light,
    pages: &[Page { name: "Compression" }, Page { name: "Detail" }],
    params: &PARAMS,
};

fn real(param: &Param, value: f32) -> f32 {
    match param.curve {
        Curve::Linear => param.linear_value(value),
        Curve::Exponential => math::exponential(value, param.range.min, param.range.max),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Character {
    Clean,
    Glue,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Transfer {
    pub(crate) threshold_db: f32,
    pub(crate) ratio: f32,
    pub(crate) knee_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Times {
    pub(crate) attack_seconds: f32,
    pub(crate) release_seconds: f32,
    pub(crate) auto: bool,
}

impl Times {
    pub(crate) fn fast_release_seconds(&self) -> f32 {
        if self.auto { self.release_seconds * AUTO_FAST_SHARE } else { self.release_seconds }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) curve: Transfer,
    pub(crate) times: Times,
    pub(crate) average: f32,
    pub(crate) low_cut_hz: f32,
    pub(crate) character: Character,
    pub(crate) trim_db: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[amount, attack, release, ratio, character, low_cut, auto, knee, average, makeup] =
            values
        else {
            return None;
        };
        Some(Self {
            curve: Transfer {
                threshold_db: amount.clamp(0.0, 1.0) * DEEPEST_THRESHOLD_DB,
                ratio: real(&RATIO, ratio),
                knee_db: real(&KNEE, knee),
            },
            times: Times {
                attack_seconds: real(&ATTACK, attack),
                release_seconds: real(&RELEASE, release),
                auto: AUTO_RELEASE.position(auto) == 1,
            },
            average: average.clamp(0.0, 1.0),
            low_cut_hz: real(&LOW_CUT, low_cut),
            character: if CHARACTER.position(character) == 1 {
                Character::Glue
            } else {
                Character::Clean
            },
            trim_db: real(&MAKEUP, makeup),
        })
    }
}
