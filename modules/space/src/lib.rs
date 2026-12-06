#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod numbers;
mod params;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;
mod wash;

use lp_dsp::math;
use lp_module::{Block, Descriptor, Effect, Init, ParamBlock, Status, Stereo};

use params::Settings;
use wash::{Coefficients, Wash};

const INAUDIBLE: f32 = 1.0e-5;

#[derive(Debug)]
pub struct Space {
    wash: Wash,
    quiet_frames: f32,
    level: f32,
    idle: bool,
}

impl Space {
    fn process_sub_block(&mut self, params: &ParamBlock, io: &mut Stereo) -> Status {
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let settings = Settings::read(params.end);
        let (Some(settings), true) = (settings, fed || !self.idle) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        self.idle = false;
        let peak = self.wash.process(&Coefficients::new(&settings.controls), io);
        let frames = math::from_usize(io.l.len());
        self.level = peak.max(self.level * settings.fall_over(frames));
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
}

impl Effect for Space {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(_init: &Init) -> Self {
        Self { wash: Wash::new(), quiet_frames: 0.0, level: 0.0, idle: true }
    }

    fn reset(&mut self) {
        self.wash.clear();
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
