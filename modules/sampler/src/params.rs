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
        visual: Visual::Waveform,
        help,
    }
}

const fn switch(id: u16, name: &'static str, help: &'static str, labels: &'static [&str]) -> Param {
    Param {
        unit: Unit::None,
        range: Range { min: 0.0, max: 1.0 },
        steps: Some(2),
        labels,
        ..percent(id, name, help)
    }
}

const START: Param = percent(0, "Start", "start");

const END: Param = Param { default: 1.0, ..percent(1, "End", "end") };

const PITCH: Param = Param {
    unit: Unit::Semitones,
    range: Range { min: -24.0, max: 24.0 },
    default: 0.5,
    ..percent(2, "Pitch", "pitch")
};

const REVERSE: Param = switch(3, "Direction", "reverse", &["Forward", "Reverse"]);

const LOOP: Param = Param { page: 1, main: false, ..switch(4, "Loop", "loop", &["Off", "On"]) };

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.sampler",
    name: "Sampler",
    kind: Kind::Source,
    version: 1,
    migrations: &[],
    teaches: "sampling",
    flags: Flags::SAMPLED,
    gain: 0.25,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Sample" }, Page { name: "Loop" }],
    params: &[START, END, PITCH, REVERSE, LOOP],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) start: f32,
    pub(crate) end: f32,
    pub(crate) pitch_semitones: f32,
    pub(crate) reverse: bool,
    pub(crate) looped: bool,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[start, end, pitch, reverse, looped] = values else {
            return None;
        };
        Some(Self {
            start: start.clamp(0.0, 1.0),
            end: end.clamp(0.0, 1.0),
            pitch_semitones: PITCH.linear_value(pitch.clamp(0.0, 1.0)),
            reverse: REVERSE.position(reverse) == 1,
            looped: LOOP.position(looped) == 1,
        })
    }
}
