use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

use crate::voice::lofi_for_bits;

const LAST_BANK: f32 = 3.0;
const LAST_WAVE: f32 = 6.9999;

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
        visual: Visual::Waveform,
        help,
    }
}

const BANK: Param = Param {
    unit: Unit::None,
    range: Range { min: 1.0, max: 4.0 },
    default: 1.0 / 3.0,
    main: true,
    ..percent(0, "Bank", "bank", 0)
};

const LOFI_ID: ParamId = ParamId(4);
const SOURCE_AUX_BITS: f32 = 5.0;

fn from_first_version(values: &mut dyn StoredValues) {
    let Some(share) = values.get(LOFI_ID).filter(|share| *share > 0.0) else { return };
    let bits = SOURCE_AUX_BITS - math::log2(share.min(1.0));
    values.set(LOFI_ID, lofi_for_bits(bits));
}

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.wavetable",
    name: "Wavetable",
    kind: Kind::Source,
    version: 2,
    migrations: &[Migration { from: 1, apply: from_first_version }],
    teaches: "wavetable synthesis",
    flags: Flags::NONE,
    gain: 0.25,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Table" }, Page { name: "Finish" }],
    params: &[
        BANK,
        Param { default: 0.3, main: true, ..percent(1, "Position", "position", 0) },
        Param { main: true, ..percent(2, "Row", "row", 0) },
        Param { main: true, ..percent(3, "Steps", "steps", 0) },
        Param { visual: Visual::Level, ..percent(LOFI_ID.0, "Lo-fi", "lofi", 1) },
        Param { visual: Visual::Modulation, ..percent(5, "Width", "width", 1) },
    ],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) bank: f32,
    pub(crate) position: f32,
    pub(crate) row: f32,
    pub(crate) quantization: f32,
    pub(crate) lofi: f32,
    pub(crate) width: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[bank, position, row, steps, lofi, width] = values else {
            return None;
        };
        Some(Self {
            bank: bank.clamp(0.0, 1.0) * LAST_BANK,
            position: position.clamp(0.0, 1.0) * LAST_WAVE,
            row: row.clamp(0.0, 1.0) * LAST_WAVE,
            quantization: steps.clamp(0.0, 1.0),
            lofi: lofi.clamp(0.0, 1.0),
            width: width.clamp(0.0, 1.0),
        })
    }
}
