#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

mod crush;
mod fold;
mod fold_table;
mod level;
mod overdrive;
mod params;
#[cfg(test)]
mod reference;
mod shaper;
#[cfg(test)]
mod tests;

use lp_dsp::math;
use lp_dsp::quiet::Quiet;
use lp_dsp::ramp::Ramp;
use lp_dsp::svf::Svf;
use lp_module::{Block, Descriptor, Effect, Init, MAX_SUB_BLOCK, ParamBlock, Status, Stereo};

use params::{Settings, Shape};
use shaper::Shaper;

const TAIL_FRAMES: u32 = 4_800;
const QUIET_FRAMES: usize = 480;
const SHAPE_FADE_FRAMES: f32 = 480.0;
const FLAT: f32 = 0.0;
pub(crate) const SAMPLE_RATE: f32 = 48_000.0;

#[derive(Debug)]
pub struct Distortion {
    shaper: Shaper,
    current: Option<Shape>,
    leaving: Option<(Shape, f32)>,
    tone: [Svf; 2],
    tone_hz: f32,
    quiet: Quiet,
    idle: bool,
}

impl Distortion {
    fn change(&mut self, wanted: Shape) {
        let current = *self.current.get_or_insert_with(|| {
            self.shaper.clear(wanted);
            wanted
        });
        if current != wanted && self.leaving.is_none() {
            self.leaving = Some((current, 1.0));
            self.shaper.clear(wanted);
            self.shaper.forget_level(wanted);
            self.current = Some(wanted);
        }
    }

    fn tune(&mut self, tone_hz: f32) {
        if self.tone_hz.to_bits() == tone_hz.to_bits() {
            return;
        }
        self.tone_hz = tone_hz;
        for tone in &mut self.tone {
            tone.set(tone_hz, FLAT, SAMPLE_RATE);
        }
    }

    fn rest(&mut self) {
        self.current = None;
        self.leaving = None;
        self.tone.iter_mut().for_each(Svf::reset);
        self.quiet.reset();
        self.idle = true;
    }

    fn process_sub_block(&mut self, params: &ParamBlock, io: &mut Stereo) -> Status {
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let range = Settings::read(params.start).zip(Settings::read(params.end));
        let (Some((start, end)), true) = (range, fed || !self.idle) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        self.change(end.shape);
        self.tune(end.tone_hz);
        let amounts = (start.amount, end.amount);
        let mut old = ([0.0; MAX_SUB_BLOCK], [0.0; MAX_SUB_BLOCK]);
        let old_l = old.0.get_mut(..io.l.len()).unwrap_or_default();
        let old_r = old.1.get_mut(..io.r.len()).unwrap_or_default();
        old_l.iter_mut().zip(io.l.iter()).for_each(|(old, x)| *old = *x);
        old_r.iter_mut().zip(io.r.iter()).for_each(|(old, x)| *old = *x);
        self.shaper.process(end.shape, amounts, io.l, io.r);
        if let Some((shape, share)) = self.leaving {
            self.shaper.process(shape, amounts, old_l, old_r);
            let mut share_now = share;
            for ((x, old), (y, old_y)) in
                io.l.iter_mut().zip(old_l.iter()).zip(io.r.iter_mut().zip(old_r.iter()))
            {
                share_now = (share_now - 1.0 / SHAPE_FADE_FRAMES).max(0.0);
                *x = math::lerp(*x, *old, share_now);
                *y = math::lerp(*y, *old_y, share_now);
            }
            self.leaving = (share_now > 0.0).then_some((shape, share_now));
        }
        let mut level = Ramp::new(start.level, end.level, io.l.len());
        let [tone_l, tone_r] = &mut self.tone;
        for (left, right) in io.l.iter_mut().zip(io.r.iter_mut()) {
            let level = level.advance();
            *left = level * tone_l.process(*left).low;
            *right = level * tone_r.process(*right).low;
        }
        self.idle = self.quiet.has_lasted(QUIET_FRAMES, fed, [io.l, io.r]);
        if self.idle {
            self.rest();
        }
        if fed { Status::Active } else { Status::Tail(TAIL_FRAMES) }
    }
}

impl Effect for Distortion {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(_init: &Init) -> Self {
        Self {
            shaper: Shaper::default(),
            current: None,
            leaving: None,
            tone: [Svf::default(), Svf::default()],
            tone_hz: 0.0,
            quiet: Quiet::default(),
            idle: true,
        }
    }

    fn reset(&mut self) {
        self.rest();
        self.shaper.forget_levels();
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
