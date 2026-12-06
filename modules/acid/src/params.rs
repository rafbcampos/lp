use lp_dsp::math;
use lp_module::{Curve, Descriptor, Flags, Kind, Page, Param, ParamId, Range, Unit, Visual};

pub(crate) const PARAMS: usize = 8;

const fn percent(id: u16, name: &'static str, help: &'static str, page: u8) -> Param {
    Param {
        id: ParamId(id),
        name,
        unit: Unit::Percent,
        range: Range { min: 0.0, max: 100.0 },
        curve: Curve::Linear,
        default: 0.0,
        steps: None,
        labels: &[],
        page,
        main: false,
        visual: Visual::Response,
        help,
    }
}

const CUTOFF: Param = Param {
    unit: Unit::Hertz,
    range: Range { min: 314.0, max: 2_394.0 },
    curve: Curve::Exponential,
    default: 0.229_02,
    main: true,
    ..percent(0, "Cutoff", "cutoff", 0)
};

const RESONANCE: Param = Param {
    range: Range { min: 15.0, max: 100.0 },
    default: 0.411_765,
    main: true,
    ..percent(1, "Resonance", "resonance", 0)
};

const SWEEP: Param = Param {
    default: 0.25,
    main: true,
    visual: Visual::Envelope,
    ..percent(2, "Sweep", "env_mod", 0)
};

const DECAY: Param = Param {
    unit: Unit::Seconds,
    range: Range { min: 0.2, max: 2.0 },
    curve: Curve::Exponential,
    default: core::f32::consts::LOG10_2,
    main: true,
    visual: Visual::Envelope,
    ..percent(3, "Decay", "decay", 0)
};

const ACCENT: Param =
    Param { default: 0.5, visual: Visual::Envelope, ..percent(4, "Accent", "accent", 1) };

const WAVE: Param =
    Param { default: 0.85, visual: Visual::Waveform, ..percent(5, "Wave", "waveform", 1) };

const SLIDE: Param = Param {
    unit: Unit::Seconds,
    range: Range { min: 0.02, max: 0.4 },
    curve: Curve::Exponential,
    default: 0.366_7,
    visual: Visual::Modulation,
    ..percent(6, "Slide time", "slide", 2)
};

const TUNING: Param = Param {
    unit: Unit::Hertz,
    range: Range { min: 400.0, max: 480.0 },
    default: 0.5,
    visual: Visual::Waveform,
    ..percent(7, "Tuning", "tuning", 2)
};

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.acid",
    name: "Acid",
    kind: Kind::Source,
    version: 1,
    migrations: &[],
    teaches: "the acid bass line: one oscillator, one filter, accent and slide",
    flags: Flags::SELF_ENVELOPED.with(Flags::STRUCK_IN_PLACE),
    gain: 0.34,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Filter" }, Page { name: "Accent and wave" }, Page { name: "Slide" }],
    params: &[CUTOFF, RESONANCE, SWEEP, DECAY, ACCENT, WAVE, SLIDE, TUNING],
};

fn real(param: &Param, value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    match param.curve {
        Curve::Linear => param.linear_value(value),
        Curve::Exponential => math::exponential(value, param.range.min, param.range.max),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) cutoff_hz: f32,
    pub(crate) resonance_percent: f32,
    pub(crate) env_mod_percent: f32,
    pub(crate) decay_ms: f32,
    pub(crate) accent: f32,
    pub(crate) waveform: f32,
    pub(crate) slide_ms: f32,
    pub(crate) tuning_hz: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[cutoff, resonance, env_mod, decay, accent, waveform, slide, tuning] =
            <&[f32; PARAMS]>::try_from(values).ok()?;
        Some(Self {
            cutoff_hz: real(&CUTOFF, cutoff),
            resonance_percent: real(&RESONANCE, resonance),
            env_mod_percent: real(&SWEEP, env_mod),
            decay_ms: real(&DECAY, decay) * 1_000.0,
            accent: real(&ACCENT, accent) / 100.0,
            waveform: real(&WAVE, waveform) / 100.0,
            slide_ms: real(&SLIDE, slide) * 1_000.0,
            tuning_hz: real(&TUNING, tuning),
        })
    }
}
