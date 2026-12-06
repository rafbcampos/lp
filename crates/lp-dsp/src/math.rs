pub const TAU: f32 = core::f32::consts::TAU;

#[must_use]
pub fn sin(x: f32) -> f32 {
    libm::sinf(x)
}

#[must_use]
pub fn sin_f64(x: f64) -> f64 {
    libm::sin(x)
}

#[must_use]
pub fn exp(x: f32) -> f32 {
    libm::expf(x)
}

#[must_use]
pub fn exp2(x: f32) -> f32 {
    libm::exp2f(x)
}

#[must_use]
pub fn cos(x: f32) -> f32 {
    libm::cosf(x)
}

#[must_use]
pub fn tan(x: f32) -> f32 {
    libm::tanf(x)
}

#[must_use]
pub fn tanh(x: f32) -> f32 {
    libm::tanhf(x)
}

#[must_use]
pub fn sqrt(x: f32) -> f32 {
    libm::sqrtf(x)
}

#[must_use]
pub fn powi(x: f32, exponent: i32) -> f32 {
    libm::powf(x, exponent_as_float(exponent))
}

fn exponent_as_float(exponent: i32) -> f32 {
    let size = from_usize(usize::try_from(exponent.unsigned_abs()).unwrap_or(usize::MAX));
    if exponent < 0 { -size } else { size }
}

#[must_use]
pub fn log2(x: f32) -> f32 {
    libm::log2f(x)
}

#[must_use]
pub fn floor(x: f32) -> f32 {
    libm::floorf(x)
}

#[must_use]
pub fn log10(x: f32) -> f32 {
    libm::log10f(x)
}

#[must_use]
pub fn db_to_gain(db: f32) -> f32 {
    libm::expf(db * core::f32::consts::LN_10 / 20.0)
}

#[must_use]
pub fn exponential(x: f32, min: f32, max: f32) -> f32 {
    min * libm::exp2f(x * libm::log2f(max / min))
}

const INAUDIBLE: f32 = 1.0e-18;

#[must_use]
pub fn flush(x: f32) -> f32 {
    if x.abs() < INAUDIBLE { 0.0 } else { x }
}

#[must_use]
pub fn flush_pair(one: f32, other: f32) -> (f32, f32) {
    if one.abs() < INAUDIBLE && other.abs() < INAUDIBLE { (0.0, 0.0) } else { (one, other) }
}

#[must_use]
pub fn from_usize(x: usize) -> f32 {
    let x = u32::try_from(x).unwrap_or(u32::MAX);
    let high = u16::try_from(x >> 16).unwrap_or(u16::MAX);
    let low = u16::try_from(x & 0xFFFF).unwrap_or(u16::MAX);
    f32::from(high) * 65_536.0 + f32::from(low)
}

#[must_use]
pub fn to_usize(x: f32) -> usize {
    let bits = x.to_bits();
    let exponent = (bits >> 23) & 0xFF;
    if x < 1.0 || exponent < 127 {
        return 0;
    }
    if exponent > 150 {
        return 1 << 24;
    }
    let mantissa = (bits & 0x7F_FFFF) | 0x80_0000;
    usize::try_from(mantissa >> (150 - exponent)).unwrap_or(1 << 24)
}

#[must_use]
pub fn identical(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits())
}

#[must_use]
pub fn lerp(a: f32, b: f32, x: f32) -> f32 {
    a + (b - a) * x
}

pub mod wide {
    #[must_use]
    pub fn sin(x: f64) -> f64 {
        libm::sin(x)
    }

    #[must_use]
    pub fn cos(x: f64) -> f64 {
        libm::cos(x)
    }

    #[must_use]
    pub fn tan(x: f64) -> f64 {
        libm::tan(x)
    }

    #[must_use]
    pub fn tanh(x: f64) -> f64 {
        libm::tanh(x)
    }

    #[must_use]
    pub fn exp(x: f64) -> f64 {
        libm::exp(x)
    }

    #[must_use]
    pub fn exp2(x: f64) -> f64 {
        libm::exp2(x)
    }

    #[must_use]
    pub fn ln(x: f64) -> f64 {
        libm::log(x)
    }

    #[must_use]
    pub fn sqrt(x: f64) -> f64 {
        libm::sqrt(x)
    }

    #[must_use]
    pub fn floor(x: f64) -> f64 {
        libm::floor(x)
    }

    #[must_use]
    pub fn pow(x: f64, exponent: f64) -> f64 {
        libm::pow(x, exponent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers_survive_the_round_trip() {
        for x in [0, 1, 2, 15, 16, 47_999, 65_535, 65_536, 1_000_001, 1 << 24] {
            assert_eq!(to_usize(from_usize(x)), x);
        }
        assert_eq!(to_usize(-3.0), 0);
        assert_eq!(to_usize(0.999), 0);
        assert_eq!(to_usize(7.999), 7);
        assert_eq!(to_usize(f32::INFINITY), 1 << 24);
        assert_eq!(to_usize(f32::NAN), 1 << 24);
    }

    #[test]
    fn decibels_are_twenty_per_decade() {
        assert!((db_to_gain(0.0) - 1.0).abs() < 1.0e-6);
        assert!((db_to_gain(-20.0) - 0.1).abs() < 1.0e-6);
    }

    #[test]
    fn an_exponential_curve_hits_both_ends_and_the_geometric_middle() {
        assert!((exponential(0.0, 20.0, 20_000.0) - 20.0).abs() < 0.01);
        assert!((exponential(0.5, 20.0, 20_000.0) - 632.455).abs() < 0.1);
        assert!((exponential(1.0, 20.0, 20_000.0) - 20_000.0).abs() < 10.0);
    }

    #[test]
    fn only_the_same_values_are_identical() {
        assert!(identical(&[0.1, f32::NAN], &[0.1, f32::NAN]));
        assert!(!identical(&[0.1], &[0.1, 0.2]));
        assert!(!identical(&[0.1, 0.3], &[0.1, 0.300_000_1]));
    }

    #[test]
    fn flushing_only_touches_the_inaudible() {
        assert_eq!(flush(1.0e-30).to_bits(), 0);
        assert_eq!(flush(-1.0e-10).to_bits(), (-1.0e-10_f32).to_bits());
    }
}
