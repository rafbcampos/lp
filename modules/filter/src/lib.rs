#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

mod params;
mod side;
#[cfg(test)]
mod tests;

use lp_dsp::quiet::Quiet;
use lp_module::{Block, Descriptor, Effect, Init, ParamBlock, Status, Stereo};

use params::{Settings, Weights};
use side::Side;

const TAIL_FRAMES: u32 = 96_000;
const QUIET_FRAMES: usize = 4_800;
const WEIGHT_STEP: f32 = 1.0 / 15.0;

#[derive(Debug)]
pub struct Filter {
    sample_rate: f32,
    left: Side,
    right: Side,
    weights: Option<Weights>,
    quiet: Quiet,
    idle: bool,
}

fn toward(from: f32, to: f32) -> f32 {
    from + (to - from).clamp(-WEIGHT_STEP, WEIGHT_STEP)
}

impl Filter {
    fn weights(&mut self, wanted: Weights) -> (Weights, Weights) {
        let from = self.weights.unwrap_or(wanted);
        let to = Weights {
            low: toward(from.low, wanted.low),
            high: toward(from.high, wanted.high),
            band: toward(from.band, wanted.band),
            steep: toward(from.steep, wanted.steep),
            ladder: toward(from.ladder, wanted.ladder),
        };
        self.weights = Some(to);
        (from, to)
    }

    fn process_sub_block(&mut self, params: &ParamBlock, io: &mut Stereo) -> Status {
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let range = Settings::read(params.start).zip(Settings::read(params.end));
        let (Some((_, end)), true) = (range, fed || !self.idle) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        let weights = self.weights(end.weights);
        let drive = end.drive;
        self.left.tune(&end, self.sample_rate);
        self.right.tune_like(&self.left);
        self.left.process(weights, drive, io.l);
        self.right.process(weights, drive, io.r);
        self.idle = self.quiet.has_lasted(QUIET_FRAMES, fed, [io.l, io.r]);
        if self.idle {
            self.reset();
        }
        if fed { Status::Active } else { Status::Tail(TAIL_FRAMES) }
    }
}

impl Effect for Filter {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(init: &Init) -> Self {
        Self {
            sample_rate: init.sample_rate,
            left: Side::default(),
            right: Side::default(),
            weights: None,
            quiet: Quiet::default(),
            idle: true,
        }
    }

    fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.weights = None;
        self.quiet.reset();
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
