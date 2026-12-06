use lp_dsp::math;

pub(crate) const PI: f64 = core::f64::consts::PI;
pub(crate) const TINY: f64 = 1.175_494_350_822_287_5e-38;

#[expect(
    clippy::cast_possible_truncation,
    reason = "the sound leaves the voice as f32; the state stays f64 as upstream's does"
)]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}

pub(crate) fn exp(x: f64) -> f64 {
    math::wide::exp(x)
}

pub(crate) fn exp2(x: f64) -> f64 {
    math::wide::exp2(x)
}

pub(crate) fn single_precision_exp2(x: f64) -> f64 {
    f64::from(math::exp2(narrow(x)))
}

pub(crate) fn sin(x: f64) -> f64 {
    math::wide::sin(x)
}

pub(crate) fn cos(x: f64) -> f64 {
    math::wide::cos(x)
}

pub(crate) fn tan(x: f64) -> f64 {
    math::wide::tan(x)
}

pub(crate) fn tanh(x: f64) -> f64 {
    math::wide::tanh(x)
}

pub(crate) fn ln(x: f64) -> f64 {
    math::wide::ln(x)
}

pub(crate) fn db_to_gain(db: f64) -> f64 {
    exp(db * core::f64::consts::LN_10 / 20.0)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "a table position is non-negative and below the table length"
)]
pub(crate) fn whole_and_fraction(position: f64) -> (usize, f64) {
    let whole = position.max(0.0) as usize;
    (whole, position - whole as f64)
}

pub(crate) fn binary_exponent(x: f64) -> i32 {
    let biased = (x.to_bits() >> 52) & 0x7FF;
    i32::try_from(biased).unwrap_or(0) - 1023
}
