// Helpers from stmlib (dsp/dsp.h, dsp/units.h, utils/random.h), Copyright 2012-2014 Emilie Gillet, MIT licence; see PROVENANCE.md.

use lp_dsp::math;

const LOWEST_SEMITONES: f32 = -128.0;
const HIGHEST_SEMITONES: f32 = 127.99;
const FIRST_RANDOM_STATE: u32 = 0x21;
const WORDS: f32 = 4_294_967_296.0;

pub(crate) fn semitones_to_ratio(semitones: f32) -> f32 {
    let inside =
        if semitones.is_nan() { 0.0 } else { semitones.clamp(LOWEST_SEMITONES, HIGHEST_SEMITONES) };
    mi_plaits_dsp::utils::units::semitones_to_ratio(inside)
}

pub(crate) fn one_pole(state: &mut f32, target: f32, coefficient: f32) {
    *state += coefficient * (target - *state);
}

pub(crate) fn slope(state: &mut f32, target: f32, rising: f32, falling: f32) {
    let error = target - *state;
    *state += if error > 0.0 { rising } else { falling } * error;
}

pub(crate) fn crossfade(from: f32, to: f32, fade: f32) -> f32 {
    from + (to - from) * fade
}

pub(crate) fn interpolate(table: &[f32], index: f32, size: f32) -> f32 {
    let scaled = index.clamp(0.0, 1.0) * size;
    let integral = math::to_usize(scaled);
    let fractional = scaled - math::from_usize(integral);
    let a = table.get(integral).copied().unwrap_or(0.0);
    let b = table.get(integral + 1).copied().unwrap_or(a);
    a + (b - a) * fractional
}

pub(crate) fn power(base: f32, exponent: f32) -> f32 {
    math::exp2(math::log2(base) * exponent)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Random {
    state: u32,
}

impl Default for Random {
    fn default() -> Self {
        Self { state: FIRST_RANDOM_STATE }
    }
}

impl Random {
    pub(crate) fn float(&mut self) -> f32 {
        self.state = self.state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let high = u16::try_from(self.state >> 16).unwrap_or(u16::MAX);
        let low = u16::try_from(self.state & 0xFFFF).unwrap_or(u16::MAX);
        (f32::from(high) * 65_536.0 + f32::from(low)) / WORDS
    }
}
