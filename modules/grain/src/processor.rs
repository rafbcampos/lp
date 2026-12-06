// Port of the granular path of clouds/dsp/granular_processor.cc, Copyright 2014 Emilie Gillet, MIT licence; see PROVENANCE.md.

use alloc::boxed::Box;

use mi_plaits_dsp::utils::filter::{FilterMode, FrequencyApproximation, Svf};
use mi_plaits_dsp::utils::soft_limit;

use crate::buffer::Recording;
use crate::fx::{Diffuser, Reverb, ReverbSettings};
use crate::grain::{MAX_BLOCK, Mix};
use crate::player::{Cloud, Normalization, Player, Scene};
use crate::rate::Rate;
use crate::tables;
use crate::units::{Random, one_pole};

const UPSTREAM_BLOCK: usize = 32;
const LONGEST_FEEDBACK_DELAY: usize = 48;
const FREEZE_SMOOTHING: f32 = 0.0005;
const FEEDBACK_HIGH_PASS_HZ: f32 = 20.0;
const FEEDBACK_HIGH_PASS_SPAN_HZ: f32 = 100.0;
const FEEDBACK_DRIVE: f32 = 1.4;
const DETERMINISTIC_BELOW: f32 = 0.5;
const RANDOM_FROM: f32 = 0.53;
const REGULAR_UNTIL: f32 = 0.47;
const OVERLAP_SPAN: f32 = 2.12;
const WINDOW_UNTIL: f32 = 0.75;
const WINDOW_SPAN: f32 = 1.333;
const DIFFUSION_SPAN: f32 = 4.0;
const REVERB_KNOB: f32 = 0.95;
const REVERB_WET: f32 = 0.54;
const REVERB_DIFFUSION: f32 = 0.7;
const REVERB_SHORTEST: f32 = 0.35;
const REVERB_TIME_SPAN: f32 = 0.63;
const REVERB_INPUT_GAIN: f32 = 0.2;
const REVERB_DARKEST: f32 = 0.6;
const REVERB_BRIGHTNESS_SPAN: f32 = 0.37;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) position: f32,
    pub(crate) size: f32,
    pub(crate) pitch: f32,
    pub(crate) density: f32,
    pub(crate) texture: f32,
    pub(crate) stereo_spread: f32,
    pub(crate) feedback: f32,
    pub(crate) reverb: f32,
    pub(crate) freeze: bool,
}

impl Controls {
    fn cloud(&self) -> Cloud {
        let density = self.density;
        let overlap = if density >= RANDOM_FROM {
            (density - RANDOM_FROM) * OVERLAP_SPAN
        } else if density <= REGULAR_UNTIL {
            (REGULAR_UNTIL - density) * OVERLAP_SPAN
        } else {
            0.0
        };
        let window_shape =
            if self.texture < WINDOW_UNTIL { self.texture * WINDOW_SPAN } else { 1.0 };
        Cloud {
            position: self.position,
            size: self.size,
            pitch: self.pitch,
            stereo_spread: self.stereo_spread,
            overlap,
            window_shape,
            use_deterministic_seed: density < DETERMINISTIC_BELOW,
            recording: !self.freeze,
        }
    }

    fn diffusion(&self) -> f32 {
        if self.texture > WINDOW_UNTIL {
            (self.texture - WINDOW_UNTIL) * DIFFUSION_SPAN
        } else {
            0.0
        }
    }
}

#[derive(Debug)]
struct FeedbackDelay {
    left: [f32; LONGEST_FEEDBACK_DELAY],
    right: [f32; LONGEST_FEEDBACK_DELAY],
    length: usize,
    index: usize,
}

impl FeedbackDelay {
    fn new(rate: Rate) -> Self {
        let length = rate.length(UPSTREAM_BLOCK).clamp(MAX_BLOCK, LONGEST_FEEDBACK_DELAY);
        Self {
            left: [0.0; LONGEST_FEEDBACK_DELAY],
            right: [0.0; LONGEST_FEEDBACK_DELAY],
            length,
            index: 0,
        }
    }

    fn clear(&mut self) {
        self.left = [0.0; LONGEST_FEEDBACK_DELAY];
        self.right = [0.0; LONGEST_FEEDBACK_DELAY];
        self.index = 0;
    }

    fn slot(&self, frame: usize) -> usize {
        (self.index + frame) % self.length
    }

    fn read(&self, left: &mut [f32], right: &mut [f32]) {
        for (frame, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let slot = self.slot(frame);
            *l = self.left.get(slot).copied().unwrap_or(0.0);
            *r = self.right.get(slot).copied().unwrap_or(0.0);
        }
    }

    fn write(&mut self, left: &[f32], right: &[f32]) {
        for (frame, (l, r)) in left.iter().zip(right).enumerate() {
            let slot = self.slot(frame);
            if let Some(cell) = self.left.get_mut(slot) {
                *cell = *l;
            }
            if let Some(cell) = self.right.get_mut(slot) {
                *cell = *r;
            }
        }
        self.index = self.slot(left.len());
    }
}

