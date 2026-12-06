use lp_dsp::oversample::Oversample4;
use mi_plaits_dsp::utils::soft_clip;

pub(crate) const TRACK_TO_SOURCE_LEVEL: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Gains {
    pre: f32,
    post: f32,
}

impl Gains {
    pub(crate) fn at(drive: f32) -> Self {
        let drive_2 = drive * drive;
        let pre_gain_a = drive * 0.5;
        let pre_gain_b = drive_2 * drive_2 * drive * 24.0;
        let pre = pre_gain_a + (pre_gain_b - pre_gain_a) * drive_2;
        let drive_squashed = drive * (2.0 - drive);
        let post = 1.0 / soft_clip(0.33 + drive_squashed * (pre - 0.33));
        Self { pre, post }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Clipper {
    pre_gain: f32,
    post_gain: f32,
}

impl Clipper {
    pub(crate) fn process(&mut self, gains: Gains, x: f32) -> f32 {
        self.pre_gain += gains.pre - self.pre_gain;
        let pre = self.pre_gain * x;
        self.post_gain += gains.post - self.post_gain;
        soft_clip(pre) * self.post_gain
    }
}

#[derive(Debug, Clone, Default)]
struct Side {
    clipper: Clipper,
    rate: Oversample4,
}

impl Side {
    fn process(&mut self, x: f32, gains: Gains) -> f32 {
        let clipper = &mut self.clipper;
        self.rate.process(x * TRACK_TO_SOURCE_LEVEL, |x| clipper.process(gains, x))
            / TRACK_TO_SOURCE_LEVEL
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Overdrive {
    left: Side,
    right: Side,
}

impl Overdrive {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn process(&mut self, left: f32, right: f32, gains: Gains) -> (f32, f32) {
        (self.left.process(left, gains), self.right.process(right, gains))
    }
}
