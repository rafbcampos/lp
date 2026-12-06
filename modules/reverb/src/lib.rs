#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod glide;
mod numbers;
mod params;
#[cfg(test)]
mod reference;
mod room;
#[cfg(test)]
mod tests;

use lp_dsp::delay::DelayLine;
use lp_dsp::math;
use lp_module::{Block, Descriptor, Effect, Init, MAX_SUB_BLOCK, ParamBlock, Status, Stereo};

use glide::GlidingLength;
use params::{MAX_PREDELAY_SECONDS, SAMPLE_RATE, Settings};
use room::{Coefficients, Room};

const INAUDIBLE: f32 = 1.0e-5;
const OUTPUT_GAIN: f32 = 0.6;

#[derive(Debug)]
pub struct Reverb {
    predelay: [DelayLine; 2],
    predelay_length: GlidingLength,
    scale: Option<f32>,
    room: Room,
    quiet_frames: f32,
    level: f32,
    idle: bool,
}

impl Reverb {
    fn process_sub_block(&mut self, params: &ParamBlock, io: &mut Stereo) -> Status {
        let heard = io.l.iter().chain(io.r.iter()).fold(0.0_f32, |loudest, x| loudest.max(x.abs()));
        let fed = heard > 0.0;
        let (Some(target), true) = (params::scale_for(params.end), fed || !self.idle) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        let scale = self.glide_scale(target, io.l.len());
        let Some(settings) = Settings::read(params.end, scale) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        if self.idle {
            self.predelay_length.jump_to(settings.predelay_frames + 1.0);
            self.idle = false;
        }
        self.hold_back(&settings, io);
        let peak = self.room.process(&Coefficients::new(&settings.controls), io) * OUTPUT_GAIN;
        io.l.iter_mut().chain(io.r.iter_mut()).for_each(|x| *x *= OUTPUT_GAIN);
        let frames = math::from_usize(io.l.len());
        self.level = peak.max(heard).max(self.level * settings.fall_over(frames));
        if fed {
            self.quiet_frames = 0.0;
            return Status::Active;
        }
        self.quiet_frames = if peak < INAUDIBLE { self.quiet_frames + frames } else { 0.0 };
        let still_to_wait = settings.longest_gap_frames - self.quiet_frames;
        if still_to_wait <= 0.0 {
            self.reset();
            return Status::Silent;
        }
        let tail = settings.frames_to_fall(self.level, INAUDIBLE) + still_to_wait;
        Status::Tail(u32::try_from(math::to_usize(tail)).unwrap_or(u32::MAX))
    }

    fn glide_scale(&mut self, target: f32, frames: usize) -> f32 {
        let reach = params::fastest_scale_change_per_frame() * math::from_usize(frames);
        let scale =
            self.scale.map_or(target, |scale| scale + (target - scale).clamp(-reach, reach));
        self.scale = Some(scale);
        scale
    }

    fn hold_back(&mut self, settings: &Settings, io: &mut Stereo) {
        let frames = io.l.len();
        let written = math::from_usize(frames) - 1.0;
        let span = self
            .predelay_length
            .glide_toward(settings.predelay_frames + 1.0, frames)
            .plus(written, written);
        let [left, right] = &mut self.predelay;
        left.write_block(io.l);
        right.write_block(io.r);
        span.read(left, io.l);
        span.read(right, io.r);
    }
}

impl Effect for Reverb {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(_init: &Init) -> Self {
        let longest = math::to_usize(MAX_PREDELAY_SECONDS * SAMPLE_RATE) + 2 * MAX_SUB_BLOCK;
        Self {
            predelay: [DelayLine::new(longest), DelayLine::new(longest)],
            predelay_length: GlidingLength::UNSET,
            scale: None,
            room: Room::new(),
            quiet_frames: 0.0,
            level: 0.0,
            idle: true,
        }
    }

    fn reset(&mut self) {
        self.predelay.iter_mut().for_each(DelayLine::clear);
        self.room.clear();
        self.scale = None;
        self.quiet_frames = 0.0;
        self.level = 0.0;
        self.idle = true;
    }

    fn process(
        &mut self,
        _ctx: &Block,
        params: &ParamBlock,
        io: &mut Stereo,
        _sidechain: Option<(&[f32], &[f32])>,
    ) -> Status {
        let mut status = Status::Silent;
        for (mut io, params) in io.sub_blocks().zip(params.sub_blocks()) {
            status = self.process_sub_block(&params, &mut io);
        }
        status
    }
}
