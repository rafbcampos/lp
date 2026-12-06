// Port of rings/dsp/resonator.cc, Copyright 2015 Emilie Gillet, MIT licence; see PROVENANCE.md.

use lp_dsp::math;
use mi_plaits_dsp::utils::cosine_oscillator::{CosineOscillator, CosineOscillatorMode};
use mi_plaits_dsp::utils::filter::{FilterMode, FrequencyApproximation, Svf};

use crate::tables::{FOUR_DECADES, STIFFNESS, interpolate};
use crate::units::Interpolator;

pub(crate) const MAX_MODES: usize = 64;
pub(crate) const RESOLUTION: usize = MAX_MODES - 4;
const HIGHEST_PARTIAL: f32 = 0.49;
const INPUT_GAIN: f32 = 0.125;
const TABLE_STEPS: f32 = 256.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Patch {
    pub(crate) structure: f32,
    pub(crate) brightness: f32,
    pub(crate) damping: f32,
    pub(crate) position: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct Modal {
    filters: [Svf; RESOLUTION],
    previous_position: f32,
}

impl Modal {
    pub(crate) fn new() -> Self {
        let mut modal =
            Self { filters: core::array::from_fn(|_| Svf::default()), previous_position: 0.0 };
        modal.init();
        modal
    }

    pub(crate) fn init(&mut self) {
        for filter in &mut self.filters {
            filter.init();
        }
        self.previous_position = 0.0;
    }

    fn compute_filters(&mut self, frequency: f32, patch: &Patch) -> usize {
        let mut stiffness = interpolate(&STIFFNESS, patch.structure, TABLE_STEPS);
        let mut harmonic = frequency;
        let mut stretch_factor = 1.0;
        let mut q = 500.0 * interpolate(&FOUR_DECADES, patch.damping, TABLE_STEPS);
        let mut brightness_attenuation = 1.0 - patch.structure;
        brightness_attenuation *= brightness_attenuation;
        brightness_attenuation *= brightness_attenuation;
        brightness_attenuation *= brightness_attenuation;
        let brightness = patch.brightness * (1.0 - 0.2 * brightness_attenuation);
        let mut q_loss = brightness * (2.0 - brightness) * 0.85 + 0.15;
        let q_loss_damping_rate = patch.structure * (2.0 - patch.structure) * 0.1;
        let mut modes = 0;
        for (index, filter) in self.filters.iter_mut().enumerate() {
            let mut partial_frequency = harmonic * stretch_factor;
            if partial_frequency >= HIGHEST_PARTIAL {
                partial_frequency = HIGHEST_PARTIAL;
            } else {
                modes = index + 1;
            }
            filter.set_f_q(
                partial_frequency,
                1.0 + partial_frequency * q,
                FrequencyApproximation::Fast,
            );
            stretch_factor += stiffness;
            stiffness *= if stiffness < 0.0 { 0.93 } else { 0.98 };
            q_loss += q_loss_damping_rate * (1.0 - q_loss);
            harmonic += frequency;
            q *= q_loss;
        }
        modes
    }

    pub(crate) fn process(
        &mut self,
        frequency: f32,
        patch: &Patch,
        input: &[f32],
        odd_out: &mut [f32],
        even_out: &mut [f32],
    ) {
        let pairs = self.compute_filters(frequency, patch).div_ceil(2);
        let mut position = Interpolator::new(self.previous_position, patch.position, input.len());
        let mut last_outputs = [[0.0; 2]; RESOLUTION / 2];
        for ((x, odd_out), even_out) in input.iter().zip(odd_out).zip(even_out) {
            let mut amplitudes = CosineOscillator::new();
            amplitudes.init(position.next(), CosineOscillatorMode::Approximate);
            let input = x * INPUT_GAIN;
            let mut odd = 0.0;
            let mut even = 0.0;
            let pairs_of_filters = self.filters.as_chunks_mut::<2>().0.iter_mut();
            for ([first, second], last) in pairs_of_filters.zip(&mut last_outputs).take(pairs) {
                *last = [
                    first.process(input, FilterMode::BandPass),
                    second.process(input, FilterMode::BandPass),
                ];
                odd += amplitudes.next() * last[0];
                even += amplitudes.next() * last[1];
            }
            *odd_out = odd;
            *even_out = even;
        }
        self.previous_position = position.reached();
        let last_outputs = last_outputs.as_flattened().iter();
        for (filter, last) in self.filters.iter_mut().zip(last_outputs).take(2 * pairs) {
            if math::flush(*last) == 0.0 {
                filter.reset();
            }
        }
    }

    pub(crate) fn slowest_decay_frames(frequency: f32, damping: f32) -> f32 {
        let q = 500.0 * interpolate(&FOUR_DECADES, damping, TABLE_STEPS);
        let partial = frequency.min(HIGHEST_PARTIAL);
        let quality = 1.0 + partial * q;
        core::f32::consts::LN_10 * 3.0 * quality / (core::f32::consts::PI * partial)
    }
}
