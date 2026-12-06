// Port of clouds/dsp/grain.h, Copyright 2014 Emilie Gillet, MIT licence; see PROVENANCE.md.

use lp_dsp::math;

use crate::buffer::{Interpolation, Recording};
use crate::units::interpolate;

pub(crate) const MAX_BLOCK: usize = 32;
const PHASE_BITS: u32 = 16;
const PHASE_FRACTION: u64 = 0xFFFF;
const WINDOW_TABLE_SIZE: f32 = 4_096.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Quality {
    Medium,
    #[default]
    High,
}

impl Quality {
    fn interpolation(self) -> Interpolation {
        match self {
            Self::Medium => Interpolation::Linear,
            Self::High => Interpolation::Hermite,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Start {
    pub(crate) pre_delay: usize,
    pub(crate) buffer_size: usize,
    pub(crate) from: isize,
    pub(crate) width: usize,
    pub(crate) phase_increment: u32,
    pub(crate) window_shape: f32,
    pub(crate) gain_l: f32,
    pub(crate) gain_r: f32,
    pub(crate) quality: Quality,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Grain {
    first_sample: usize,
    phase: u64,
    phase_increment: u32,
    pre_delay: usize,
    envelope_smoothness: f32,
    envelope_slope: f32,
    envelope_phase: f32,
    envelope_phase_increment: f32,
    gain_l: f32,
    gain_r: f32,
    active: bool,
    quality: Quality,
}

impl Default for Grain {
    fn default() -> Self {
        Self {
            first_sample: 0,
            phase: 0,
            phase_increment: 0,
            pre_delay: 0,
            envelope_smoothness: 0.0,
            envelope_slope: 0.0,
            envelope_phase: 2.0,
            envelope_phase_increment: 0.0,
            gain_l: 0.0,
            gain_r: 0.0,
            active: false,
            quality: Quality::High,
        }
    }
}

pub(crate) struct Mix<'a> {
    pub(crate) recordings: &'a [Recording; 2],
    pub(crate) window: &'a [f32],
}

impl Grain {
    pub(crate) fn start(&mut self, start: &Start) {
        let size = isize::try_from(start.buffer_size).unwrap_or(isize::MAX).max(1);
        self.pre_delay = start.pre_delay;
        self.first_sample = usize::try_from(start.from.rem_euclid(size)).unwrap_or(0);
        self.phase_increment = start.phase_increment;
        self.phase = 0;
        self.envelope_phase = 0.0;
        self.envelope_phase_increment = 2.0 / math::from_usize(start.width);
        if start.window_shape >= 0.5 {
            self.envelope_smoothness = (start.window_shape - 0.5) * 2.0;
            self.envelope_slope = 0.0;
        } else {
            self.envelope_smoothness = 0.0;
            self.envelope_slope = 0.5 / (start.window_shape + 0.01);
        }
        self.active = true;
        self.gain_l = start.gain_l;
        self.gain_r = start.gain_r;
        self.quality = start.quality;
    }

    pub(crate) fn active(&self) -> bool {
        self.active
    }

    fn render_envelope(&mut self, window: &[f32], envelope: &mut [f32]) -> (usize, bool) {
        let use_table = self.envelope_smoothness != 0.0;
        let mut phase = self.envelope_phase;
        let mut rendered = 0;
        let mut ended = false;
        for slot in envelope.iter_mut() {
            let mut gain = phase;
            if gain >= 1.0 {
                gain = 2.0 - gain;
            }
            if use_table {
                if self.quality == Quality::High {
                    let shaped = interpolate(window, gain, WINDOW_TABLE_SIZE);
                    gain += self.envelope_smoothness * (shaped - gain);
                }
            } else {
                gain = (gain * self.envelope_slope).min(1.0);
            }
            phase += self.envelope_phase_increment;
            if phase >= 2.0 {
                ended = true;
                break;
            }
            *slot = gain;
            rendered += 1;
        }
        self.envelope_phase = phase;
        (rendered, ended)
    }

    pub(crate) fn overlap_add(&mut self, mix: &Mix, left: &mut [f32], right: &mut [f32]) {
        if !self.active {
            return;
        }
        let skipped = self.pre_delay.min(left.len());
        self.pre_delay -= skipped;
        let (Some(left), Some(right)) = (left.get_mut(skipped..), right.get_mut(skipped..)) else {
            return;
        };
        let mut envelope = [0.0; MAX_BLOCK];
        let frames = left.len().min(MAX_BLOCK);
        let envelope = envelope.get_mut(..frames).unwrap_or(&mut []);
        let (rendered, ended) = self.render_envelope(mix.window, envelope);
        let interpolation = self.quality.interpolation();
        let [recording_l, recording_r] = mix.recordings;
        let mut phase = self.phase;
        for ((gain, out_l), out_r) in envelope.iter().take(rendered).zip(left).zip(right) {
            let index = self.first_sample + usize::try_from(phase >> PHASE_BITS).unwrap_or(0);
            let fractional = u32::try_from(phase & PHASE_FRACTION).unwrap_or(0);
            let l = recording_l.read(interpolation, index, fractional) * gain;
            let r = recording_r.read(interpolation, index, fractional) * gain;
            *out_l += l * self.gain_l + r * (1.0 - self.gain_r);
            *out_r += r * self.gain_r + l * (1.0 - self.gain_l);
            phase += u64::from(self.phase_increment);
        }
        if ended {
            self.active = false;
        }
        self.phase = phase;
    }
}
