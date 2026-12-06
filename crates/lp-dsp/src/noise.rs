const SEED_SPREAD: u32 = 0x9E37_79B9;
const UNESCAPABLE_STATE: u32 = 0;
const ONE_TO_TWO_EXPONENT: u32 = 0x3F80_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noise {
    state: u32,
}

impl Default for Noise {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Noise {
    #[must_use]
    pub fn new(seed: u32) -> Self {
        let mut state = seed ^ SEED_SPREAD;
        state = (state ^ (state >> 16)).wrapping_mul(0x85EB_CA6B);
        state = (state ^ (state >> 13)).wrapping_mul(0xC2B2_AE35);
        state ^= state >> 16;
        Self { state: if state == UNESCAPABLE_STATE { SEED_SPREAD } else { state } }
    }

    pub fn bits(&mut self) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state
    }

    pub fn unit(&mut self) -> f32 {
        let one_to_two = f32::from_bits(ONE_TO_TWO_EXPONENT | (self.bits() >> 9));
        one_to_two - 1.0
    }

    pub fn bipolar(&mut self) -> f32 {
        2.0 * self.unit() - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_always_gives_the_same_sequence_and_seeds_differ() {
        let (mut a, mut b, mut c) = (Noise::new(7), Noise::new(7), Noise::new(8));
        let mut same = 0;
        for _ in 0..1000 {
            let bits = a.bits();
            assert_eq!(bits, b.bits());
            same += u32::from(bits == c.bits());
        }
        assert!(same < 3);
    }

    #[test]
    fn every_seed_runs() {
        for seed in [0, 1, 0x9E37_79B9, u32::MAX] {
            let mut noise = Noise::new(seed);
            assert_ne!(noise.bits(), noise.bits());
        }
    }

    #[test]
    fn is_white_centred_and_fills_its_range() {
        let mut noise = Noise::new(1);
        let (mut sum, mut power, mut product, mut previous) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0);
        let (mut low, mut high) = (0.0_f32, 0.0_f32);
        for _ in 0..50_000 {
            let x = noise.bipolar();
            assert!((-1.0..1.0).contains(&x));
            sum += x;
            power += x * x;
            product += x * previous;
            previous = x;
            low = low.min(x);
            high = high.max(x);
        }
        assert!((sum / 50_000.0).abs() < 0.02);
        assert!((power / 50_000.0 - 1.0 / 3.0).abs() < 0.01);
        assert!((product / 50_000.0).abs() < 0.01, "neighbouring values are unrelated");
        assert!(low < -0.99 && high > 0.99);
    }
}
