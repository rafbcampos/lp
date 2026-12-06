// Ported from mi-plaits-dsp-rs `src/fx/ensemble.rs` (MIT, (c) 2022 Oliver Rockstedt),
// itself based on MIT-licensed code (c) 2014 by Emilie Gillet.

use mi_plaits_dsp::fx::{DataFormat32Bit, FxContext, FxEngine};
use mi_plaits_dsp::oscillator::sine_oscillator::sine_raw;
use mi_plaits_dsp::utils::delay_line::DelayLine;

use lp_module::Status;

const SLOW_INCREMENT: u32 = 67_289;
const FAST_INCREMENT: u32 = 589_980;
const ONE_THIRD: u32 = 1_417_339_207;
const TWO_THIRDS: u32 = 2_834_678_415;
const SLOW_DEVIATION: f32 = 160.0;
const FAST_DEVIATION: f32 = 16.0;
const CENTRE_DELAY: f32 = 192.0;
const TAP: f32 = 0.33;
const LINE_FRAMES: usize = 511;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Lfo {
    slow: u32,
    fast: u32,
}

impl Lfo {
    pub(crate) fn advanced(self, frames: usize) -> Self {
        let frames = u32::try_from(frames).unwrap_or(0);
        Self {
            slow: self.slow.wrapping_add(SLOW_INCREMENT.wrapping_mul(frames)),
            fast: self.fast.wrapping_add(FAST_INCREMENT.wrapping_mul(frames)),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Ensemble {
    line_l: DelayLine<f32, LINE_FRAMES>,
    line_r: DelayLine<f32, LINE_FRAMES>,
    engine: FxEngine<1024, DataFormat32Bit>,
    unfed_frames: usize,
}

impl Ensemble {
    pub(crate) fn process(
        &mut self,
        lfo: Lfo,
        amount: f32,
        depth: f32,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let fed = left.iter().chain(right.iter()).any(|x| *x != 0.0);
        self.unfed_frames = if fed { 0 } else { self.unfed_frames.saturating_add(left.len()) };
        let mut c = FxContext::new();
        let mut lfo = lfo;
        let dry_amount = 1.0 - amount * 0.5;
        let a = depth * SLOW_DEVIATION;
        let b = depth * FAST_DEVIATION;
        for (left_sample, right_sample) in left.iter_mut().zip(right.iter_mut()) {
            self.engine.start(&mut c);
            lfo = lfo.advanced(1);
            let slow_0 = sine_raw(lfo.slow);
            let slow_120 = sine_raw(lfo.slow.wrapping_add(ONE_THIRD));
            let slow_240 = sine_raw(lfo.slow.wrapping_add(TWO_THIRDS));
            let fast_0 = sine_raw(lfo.fast);
            let fast_120 = sine_raw(lfo.fast.wrapping_add(ONE_THIRD));
            let fast_240 = sine_raw(lfo.fast.wrapping_add(TWO_THIRDS));

            let mod_1 = slow_0 * a + fast_0 * b;
            let mod_2 = slow_120 * a + fast_120 * b;
            let mod_3 = slow_240 * a + fast_240 * b;

            let mut wet = 0.0;
            c.read_with_scale(*left_sample, 1.0);
            c.write_line(&mut self.line_l, 0.0);
            c.read_with_scale(*right_sample, 1.0);
            c.write_line(&mut self.line_r, 0.0);

            c.interpolate(&mut self.line_l, mod_1 + CENTRE_DELAY, 0.0, TAP);
            c.interpolate(&mut self.line_l, mod_2 + CENTRE_DELAY, 0.0, TAP);
            c.interpolate(&mut self.line_r, mod_3 + CENTRE_DELAY, 0.0, TAP);
            c.write(&mut wet);
            *left_sample = wet * amount + *left_sample * dry_amount;

            c.interpolate(&mut self.line_r, mod_1 + CENTRE_DELAY, 0.0, TAP);
            c.interpolate(&mut self.line_r, mod_2 + CENTRE_DELAY, 0.0, TAP);
            c.interpolate(&mut self.line_l, mod_3 + CENTRE_DELAY, 0.0, TAP);
            c.write(&mut wet);
            *right_sample = wet * amount + *right_sample * dry_amount;
        }
    }

    pub(crate) fn status(&self) -> Status {
        match LINE_FRAMES.checked_sub(self.unfed_frames) {
            None | Some(0) => Status::Silent,
            Some(_) if self.unfed_frames == 0 => Status::Active,
            Some(left) => Status::Tail(u32::try_from(left).unwrap_or(u32::MAX)),
        }
    }
}
