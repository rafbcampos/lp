// Port of rings/dsp/string.cc and rings/dsp/string.h, Copyright 2015 Emilie Gillet, MIT licence; see PROVENANCE.md.

use lp_dsp::math;
use mi_plaits_dsp::utils::delay_line::DelayLine;
use mi_plaits_dsp::utils::filter::{DcBlocker, FilterMode, FrequencyApproximation, Svf};

use crate::tables::{SVF_SHIFT, interpolate};
use crate::units::{Interpolator, Random, semitones_to_ratio};

pub(crate) const DELAY_LINE_SIZE: usize = 2048;
const STIFFNESS_LINE_SIZE: usize = DELAY_LINE_SIZE / 2;
const SAMPLE_RATE: f32 = 48_000.0;
const SHORTEST_DELAY: f32 = 4.0;
const LONGEST_DELAY: f32 = 2044.0;
const DC_BLOCKER_HZ: f32 = 20.0;
const DC_BLOCKER_POLE: f32 = 1.0 - DC_BLOCKER_HZ / SAMPLE_RATE;
const INFINITE_DECAY_FROM: f32 = 0.95;

#[derive(Debug, Clone, Copy, Default)]
struct DampingFilter {
    x: f32,
    x_before: f32,
    brightness: f32,
    brightness_increment: f32,
    damping: f32,
    damping_increment: f32,
}

impl DampingFilter {
    fn configure(&mut self, damping: f32, brightness: f32, frames: usize) {
        let step = 1.0 / math::from_usize(frames);
        self.damping_increment = (damping - self.damping) * step;
        self.brightness_increment = (brightness - self.brightness) * step;
    }