#[derive(Debug)]
pub(crate) struct Processor {
    rate: Rate,
    recordings: [Recording; 2],
    window: Box<[f32]>,
    player: Player,
    random: Random,
    diffuser: Diffuser,
    reverb: Reverb,
    fb_filters: [Svf; 2],
    feedback: FeedbackDelay,
    freeze_lp: f32,
}

fn high_pass() -> Svf {
    let mut filter = Svf::default();
    filter.init();
    filter
}

impl Processor {
    pub(crate) fn new(rate: Rate, normalization: Normalization) -> Self {
        Self {
            rate,
            recordings: [Recording::new(rate.buffer_frames), Recording::new(rate.buffer_frames)],
            window: tables::window().into_boxed_slice(),
            player: Player::new(normalization),
            random: Random::default(),
            diffuser: Diffuser::new(rate),
            reverb: Reverb::new(rate),
            fb_filters: [high_pass(), high_pass()],
            feedback: FeedbackDelay::new(rate),
            freeze_lp: 0.0,
        }
    }

    pub(crate) fn clear(&mut self) {
        for recording in &mut self.recordings {
            recording.clear();
        }
        self.player = self.player.cleared();
        self.random = Random::default();
        self.diffuser.clear();
        self.reverb.clear();
        self.fb_filters = [high_pass(), high_pass()];
        self.feedback.clear();
        self.freeze_lp = 0.0;
    }

    #[cfg(test)]
    pub(crate) fn sounding_grains(&self) -> usize {
        self.player.sounding()
    }

    pub(crate) fn holds_sound(&self) -> bool {
        self.recordings.iter().any(Recording::holds_sound)
    }

    pub(crate) fn frames_until_quiet(&self) -> usize {
        self.recordings.iter().map(Recording::frames_until_quiet).max().unwrap_or(0)
    }

    pub(crate) fn reverb_loop_frames(&self) -> usize {
        self.reverb.loop_frames()
    }

    pub(crate) fn reverb_settings(&self, controls: &Controls) -> ReverbSettings {
        let feedback = controls.feedback;
        let amount = (controls.reverb * REVERB_KNOB + feedback * (2.0 - feedback) * self.freeze_lp)
            .clamp(0.0, 1.0);
        ReverbSettings {
            amount: amount * REVERB_WET,
            input_gain: REVERB_INPUT_GAIN,
            time: REVERB_SHORTEST + REVERB_TIME_SPAN * amount,
            diffusion: REVERB_DIFFUSION,
            lp: self.rate.per_sample(REVERB_DARKEST + REVERB_BRIGHTNESS_SPAN * feedback),
        }
    }

    pub(crate) fn process(&mut self, controls: &Controls, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len()).min(MAX_BLOCK);
        let (Some(left), Some(right)) = (left.get_mut(..frames), right.get_mut(..frames)) else {
            return;
        };
        let freeze_target = if controls.freeze { 1.0 } else { 0.0 };
        one_pole(&mut self.freeze_lp, freeze_target, self.rate.per_block(FREEZE_SMOOTHING, frames));

        let feedback = controls.feedback;
        let cutoff = (FEEDBACK_HIGH_PASS_HZ + FEEDBACK_HIGH_PASS_SPAN_HZ * feedback * feedback)
            / self.rate.sample_rate;
        let mut fb = ([0.0; MAX_BLOCK], [0.0; MAX_BLOCK]);
        let fb_l = fb.0.get_mut(..frames).unwrap_or(&mut []);
        let fb_r = fb.1.get_mut(..frames).unwrap_or(&mut []);
        self.feedback.read(fb_l, fb_r);
        let [filter_l, filter_r] = &mut self.fb_filters;
        filter_l.set_f_q(cutoff, 1.0, FrequencyApproximation::Fast);
        filter_r.set(filter_l);
        for x in fb_l.iter_mut() {
            *x = filter_l.process(*x, FilterMode::HighPass);
        }
        for x in fb_r.iter_mut() {
            *x = filter_r.process(*x, FilterMode::HighPass);
        }
        let fb_gain = feedback * (1.0 - self.freeze_lp);
        for (input, fed_back) in
            left.iter_mut().zip(fb_l.iter()).chain(right.iter_mut().zip(fb_r.iter()))
        {
            *input += fb_gain * (soft_limit(fb_gain * FEEDBACK_DRIVE * fed_back + *input) - *input);
        }

        let [recording_l, recording_r] = &mut self.recordings;
        recording_l.write_fade(left, !controls.freeze);
        recording_r.write_fade(right, !controls.freeze);

        let cloud = controls.cloud();
        let mut scene = Scene {
            mix: Mix { recordings: &self.recordings, window: &self.window },
            rate: self.rate,
            random: &mut self.random,
        };
        self.player.play(&mut scene, &cloud, left, right);

        self.diffuser.set_amount(controls.diffusion());
        self.diffuser.process(left, right);

        self.feedback.write(left, right);

        let reverb = self.reverb_settings(controls);
        self.reverb.process(&reverb, left, right);
    }
}
