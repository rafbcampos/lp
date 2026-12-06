use lp_dsp::math;
use lp_module::MAX_SUB_BLOCK;
use mi_plaits_dsp::fx::overdrive::Overdrive as Amplifier;

use crate::crush::{RateReducer, fewer_bits};
use crate::fold::{Fold, RATIO, skewed};
use crate::level::LevelMatch;
use crate::overdrive::{Gains, Overdrive};
use crate::params::Shape;

pub(crate) const OVERDRIVE_DRIVE: (f32, f32) = (0.45, 0.8);
pub(crate) const FOLD_PARAMETER: (f32, f32) = (0.0, 1.0);
pub(crate) const INPUT_LEVEL_AT_NOON: f32 = 0.5;
pub(crate) const RATE_OCTAVES_DOWN: (f32, f32) = (1.5, 4.0);
pub(crate) const BITS_STEPS_PER_OCTAVE_EXPONENT: (f32, f32) = (4.5, 1.0);

fn overdrive_drive(amount: f32) -> f32 {
    math::lerp(OVERDRIVE_DRIVE.0, OVERDRIVE_DRIVE.1, amount)
}

pub(crate) fn fold_parameter(amount: f32) -> f32 {
    skewed(math::lerp(FOLD_PARAMETER.0, FOLD_PARAMETER.1, amount))
}

pub(crate) fn rate_of(amount: f32) -> f32 {
    math::exp2(-math::lerp(RATE_OCTAVES_DOWN.0, RATE_OCTAVES_DOWN.1, amount))
}

pub(crate) fn rate_amount_for_octaves_down(octaves: f32) -> f32 {
    let (fewest, most) = RATE_OCTAVES_DOWN;
    ((octaves - fewest) / (most - fewest)).clamp(0.0, 1.0)
}

fn steps_per_octave(amount: f32) -> f32 {
    let (finest, coarsest) = BITS_STEPS_PER_OCTAVE_EXPONENT;
    math::exp2(math::lerp(finest, coarsest, amount))
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Shaper {
    overdrive: Overdrive,
    overdrive_level: LevelMatch,
    amplifiers: [Amplifier; 2],
    fold: Fold,
    fold_level: LevelMatch,
    rate: RateReducer,
}

impl Shaper {
    pub(crate) fn clear(&mut self, shape: Shape) {
        match shape {
            Shape::Overdrive => self.overdrive.clear(),
            Shape::Fold => {
                self.amplifiers = [Amplifier::new(), Amplifier::new()];
                self.fold.clear();
            }
            Shape::Rate => self.rate.clear(),
            Shape::Bits => {}
        }
    }

    pub(crate) fn forget_level(&mut self, shape: Shape) {
        if let Some(level) = self.level(shape) {
            level.clear();
        }
    }

    pub(crate) fn forget_levels(&mut self) {
        self.overdrive_level.clear();
        self.fold_level.clear();
    }

    fn level(&mut self, shape: Shape) -> Option<&mut LevelMatch> {
        match shape {
            Shape::Overdrive => Some(&mut self.overdrive_level),
            Shape::Fold => Some(&mut self.fold_level),
            Shape::Rate | Shape::Bits => None,
        }
    }

    pub(crate) fn process(
        &mut self,
        shape: Shape,
        amounts: (f32, f32),
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let mut dry = [0.0; MAX_SUB_BLOCK];
        for (power, (l, r)) in dry.iter_mut().zip(left.iter().zip(right.iter())) {
            *power = l * l + r * r;
        }
        self.shape(shape, amounts, left, right);
        let mut level = self.level(shape);
        for ((l, r), power) in left.iter_mut().zip(right.iter_mut()).zip(dry) {
            let (matched_l, matched_r) = match &mut level {
                Some(level) => level.process(power, *l, *r),
                None => (*l, *r),
            };
            (*l, *r) = (math::flush(matched_l), math::flush(matched_r));
        }
    }

    pub(crate) fn shape(
        &mut self,
        shape: Shape,
        (start, end): (f32, f32),
        left: &mut [f32],
        right: &mut [f32],
    ) {
        match shape {
            Shape::Overdrive => {
                let gains = Gains::at(overdrive_drive(end));
                for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                    (*l, *r) = self.overdrive.process(*l, *r, gains);
                }
            }
            Shape::Fold => self.fold(start, end, left, right),
            Shape::Rate => self.rate.process(left, right, rate_of(end)),
            Shape::Bits => {
                let steps = steps_per_octave(end);
                for x in left.iter_mut().chain(right.iter_mut()) {
                    *x = fewer_bits(*x, steps);
                }
            }
        }
    }

    fn fold(&mut self, start: f32, end: f32, left: &mut [f32], right: &mut [f32]) {
        let [amp_l, amp_r] = &mut self.amplifiers;
        amp_l.process(INPUT_LEVEL_AT_NOON, left);
        amp_r.process(INPUT_LEVEL_AT_NOON, right);
        let from = fold_parameter(start);
        let oversampled = math::from_usize(left.len().min(MAX_SUB_BLOCK) * RATIO);
        let step = (fold_parameter(end) - from) / oversampled;
        for (frame, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let parameter = from + step * math::from_usize(frame * RATIO);
            let (folded_l, folded_r) = self.fold.process(*l, *r, parameter, step);
            (*l, *r) = (-folded_l, -folded_r);
        }
    }
}
