use crate::phasor::Phasor;

const MAX_INCREMENT: f32 = 0.45;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Osc {
    phasor: Phasor,
}

impl Osc {
    #[must_use]
    pub fn with_phase(phase: f32) -> Self {
        let mut phasor = Phasor::default();
        phasor.tick(phase - crate::math::floor(phase));
        Self { phasor }
    }

    pub fn next(&mut self, increment: f32, shape: f32, width: f32) -> f32 {
        let increment = increment.clamp(0.0, MAX_INCREMENT);
        let phase = self.phasor.tick(increment);
        let first = saw(phase, increment);
        if shape <= 0.0 {
            return first;
        }
        let mut shifted = phase + width;
        if shifted >= 1.0 {
            shifted -= 1.0;
        }
        let equal_loudness = 1.0 - 0.3 * shape;
        (first - shape * saw(shifted, increment)) * equal_loudness
    }
}

fn saw(phase: f32, increment: f32) -> f32 {
    let naive = 2.0 * phase - 1.0;
    if phase < increment {
        let t = phase / increment;
        naive - (t + t - t * t - 1.0)
    } else if phase > 1.0 - increment {
        let t = (phase - 1.0) / increment;
        naive - (t * t + t + t + 1.0)
    } else {
        naive
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::math;
    use std::vec::Vec;

    const FS: f32 = 48_000.0;
    const FRAMES: usize = 9600;

    fn render(hz: f32, shape: f32, width: f32) -> Vec<f32> {
        let mut osc = Osc::default();
        (0..FRAMES).map(|_| osc.next(hz / FS, shape, width)).collect()
    }

    fn amplitude(signal: &[f32], hz: f32) -> f32 {
        let mut phasor = Phasor::default();
        let (mut re, mut im) = (0.0, 0.0);
        for x in signal {
            let angle = math::TAU * phasor.tick(hz / FS);
            re += x * math::cos(angle);
            im += x * math::sin(angle);
        }
        2.0 * math::sqrt(re * re + im * im) / math::from_usize(signal.len())
    }

    #[test]
    fn saw_harmonics_fall_as_one_over_n() {
        let saw = render(100.0, 0.0, 0.5);
        let fundamental = amplitude(&saw, 100.0);
        assert!((fundamental - 2.0 / core::f32::consts::PI).abs() < 0.01);
        for harmonic in [2.0, 3.0, 5.0, 10.0] {
            let ratio = amplitude(&saw, 100.0 * harmonic) * harmonic / fundamental;
            assert!((ratio - 1.0).abs() < 0.03, "harmonic {harmonic}: {ratio}");
        }
    }

    #[test]
    fn square_has_only_odd_harmonics_and_a_narrow_pulse_has_even_ones() {
        let square = render(100.0, 1.0, 0.5);
        assert!(amplitude(&square, 200.0) < 0.002);
        assert!((amplitude(&square, 300.0) * 3.0 / amplitude(&square, 100.0) - 1.0).abs() < 0.03);
        assert!(amplitude(&render(100.0, 1.0, 0.2), 200.0) > 0.3);
    }

    #[test]
    fn morphing_changes_the_even_harmonics_continuously() {
        let mut previous = f32::MAX;
        for shape in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let even = amplitude(&render(100.0, shape, 0.5), 200.0);
            assert!(even < previous);
            previous = even;
        }
    }

    #[test]
    fn every_shape_and_width_is_free_of_offset() {
        for shape in [0.0, 0.5, 1.0] {
            for width in [0.05, 0.3, 0.5] {
                let signal = render(100.0, shape, width);
                let mean = signal.iter().sum::<f32>() / math::from_usize(FRAMES);
                assert!(mean.abs() < 0.005, "{mean}");
            }
        }
    }

    #[test]
    fn high_notes_alias_far_less_than_an_unlimited_saw() {
        let hz = 4185.0;
        let mut phasor = Phasor::default();
        let naive: Vec<f32> = (0..FRAMES).map(|_| 2.0 * phasor.tick(hz / FS) - 1.0).collect();
        let limited = render(hz, 0.0, 0.5);
        for (folded, sinc_squared_at_source) in
            [(14_520.0, 0.14), (10_335.0, 0.07), (6150.0, 0.022), (1965.0, 0.004)]
        {
            let before = amplitude(&naive, folded);
            let after = amplitude(&limited, folded);
            assert!(after < sinc_squared_at_source * before, "{folded} Hz: {after} from {before}");
        }
        for folded in [10_335.0, 6150.0, 1965.0] {
            let db = 20.0 * math::log10(amplitude(&limited, folded) / amplitude(&limited, hz));
            assert!(db < -42.0, "{folded} Hz: {db} dB");
        }
    }

    #[test]
    fn a_starting_phase_shifts_the_cycle() {
        let mut half = Osc::with_phase(2.5);
        let mut zero = Osc::default();
        for _ in 0..240 {
            zero.next(0.01 / 4.8, 0.0, 0.5);
        }
        assert!((half.next(0.01, 0.0, 0.5) - zero.next(0.01, 0.0, 0.5)).abs() < 0.01);
    }

    #[test]
    fn stays_bounded_at_any_increment() {
        let mut osc = Osc::default();
        for increment in [0.0, 0.2, 0.49, 0.9, 20.0] {
            for _ in 0..1000 {
                assert!(osc.next(increment, 1.0, 0.05).abs() < 3.0);
            }
        }
    }
}
