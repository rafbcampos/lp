use lp_dsp::math;
use mi_plaits_dsp::drums::synthetic_bass_drum::SyntheticBassDrumClick;
use mi_plaits_dsp::oscillator::sine_oscillator::sine;
use mi_plaits_dsp::utils::one_pole;
use mi_plaits_dsp::utils::parameter_interpolator::ParameterInterpolator;
use mi_plaits_dsp::utils::units::semitones_to_ratio;

use crate::random::Random;
use crate::voice::Hit;

pub(crate) const BASE_HZ: f32 = 50.0;
pub(crate) const LEVEL: f32 = 1.145;
const LONGEST_DECAY: f32 = 0.85;
const CLEANEST_DIRT: f32 = 0.4;
const DIRT_CLEANED_BY_DECAY: f32 = 0.25;
const FM_AMOUNT_SHARE_OF_SNAP: f32 = 2.0;

const BODY_PULSE_SECONDS: f32 = 0.001;
const FM_PULSE_SECONDS: f32 = 0.0013;
const FM_DECAY_SECONDS: f32 = 0.008;
const BODY_DECAY_SECONDS: f32 = 0.02;
const TRANSIENT_DECAY_SECONDS: f32 = 0.005;
const ENVELOPE_SMOOTHING: f32 = 0.1;
const PHASE_NOISE_SMOOTHING: f32 = 0.002;
const START_PHASE: f32 = 0.25;
const HIGHEST_INCREMENT: f32 = 0.5;

#[derive(Debug, Clone, Default)]
pub(crate) struct SynthKick {
    sample_rate: f32,
    f0: f32,
    phase: f32,
    phase_noise: f32,
    fm: f32,
    fm_lp: f32,
    body_env: f32,
    body_env_lp: f32,
    transient_env: f32,
    transient_env_lp: f32,
    tone_lp: f32,
    click: SyntheticBassDrumClick,
    attack_noise: AttackNoise,
    body_env_pulse_width: usize,
    fm_pulse_width: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) trigger: bool,
    pub(crate) accent: f32,
    pub(crate) f0: f32,
    pub(crate) tone: f32,
    pub(crate) decay: f32,
    pub(crate) dirtiness: f32,
    pub(crate) fm_envelope_amount: f32,
    pub(crate) fm_envelope_decay: f32,
}

impl Controls {
    pub(crate) fn of(hit: &Hit, f0: f32) -> Self {
        let settings = hit.settings;
        let decay = settings.decay * LONGEST_DECAY;
        let source_dirt = CLEANEST_DIRT - DIRT_CLEANED_BY_DECAY * decay * decay;
        let harmonics = settings.snap * FM_AMOUNT_SHARE_OF_SNAP;
        Self {
            trigger: hit.begins,
            accent: hit.accent,
            f0,
            tone: settings.tone,
            decay,
            dirtiness: math::lerp(source_dirt, 1.0, settings.grit),
            fm_envelope_amount: harmonics.min(1.0),
            fm_envelope_decay: (harmonics - 1.0).max(0.0),
        }
    }
}

impl SynthKick {
    pub(crate) fn started(sample_rate: f32) -> Self {
        let mut kick = Self { sample_rate, ..Self::default() };
        kick.click.init(sample_rate);
        kick
    }

    pub(crate) fn render(&mut self, controls: &Controls, random: &mut Random, out: &mut [f32]) {
        let decay = controls.decay * controls.decay;
        let fm_envelope_decay = controls.fm_envelope_decay * controls.fm_envelope_decay;
        let f0 = controls.f0;
        let mut f0_mod = ParameterInterpolator::new(&mut self.f0, f0, out.len());
        let dirtiness = controls.dirtiness * (1.0 - 8.0 * f0).max(0.0);
        let fm_decay =
            1.0 - 1.0 / (FM_DECAY_SECONDS * (1.0 + fm_envelope_decay * 4.0) * self.sample_rate);
        let body_env_decay =
            1.0 - 1.0 / (BODY_DECAY_SECONDS * self.sample_rate) * semitones_to_ratio(-decay * 60.0);
        let transient_env_decay = 1.0 - 1.0 / (TRANSIENT_DECAY_SECONDS * self.sample_rate);
        let tone_f = (4.0 * f0 * semitones_to_ratio(controls.tone * 108.0)).min(1.0);
        let transient_level = controls.tone;

        if controls.trigger {
            self.fm = 1.0;
            self.body_env = 0.3 + 0.7 * controls.accent;
            self.transient_env = self.body_env;
            self.body_env_pulse_width = math::to_usize(self.sample_rate * BODY_PULSE_SECONDS);
            self.fm_pulse_width = math::to_usize(self.sample_rate * FM_PULSE_SECONDS);
        }

        for out in out.iter_mut() {
            one_pole(&mut self.phase_noise, random.float() - 0.5, PHASE_NOISE_SMOOTHING);
            let mut mix = 0.0;
            if self.fm_pulse_width == 0 {
                self.fm *= fm_decay;
                let fm = 1.0 + controls.fm_envelope_amount * 3.5 * self.fm_lp;
                self.phase += (f0_mod.next() * fm).min(HIGHEST_INCREMENT);
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                }
            } else {
                self.fm_pulse_width -= 1;
                self.phase = START_PHASE;
            }
            if self.body_env_pulse_width == 0 {
                self.body_env *= body_env_decay;
                self.transient_env *= transient_env_decay;
            } else {
                self.body_env_pulse_width -= 1;
            }
            one_pole(&mut self.body_env_lp, self.body_env, ENVELOPE_SMOOTHING);
            one_pole(&mut self.transient_env_lp, self.transient_env, ENVELOPE_SMOOTHING);
            one_pole(&mut self.fm_lp, self.fm, ENVELOPE_SMOOTHING);

            let body = distorted_sine(self.phase, self.phase_noise, dirtiness);
            let clicking = if self.body_env_pulse_width == 0 { 1.0 } else { 0.0 };
            let transient = self.click.process(clicking) + self.attack_noise.render(random);

            mix -= transistor_vca(body, self.body_env_lp);
            mix -= transient * self.transient_env_lp * transient_level;
            one_pole(&mut self.tone_lp, mix, tone_f);
            *out = self.tone_lp;
        }
    }
}

fn distorted_sine(phase: f32, phase_noise: f32, dirtiness: f32) -> f32 {
    let noisy = phase + phase_noise * dirtiness;
    let phase = noisy - math::from_usize(math::to_usize(noisy));
    let triangle = (if phase < 0.5 { phase } else { 1.0 - phase }) * 4.0 - 1.0;
    let rounded = 2.0 * triangle / (1.0 + triangle.abs());
    let clean_sine = sine(phase + 0.75);
    rounded + (1.0 - dirtiness) * (clean_sine - rounded)
}

fn transistor_vca(s: f32, gain: f32) -> f32 {
    let s = (s - 0.6) * gain;
    3.0 * s / (2.0 + s.abs()) + gain * 0.3
}

#[derive(Debug, Clone, Copy, Default)]
struct AttackNoise {
    lp: f32,
    hp: f32,
}

impl AttackNoise {
    fn render(&mut self, random: &mut Random) -> f32 {
        let sample = random.float();
        one_pole(&mut self.lp, sample, 0.05);
        one_pole(&mut self.hp, self.lp, 0.005);
        self.lp - self.hp
    }
}
