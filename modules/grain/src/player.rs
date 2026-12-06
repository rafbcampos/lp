// Port of clouds/dsp/granular_sample_player.h, Copyright 2014 Emilie Gillet, MIT licence; see PROVENANCE.md.

use lp_dsp::math;
use mi_plaits_dsp::utils::rsqrt::fast_rsqrt_carmack;

use crate::grain::{Grain, Mix, Quality, Start};
use crate::rate::Rate;
use crate::tables::GRAIN_SIZE;
use crate::units::{Random, crossfade, interpolate, one_pole, semitones_to_ratio, slope};

pub(crate) const GRAINS: usize = 32;
const MEDIUM_QUALITY_GRAINS: usize = 3 * GRAINS / 4;
const FIRST_GRAIN_SIZE_HINT: f32 = 1_024.0;
const GRAIN_SIZE_TABLE: f32 = 256.0;
const PHASE_ONE: f32 = 65_536.0;
const UNSEEDED_PHASOR: f32 = -1_000.0;
const GRAIN_COUNT_RISE: f32 = 0.9;
const GRAIN_COUNT_FALL: f32 = 0.2;
const NORMALIZATION_SMOOTHING: f32 = 0.01;
const SIZE_HINT_SMOOTHING: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cloud {
    pub(crate) position: f32,
    pub(crate) size: f32,
    pub(crate) pitch: f32,
    pub(crate) stereo_spread: f32,
    pub(crate) overlap: f32,
    pub(crate) window_shape: f32,
    pub(crate) use_deterministic_seed: bool,
    pub(crate) recording: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Normalization {
    #[cfg(test)]
    Upstream,
    InPhaseAtUnison,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Player {
    normalization: Normalization,
    num_grains: f32,
    gain_normalization: f32,
    grain_size_hint: f32,
    grain_rate_phasor: f32,
    grains: [Grain; GRAINS],
}

impl Player {
    pub(crate) fn new(normalization: Normalization) -> Self {
        Self {
            normalization,
            num_grains: 0.0,
            gain_normalization: 1.0,
            grain_size_hint: FIRST_GRAIN_SIZE_HINT,
            grain_rate_phasor: 0.0,
            grains: [Grain::default(); GRAINS],
        }
    }

    pub(crate) fn cleared(&self) -> Self {
        Self::new(self.normalization)
    }
}

pub(crate) struct Scene<'a> {
    pub(crate) mix: Mix<'a>,
    pub(crate) rate: Rate,
    pub(crate) random: &'a mut Random,
}

impl Player {
    pub(crate) fn play(
        &mut self,
        scene: &mut Scene,
        cloud: &Cloud,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let frames = left.len();
        let max_grains = math::from_usize(GRAINS);
        let overlap = cloud.overlap * cloud.overlap * cloud.overlap;
        let target_num_grains = max_grains * overlap;
        let mut p = target_num_grains / self.grain_size_hint;
        let space_between_grains = self.grain_size_hint / target_num_grains;
        if cloud.use_deterministic_seed {
            p = -1.0;
        } else {
            self.grain_rate_phasor = UNSEEDED_PHASOR;
        }

        let mut available = [0; GRAINS];
        let mut num_available = 0;
        for (index, grain) in self.grains.iter().enumerate() {
            if !grain.active()
                && let Some(slot) = available.get_mut(num_available)
            {
                *slot = index;
                num_available += 1;
            }
        }

        let [recording, _] = scene.mix.recordings;
        let buffer_size = recording.size();
        let head = isize::try_from(recording.head()).unwrap_or(0);
        let block = isize::try_from(frames).unwrap_or(0);
        for t in 0..frames {
            self.grain_rate_phasor += 1.0;
            let seed_probabilistic =
                scene.random.float() < p && target_num_grains > self.num_grains;
            let seed_deterministic = self.grain_rate_phasor >= space_between_grains;
            if num_available > 0 && (seed_probabilistic || seed_deterministic) {
                num_available -= 1;
                let quality = if num_available < MEDIUM_QUALITY_GRAINS {
                    Quality::Medium
                } else {
                    Quality::High
                };
                let index = available.get(num_available).copied().unwrap_or(0);
                let at = head - block + isize::try_from(t).unwrap_or(0);
                let start = self.schedule(scene, cloud, t, buffer_size, at, quality);
                if let Some(grain) = self.grains.get_mut(index) {
                    grain.start(&start);
                }
                self.grain_rate_phasor = 0.0;
            }
        }

        left.fill(0.0);
        right.fill(0.0);
        for grain in &mut self.grains {
            grain.overlap_add(&scene.mix, left, right);
        }

        let active_grains = math::from_usize(GRAINS - num_available);
        let rise = scene.rate.per_block(GRAIN_COUNT_RISE, frames);
        let fall = scene.rate.per_block(GRAIN_COUNT_FALL, frames);
        slope(&mut self.num_grains, active_grains, rise, fall);
        let in_phase = self.normalization == Normalization::InPhaseAtUnison
            && cloud.pitch == 0.0
            && cloud.recording;
        let mut gain_normalization = match (self.num_grains > 2.0, in_phase) {
            (false, _) => 1.0,
            (true, false) => fast_rsqrt_carmack(self.num_grains - 1.0),
            (true, true) => 1.0 / (self.num_grains - 1.0),
        };
        let window_gain = (1.0 + 2.0 * cloud.window_shape).clamp(1.0, 2.0);
        gain_normalization *= crossfade(1.0, window_gain, cloud.overlap);
        let smoothing = scene.rate.per_sample(NORMALIZATION_SMOOTHING);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            one_pole(&mut self.gain_normalization, gain_normalization, smoothing);
            *l *= self.gain_normalization;
            *r *= self.gain_normalization;
        }
    }

    #[cfg(test)]
    pub(crate) fn sounding(&self) -> usize {
        self.grains.iter().filter(|grain| grain.active()).count()
    }

    fn schedule(
        &mut self,
        scene: &mut Scene,
        cloud: &Cloud,
        pre_delay: usize,
        buffer_size: usize,
        buffer_head: isize,
        quality: Quality,
    ) -> Start {
        let mut grain_size =
            scene.rate.frames(interpolate(&GRAIN_SIZE, cloud.size, GRAIN_SIZE_TABLE));
        let pitch_ratio = semitones_to_ratio(cloud.pitch);
        let inv_pitch_ratio = semitones_to_ratio(-cloud.pitch);
        let pan = 0.5 + cloud.stereo_spread * (scene.random.float() - 0.5);
        let (gain_l, gain_r) = if pan < 0.5 { (1.0, 2.0 * pan) } else { (2.0 * (1.0 - pan), 1.0) };
        let size = math::from_usize(buffer_size);
        if pitch_ratio > 1.0 {
            grain_size = grain_size.min(size * 0.25 * inv_pitch_ratio);
        }
        let eaten_by_play_head = grain_size * pitch_ratio;
        let eaten_by_recording_head = grain_size;
        let available = size - eaten_by_play_head - eaten_by_recording_head;
        let width = math::to_usize(grain_size) & !1;
        let back = math::to_usize(cloud.position * available + eaten_by_play_head);
        let from = buffer_head - isize::try_from(back).unwrap_or(0);
        one_pole(&mut self.grain_size_hint, grain_size, SIZE_HINT_SMOOTHING);
        Start {
            pre_delay,
            buffer_size,
            from,
            width,
            phase_increment: u32::try_from(math::to_usize(pitch_ratio * PHASE_ONE)).unwrap_or(0),
            window_shape: cloud.window_shape,
            gain_l,
            gain_r,
            quality,
        }
    }
}
