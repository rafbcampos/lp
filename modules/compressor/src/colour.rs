// The output stage of Pressure6 by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see PROVENANCE.md.

use core::f32::consts::FRAC_PI_2;

use lp_dsp::math;

const RATIO_AT_DEFAULT: f32 = 1.0;
const WET: f32 = RATIO_AT_DEFAULT * 0.9;
const DRY_PAD: f32 = 1.1;
const UNITY: f32 = 1.0 / (WET * WET + 1.0 - WET * DRY_PAD);

pub(crate) fn pressure_stage(dry: f32, compressed: f32) -> f32 {
    dry * (1.0 - WET * DRY_PAD) + math::sin((compressed * WET).clamp(-FRAC_PI_2, FRAC_PI_2)) * WET
}

pub(crate) fn glue(dry: f32, compressed: f32) -> f32 {
    pressure_stage(dry, compressed) * UNITY
}
