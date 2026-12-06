use lp_dsp::math;
use mi_plaits_dsp::fx::sample_rate_reducer::SampleRateReducer;

const SIGN: u32 = 0x8000_0000;
const EXPONENT: u32 = 0x7F80_0000;
const MANTISSA: u32 = 0x007F_FFFF;
const ONE: u32 = 0x3F80_0000;

pub(crate) fn fewer_bits(x: f32, steps_per_octave: f32) -> f32 {
    let bits = x.to_bits();
    let exponent = bits & EXPONENT;
    if exponent == 0 || exponent == EXPONENT {
        return if exponent == 0 { 0.0 } else { x };
    }
    let mantissa = f32::from_bits((bits & MANTISSA) | ONE) - 1.0;
    let kept = 1.0 + math::floor(mantissa * steps_per_octave) / steps_per_octave;
    f32::from_bits((bits & SIGN) | exponent | (kept.min(1.0 + mantissa).to_bits() & MANTISSA))
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RateReducer {
    left: SampleRateReducer,
    right: SampleRateReducer,
}

impl RateReducer {
    pub(crate) fn clear(&mut self) {
        self.left.init();
        self.right.init();
    }

    pub(crate) fn process(&mut self, left: &mut [f32], right: &mut [f32], rate: f32) {
        self.left.process(rate, left, false);
        self.right.process(rate, right, false);
    }
}
