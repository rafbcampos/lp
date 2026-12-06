use lp_dsp::math;
use mi_plaits_dsp::utils::filter::{FilterMode, FrequencyApproximation, Svf};
use mi_plaits_dsp::utils::units::semitones_to_ratio;
use mi_plaits_dsp::utils::{one_pole, soft_clip};

use crate::random::Random;
use crate::voice::Hit;

pub(crate) const BASE_HZ: f32 = 185.0;
pub(crate) const LEVEL: f32 = 1.03;
const SHORTEST_DECAY: f32 = 0.2;
const LONGEST_DECAY: f32 = 0.72;

const MODES: usize = 5;
const MODE_FREQUENCIES: [f32; MODES] = [1.00, 2.00, 3.18, 4.16, 5.62];
const HIGHEST_F: f32 = 0.499;
const TRIGGER_PULSE_SECONDS: f32 = 1.0e-3;
const PULSE_DECAY_SECONDS: f32 = 0.1e-3;
const TWO_MODE_TONES: f32 = 0.666_667;
const RATTLE_SEMITONES_AT_FULL_GRIT: f32 = 12.0;

#[derive(Debug, Clone, Default)]
pub(crate) struct AnalogSnare {
    pulse_remaining_samples: usize,
    pulse: f32,
    pulse_height: f32,
    pulse_lp: f32,
    noise_envelope: f32,
    resonator: [Svf; MODES],
    noise_filter: Svf,
    trigger_pulse_duration: usize,
    pulse_decay_time: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) trigger: bool,
    pub(crate) accent: f32,
    pub(crate) f0: f32,
    pub(crate) tone: f32,
    pub(crate) decay: f32,
    pub(crate) snappy: f32,
    pub(crate) grit: f32,
}

impl Controls {
    pub(crate) fn of(hit: &Hit, f0: f32) -> Self {
        let settings = hit.settings;
        Self {
            trigger: hit.begins,
            accent: hit.accent,
            f0,
            tone: settings.tone,
            decay: math::lerp(SHORTEST_DECAY, LONGEST_DECAY, settings.decay),
            snappy: settings.snap,
            grit: settings.grit,
        }
    }
}

impl AnalogSnare {
    pub(crate) fn started(sample_rate: f32) -> Self {
        let mut snare = Self::default();
        for resonator in &mut snare.resonator {
            resonator.init();
        }
        snare.noise_filter.init();
        snare.trigger_pulse_duration = math::to_usize(TRIGGER_PULSE_SECONDS * sample_rate);
        snare.pulse_decay_time = math::to_usize(PULSE_DECAY_SECONDS * sample_rate);
        snare
    }

    pub(crate) fn render(&mut self, controls: &Controls, random: &mut Random, out: &mut [f32]) {
        let Controls { trigger, accent, f0, decay, .. } = *controls;
        let decay_xt = decay * (1.0 + decay * (decay - 1.0));
        let q = 2000.0 * semitones_to_ratio(decay_xt * 84.0);
        let noise_envelope_decay = 1.0
            - 0.0017
                * semitones_to_ratio(
                    -decay * (50.0 + controls.snappy * 10.0)
                        - controls.grit * RATTLE_SEMITONES_AT_FULL_GRIT,
                );
        let exciter_leak = controls.snappy * (2.0 - controls.snappy) * 0.1;
        let snappy = (controls.snappy * 1.1 - 0.05).clamp(0.0, 1.0);
        let wires = snappy + controls.grit * (1.0 - snappy);

        if trigger {
            self.pulse_remaining_samples = self.trigger_pulse_duration;
            self.pulse_height = 3.0 + 7.0 * accent;
            self.noise_envelope = 2.0;
        }

        let f = MODE_FREQUENCIES.map(|ratio| (f0 * ratio).min(HIGHEST_F));
        let mut first = true;
        for (resonator, f) in self.resonator.iter_mut().zip(f) {
            let mode_q = if first { q } else { q * 0.25 };
            resonator.set_f_q(f, 1.0 + f * mode_q, FrequencyApproximation::Fast);
            first = false;
        }
        let gain = mode_gains(controls.tone);

        let f_noise = (f0 * 16.0).clamp(0.0, HIGHEST_F);
        self.noise_filter.set_f_q(f_noise, 1.0 + f_noise * 1.5, FrequencyApproximation::Fast);
        let pulse_fall = 1.0 - 1.0 / math::from_usize(self.pulse_decay_time);

        for out in out.iter_mut() {
            let pulse = if self.pulse_remaining_samples == 0 {
                self.pulse *= pulse_fall;
                self.pulse
            } else {
                self.pulse_remaining_samples -= 1;
                self.pulse = if self.pulse_remaining_samples == 0 {
                    self.pulse_height - 1.0
                } else {
                    self.pulse_height
                };
                self.pulse
            };

            one_pole(&mut self.pulse_lp, pulse, 0.75);

            let mut shell = 0.0;
            let mut first = true;
            for (resonator, gain) in self.resonator.iter_mut().zip(gain) {
                let excitation =
                    if first { (pulse - self.pulse_lp) + 0.006 * pulse } else { 0.026 * pulse };
                shell += gain
                    * (resonator.process(excitation, FilterMode::BandPass)
                        + excitation * exciter_leak);
                first = false;
            }
            let shell = soft_clip(shell);

            let mut noise = (2.0 * random.float() - 1.0).max(0.0);
            self.noise_envelope *= noise_envelope_decay;
            noise *= self.noise_envelope * wires * 2.0;
            let noise = self.noise_filter.process(noise, FilterMode::BandPass);

            *out = noise + shell * (1.0 - snappy);
        }
    }
}

fn mode_gains(tone: f32) -> [f32; MODES] {
    let mut gain = [0.0; MODES];
    if tone < TWO_MODE_TONES {
        let tone = tone * 1.5;
        gain[0] = 1.5 + (1.0 - tone) * (1.0 - tone) * 4.5;
        gain[1] = 2.0 * tone + 0.15;
    } else {
        let mut tone = (tone - TWO_MODE_TONES) * 3.0;
        gain[0] = 1.5 - tone * 0.5;
        gain[1] = 2.15 - tone * 0.7;
        for upper in gain.iter_mut().skip(2) {
            *upper = tone;
            tone *= tone;
        }
    }
    gain
}
