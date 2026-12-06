use lp_module::{Curve, Descriptor, Flags, Kind, Page, Param, ParamId, Range, Unit, Visual};

use crate::modal::Patch;
use crate::part::{Model, Performance};

const MODELS: [Model; 3] = [Model::Modal, Model::Strings, Model::String];
const LOWEST_NOTE: f32 = 24.0;
const HIGHEST_NOTE: f32 = 72.0;
const NOTES: u16 = 49;
const HIGHEST_STRUCTURE: f32 = 0.9995;
pub(crate) const HIGHEST_POSITION: f32 = 0.2;
pub(crate) const HIGHEST_DAMPING: f32 = 0.8;

const NOTE_NAMES: [&str; NOTES as usize] = [
    "C1", "C#1", "D1", "D#1", "E1", "F1", "F#1", "G1", "G#1", "A1", "A#1", "B1", "C2", "C#2", "D2",
    "D#2", "E2", "F2", "F#2", "G2", "G#2", "A2", "A#2", "B2", "C3", "C#3", "D3", "D#3", "E3", "F3",
    "F#3", "G3", "G#3", "A3", "A#3", "B3", "C4", "C#4", "D4", "D#4", "E4", "F4", "F#4", "G4",
    "G#4", "A4", "A#4", "B4", "C5",
];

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
        visual: Visual::Response,
        help,
    }
}

const MODEL: Param = Param {
    unit: Unit::None,
    range: Range { min: 0.0, max: 2.0 },
    steps: Some(3),
    labels: &["Plate", "Strings", "One string"],
    visual: Visual::Waveform,
    ..percent(0, "Model", "model", 0.0)
};

const NOTE: Param = Param {
    unit: Unit::None,
    range: Range { min: LOWEST_NOTE, max: HIGHEST_NOTE },
    steps: Some(NOTES),
    labels: &NOTE_NAMES,
    main: true,
    visual: Visual::Waveform,
    ..percent(1, "Note", "note", 0.5)
};

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.resonator",
    name: "Resonator",
    kind: Kind::Effect,
    version: 1,
    migrations: &[],
    teaches: "tuned strings and plates that ring with the sound",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Tuning" }, Page { name: "Tone" }],
    params: &[
        MODEL,
        NOTE,
        Param {
            main: true,
            visual: Visual::Waveform,
            ..percent(2, "Structure", "structure", 0.25)
        },
        Param { main: true, page: 1, ..percent(3, "Brightness", "brightness", 0.5) },
        Param {
            main: true,
            page: 1,
            visual: Visual::Envelope,
            ..percent(4, "Damping", "damping", 0.6)
        },
        Param { page: 1, visual: Visual::Waveform, ..percent(5, "Position", "position", 0.7) },
        Param { page: 1, visual: Visual::Level, ..percent(6, "Width", "width", 0.6) },
    ],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) performance: Performance,
    pub(crate) width: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[model, note, structure, brightness, damping, position, width] = values else {
            return None;
        };
        let model = *MODELS.get(usize::from(MODEL.position(model)))?;
        let note = LOWEST_NOTE + f32::from(NOTE.position(note));
        let unit = |x: f32| x.clamp(0.0, 1.0);
        Some(Self {
            performance: Performance {
                model,
                note,
                chord_control: unit(structure),
                patch: Patch {
                    structure: unit(structure) * HIGHEST_STRUCTURE,
                    brightness: unit(brightness),
                    damping: unit(damping) * HIGHEST_DAMPING,
                    position: unit(position) * HIGHEST_POSITION,
                },
            },
            width: unit(width),
        })
    }
}
