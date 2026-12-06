use crate::math;

const MAX_HZ_PER_SAMPLE_RATE: f32 = 0.49;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

struct Band {
    sqrt_gain: f32,
    cos: f32,
    one_minus_cos: f32,
    alpha: f32,
}

impl Band {
    fn new(hz: f32, gain_db: f32, q: f32, sample_rate: f32) -> Self {
        let hz = hz.clamp(1.0, MAX_HZ_PER_SAMPLE_RATE * sample_rate);
        let omega = math::TAU * hz / sample_rate;
        let half = math::sin(omega / 2.0);
        let one_minus_cos = 2.0 * half * half;
        Self {
            sqrt_gain: math::db_to_gain(gain_db / 2.0),
            cos: 1.0 - one_minus_cos,
            one_minus_cos,
            alpha: math::sin(omega) / (2.0 * q.max(0.01)),
        }
    }
}

impl Coefficients {
    pub const FLAT: Self = Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

    #[must_use]
    pub fn low_shelf(hz: f32, gain_db: f32, q: f32, sample_rate: f32) -> Self {
        let Band { sqrt_gain: a, cos, one_minus_cos, alpha } =
            Band::new(hz, gain_db, q, sample_rate);
        let minus_cos_term = 2.0 + (a - 1.0) * one_minus_cos;
        let plus_cos_term = 2.0 * a - (a - 1.0) * one_minus_cos;
        let slope = 2.0 * math::sqrt(a) * alpha;
        Self::normalised(
            a * (minus_cos_term + slope),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
            a * (minus_cos_term - slope),
            plus_cos_term + slope,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos),
            plus_cos_term - slope,
        )
    }

    #[must_use]
    pub fn peak(hz: f32, gain_db: f32, q: f32, sample_rate: f32) -> Self {
        let Band { sqrt_gain: a, cos, alpha, .. } = Band::new(hz, gain_db, q, sample_rate);
        Self::normalised(
            1.0 + alpha * a,
            -2.0 * cos,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos,
            1.0 - alpha / a,
        )
    }

    #[must_use]
    pub fn high_shelf(hz: f32, gain_db: f32, q: f32, sample_rate: f32) -> Self {
        let Band { sqrt_gain: a, cos, one_minus_cos, alpha } =
            Band::new(hz, gain_db, q, sample_rate);
        let minus_cos_term = 2.0 + (a - 1.0) * one_minus_cos;
        let plus_cos_term = 2.0 * a - (a - 1.0) * one_minus_cos;
        let slope = 2.0 * math::sqrt(a) * alpha;
        Self::normalised(
            a * (plus_cos_term + slope),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
            a * (plus_cos_term - slope),
            minus_cos_term + slope,
            2.0 * ((a - 1.0) - (a + 1.0) * cos),
            minus_cos_term - slope,
        )
    }

    fn normalised(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        let scale = 1.0 / a0;
        Self { b0: b0 * scale, b1: b1 * scale, b2: b2 * scale, a1: a1 * scale, a2: a2 * scale }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Biquad {
    state1: f32,
    state2: f32,
}

impl Biquad {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn process(&mut self, coefficients: &Coefficients, x: f32) -> f32 {
        let Coefficients { b0, b1, b2, a1, a2 } = *coefficients;
        let y = b0 * x + self.state1;
        (self.state1, self.state2) =
            math::flush_pair(b1 * x - a1 * y + self.state2, b2 * x - a2 * y);
        y
    }
}

pub fn process_stereo(
    left: &mut Biquad,
    right: &mut Biquad,
    coefficients: &Coefficients,
    l: &mut [f32],
    r: &mut [f32],
) {
    let Coefficients { b0, b1, b2, a1, a2 } = *coefficients;
    let (mut one, mut other) = (*left, *right);
    for (l, r) in l.iter_mut().zip(r) {
        let (x, y) = ([*l, *r], [b0 * *l + one.state1, b0 * *r + other.state1]);
        one = Biquad { state1: b1 * x[0] - a1 * y[0] + one.state2, state2: b2 * x[0] - a2 * y[0] };
        other =
            Biquad { state1: b1 * x[1] - a1 * y[1] + other.state2, state2: b2 * x[1] - a2 * y[1] };
        [*l, *r] = y;
    }
    (left.state1, left.state2) = math::flush_pair(one.state1, one.state2);
    (right.state1, right.state2) = math::flush_pair(other.state1, other.state2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::Noise;
    use crate::phasor::Phasor;

    const FS: f32 = 48_000.0;
    const Q: f32 = core::f32::consts::FRAC_1_SQRT_2;

    fn settled_db_at(coefficients: &Coefficients, hz: f32) -> f32 {
        let mut band = Biquad::default();
        let mut phasor = Phasor::default();
        let mut peak = 0.0_f32;
        for frame in 0..96_000_u32 {
            let y = band.process(coefficients, math::sin(math::TAU * phasor.tick(hz / FS)));
            if frame > 48_000 {
                peak = peak.max(y.abs());
            }
        }
        20.0 * math::log10(peak)
    }

    fn assert_db(coefficients: &Coefficients, hz: f32, expected: f32) {
        let db = settled_db_at(coefficients, hz);
        assert!((db - expected).abs() < 0.25, "{db} dB at {hz} Hz, expected {expected}");
    }

    #[test]
    fn low_shelf_moves_lows_by_its_gain_and_leaves_highs() {
        for gain in [-18.0, -6.0, 9.0, 18.0] {
            let shelf = Coefficients::low_shelf(400.0, gain, Q, FS);
            assert_db(&shelf, 20.0, gain);
            assert_db(&shelf, 400.0, gain / 2.0);
            assert_db(&shelf, 12_000.0, 0.0);
        }
    }

    #[test]
    fn high_shelf_moves_highs_by_its_gain_and_leaves_lows() {
        for gain in [-18.0, -6.0, 9.0, 18.0] {
            let shelf = Coefficients::high_shelf(2000.0, gain, Q, FS);
            assert_db(&shelf, 20_000.0, gain);
            assert_db(&shelf, 2000.0, gain / 2.0);
            assert_db(&shelf, 50.0, 0.0);
        }
    }

    #[test]
    fn peak_moves_its_centre_and_leaves_the_rest() {
        let peak = Coefficients::peak(1000.0, 12.0, 2.0, FS);
        assert_db(&peak, 1000.0, 12.0);
        assert_db(&peak, 30.0, 0.0);
        assert_db(&peak, 18_000.0, 0.0);
        let wide = settled_db_at(&Coefficients::peak(1000.0, 12.0, 0.5, FS), 2000.0);
        assert!(wide > settled_db_at(&peak, 2000.0) + 3.0, "a lower q is wider");
    }

    #[test]
    fn bands_at_the_lowest_frequency_keep_their_gain() {
        assert_db(&Coefficients::peak(20.0, 12.0, 1.0, FS), 20.0, 12.0);
        assert_db(&Coefficients::low_shelf(20.0, 12.0, Q, FS), 400.0, 0.0);
    }

    #[test]
    fn a_band_with_no_gain_and_the_flat_band_pass_the_signal() {
        for coefficients in [Coefficients::FLAT, Coefficients::peak(500.0, 0.0, 1.0, FS)] {
            for hz in [40.0, 500.0, 9000.0] {
                assert_db(&coefficients, hz, 0.0);
            }
        }
    }

    #[test]
    fn extreme_settings_stay_bounded_and_fall_silent() {
        let mut noise = Noise::new(9);
        for hz in [0.0, 20.0, 20_000.0, 90_000.0] {
            for gain in [-18.0, 18.0] {
                for q in [0.0, 0.3, 6.0] {
                    for coefficients in [
                        Coefficients::low_shelf(hz, gain, q, FS),
                        Coefficients::peak(hz, gain, q, FS),
                        Coefficients::high_shelf(hz, gain, q, FS),
                    ] {
                        let mut band = Biquad::default();
                        for _ in 0..4000 {
                            assert!(band.process(&coefficients, noise.bipolar()).abs() < 1000.0);
                        }
                        band.reset();
                        assert_eq!(band.process(&coefficients, 0.0).to_bits(), 0);
                    }
                }
            }
        }
    }

    #[test]
    fn rings_down_to_exact_zero() {
        let mut band = Biquad::default();
        let coefficients = Coefficients::peak(200.0, 18.0, 6.0, FS);
        band.process(&coefficients, 1.0);
        for _ in 0..480_000 {
            band.process(&coefficients, 0.0);
        }
        assert_eq!(band, Biquad::default());
    }

    #[test]
    fn a_stereo_block_matches_each_side_sample_by_sample() {
        let coefficients = Coefficients::peak(700.0, 9.0, 1.2, FS);
        let mut noise = Noise::new(4);
        let (mut left, mut right) = (Biquad::default(), Biquad::default());
        let (mut one, mut other) = (left, right);
        for _ in 0..100 {
            let (mut l, mut r) = ([0.0; 16], [0.0; 16]);
            l.fill_with(|| noise.bipolar());
            r.fill_with(|| noise.bipolar());
            let expected_l = l.map(|x| one.process(&coefficients, x));
            let expected_r = r.map(|x| other.process(&coefficients, x));
            process_stereo(&mut left, &mut right, &coefficients, &mut l, &mut r);
            assert_eq!((l, r), (expected_l, expected_r));
        }
        for _ in 0..30_000 {
            process_stereo(&mut left, &mut right, &coefficients, &mut [0.0; 16], &mut [0.0; 16]);
        }
        assert_eq!((left, right), (Biquad::default(), Biquad::default()));
    }

    #[test]
    fn every_band_rings_down_to_exact_zero() {
        for hz in [20.0, 60.0, 113.0, 400.0, 3_000.0, 18_000.0] {
            for gain in [-18.0, -4.0, 2.5, 18.0] {
                for q in [0.3, Q, 6.0] {
                    for coefficients in [
                        Coefficients::low_shelf(hz, gain, q, FS),
                        Coefficients::peak(hz, gain, q, FS),
                        Coefficients::high_shelf(hz, gain, q, FS),
                    ] {
                        let mut band = Biquad::default();
                        let mut noise = Noise::new(3);
                        for _ in 0..200 {
                            band.process(&coefficients, noise.bipolar());
                        }
                        for _ in 0..480_000 {
                            band.process(&coefficients, 0.0);
                            if band == Biquad::default() {
                                break;
                            }
                        }
                        assert_eq!(band, Biquad::default(), "{hz} Hz {gain} dB {q}");
                    }
                }
            }
        }
    }
}
