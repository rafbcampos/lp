#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

mod ensemble;
mod juno;
mod params;
#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;

use lp_dsp::math;
use lp_dsp::quiet::Quiet;
use lp_module::{Block, Descriptor, Effect, Init, MAX_SUB_BLOCK, ParamBlock, Status, Stereo};

use ensemble::Ensemble;
use juno::{Juno, LONGEST_SECONDS, OnePole, POST_CUTOFF, SAMPLE_RATE};
use params::{Fade, Settings};

const JUNO_LEVEL: f32 = 0.5;
const MODE_FADE_FRAMES: f32 = 480.0;
const ENSEMBLE_LONGEST_FRAMES: f32 = 192.0 + 176.0 + 2.0;
const TAIL_REPEATS: f32 = 4.0;
const WIDEST_SWEEP: f32 = 1.5;

#[derive(Debug)]
pub struct Chorus {
    juno: Juno,
    ensemble: Ensemble,
    ensemble_tone: [OnePole; 2],
    ensemble_tuned: Option<f32>,
    mix: Option<Fade>,
    quiet: Quiet,
    idle: bool,
}

impl Chorus {
    fn longest_frames() -> f32 {
        (LONGEST_SECONDS * WIDEST_SWEEP * SAMPLE_RATE).max(ENSEMBLE_LONGEST_FRAMES)
    }

    fn forget_sound(&mut self) {
        self.juno.clear();
        self.ensemble.clear();
        self.ensemble_tone.iter_mut().for_each(OnePole::clear);
        self.ensemble_tuned = None;
        self.mix = None;
    }

    fn tune_ensemble_tone(&mut self, tone: f32) {
        if self.ensemble_tuned.is_some_and(|tuned| tuned.to_bits() == tone.to_bits()) {
            return;
        }
        self.ensemble_tuned = Some(tone);
        for filter in &mut self.ensemble_tone {
            filter.set_cutoff(POST_CUTOFF, tone);
        }
    }

    fn process_sub_block(&mut self, params: &ParamBlock, io: &mut Stereo) -> Status {
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let settings = Settings::read(params.end);
        let (Some(settings), true) = (settings, fed || !self.idle) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        self.juno.tune(settings.controls);
        self.tune_ensemble_tone(settings.controls.tone);
        let mut fade =
            *self.mix.get_or_insert(Fade::settled(settings.mode.mix())).aim(settings.mode.mix());
        let mut wide_l = [0.0; MAX_SUB_BLOCK];
        let mut wide_r = [0.0; MAX_SUB_BLOCK];
        let wide_l = wide_l.get_mut(..io.l.len()).unwrap_or_default();
        let wide_r = wide_r.get_mut(..io.r.len()).unwrap_or_default();
        wide_l.iter_mut().zip(io.l.iter()).for_each(|(wide, x)| *wide = *x);
        wide_r.iter_mut().zip(io.r.iter()).for_each(|(wide, x)| *wide = *x);
        self.ensemble.wet(settings.ensemble_depth, wide_l, wide_r);
        let [tone_l, tone_r] = &mut self.ensemble_tone;
        let frames = io.l.iter_mut().zip(io.r.iter_mut()).zip(wide_l.iter().zip(wide_r.iter()));
        for ((left, right), (wide_l, wide_r)) in frames {
            let mix = fade.advance(1.0 / MODE_FADE_FRAMES);
            let (juno_l, juno_r) = self.juno.frame(*left, *right, mix.juno);
            *left = juno_l * JUNO_LEVEL + tone_l.process(*wide_l) * mix.ensemble;
            *right = juno_r * JUNO_LEVEL + tone_r.process(*wide_r) * mix.ensemble;
        }
        self.mix = Some(fade);
        let longest = Self::longest_frames();
        let silence = math::to_usize(longest) + io.l.len();
        self.idle = self.quiet.has_lasted(silence, fed, [io.l, io.r]);
        if self.idle {
            self.forget_sound();
        }
        if fed {
            return Status::Active;
        }
        Status::Tail(u32::try_from(math::to_usize(longest * TAIL_REPEATS)).unwrap_or(u32::MAX))
    }
}

impl Effect for Chorus {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(_init: &Init) -> Self {
        Self {
            juno: Juno::default(),
            ensemble: Ensemble::default(),
            ensemble_tone: [OnePole::default(); 2],
            ensemble_tuned: None,
            mix: None,
            quiet: Quiet::default(),
            idle: true,
        }
    }

    fn reset(&mut self) {
        self.forget_sound();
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
