use lp_module::{Curve, Descriptor, Flags, Kind, Page, Param, ParamId, Range, Unit, Visual};

use crate::processor::Controls;

const LOWEST_PITCH: f32 = -24.0;
const HIGHEST_PITCH: f32 = 24.0;
const PITCHES: u16 = 49;
const SPARSEST_OVERLAP: f32 = 0.3;
const REGULAR_UNTIL: f32 = 0.47;
const RANDOM_FROM: f32 = 0.53;
const OVERLAP_SPAN: f32 = 2.12;
const KNOB_CENTRE: f32 = 0.5;

const fn percent(id: u16, name: &'static str, help: &'static str, default: f32) -> Param {
    Param {
        id: ParamId(id),
        name,
        unit: Unit::Percent,
        range: Range { min: 0.0, max: 100.0 },
        curve: Curve::Linear,
        default,
        steps: None,
        labels: &[],
        page: 0,
        main: false,
        visual: Visual::Waveform,
        help,
    }
}

const PITCH: Param = Param {
    unit: Unit::Semitones,
    range: Range { min: LOWEST_PITCH, max: HIGHEST_PITCH },
    steps: Some(PITCHES),
    page: 1,
    ..percent(4, "Pitch", "pitch", 0.5)
};

const FREEZE: Param = Param {
    unit: Unit::None,
    range: Range { min: 0.0, max: 1.0 },
    steps: Some(2),
    labels: &["Off", "On"],
    page: 1,
    visual: Visual::Level,
    ..percent(5, "Freeze", "freeze", 0.0)
};

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.grain",
    name: "Grain",
    kind: Kind::Effect,
    version: 1,
    migrations: &[],
    teaches: "granular texture: freezes and scatters what passes",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Cloud" }, Page { name: "Pitch" }, Page { name: "Space" }],
    params: &[
        Param { main: true, ..percent(0, "Position", "position", 0.25) },
        Param { main: true, visual: Visual::Envelope, ..percent(1, "Size", "size", 0.5) },
        Param { main: true, visual: Visual::Modulation, ..percent(2, "Density", "density", 0.25) },
        Param { main: true, visual: Visual::Envelope, ..percent(3, "Texture", "texture", 0.6) },
        PITCH,
        FREEZE,
        Param { page: 2, visual: Visual::Level, ..percent(6, "Spread", "spread", 0.6) },
        Param { page: 2, visual: Visual::Level, ..percent(7, "Feedback", "feedback", 0.0) },
        Param { page: 2, visual: Visual::Level, ..percent(8, "Reverb", "reverb", 0.3) },
    ],
};

pub(crate) fn upstream_density(knob: f32) -> f32 {
    let sparsest_regular = REGULAR_UNTIL - SPARSEST_OVERLAP / OVERLAP_SPAN;
    let sparsest_random = RANDOM_FROM + SPARSEST_OVERLAP / OVERLAP_SPAN;
    if knob < KNOB_CENTRE {
        knob / KNOB_CENTRE * sparsest_regular
    } else {
        sparsest_random + (knob - KNOB_CENTRE) / KNOB_CENTRE * (1.0 - sparsest_random)
    }
}

pub(crate) fn read(values: &[f32]) -> Option<Controls> {
    let &[position, size, density, texture, pitch, freeze, spread, feedback, reverb] = values
    else {
        return None;
    };
    let unit = |x: f32| x.clamp(0.0, 1.0);
    Some(Controls {
        position: unit(position),
        size: unit(size),
        pitch: LOWEST_PITCH + f32::from(PITCH.position(pitch)),
        density: upstream_density(unit(density)),
        texture: unit(texture),
        stereo_spread: unit(spread),
        feedback: unit(feedback),
        reverb: unit(reverb),
        freeze: FREEZE.position(freeze) == 1,
    })
}
