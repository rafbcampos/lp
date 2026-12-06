#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

mod colour;
mod computer;
mod detector;
mod params;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;

use lp_dsp::math;
use lp_dsp::ramp::Ramp;
use lp_module::{Block, Descriptor, Effect, Init, MAX_SUB_BLOCK, ParamBlock, Status, Stereo};

use detector::{Detector, OCTAVES_PER_DB};
use params::{Character, Settings};

#[derive(Debug)]
pub struct Compressor {
    sample_rate: f32,
    detector: Detector,
}

fn makeup_db(settings: &Settings) -> f32 {
    settings.curve.makeup_db() + settings.trim_db
}

impl Compressor {
    fn process_sub_block(
        &mut self,
        params: &ParamBlock,
        io: &mut Stereo,
        sidechain: Option<(&[f32], &[f32])>,
    ) -> Status {
        let (Some(start), Some(settings)) =
            (Settings::read(params.start), Settings::read(params.end))
        else {
            return Status::Silent;
        };
        let mut reductions = [0.0; MAX_SUB_BLOCK];
        let reductions = reductions.split_at_mut(io.l.len()).0;
        self.detector.tune(&settings, self.sample_rate);
        match sidechain {
            Some((l, r)) => self.detector.follow(&settings, l, r, reductions),
            None => self.detector.follow(&settings, io.l, io.r, reductions),
        }
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let mut makeup = Ramp::new(makeup_db(&start), makeup_db(&settings), io.l.len());
        for ((l, r), reduction) in io.l.iter_mut().zip(io.r.iter_mut()).zip(reductions.iter()) {
            let gain = math::exp2((makeup.advance() - reduction) * OCTAVES_PER_DB);
            match settings.character {
                Character::Clean => {
                    *l *= gain;
                    *r *= gain;
                }
                Character::Glue => {
                    *l = colour::glue(*l, *l * gain);
                    *r = colour::glue(*r, *r * gain);
                }
            }
        }
        if fed {
            return Status::Active;
        }
        if !self.detector.is_at_rest() {
            let frames = self.detector.frames_to_rest(&settings.times, self.sample_rate);
            return Status::Tail(u32::try_from(math::to_usize(frames)).unwrap_or(u32::MAX).max(1));
        }
        self.detector.reset();
        Status::Silent
    }
}

impl Effect for Compressor {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(init: &Init) -> Self {
        Self { sample_rate: init.sample_rate, detector: Detector::default() }
    }

    fn reset(&mut self) {
        self.detector.reset();
    }

    fn process(
        &mut self,
        _ctx: &Block,
        params: &ParamBlock,
        io: &mut Stereo,
        sidechain: Option<(&[f32], &[f32])>,
    ) -> Status {
        let mut status = Status::Silent;
        let mut heard =
            sidechain.map(|(l, r)| l.chunks(MAX_SUB_BLOCK).zip(r.chunks(MAX_SUB_BLOCK)));
        for (mut io, params) in io.sub_blocks().zip(params.sub_blocks()) {
            let heard = heard.as_mut().and_then(Iterator::next);
            status = self.process_sub_block(&params, &mut io, heard);
        }
        status
    }

    fn meter(&self) -> Option<f32> {
        Some(self.detector.reduction_db())
    }
}
