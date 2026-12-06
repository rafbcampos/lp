#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod buffer;
mod fx;
mod grain;
mod params;
mod player;
mod processor;
mod rate;
#[cfg(test)]
mod reference;
mod tables;
#[cfg(test)]
mod tests;
mod units;

use lp_dsp::math;
use lp_module::{Block, Descriptor, Effect, Init, ParamBlock, Status, Stereo};
use mi_plaits_dsp::utils::soft_limit;

use player::Normalization;
use processor::{Controls, Processor};
use rate::Rate;

const OUTPUT_GAIN: f32 = 1.2;
const INAUDIBLE: f32 = 1.0e-5;
const QUIET_FRAMES: usize = 4_800;
const LONGEST_UPSTREAM_GRAIN: f32 = 16_384.0;
const FADE_FRAMES: f32 = 192_000.0;
const RECOVER_FRAMES: f32 = 480.0;
const FULL_SCALE_OVER_INAUDIBLE_DB: f32 = 100.0;
const DB_MARGIN: f32 = 20.0;
const SLOWER_THAN_PROMISED: f32 = 1.25;

#[derive(Debug)]
pub struct Grain {
    processor: Processor,
    fade: f32,
    idle_frames: usize,
    quiet_frames: usize,
    asleep: bool,
}

impl Grain {
    fn hold_frames() -> usize {
        Rate::OURS.buffer_frames + math::to_usize(Rate::OURS.frames(LONGEST_UPSTREAM_GRAIN))
    }

    fn reverb_fall_frames(&self, controls: &Controls) -> usize {
        let reverb = self.processor.reverb_settings(controls);
        if reverb.amount <= 0.0 {
            return 0;
        }
        let loop_gain = reverb.time * reverb.time;
        let fall_per_loop_db = -20.0 * math::log10(loop_gain);
        let loops = (FULL_SCALE_OVER_INAUDIBLE_DB + DB_MARGIN) / fall_per_loop_db;
        let frames = loops * math::from_usize(self.processor.reverb_loop_frames());
        math::to_usize(frames * SLOWER_THAN_PROMISED)
    }

    fn tail(&self, ctx: &Block, controls: &Controls) -> Status {
        let frames = if ctx.playing {
            if (controls.freeze && self.processor.holds_sound()) || controls.feedback > 0.0 {
                return Status::Active;
            }
            self.processor.frames_until_quiet() + self.reverb_fall_frames(controls) + QUIET_FRAMES
        } else {
            Self::hold_frames().saturating_sub(self.idle_frames)
                + math::to_usize(self.fade * FADE_FRAMES)
        };
        Status::Tail(u32::try_from(frames).unwrap_or(u32::MAX))
    }

    fn process_sub_block(&mut self, ctx: &Block, params: &ParamBlock, io: &mut Stereo) -> Status {
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let controls = params::read(params.end);
        let (Some(controls), true) = (controls, fed || !self.asleep) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        self.asleep = false;
        self.processor.process(&controls, io.l, io.r);

        let frames = io.l.len();
        self.idle_frames = if fed { 0 } else { self.idle_frames.saturating_add(frames) };
        let fading = !ctx.playing && self.idle_frames >= Self::hold_frames();
        let from = self.fade;
        let to = if fading {
            (from - math::from_usize(frames) / FADE_FRAMES).max(0.0)
        } else {
            (from + math::from_usize(frames) / RECOVER_FRAMES).min(1.0)
        };
        self.fade = to;
        let step = (to - from) / math::from_usize(frames.max(1));
        let mut gain = from;
        let mut peak = 0.0_f32;
        for x in io.l.iter_mut().chain(io.r.iter_mut()) {
            *x = soft_limit(OUTPUT_GAIN * *x).clamp(-1.0, 1.0);
        }
        for (l, r) in io.l.iter_mut().zip(io.r.iter_mut()) {
            gain = (gain + step).clamp(0.0, 1.0);
            *l *= gain;
            *r *= gain;
            peak = peak.max(l.abs()).max(r.abs());
        }

        if fed {
            self.quiet_frames = 0;
            return Status::Active;
        }
        self.quiet_frames = if peak < INAUDIBLE { self.quiet_frames + frames } else { 0 };
        let ended = to <= 0.0;
        let settled = self.quiet_frames >= QUIET_FRAMES && !self.processor.holds_sound();
        if ended || settled {
            self.reset();
            return Status::Silent;
        }
        self.tail(ctx, &controls)
    }
}

impl Effect for Grain {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(_init: &Init) -> Self {
        Self {
            processor: Processor::new(Rate::OURS, Normalization::InPhaseAtUnison),
            fade: 1.0,
            idle_frames: 0,
            quiet_frames: 0,
            asleep: true,
        }
    }

    fn reset(&mut self) {
        self.processor.clear();
        self.fade = 1.0;
        self.idle_frames = 0;
        self.quiet_frames = 0;
        self.asleep = true;
    }

    fn process(
        &mut self,
        ctx: &Block,
        params: &ParamBlock,
        io: &mut Stereo,
        _sidechain: Option<(&[f32], &[f32])>,
    ) -> Status {
        let mut status = Status::Silent;
        for (mut io, params) in io.sub_blocks().zip(params.sub_blocks()) {
            status = self.process_sub_block(ctx, &params, &mut io);
        }
        status
    }
}
