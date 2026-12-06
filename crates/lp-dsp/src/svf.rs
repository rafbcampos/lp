use crate::math;

const DAMPING_FLAT: f32 = core::f32::consts::SQRT_2;

const DAMPING_RESONANT: f32 = 0.125;

const MIN_HZ: f32 = 5.0;

const MAX_HZ_PER_SAMPLE_RATE: f32 = 0.49;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SvfOut {
    pub low: f32,
    pub high: f32,
    pub band: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Svf {
    damping: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    state1: f32,
    state2: f32,
}

impl Default for Svf {
    fn default() -> Self {
        Self { damping: DAMPING_FLAT, a1: 1.0, a2: 0.0, a3: 0.0, state1: 0.0, state2: 0.0 }
    }
}

impl Svf {
    pub fn set(&mut self, hz: f32, resonance: f32, sample_rate: f32) {
        let hz = hz.clamp(MIN_HZ, MAX_HZ_PER_SAMPLE_RATE * sample_rate);
        let g = math::tan(core::f32::consts::PI * hz / sample_rate);
        self.damping = math::exponential(resonance.clamp(0.0, 1.0), DAMPING_FLAT, DAMPING_RESONANT);
        self.a1 = 1.0 / (1.0 + g * (g + self.damping));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    pub fn copy_coefficients(&mut self, other: &Self) {
        *self = Self { state1: self.state1, state2: self.state2, ..*other };
    }

    pub fn process(&mut self, x: f32) -> SvfOut {
        let mut filter = *self;
        let out = filter.advance(x);
        self.keep_state_of(&filter);
        out
    }

    pub fn high_pass(&mut self, block: &mut [f32]) {
        let mut filter = *self;
        for x in block {
            *x = filter.advance(*x).high;
        }
        self.keep_state_of(&filter);
    }

    pub fn low_pass_stereo(&mut self, right: &mut Self, l: &mut [f32], r: &mut [f32]) {
        let (mut left_filter, mut right_filter) = (*self, *right);
        for (l, r) in l.iter_mut().zip(r) {
            *l = left_filter.advance(*l).low;
            *r = right_filter.advance(*r).low;
        }
        self.keep_state_of(&left_filter);
        right.keep_state_of(&right_filter);
    }

    pub fn high_pass_stereo(&mut self, right: &mut Self, l: &mut [f32], r: &mut [f32]) {
        let (mut left_filter, mut right_filter) = (*self, *right);
        for (l, r) in l.iter_mut().zip(r) {
            *l = left_filter.advance(*l).high;
            *r = right_filter.advance(*r).high;
        }
        self.keep_state_of(&left_filter);
        right.keep_state_of(&right_filter);
    }

    pub fn reset(&mut self) {
        self.state1 = 0.0;
        self.state2 = 0.0;
    }

    fn advance(&mut self, x: f32) -> SvfOut {
        let v3 = x - self.state2;
        let v1 = self.a1 * self.state1 + self.a2 * v3;
        let low = self.state2 + self.a2 * self.state1 + self.a3 * v3;
        self.state1 = 2.0 * v1 - self.state1;
        self.state2 = 2.0 * low - self.state2;
        let band = self.damping * v1;
        SvfOut { low, high: x - band - low, band }
    }

    fn keep_state_of(&mut self, filter: &Self) {
        (self.state1, self.state2) = math::flush_pair(filter.state1, filter.state2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::Noise;
    use crate::phasor::Phasor;

    const FS: f32 = 48_000.0;

    fn gain_at(filter: &mut Svf, hz: f32) -> SvfOut {
        let mut peak = SvfOut::default();
        let mut phasor = Phasor::default();
        for frame in 0..24_000_u16 {
            let out = filter.process(math::sin(math::TAU * phasor.tick(hz / FS)));
            if frame > 12_000 {
                peak.low = peak.low.max(out.low.abs());
                peak.high = peak.high.max(out.high.abs());
                peak.band = peak.band.max(out.band.abs());
            }
        }
        peak
    }

    fn filter(hz: f32, resonance: f32) -> Svf {
        let mut svf = Svf::default();
        svf.set(hz, resonance, FS);
        svf
    }

    #[test]
    fn low_pass_keeps_lows_and_falls_twelve_db_per_octave() {
        assert!((gain_at(&mut filter(1000.0, 0.0), 50.0).low - 1.0).abs() < 0.01);
        let one = gain_at(&mut filter(500.0, 0.0), 2000.0).low;
        let two = gain_at(&mut filter(500.0, 0.0), 4000.0).low;
        let db = 20.0 * math::log10(two / one);
        assert!((-13.5..-11.5).contains(&db), "{db} dB per octave");
    }

    #[test]
    fn high_pass_mirrors_it() {
        assert!((gain_at(&mut filter(500.0, 0.0), 10_000.0).high - 1.0).abs() < 0.02);
        let db = 20.0 * math::log10(gain_at(&mut filter(4000.0, 0.0), 500.0).high);
        assert!((-38.0..-34.0).contains(&db), "{db} dB three octaves down");
    }

    #[test]
    fn band_pass_has_unit_gain_at_the_cutoff_at_any_resonance() {
        for resonance in [0.0, 0.5, 1.0] {
            let gain = gain_at(&mut filter(1000.0, resonance), 1000.0).band;
            assert!((gain - 1.0).abs() < 0.02, "{gain} at resonance {resonance}");
        }
        assert!(gain_at(&mut filter(1000.0, 0.5), 100.0).band < 0.1);
    }

    #[test]
    fn resonance_raises_the_cutoff_and_nothing_peaks_without_it() {
        let flat = gain_at(&mut filter(1000.0, 0.0), 1000.0).low;
        let full = gain_at(&mut filter(1000.0, 1.0), 1000.0).low;
        assert!((flat - 0.707).abs() < 0.01, "{flat}");
        assert!((7.0..9.0).contains(&full), "{full}");
        for hz in [100.0, 400.0, 700.0, 900.0] {
            assert!(gain_at(&mut filter(1000.0, 0.0), hz).low <= 1.01);
        }
    }

    #[test]
    fn stays_bounded_under_random_audio_rate_modulation() {
        let mut noise = Noise::new(3);
        let mut svf = Svf::default();
        for _ in 0..200_000 {
            svf.set(noise.unit() * 60_000.0 - 100.0, noise.unit(), FS);
            let out = svf.process(noise.bipolar());
            assert!(out.low.abs() < 100.0 && out.high.abs() < 100.0 && out.band.abs() < 100.0);
        }
    }

    #[test]
    fn falls_to_exact_zero_after_the_input_stops_and_on_reset() {
        let mut svf = filter(200.0, 0.8);
        svf.process(1.0);
        let mut ringing = svf;
        ringing.reset();
        assert_eq!(ringing.process(0.0), SvfOut { low: 0.0, high: 0.0, band: 0.0 });
        for _ in 0..200_000 {
            svf.process(0.0);
        }
        assert_eq!(svf.process(0.0), SvfOut { low: 0.0, high: 0.0, band: 0.0 });
    }

    #[test]
    fn block_filtering_matches_sample_by_sample() {
        let mut noise = Noise::new(6);
        let mut single = filter(700.0, 0.4);
        let (mut high, mut high_left, mut high_right) = (single, single, single);
        let (mut low_left, mut low_right) = (single, single);
        for _ in 0..100 {
            let mut highs = [0.0; 16];
            highs.fill_with(|| noise.bipolar());
            let (mut highs_l, mut highs_r) = (highs, highs);
            let (mut lows_l, mut lows_r) = (highs, highs);
            let expected = highs.map(|x| single.process(x));
            high.high_pass(&mut highs);
            high_left.high_pass_stereo(&mut high_right, &mut highs_l, &mut highs_r);
            low_left.low_pass_stereo(&mut low_right, &mut lows_l, &mut lows_r);
            assert_eq!([highs, highs_l, highs_r], [expected.map(|out| out.high); 3]);
            assert_eq!([lows_l, lows_r], [expected.map(|out| out.low); 2]);
        }
    }

    #[test]
    fn copied_coefficients_filter_the_other_channel_the_same_way() {
        let left = filter(700.0, 0.4);
        let mut right = Svf::default();
        right.process(0.0);
        right.copy_coefficients(&left);
        assert_eq!(right, left);
    }

    #[test]
    fn falls_to_exact_zero_at_every_cutoff_and_resonance() {
        for hz in [8.0, 20.0, 47.0, 150.0, 1_000.0, 9_000.0, 22_000.0] {
            for resonance in [0.0, 0.3, 0.7, 1.0] {
                let mut svf = filter(hz, resonance);
                let mut noise = Noise::new(3);
                for _ in 0..200 {
                    svf.process(noise.bipolar());
                }
                for _ in 0..960_000 {
                    svf.process(0.0);
                    if (svf.state1, svf.state2) == (0.0, 0.0) {
                        break;
                    }
                }
                assert_eq!((svf.state1, svf.state2), (0.0, 0.0), "{hz} Hz {resonance}");
            }
        }
    }
}
