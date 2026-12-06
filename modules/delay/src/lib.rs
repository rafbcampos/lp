#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod numbers;
mod params;
#[cfg(test)]
mod reference;
mod tape;
#[cfg(test)]
mod tests;

use lp_dsp::math;
use lp_dsp::ramp::Ramp;
use lp_module::{Block, Descriptor, Effect, Init, MAX_SUB_BLOCK, ParamBlock, Status, Stereo};

use numbers::{narrow, widen};
use params::Settings;
use tape::{Coefficients, Tape};

const TAPE_CELLS: usize = 176_400;
const TAPE_ORIGIN: f64 = 0.5;
const INAUDIBLE: f32 = 1.0e-5;
const LOUDEST_ECHO_OVER_INAUDIBLE: f32 = 40.0 / INAUDIBLE;
const SLOWEST_TEMPO_CBPM: u32 = 4000;
const CBPM_FRAMES_PER_TICK_AT_ONE_HZ: f32 = 6.25;
const REPEATS_BEYOND_THE_DECAY: f32 = 3.0;
const GLIDE_SECONDS: f32 = 0.1;
const FILTER_RING_FRAMES: f32 = 960.0;

#[derive(Debug, Clone, Copy)]
struct Glide {
    speed: f64,
    target: f64,
    step: f64,
    left: usize,
    frames: usize,
}

impl Glide {
    fn new(frames: usize) -> Self {
        Self { speed: 1.0, target: 1.0, step: 0.0, left: 0, frames: frames.max(1) }
    }

    fn jump_to(&mut self, speed: f64) {
        self.speed = speed;
        self.target = speed;
        self.left = 0;
    }

    fn move_to(&mut self, target: f64) {
        if target.to_bits() == self.target.to_bits() {
            return;
        }
        self.target = target;
        self.left = self.frames;
        self.step = (target - self.speed) / widen(self.frames);
    }

    fn slowest(&self) -> f64 {
        self.speed.min(self.target)
    }

    fn next(&mut self) -> f64 {
        if self.left > 0 {
            self.left -= 1;
            self.speed = if self.left == 0 { self.target } else { self.speed + self.step };
        }
        self.speed
    }
}

#[derive(Debug)]
pub struct Delay {
    sample_rate: f32,
    tape: Tape,
    glide: Glide,
    quiet_frames: f32,
    idle: bool,
}

impl Delay {
    fn delay_frames(&self, ticks: f32, tempo_cbpm: u32) -> f32 {
        let tempo = math::from_usize(
            usize::try_from(tempo_cbpm.max(SLOWEST_TEMPO_CBPM)).unwrap_or(usize::MAX),
        );
        ticks * (CBPM_FRAMES_PER_TICK_AT_ONE_HZ * self.sample_rate) / tempo
    }

    fn longest_lap_frames(&self) -> f32 {
        narrow(widen(self.tape.cells()) / self.glide.slowest())
    }

    fn tail_frames(&self, loop_gain: f32) -> u32 {
        let halvings_per_repeat = -math::log2(loop_gain);
        let repeats = math::log2(LOUDEST_ECHO_OVER_INAUDIBLE) / halvings_per_repeat
            + REPEATS_BEYOND_THE_DECAY;
        let frames = repeats * self.longest_lap_frames();
        u32::try_from(math::to_usize(frames)).unwrap_or(u32::MAX)
    }

    fn process_sub_block(&mut self, ctx: &Block, params: &ParamBlock, io: &mut Stereo) -> Status {
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let settings = Settings::read(params.end);
        let start_crossing = Settings::crossing(params.start);
        let (Some(settings), Some(start_crossing), true) =
            (settings, start_crossing, fed || !self.idle)
        else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        let delay = self.delay_frames(settings.ticks, ctx.tempo_cbpm);
        let speed = widen(self.tape.cells()) / f64::from(delay);
        if self.idle {
            self.glide.jump_to(speed);
            self.idle = false;
        } else {
            self.glide.move_to(speed);
        }
        let frames = io.l.len();
        let mut speeds = [0.0; MAX_SUB_BLOCK];
        speeds.iter_mut().take(frames).for_each(|speed| *speed = self.glide.next());
        let mut crossing = Ramp::new(start_crossing, settings.crossing, frames);
        let crossings = (0..frames).map(|_| f64::from(crossing.advance()));
        let k = Coefficients::new(&settings.controls);
        let peak = self.tape.process(&k, speeds.into_iter().take(frames), crossings, io);
        if fed {
            self.quiet_frames = 0.0;
            return Status::Active;
        }
        self.quiet_frames =
            if peak < INAUDIBLE { self.quiet_frames + math::from_usize(frames) } else { 0.0 };
        if self.quiet_frames > self.longest_lap_frames() + FILTER_RING_FRAMES {
            self.reset();
            return Status::Silent;
        }
        Status::Tail(self.tail_frames(settings.loop_gain))
    }
}

impl Effect for Delay {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(init: &Init) -> Self {
        Self {
            sample_rate: init.sample_rate,
            tape: Tape::new(TAPE_CELLS, TAPE_ORIGIN),
            glide: Glide::new(math::to_usize(GLIDE_SECONDS * init.sample_rate)),
            quiet_frames: 0.0,
            idle: true,
        }
    }

    fn reset(&mut self) {
        self.tape.clear();
        self.quiet_frames = 0.0;
        self.idle = true;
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
