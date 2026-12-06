use lp_module::{Curve, Descriptor, Flags, Kind, Page, Param, ParamId, Range, Unit, Visual};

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
        visual: Visual::Level,
        help,
    }
}

const MODEL: Param = Param {
    unit: Unit::None,
    range: Range { min: 0.0, max: 1.0 },
    steps: Some(2),
    labels: &["String", "Bar or bell"],
    visual: Visual::Waveform,
    ..percent(0, "Model", "model", 0)
};

const STRING_PLAIN: f32 = 0.26;
const STRING_STIFFEST: f32 = 0.81;
const LONGEST_DAMPING: f32 = 0.72;
const NEAREST_THE_END: f32 = 0.015;
const MIDDLE: f32 = 0.5;
const BAR_STIFFEST: f32 = 0.999;

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.string",
    name: "Physical",
    kind: Kind::Source,
    version: 1,
    migrations: &[],
    teaches: "physical modelling",
    flags: Flags::SELF_ENVELOPED,
    gain: 0.8,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Body" }, Page { name: "Strike" }],
    params: &[
        MODEL,
        Param {
            default: 0.3,
            main: true,
            visual: Visual::Waveform,
            ..percent(1, "Material", "material", 0)
        },
        Param {
            default: 0.5,
            main: true,
            visual: Visual::Response,
            ..percent(2, "Brightness", "brightness", 0)
        },
        Param {
            default: 0.3,
            main: true,
            visual: Visual::Envelope,
            ..percent(3, "Decay", "decay", 0)
        },
        Param { main: true, visual: Visual::Modulation, ..percent(4, "Bow", "bow", 0) },
        Param { visual: Visual::Waveform, ..percent(5, "Position", "position", 1) },
    ],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    String,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) model: Model,
    pub(crate) material: f32,
    pub(crate) brightness: f32,
    pub(crate) damping: f32,
    pub(crate) bow: f32,
    pub(crate) position: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[model, material, brightness, decay, bow, position] = values else {
            return None;
        };
        let model = if MODEL.position(model) == 0 { Model::String } else { Model::Bar };
        let material = material.clamp(0.0, 1.0);
        Some(Self {
            model,
            material,
            brightness: brightness.clamp(0.0, 1.0),
            damping: decay.clamp(0.0, 1.0) * LONGEST_DAMPING,
            bow: bow.clamp(0.0, 1.0),
            position: NEAREST_THE_END + position.clamp(0.0, 1.0) * (MIDDLE - NEAREST_THE_END),
        })
    }

    pub(crate) fn bar_structure(&self) -> f32 {
        self.material * BAR_STIFFEST
    }

    pub(crate) fn string_structure(&self) -> f32 {
        STRING_PLAIN + self.material * (STRING_STIFFEST - STRING_PLAIN)
    }
}
