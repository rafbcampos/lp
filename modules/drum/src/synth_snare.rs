use lp_dsp::math;
use mi_plaits_dsp::utils::filter::{FilterMode, FrequencyApproximation, OnePole, Svf};
use mi_plaits_dsp::utils::units::semitones_to_ratio;

use crate::random::Random;
use crate::voice::Hit;

pub(crate) const BASE_HZ: f32 = 185.0;
pub(crate) const LEVEL: f32 = 1.185;
const SHORTEST_DECAY: f32 = 0.1;
const LONGEST_DECAY: f32 = 0.8;

const DRUM_DECAY_SECONDS: f32 = 0.015;
const SNARE_DECAY_SECONDS: f32 = 0.01;
const FM_DECAY_SECONDS: f32 = 0.007;
const SHORTEST_HOLD_SECONDS: f32 = 0.04;
const HOLD_SECONDS_PER_DECAY: f32 = 0.03;
const SECOND_MODE: f32 = 1.47;
const RATTLE_SEMITONES_AT_FULL_GRIT: f32 = 12.0;

#[derive(Debug, Clone, Default)]
pub(crate) struct SynthSnare {
    sample_rate: f32,
    phase: [f32; 2],
    drum_amplitude: f32,
    snare_amplitude: f32,
    fm: f32,
    hold_counter: usize,
    drum_lp: OnePole,
    snare_hp: OnePole,
    snare_lp: Svf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) trigger: bool,
    pub(crate) accent: f32,
    pub(crate) f0: f32,
    pub(crate) fm_amount: f32,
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
            fm_amount: settings.tone,
            decay: math::lerp(SHORTEST_DECAY, LONGEST_DECAY, settings.decay),
            snappy: settings.snap,
            grit: settings.grit,
        }
    }
}

impl SynthSnare {
    pub(crate) fn started(sample_rate: f32) -> Self {
        let mut snare = Self { sample_rate, ..Self::default() };
        snare.drum_lp.init();
        snare.snare_hp.init();
        snare.snare_lp.init();
        snare
    }

    pub(crate) fn render(&mut self, controls: &Controls, random: &mut Random, out: &mut [f32]) {
        let Controls { trigger, accent, f0, decay, .. } = *controls;
        let decay_xt = decay * (1.0 + decay * (decay - 1.0));
        let fm_amount = controls.fm_amount * controls.fm_amount;
        let drum_decay = 1.0
            - 1.0 / (DRUM_DECAY_SECONDS * self.sample_rate)
                * semitones_to_ratio(-decay_xt * 72.0 - fm_amount * 12.0 + controls.snappy * 7.0);
        let snare_decay = 1.0
            - 1.0 / (SNARE_DECAY_SECONDS * self.sample_rate)
                * semitones_to_ratio(
                    -decay * 60.0
                        - controls.snappy * 7.0
                        - controls.grit * RATTLE_SEMITONES_AT_FULL_GRIT,
                );
        let fm_decay = 1.0 - 1.0 / (FM_DECAY_SECONDS * self.sample_rate);

        let snappy = (controls.snappy * 1.1 - 0.05).clamp(0.0, 1.0);
        let drum_level = math::sqrt(1.0 - snappy);
        let snare_level = math::sqrt(snappy + controls.grit * (1.0 - snappy));

        let snare_f_min = (10.0 * f0).min(0.5);
        let snare_f_max = (35.0 * f0).min(0.5);
        self.snare_hp.set_f(snare_f_min, FrequencyApproximation::Fast);
        self.snare_lp.set_f_q(snare_f_max, 0.5 + 2.0 * snappy, FrequencyApproximation::Fast);
        self.drum_lp.set_f(3.0 * f0, FrequencyApproximation::Fast);

        if trigger {
            self.snare_amplitude = 0.3 + 0.7 * accent;
            self.drum_amplitude = self.snare_amplitude;
            self.fm = 1.0;
            self.phase = [0.0; 2];
            self.hold_counter = math::to_usize(
                (SHORTEST_HOLD_SECONDS + decay * HOLD_SECONDS_PER_DECAY) * self.sample_rate,
            );
        }

        let reset_noise_amount = (0.125 - f0) * 8.0;
        let reset_noise_amount = reset_noise_amount.clamp(0.0, 1.0);
        let reset_noise_amount = reset_noise_amount * reset_noise_amount * fm_amount;

        for out in out.iter_mut() {
            self.drum_amplitude *= drum_decay;
            if self.hold_counter == 0 {
                self.snare_amplitude *= snare_decay;
            } else {
                self.hold_counter -= 1;
            }
            self.fm *= fm_decay;

            let [first, second] = &mut self.phase;
            let mut reset_noise = 0.0;
            reset_noise += if *first > 0.5 { -1.0 } else { 1.0 };
            reset_noise += if *second > 0.5 { -1.0 } else { 1.0 };
            reset_noise *= reset_noise_amount * 0.025;

            let f = f0 * (1.0 + fm_amount * (4.0 * self.fm));
            *first += f;
            *second += f * SECOND_MODE;

            if reset_noise_amount > 0.1 {
                if *first >= 1.0 + reset_noise {
                    *first = 1.0 - *first;
                }
                if *second >= 1.0 + reset_noise {
                    *second = 1.0 - *second;
                }
            } else {
                if *first >= 1.0 {
                    *first -= 1.0;
                }
                if *second >= 1.0 {
                    *second -= 1.0;
                }
            }

            let mut drum = -0.1;
            drum += distorted_sine(*first) * 0.60;
            drum += distorted_sine(*second) * 0.25;
            drum *= self.drum_amplitude * drum_level;
            drum = self.drum_lp.process(drum, FilterMode::LowPass);

            let noise = random.float();
            let mut snare = self.snare_lp.process(noise, FilterMode::LowPass);
            snare = self.snare_hp.process(snare, FilterMode::HighPass);
            snare = (snare + 0.1) * (self.snare_amplitude + self.fm) * snare_level;

            *out = snare + drum;
        }
    }
}

fn distorted_sine(phase: f32) -> f32 {
    let triangle = (if phase < 0.5 { phase } else { 1.0 - phase }) * 4.0 - 1.3;
    2.0 * triangle / (1.0 + triangle.abs())
}
