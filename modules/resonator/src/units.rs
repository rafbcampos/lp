// Helpers from stmlib (dsp/units.h, dsp/parameter_interpolator.h, utils/random.h), Copyright 2012-2015 Emilie Gillet, MIT licence; see PROVENANCE.md.

const LOWEST_SEMITONES: f32 = -128.0;
const HIGHEST_SEMITONES: f32 = 127.99;
const FIRST_RANDOM_STATE: u32 = 0x21;
const WORDS: f32 = 4_294_967_296.0;

pub(crate) fn semitones_to_ratio(semitones: f32) -> f32 {
    let inside =
        if semitones.is_nan() { 0.0 } else { semitones.clamp(LOWEST_SEMITONES, HIGHEST_SEMITONES) };
    mi_plaits_dsp::utils::units::semitones_to_ratio(inside)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Interpolator {
    value: f32,
    increment: f32,
}

impl Interpolator {
    pub(crate) fn new(state: f32, target: f32, frames: usize) -> Self {
        Self { value: state, increment: (target - state) / lp_dsp::math::from_usize(frames) }
    }

    pub(crate) fn next(&mut self) -> f32 {
        self.value += self.increment;
        self.value
    }

    pub(crate) fn reached(self) -> f32 {
        self.value
    }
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
