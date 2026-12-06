use lp_dsp::math;
use lp_module::MAX_SUB_BLOCK;
use mi_plaits_dsp::drums::hihat::SquareNoise;
use mi_plaits_dsp::utils::filter::{FilterMode, FrequencyApproximation, Svf};
use mi_plaits_dsp::utils::units::semitones_to_ratio;

use crate::decay::{Decay, factor};
use crate::random::Random;
use crate::voice::Hit;

pub(crate) const BASE_HZ: f32 = 207.0;
const DARKEST_TONE: f32 = 0.5;
const BRIGHTEST_TONE: f32 = 1.0;
const TICK_SECONDS: f32 = 0.006;
const TICK_FLOOR: f32 = 0.3;
const LOWEST_CUTOFF_HZ: f32 = 150.0;
const HIGHEST_CUTOFF_HZ: f32 = 16_000.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Length {
    pub(crate) shortest: f32,
    pub(crate) longest: f32,
    pub(crate) level: f32,
}

pub(crate) const CLOSED: Length = Length { shortest: 0.05, longest: 0.5, level: 1.545 };
pub(crate) const OPEN: Length = Length { shortest: 0.45, longest: 0.88, level: 1.64 };

#[derive(Debug, Clone, Default)]
pub(crate) struct Hat {
    sample_rate: f32,
    envelope: f32,
    noise_clock: f32,
    noise_sample: f32,
    square_noise: SquareNoise,
    noise_coloration_svf: Svf,
    hpf: Svf,
    tick: Decay,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) trigger: bool,
    pub(crate) accent: f32,
    pub(crate) f0: f32,
    pub(crate) tone: f32,
    pub(crate) decay: f32,
    pub(crate) noisiness: f32,
}

impl Controls {
    pub(crate) fn of(hit: &Hit, length: Length, f0: f32) -> Self {
        let settings = hit.settings;
        Self {
            trigger: hit.begins,
            accent: hit.accent,
            f0,
            tone: math::lerp(DARKEST_TONE, BRIGHTEST_TONE, settings.tone),
            decay: math::lerp(length.shortest, length.longest, settings.decay),
            noisiness: settings.grit,
        }
    }
}

impl Hat {
    pub(crate) fn started(sample_rate: f32) -> Self {
        let mut hat = Self { sample_rate, ..Self::default() };
        hat.square_noise.init();
        hat.noise_coloration_svf.init();
        hat.hpf.init();
        hat.tick.restart();
        hat
    }

    pub(crate) fn render(
        &mut self,
        hit: &Hit,
        controls: &Controls,
        random: &mut Random,
        out: &mut [f32],
    ) {
        self.render_metal(controls, random, out);
        let tick_fall = factor(TICK_SECONDS, hit.sample_rate);
        let snap = hit.settings.snap;
        for x in out {
            let ticked = TICK_FLOOR + self.tick.advance(tick_fall);
            *x *= math::lerp(1.0, ticked, snap);
        }
    }

    pub(crate) fn render_metal(
        &mut self,
        controls: &Controls,
        random: &mut Random,
        out: &mut [f32],
    ) {
        let mut scratch = [0.0; MAX_SUB_BLOCK];
        let Some(scratch) = scratch.get_mut(..out.len()) else {
            return;
        };
        let Controls { trigger, accent, f0, tone, decay, .. } = *controls;
        let envelope_decay = 1.0 - 0.003 * semitones_to_ratio(-decay * 84.0);

        if trigger {
            self.envelope = (1.5 + 0.5 * (1.0 - decay)) * (0.3 + 0.7 * accent);
        }

        self.square_noise.render(2.0 * f0, out);

        let cutoff = (LOWEST_CUTOFF_HZ / self.sample_rate * semitones_to_ratio(tone * 72.0))
            .clamp(0.0, HIGHEST_CUTOFF_HZ / self.sample_rate);
        self.noise_coloration_svf.set_f_q(
            cutoff,
            3.0 + 3.0 * tone,
            FrequencyApproximation::Accurate,
        );
        self.noise_coloration_svf.process_buffer(out, scratch, FilterMode::BandPass);
        out.copy_from_slice(scratch);

        let noisiness = controls.noisiness * controls.noisiness;
        let noise_f = (f0 * (16.0 + 16.0 * (1.0 - noisiness))).clamp(0.0, 0.5);
        for x in out.iter_mut() {
            self.noise_clock += noise_f;
            if self.noise_clock >= 1.0 {
                self.noise_clock -= 1.0;
                self.noise_sample = random.float() - 0.5;
            }
            *x += noisiness * (self.noise_sample - *x);
        }

        for x in out.iter_mut() {
            self.envelope *= envelope_decay;
            *x = swing_vca(*x, self.envelope);
        }

        self.hpf.set_f_q(cutoff, 0.5, FrequencyApproximation::Accurate);
        self.hpf.process_buffer(out, scratch, FilterMode::HighPass);
        out.copy_from_slice(scratch);
    }
}

fn swing_vca(s: f32, gain: f32) -> f32 {
    let s = s * if s > 0.0 { 4.0 } else { 0.1 };
    let s = s / (1.0 + s.abs());
    (s + 0.1) * gain
}
