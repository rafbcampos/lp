// A four-pole transistor ladder low-pass, implemented from the zero-delay
// feedback ladder of Vadim Zavalishin, "The Art of VA Filter Design",
// rev. 2.1, chapters "Ladder filter" and "Nonlinearities". See
// modules/va/PROVENANCE.md.

use crate::math;
use crate::oversample::Oversample2;
use crate::shape::soft_clip;

const MIN_HZ: f32 = 5.0;
const MAX_HZ_PER_SAMPLE_RATE: f32 = 0.49;
const MOST_FEEDBACK: f32 = 4.4;
const BASS_COMPENSATION: f32 = 0.5;
const HEADROOM: f32 = 0.5;
const DRIVE_OCTAVES: f32 = 4.0;
const SMALLEST_SIGNAL: f32 = 1.0e-6;
const OVERSAMPLING: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ladder {
    stage_gain: f32,
    feedback: f32,
    input_gain: f32,
    output_gain: f32,
    saturation: f32,
    states: [f32; 4],
}

impl Default for Ladder {
    fn default() -> Self {
        Self {
            stage_gain: 1.0,
            feedback: 0.0,
            input_gain: HEADROOM,
            output_gain: 1.0 / HEADROOM,
            saturation: 1.0,
            states: [0.0; 4],
        }
    }
}

impl Ladder {
    pub fn set(&mut self, hz: f32, resonance: f32, drive: f32, sample_rate: f32) {
        let hz = hz.clamp(MIN_HZ, MAX_HZ_PER_SAMPLE_RATE * sample_rate);
        let g = math::tan(core::f32::consts::PI * hz / sample_rate);
        self.stage_gain = g / (1.0 + g);
        self.feedback = MOST_FEEDBACK * resonance.clamp(0.0, 1.0);
        let drive_gain = math::exp2(DRIVE_OCTAVES * drive.clamp(0.0, 1.0));
        self.input_gain = HEADROOM * drive_gain * (1.0 + BASS_COMPENSATION * self.feedback);
        self.output_gain = 1.0 / (HEADROOM * math::sqrt(drive_gain));
    }

    pub fn copy_coefficients(&mut self, other: &Self) {
        *self = Self { saturation: self.saturation, states: self.states, ..*other };
    }

    pub fn reset(&mut self) {
        self.states = [0.0; 4];
        self.saturation = 1.0;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let mut filter = *self;
        let y = filter.advance(x);
        self.keep_state_of(&filter);
        y
    }

    pub fn process_block(&mut self, block: &mut [f32]) {
        let mut filter = *self;
        for x in block {
            *x = filter.advance(*x);
        }
        self.keep_state_of(&filter);
    }

    fn advance(&mut self, x: f32) -> f32 {
        let gain = self.stage_gain;
        let hold = 1.0 - gain;
        let [s1, s2, s3, s4] = self.states;
        let carried = ((s1 * hold * gain + s2 * hold) * gain + s3 * hold) * gain + s4 * hold;
        let through = gain * gain * gain * gain;
        let input = self.input_gain * x;
        let estimate =
            (input - self.feedback * carried) / (1.0 + self.feedback * through * self.saturation);
        let driven = soft_clip(estimate);
        self.saturation = if estimate.abs() > SMALLEST_SIGNAL { driven / estimate } else { 1.0 };
        let mut signal = driven;
        for state in &mut self.states {
            let v = (signal - *state) * gain;
            signal = v + *state;
            *state = signal + v;
        }
        signal * self.output_gain
    }