    fn process(&mut self, x: f32) -> f32 {
        let h0 = f32::midpoint(1.0, self.brightness);
        let h1 = (1.0 - self.brightness) * 0.25;
        let y = self.damping * (h0 * self.x + h1 * (x + self.x_before));
        self.x_before = self.x;
        self.x = x;
        self.brightness += self.brightness_increment;
        self.damping += self.damping_increment;
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Strike {
    pub(crate) frequency: f32,
    pub(crate) dispersion: f32,
    pub(crate) brightness: f32,
    pub(crate) damping: f32,
    pub(crate) position: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct String {
    dispersive: bool,
    frequency: f32,
    delay: f32,
    clamped_position: f32,
    previous_dispersion: f32,
    previous_damping_compensation: f32,
    dispersion_noise: f32,
    src_phase: f32,
    out_sample: [f32; 2],
    aux_sample: [f32; 2],
    curved_bridge: f32,
    line: DelayLine<f32, DELAY_LINE_SIZE>,
    stretch: DelayLine<f32, STIFFNESS_LINE_SIZE>,
    fir_damping_filter: DampingFilter,
    iir_damping_filter: Svf,
    dc_blocker: DcBlocker,
}

impl String {
    pub(crate) fn new() -> Self {
        let mut string = Self {
            dispersive: false,
            frequency: 0.0,
            delay: 0.0,
            clamped_position: 0.0,
            previous_dispersion: 0.0,
            previous_damping_compensation: 0.0,
            dispersion_noise: 0.0,
            src_phase: 0.0,
            out_sample: [0.0; 2],
            aux_sample: [0.0; 2],
            curved_bridge: 0.0,
            line: DelayLine::new(),
            stretch: DelayLine::new(),
            fir_damping_filter: DampingFilter::default(),
            iir_damping_filter: Svf::default(),
            dc_blocker: DcBlocker::default(),
        };
        string.init(false);
        string
    }

    pub(crate) fn init(&mut self, dispersive: bool) {
        self.dispersive = dispersive;
        self.line.init();
        self.stretch.init();
        self.fir_damping_filter = DampingFilter::default();
        self.iir_damping_filter.init();
        self.frequency = 220.0 / SAMPLE_RATE;
        self.delay = 1.0 / self.frequency;
        self.clamped_position = 0.0;
        self.previous_dispersion = 0.0;
        self.dispersion_noise = 0.0;
        self.curved_bridge = 0.0;
        self.previous_damping_compensation = 0.0;
        self.src_phase = 0.0;
        self.out_sample = [0.0; 2];
        self.aux_sample = [0.0; 2];
        self.dc_blocker.init(DC_BLOCKER_POLE);
    }

    pub(crate) fn rt60_frames(damping: f32) -> f32 {
        let lf_damping = damping * (2.0 - damping);
        0.07 * semitones_to_ratio(lf_damping * 96.0) * SAMPLE_RATE
    }

    pub(crate) fn process(
        &mut self,
        strike: &Strike,
        random: &mut Random,
        input: &[f32],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        let frames = input.len();
        self.frequency += strike.frequency - self.frequency;
        let delay = (1.0 / self.frequency).clamp(SHORTEST_DELAY, LONGEST_DELAY);
        let mut src_ratio = delay * self.frequency;
        if src_ratio >= 0.9999 {
            self.src_phase = 1.0;
            src_ratio = 1.0;
        }
        let clamped_position = 0.5 - 0.98 * (strike.position - 0.5).abs();
        let mut delay_modulation = Interpolator::new(self.delay, delay, frames);
        let mut position_modulation =
            Interpolator::new(self.clamped_position, clamped_position, frames);
        let mut dispersion_modulation =
            Interpolator::new(self.previous_dispersion, strike.dispersion, frames);

        let damping = strike.damping;
        let lf_damping = damping * (2.0 - damping);
        let rt60 = 0.07 * semitones_to_ratio(lf_damping * 96.0) * SAMPLE_RATE;
        let rt60_base_2_12 = (-120.0 * delay / src_ratio / rt60).max(-127.0);
        let mut damping_coefficient = semitones_to_ratio(rt60_base_2_12);
        let mut brightness = strike.brightness * strike.brightness;
        let noise_filter = semitones_to_ratio((strike.brightness - 1.0) * 48.0);
        let mut damping_cutoff =
            (24.0 + damping * damping * 48.0 + strike.brightness * strike.brightness * 24.0)
                .min(84.0);
        let mut damping_f = (self.frequency * semitones_to_ratio(damping_cutoff)).min(0.499);
        if damping >= INFINITE_DECAY_FROM {
            let to_infinite = 20.0 * (damping - INFINITE_DECAY_FROM);
            damping_coefficient += to_infinite * (1.0 - damping_coefficient);
            brightness += to_infinite * (1.0 - brightness);
            damping_f += to_infinite * (0.4999 - damping_f);
            damping_cutoff += to_infinite * (128.0 - damping_cutoff);
        }
        self.fir_damping_filter.configure(damping_coefficient, brightness, frames);
        self.iir_damping_filter.set_f_q(damping_f, 0.5, FrequencyApproximation::Accurate);
        let mut damping_compensation_modulation = Interpolator::new(
            self.previous_damping_compensation,
            1.0 - interpolate(&SVF_SHIFT, damping_cutoff, 1.0),
            frames,
        );

        for ((x, out), aux) in input.iter().zip(out).zip(aux) {
            self.src_phase += src_ratio;
            if self.src_phase > 1.0 {
                self.src_phase -= 1.0;
                let mut delay = delay_modulation.next();
                let comb_delay = delay * position_modulation.next();
                delay *= damping_compensation_modulation.next();
                delay -= 1.0;
                let mut s = if self.dispersive {
                    self.dispersed(&mut dispersion_modulation, noise_filter, delay, random)
                } else {
                    self.line.read_hermite(delay)
                };
                s += *x;
                s = self.fir_damping_filter.process(s);
                s = math::flush(self.iir_damping_filter.process(s, FilterMode::LowPass));
                if s == 0.0 {
                    self.iir_damping_filter.reset();
                }
                self.line.write(s);
                self.out_sample[1] = self.out_sample[0];
                self.aux_sample[1] = self.aux_sample[0];
                self.out_sample[0] = s;
                self.aux_sample[0] = self.line.read_with_delay_frac(comb_delay);
            }
            *out += crossfade(self.out_sample[1], self.out_sample[0], self.src_phase);
            *aux += crossfade(self.aux_sample[1], self.aux_sample[0], self.src_phase);
        }
        self.delay = delay_modulation.reached();
        self.clamped_position = position_modulation.reached();
        self.previous_dispersion = dispersion_modulation.reached();
        self.previous_damping_compensation = damping_compensation_modulation.reached();
    }

    fn dispersed(
        &mut self,
        dispersion_modulation: &mut Interpolator,
        noise_filter: f32,
        mut delay: f32,
        random: &mut Random,
    ) -> f32 {
        let mut noise = 2.0 * random.float() - 1.0;
        noise *= 1.0 / (0.2 + noise_filter);
        self.dispersion_noise += noise_filter * (noise - self.dispersion_noise);

        let dispersion = dispersion_modulation.next();
        let stretch_point =
            if dispersion <= 0.0 { 0.0 } else { dispersion * (2.0 - dispersion) * 0.475 };
        let mut noise_amount = if dispersion > 0.75 { 4.0 * (dispersion - 0.75) } else { 0.0 };
        let mut bridge_curving = if dispersion < 0.0 { -dispersion } else { 0.0 };
        noise_amount = noise_amount * noise_amount * 0.025;
        let ac_blocking_amount = bridge_curving;
        bridge_curving = bridge_curving * bridge_curving * 0.01;
        let ap_gain = -0.618 * dispersion / (0.15 + dispersion.abs());

        let mut delay_fm = 1.0;
        delay_fm += self.dispersion_noise * noise_amount;
        delay_fm -= self.curved_bridge * bridge_curving;
        delay *= delay_fm;

        let ap_delay = delay * stretch_point;
        let main_delay = delay - ap_delay;
        let mut s = if ap_delay >= 4.0 && main_delay >= 4.0 {
            let s = self.line.read_hermite(main_delay);
            self.stretch.allpass(s, math::to_usize(ap_delay), ap_gain)
        } else {
            self.line.read_hermite(delay)
        };
        let mut s_ac = [s];
        self.dc_blocker.process(&mut s_ac);
        let [s_ac] = s_ac;
        if math::flush(s_ac) == 0.0 {
            self.dc_blocker.init(DC_BLOCKER_POLE);
        }
        s += ac_blocking_amount * (s_ac - s);

        let value = s.abs() - 0.025;
        let sign = if s > 0.0 { 1.0 } else { -1.5 };
        self.curved_bridge = (value.abs() + value) * sign;
        s
    }
}

fn crossfade(a: f32, b: f32, fade: f32) -> f32 {
    a + (b - a) * fade
}
