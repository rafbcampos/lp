use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

use crate::juno::{Controls, Gains, POST_CUTOFF, RATES};

pub(crate) const PARAMS: usize = 4;
const WIDEST_AMOUNT: f32 = 1.5;

pub(crate) const MODE: Param = Param {
    id: ParamId(7),
    name: "Mode",
    unit: Unit::None,
    range: Range { min: 0.0, max: 3.0 },
    curve: Curve::Linear,
    default: 0.0,
    steps: Some(4),
    labels: &["I", "II", "I+II", "Ensemble"],
    page: 0,
    main: true,
    visual: Visual::Modulation,
    help: "mode",
};

pub(crate) const AMOUNT: Param = Param {
    id: ParamId(1),
    name: "Amount",
    unit: Unit::Percent,
    range: Range { min: 25.0, max: 150.0 },
    curve: Curve::Linear,
    default: 0.6,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Modulation,
    help: "amount",
};

pub(crate) const SPEED: Param = Param {
    id: ParamId(0),
    name: "Speed",
    unit: Unit::Percent,
    range: Range { min: 50.0, max: 200.0 },
    curve: Curve::Exponential,
    default: 0.5,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Modulation,
    help: "speed",
};

pub(crate) const TONE: Param = Param {
    id: ParamId(6),
    name: "Tone",
    unit: Unit::Percent,
    range: Range { min: 0.0, max: 100.0 },
    curve: Curve::Linear,
    default: 0.5,
    steps: None,
    labels: &[],
    page: 0,
    main: true,
    visual: Visual::Response,
    help: "tone",
};

const FIRST_RATE: ParamId = ParamId(0);
const FIRST_DEPTH: ParamId = ParamId(1);
const FIRST_TONE: ParamId = ParamId(6);
const DROPPED_AFTER_FIRST: [ParamId; 4] = [ParamId(2), ParamId(3), ParamId(4), ParamId(5)];
const FIRST_RATE_HZ: Range = Range { min: 0.05, max: 8.0 };
const FIRST_TONE_HZ: Range = Range { min: 400.0, max: 18_000.0 };

fn from_first_version(values: &mut dyn StoredValues) {
    if let Some(rate) = values.get(FIRST_RATE) {
        let hz = math::exponential(rate.clamp(0.0, 1.0), FIRST_RATE_HZ.min, FIRST_RATE_HZ.max);
        values.set(SPEED.id, speed_value(hz / RATES[0]));
    }
    if let Some(depth) = values.get(FIRST_DEPTH) {
        values.set(AMOUNT.id, depth.clamp(0.0, 1.0));
    }
    if let Some(tone) = values.get(FIRST_TONE) {
        let hz = math::exponential(tone.clamp(0.0, 1.0), FIRST_TONE_HZ.min, FIRST_TONE_HZ.max);
        values.set(TONE.id, tone_value(hz));
    }
    for dropped in DROPPED_AFTER_FIRST {
        values.remove(dropped);
    }
}

fn speed_value(ratio: f32) -> f32 {
    let percent = (ratio * 100.0).clamp(SPEED.range.min, SPEED.range.max);
    math::log2(percent / SPEED.range.min) / math::log2(SPEED.range.max / SPEED.range.min)
}

fn tone_value(hz: f32) -> f32 {
    let span = POST_CUTOFF.max - POST_CUTOFF.min;
    math::sqrt(((hz - POST_CUTOFF.min) / span).clamp(0.0, 1.0))
}

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.chorus",
    name: "Chorus",
    kind: Kind::Effect,
    version: 2,
    migrations: &[Migration { from: 1, apply: from_first_version }],
    teaches: "thickness and width from copies that drift in pitch",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Light,
    pages: &[Page { name: "Chorus" }],
    params: &[MODE, AMOUNT, SPEED, TONE],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    One,
    Two,
    Both,
    Ensemble,
}

impl Mode {
    pub(crate) fn mix(self) -> Mix {
        let both = core::f32::consts::FRAC_1_SQRT_2;
        let juno = |first, second| Mix { juno: Gains { first, second }, ensemble: 0.0 };
        match self {
            Self::One => juno(1.0, 0.0),
            Self::Two => juno(0.0, 1.0),
            Self::Both => juno(both, both),
            Self::Ensemble => Mix { juno: Gains::default(), ensemble: 1.0 },
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Mix {
    pub(crate) juno: Gains,
    pub(crate) ensemble: f32,
}

impl Mix {
    fn between(self, to: Self, share: f32) -> Self {
        Self {
            juno: Gains {
                first: math::lerp(self.juno.first, to.juno.first, share),
                second: math::lerp(self.juno.second, to.juno.second, share),
            },
            ensemble: math::lerp(self.ensemble, to.ensemble, share),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fade {
    from: Mix,
    to: Mix,
    progress: f32,
}

impl Fade {
    pub(crate) fn settled(mix: Mix) -> Self {
        Self { from: mix, to: mix, progress: 1.0 }
    }

    pub(crate) fn aim(&mut self, target: Mix) -> &mut Self {
        if target != self.to {
            *self = Self { from: self.now(), to: target, progress: 0.0 };
        }
        self
    }

    pub(crate) fn advance(&mut self, step: f32) -> Mix {
        self.progress = (self.progress + step).min(1.0);
        self.now()
    }

    fn now(&self) -> Mix {
        let p = self.progress;
        self.from.between(self.to, p * p * (3.0 - 2.0 * p))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) mode: Mode,
    pub(crate) controls: Controls,
    pub(crate) ensemble_depth: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let values: &[f32; PARAMS] = values.try_into().ok()?;
        let &[mode, amount, speed, tone] = values;
        let depth = AMOUNT.linear_value(amount.clamp(0.0, 1.0)) / 100.0;
        let percent = math::exponential(speed.clamp(0.0, 1.0), SPEED.range.min, SPEED.range.max);
        Some(Self {
            mode: match MODE.position(mode) {
                0 => Mode::One,
                1 => Mode::Two,
                2 => Mode::Both,
                _ => Mode::Ensemble,
            },
            controls: Controls { tone: tone.clamp(0.0, 1.0), depth, speed: percent / 100.0 },
            ensemble_depth: depth / WIDEST_AMOUNT,
        })
    }
}
