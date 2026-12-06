use lp_module::{Curve, Descriptor, Flags, Kind, Page, Param, ParamId, Range, Unit, Visual};

const fn percent(id: u16, name: &'static str, help: &'static str) -> Param {
    Param {
        id: ParamId(id),
        name,
        unit: Unit::Percent,
        range: Range { min: 0.0, max: 100.0 },
        curve: Curve::Linear,
        default: 0.0,
        steps: None,
        labels: &[],
        page: 0,
        main: true,
        visual: Visual::Level,
        help,
    }
}

const BRIGHTEST_SEMITONES: f32 = 60.0;
const SHALLOWEST_MOTION: f32 = 0.35;

const MOTION: Param = Param {
    range: Range { min: 35.0, max: 100.0 },
    default: 0.5,
    visual: Visual::Modulation,
    ..percent(3, "Motion", "motion")
};

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.pad",
    name: "String machine",
    kind: Kind::Source,
    version: 1,
    migrations: &[],
    teaches: "the string machine",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Ensemble" }],
    params: &[
        Param { default: 0.2, visual: Visual::Waveform, ..percent(0, "Stops", "stops") },
        Param { default: 0.7, visual: Visual::Response, ..percent(1, "Brightness", "brightness") },
        Param { default: 0.7, visual: Visual::Modulation, ..percent(2, "Ensemble", "ensemble") },
        MOTION,
    ],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) registration: f32,
    pub(crate) cutoff_semitones: f32,
    pub(crate) ensemble: f32,
    pub(crate) depth: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[stops, brightness, ensemble, motion] = values else {
            return None;
        };
        Some(Self {
            registration: stops.clamp(0.0, 1.0),
            cutoff_semitones: brightness.clamp(0.0, 1.0) * BRIGHTEST_SEMITONES,
            ensemble: ensemble.clamp(0.0, 1.0),
            depth: SHALLOWEST_MOTION + motion.clamp(0.0, 1.0) * (1.0 - SHALLOWEST_MOTION),
        })
    }
}
