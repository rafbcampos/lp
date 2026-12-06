#[must_use]
pub fn soft_clip(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    tanh_pade_approximant(x)
}

fn tanh_pade_approximant(x: f32) -> f32 {
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

const DRIVE_OCTAVES: f32 = 4.0;
const DRIVE_HEADROOM: f32 = 0.5;
const DRIVE_FADE_IN: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Saturator {
    gain: f32,
    makeup: f32,
    wet: f32,
}

impl Default for Saturator {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl Saturator {
    #[must_use]
    pub fn new(drive: f32) -> Self {
        let drive = drive.clamp(0.0, 1.0);
        let gain = crate::math::exp2(DRIVE_OCTAVES * drive);
        Self {
            gain: DRIVE_HEADROOM * gain,
            makeup: 1.0 / (DRIVE_HEADROOM * crate::math::sqrt(gain)),
            wet: (drive * DRIVE_FADE_IN).min(1.0),
        }
    }

    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.wet <= 0.0
    }

    #[must_use]
    pub fn process(&self, x: f32) -> f32 {
        if self.is_clean() {
            return x;
        }
        crate::math::lerp(x, self.makeup * soft_clip(self.gain * x), self.wet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saturator_without_drive_changes_nothing_and_with_drive_flattens_peaks() {
        let clean = Saturator::new(0.0);
        for x in [-3.0, -0.2, 0.0, 0.7, 5.0] {
            assert_eq!(clean.process(x).to_bits(), f32::to_bits(x));
        }
        let driven = Saturator::new(1.0);
        let quiet = driven.process(0.01) / 0.01;
        let loud = driven.process(1.0);
        assert!(loud < 0.6 * quiet, "{quiet} {loud}");
        let barely = Saturator::new(0.001);
        assert!((barely.process(0.8) - 0.8).abs() < 0.01, "turning drive up does not jump");
    }

    #[test]
    fn is_transparent_when_quiet_and_bounded_when_loud() {
        assert!((soft_clip(0.01) - 0.01).abs() < 1.0e-5);
        assert!((soft_clip(1.0e6) - 1.0).abs() < 1.0e-6);
        assert!((soft_clip(-50.0) + 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn rises_without_kinks() {
        let mut previous = soft_clip(-5.0);
        for step in -500..500_i16 {
            let y = soft_clip(f32::from(step) / 100.0);
            assert!(y >= previous - 1.0e-6 && y - previous < 0.011);
            previous = y;
        }
    }
}
