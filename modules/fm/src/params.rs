use lp_module::{Curve, Descriptor, Flags, Kind, Page, Param, ParamId, Range, Unit, Visual};

const RATIO_TABLE_SPAN: f32 = 128.0;
const PLATEAUS_OF_THE_RATIO_TABLE: [u8; 23] =
    [1, 4, 14, 20, 30, 33, 43, 49, 55, 61, 64, 70, 76, 79, 83, 86, 90, 96, 100, 106, 110, 116, 127];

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

const RATIO: Param = Param {
    unit: Unit::None,
    range: Range { min: 0.0, max: 22.0 },
    default: 4.0 / 22.0,
    steps: Some(23),
    labels: &[
        "0.5",
        "0.5 beating",
        "0.71",
        "0.79",
        "1",
        "1 beating",
        "1.41",
        "1.57",
        "1.75",
        "2",
        "2 beating",
        "2.25",
        "2.75",
        "2.83",
        "3",
        "3.14",
        "3.46",
        "4",
        "4.24",
        "4.71",
        "5",
        "5.66",
        "8",
    ],
    main: true,
    visual: Visual::Waveform,
    ..percent(0, "Ratio", "ratio", 0)
};

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.fm",
    name: "FM",
    kind: Kind::Source,
    version: 1,
    migrations: &[],
    teaches: "frequency modulation",
    flags: Flags::NONE,
    gain: 0.22,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Operators" }, Page { name: "Character" }, Page { name: "Width" }],
    params: &[
        RATIO,
        Param {
            default: 0.4,
            main: true,
            visual: Visual::Waveform,
            ..percent(1, "Amount", "amount", 0)
        },
        Param { main: true, visual: Visual::Waveform, ..percent(2, "Feedback", "feedback", 0) },
        Param { main: true, visual: Visual::Waveform, ..percent(3, "Sub", "sub", 0) },
        Param { visual: Visual::Modulation, ..percent(4, "Chaos", "chaos", 1) },
        Param { default: 0.3, visual: Visual::Level, ..percent(5, "Touch", "touch", 1) },
        Param { visual: Visual::Modulation, ..percent(6, "Width", "width", 2) },
    ],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) ratio_position: f32,
    pub(crate) amount: f32,
    pub(crate) roughness: f32,
    pub(crate) chaos: f32,
    pub(crate) sub: f32,
    pub(crate) touch: f32,
    pub(crate) width: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[ratio, amount, feedback, sub, chaos, touch, width] = values else {
            return None;
        };
        let plateau = PLATEAUS_OF_THE_RATIO_TABLE
            .get(usize::from(RATIO.position(ratio)))
            .copied()
            .unwrap_or(30);
        Some(Self {
            ratio_position: f32::from(plateau) / RATIO_TABLE_SPAN,
            amount: amount.clamp(0.0, 1.0),
            roughness: feedback.clamp(0.0, 1.0),
            chaos: chaos.clamp(0.0, 1.0),
            sub: sub.clamp(0.0, 1.0),
            touch: touch.clamp(0.0, 1.0),
            width: width.clamp(0.0, 1.0),
        })
    }
}

#[cfg(test)]
pub(crate) fn ratio_position_of(label: &str) -> f32 {
    let index = RATIO.labels.iter().position(|each| *each == label).unwrap_or(0);
    let positions = f32::from(RATIO.steps.unwrap_or(2) - 1);
    f32::from(u16::try_from(index).unwrap_or(0)) / positions
}

#[cfg(test)]
pub(crate) fn plateaus() -> impl Iterator<Item = usize> {
    PLATEAUS_OF_THE_RATIO_TABLE.into_iter().map(usize::from)
}
