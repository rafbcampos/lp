#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

mod console;
mod numbers;
mod params;
mod rate;
#[cfg(test)]
mod reference;
mod saturator;
mod tape;
#[cfg(test)]
mod tests;
mod tube;

use lp_dsp::math;
use lp_dsp::quiet::Quiet;
use lp_dsp::ramp::Ramp;
use lp_dsp::svf::Svf;
use lp_module::{Block, Descriptor, Effect, Init, ParamBlock, Status, Stereo};

use params::{Character, Settings};
use saturator::{Coefficients, Saturator};

const TAIL_FRAMES: u32 = 48_000;
const QUIET_FRAMES: usize = 2_400;
const TYPE_FADE_FRAMES: f32 = 480.0;
const FLAT: f32 = 0.0;
const SAMPLE_RATE: f32 = 48_000.0;

#[derive(Debug)]
pub struct Drive {
    saturator: Saturator,
    current: Option<Character>,
    leaving: Option<(Character, f32)>,
    tone: [Svf; 2],
    tone_hz: f32,
    quiet: Quiet,
    idle: bool,
}

impl Drive {
    fn change(&mut self, wanted: Character) {
        let current = *self.current.get_or_insert_with(|| {
            self.saturator.clear(wanted);
            wanted
        });
        if current != wanted && self.leaving.is_none() {
            self.leaving = Some((current, 1.0));
            self.saturator.clear(wanted);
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

    fn process_sub_block(&mut self, params: &ParamBlock, io: &mut Stereo) -> Status {
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let range = Settings::read(params.start).zip(Settings::read(params.end));
        let (Some((start, end)), true) = (range, fed || !self.idle) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        self.change(end.character);
        self.tune(end.tone_hz);
        let current = Coefficients::new(end.character, end.drive);
        let leaving =
            self.leaving.map(|(character, share)| (Coefficients::new(character, end.drive), share));
        let mut level = Ramp::new(start.level, end.level, io.l.len());
        let mut share = leaving.map_or(0.0, |(_, share)| share);
        let [tone_l, tone_r] = &mut self.tone;
        for (left, right) in io.l.iter_mut().zip(io.r.iter_mut()) {
            let (mut out_l, mut out_r) = self.saturator.frame(&current, *left, *right);
            if let Some((old, _)) = &leaving {
                share = (share - 1.0 / TYPE_FADE_FRAMES).max(0.0);
                let (old_l, old_r) = self.saturator.frame(old, *left, *right);
                out_l = math::lerp(out_l, old_l, share);
                out_r = math::lerp(out_r, old_r, share);
            }
            let level = level.advance();
            *left = level * tone_l.process(out_l).low;
            *right = level * tone_r.process(out_r).low;
        }
        self.leaving =
            self.leaving.and_then(|(character, _)| (share > 0.0).then_some((character, share)));
        self.idle = self.quiet.has_lasted(QUIET_FRAMES, fed, [io.l, io.r]);
        if self.idle {
            self.reset();
        }
        if fed { Status::Active } else { Status::Tail(TAIL_FRAMES) }
    }
}

impl Effect for Drive {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(_init: &Init) -> Self {
        Self {
            saturator: Saturator::default(),
            current: None,
            leaving: None,
            tone: [Svf::default(), Svf::default()],
            tone_hz: 0.0,
            quiet: Quiet::default(),
            idle: true,
        }
    }

    fn reset(&mut self) {
        self.current = None;
        self.leaving = None;
        self.tone.iter_mut().for_each(Svf::reset);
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