    fn keep_state_of(&mut self, filter: &Self) {
        let inaudible = filter.states.iter().all(|state| math::flush(*state) == 0.0);
        self.states = if inaudible { [0.0; 4] } else { filter.states };
        self.saturation = filter.saturation;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OversampledLadder {
    ladder: Ladder,
    oversample: Oversample2,
}

impl OversampledLadder {
    pub fn set(&mut self, hz: f32, resonance: f32, drive: f32, sample_rate: f32) {
        self.ladder.set(hz, resonance, drive, OVERSAMPLING * sample_rate);
    }

    pub fn copy_coefficients(&mut self, other: &Self) {
        self.ladder.copy_coefficients(&other.ladder);
    }

    pub fn reset(&mut self) {
        self.ladder.reset();
        self.oversample.reset();
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let mut ladder = self.ladder;
        let y = self.oversample.process(x, |x| ladder.advance(x));
        self.ladder.keep_state_of(&ladder);
        y
    }

    pub fn process_block(&mut self, block: &mut [f32]) {
        let mut ladder = self.ladder;
        for x in block {
            *x = self.oversample.process(*x, |x| ladder.advance(x));
        }
        self.ladder.keep_state_of(&ladder);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;
    use crate::noise::Noise;
    use crate::phasor::Phasor;

    const FS: f32 = 48_000.0;
    const QUIET: f32 = 0.01;

    fn filter(hz: f32, resonance: f32, drive: f32) -> Ladder {
        let mut ladder = Ladder::default();
        ladder.set(hz, resonance, drive, FS);
        ladder
    }

    fn sine_through(ladder: &mut Ladder, hz: f32, level: f32, frames: usize) -> Vec<f32> {
        let mut phasor = Phasor::default();
        (0..frames)
            .map(|_| ladder.process(level * math::sin(math::TAU * phasor.tick(hz / FS))))
            .collect()
    }

    fn gain_at(ladder: &mut Ladder, hz: f32) -> f32 {
        let out = sine_through(ladder, hz, QUIET, 48_000);
        amplitude(&out[24_000..], hz) / QUIET
    }

    fn db(gain: f32) -> f32 {
        20.0 * math::log10(gain)
    }

    fn crossing_hz(signal: &[f32]) -> f32 {
        let mut crossings = Vec::new();
        for (index, pair) in signal.windows(2).enumerate() {
            if pair[0] < 0.0 && pair[1] >= 0.0 {
                let fraction = pair[0] / (pair[0] - pair[1]);
                crossings.push(f64::from(math::from_usize(index)) + f64::from(fraction));
            }
        }
        let (Some(first), Some(last)) = (crossings.first(), crossings.last()) else { return 0.0 };
        #[expect(clippy::cast_possible_truncation, reason = "a frequency in hertz")]
        let hz = (f64::from(math::from_usize(crossings.len() - 1)) * f64::from(FS) / (last - first))
            as f32;
        hz
    }

    fn cents(hz: f32, reference: f32) -> f32 {
        1200.0 * math::log2(hz / reference)
    }

    fn amplitude(signal: &[f32], hz: f32) -> f32 {
        let mut phasor = Phasor::default();
        let length = math::from_usize(signal.len());
        let (mut re, mut im) = (0.0, 0.0);
        for (index, x) in signal.iter().enumerate() {
            let window = 1.0 - math::cos(math::TAU * math::from_usize(index) / length);
            let angle = math::TAU * phasor.tick(hz / FS);
            re += window * x * math::cos(angle);
            im += window * x * math::sin(angle);
        }
        2.0 * math::sqrt(re * re + im * im) / length
    }

    #[test]
    fn passes_the_lows_and_falls_twenty_four_db_per_octave_above_the_cutoff() {
        let passed = gain_at(&mut filter(2_000.0, 0.0, 0.0), 50.0);
        assert!((passed - 1.0).abs() < 0.02, "{passed}");
        let one = gain_at(&mut filter(250.0, 0.0, 0.0), 2_000.0);
        let two = gain_at(&mut filter(250.0, 0.0, 0.0), 4_000.0);
        let slope = db(two / one);
        assert!((-25.5..-23.0).contains(&slope), "{slope} dB per octave");
    }

    #[test]
    fn the_cutoff_lands_where_it_is_asked_for_across_the_range() {
        for hz in [30.0, 100.0, 440.0, 2_000.0, 8_000.0, 16_000.0] {
            let at = db(gain_at(&mut filter(hz, 0.0, 0.0), hz));
            assert!((at + 12.04).abs() < 0.3, "{at} dB at a {hz} Hz cutoff");
        }
    }

    #[test]
    fn at_full_resonance_it_sings_at_the_cutoff_within_a_few_cents() {
        for hz in [50.0, 110.0, 440.0, 1_000.0, 2_500.0, 5_000.0, 8_000.0] {
            let mut ladder = filter(hz, 1.0, 0.0);
            ladder.process(1.0);
            let ringing: Vec<f32> = (0..96_000).map(|_| ladder.process(0.0)).collect();
            let settled = &ringing[48_000..];
            let peak = settled.iter().fold(0.0_f32, |peak, x| peak.max(x.abs()));
            assert!(peak > 0.1, "{peak} still ringing at {hz} Hz");
            let sung = crossing_hz(settled);
            let off = cents(sung, hz);
            assert!(off.abs() < 3.0, "{off} cents at {hz} Hz");
            let pure = amplitude(settled, sung) / peak;
            assert!(pure > 0.9, "the ringing at {hz} Hz is close to a sine: {pure}");
        }
    }

    #[test]
    fn below_full_resonance_the_ringing_dies_away() {
        let mut ladder = filter(440.0, 0.85, 0.0);
        ladder.process(1.0);
        for _ in 0..48_000 {
            ladder.process(0.0);
        }
        assert!(ladder.process(0.0).abs() < 1.0e-6);
    }

    #[test]
    fn resonance_peaks_at_the_cutoff_and_keeps_most_of_the_bass() {
        let flat = gain_at(&mut filter(1_000.0, 0.0, 0.0), 1_000.0);
        let peaked = gain_at(&mut filter(1_000.0, 0.85, 0.0), 1_000.0);
        assert!(peaked > 4.0 * flat, "{flat} {peaked}");
        let bass = db(gain_at(&mut filter(2_000.0, 0.85, 0.0), 50.0));
        assert!((-6.0..-2.0).contains(&bass), "{bass} dB of bass at high resonance");
    }

    #[test]
    fn more_drive_adds_more_harmonics() {
        let mut shares = Vec::new();
        for drive in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let out = sine_through(&mut filter(20_000.0, 0.3, drive), 110.0, 0.5, 48_000);
            let settled = &out[24_000..];
            let fundamental = amplitude(settled, 110.0);
            let overtones: f32 =
                (2..12_u8).map(|n| amplitude(settled, 110.0 * f32::from(n))).map(|a| a * a).sum();
            shares.push(math::sqrt(overtones) / fundamental);
        }
        assert!(shares.windows(2).all(|w| w[1] > w[0] * 1.2), "{shares:?}");
    }

    #[test]
    fn stays_bounded_under_random_audio_rate_modulation_of_everything() {
        let mut noise = Noise::new(9);
        let mut ladder = Ladder::default();
        for _ in 0..400_000 {
            ladder.set(noise.unit() * 30_000.0, noise.unit(), noise.unit(), FS);
            let y = ladder.process(4.0 * noise.bipolar());
            assert!(y.is_finite() && y.abs() < 20.0, "{y}");
        }
    }

    #[test]
    fn every_setting_in_a_sweep_stays_finite_and_bounded() {
        let mut noise = Noise::new(4);
        for _ in 0..400 {
            let hz = math::exponential(noise.unit(), 5.0, 24_000.0);
            let mut ladder = filter(hz, noise.unit(), noise.unit());
            for _ in 0..2_000 {
                let y = ladder.process(2.0 * noise.bipolar());
                assert!(y.is_finite() && y.abs() < 20.0, "{y}");
            }
        }
    }

    #[test]
    fn falls_to_exact_zero_after_the_input_stops_and_on_reset() {
        for (hz, resonance) in [(8.0, 0.0), (200.0, 0.5), (3_000.0, 0.85), (20_000.0, 0.2)] {
            let mut ladder = filter(hz, resonance, 0.4);
            let mut noise = Noise::new(3);
            for _ in 0..500 {
                ladder.process(noise.bipolar());
            }
            let mut reset = ladder;
            reset.reset();
            assert_eq!(reset.process(0.0).to_bits(), 0);
            for _ in 0..960_000 {
                ladder.process(0.0);
                if ladder.states.map(f32::to_bits) == [0; 4] {
                    break;
                }
            }
            assert_eq!(ladder.states.map(f32::to_bits), [0; 4], "{hz} Hz {resonance}");
        }
    }

    #[test]
    fn block_filtering_matches_sample_by_sample_and_coefficients_copy() {
        let mut noise = Noise::new(6);
        let mut single = filter(700.0, 0.6, 0.5);
        let mut block = single;
        let mut fresh = Ladder::default();
        fresh.copy_coefficients(&single);
        assert_eq!(fresh, single);
        for _ in 0..100 {
            let mut samples = [0.0; 16];
            samples.fill_with(|| noise.bipolar());
            let expected = samples.map(|x| single.process(x));
            block.process_block(&mut samples);
            assert_eq!(samples, expected);
        }
    }

    fn oversampled(hz: f32, resonance: f32, drive: f32) -> OversampledLadder {
        let mut ladder = OversampledLadder::default();
        ladder.set(hz, resonance, drive, FS);
        ladder
    }

    fn band_limited_saw(hz: f32, frames: usize) -> Vec<f32> {
        let mut phasor = Phasor::default();
        (0..frames)
            .map(|_| {
                let phase = phasor.tick(hz / FS);
                let mut harmonic = 1.0;
                let mut sum = 0.0;
                while harmonic * hz < 20_000.0 {
                    sum += math::sin(math::TAU * harmonic * phase) / harmonic;
                    harmonic += 1.0;
                }
                0.6 * sum
            })
            .collect()
    }

    fn loudest_fold(signal: &[f32], hz: f32) -> f32 {
        let mut loudest = 0.0_f32;
        let mut harmonic = 2.0_f32;
        while harmonic * hz < 4.0 * FS {
            let partial = harmonic * hz;
            let folded = (partial - FS * math::floor(partial / FS + 0.5)).abs();
            if partial > FS / 2.0
                && (20.0..20_000.0).contains(&folded)
                && (folded - hz).abs() > 30.0
            {
                loudest = loudest.max(amplitude(signal, folded));
            }
            harmonic += 1.0;
        }
        db(loudest / amplitude(signal, hz))
    }

    #[test]
    fn running_twice_as_fast_keeps_a_driven_ladder_from_folding_at_high_notes() {
        let hz = 2_093.0;
        let input = band_limited_saw(hz, 48_000);
        let mut plain = filter(8_000.0, 0.2, 1.0);
        let mut fast = oversampled(8_000.0, 0.2, 1.0);
        let plain: Vec<f32> = input.iter().map(|x| plain.process(*x)).collect();
        let fast: Vec<f32> = input.iter().map(|x| fast.process(*x)).collect();
        let (before, after) = (loudest_fold(&plain[4_800..], hz), loudest_fold(&fast[4_800..], hz));
        assert!(after < before - 6.0 && after < -38.0, "{before} dB became {after} dB");
    }

    #[test]
    fn the_oversampled_ladder_still_sings_at_its_cutoff_and_falls_twenty_four_db() {
        for hz in [50.0, 440.0, 2_500.0, 8_000.0] {
            let mut ladder = oversampled(hz, 1.0, 0.0);
            ladder.process(1.0);
            let ringing: Vec<f32> = (0..96_000).map(|_| ladder.process(0.0)).collect();
            let off = cents(crossing_hz(&ringing[48_000..]), hz);
            assert!(off.abs() < 3.0, "{off} cents at {hz} Hz");
        }
        let gain = |hz: f32| {
            let mut ladder = oversampled(250.0, 0.0, 0.0);
            let mut phasor = Phasor::default();
            let out: Vec<f32> = (0..48_000)
                .map(|_| ladder.process(QUIET * math::sin(math::TAU * phasor.tick(hz / FS))))
                .collect();
            amplitude(&out[24_000..], hz) / QUIET
        };
        let slope = db(gain(4_000.0) / gain(2_000.0));
        assert!((-25.5..-23.0).contains(&slope), "{slope} dB per octave");
    }

    #[test]
    fn the_oversampled_ladder_filters_blocks_as_it_filters_samples() {
        let mut noise = Noise::new(11);
        let mut single = oversampled(900.0, 0.7, 0.6);
        let mut block = single;
        for _ in 0..50 {
            let mut samples = [0.0; 16];
            samples.fill_with(|| noise.bipolar());
            let expected = samples.map(|x| single.process(x));
            block.process_block(&mut samples);
            assert_eq!(samples, expected);
        }
        let mut reset = block;
        reset.reset();
        assert_eq!(reset.process(0.0).to_bits(), 0);
    }
}
