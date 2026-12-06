use lp_dsp::math;

use crate::units::power;

const UPSTREAM_SAMPLE_RATE: f32 = 32_000.0;
const UPSTREAM_BLOCK: f32 = 32.0;
const OUR_SAMPLE_RATE: f32 = 48_000.0;
const OUR_FRAMES_PER_SECOND: usize = 48_000;
const OUR_BUFFER_SECONDS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rate {
    pub(crate) sample_rate: f32,
    pub(crate) buffer_frames: usize,
}

impl Rate {
    pub(crate) const OURS: Self = Self {
        sample_rate: OUR_SAMPLE_RATE,
        buffer_frames: OUR_BUFFER_SECONDS * OUR_FRAMES_PER_SECOND,
    };

    pub(crate) fn ratio(self) -> f32 {
        self.sample_rate / UPSTREAM_SAMPLE_RATE
    }

    pub(crate) fn frames(self, upstream_frames: f32) -> f32 {
        upstream_frames * self.ratio()
    }

    pub(crate) fn length(self, upstream_frames: usize) -> usize {
        math::to_usize(math::from_usize(upstream_frames) * self.ratio() + 0.5)
    }

    pub(crate) fn per_sample(self, upstream_coefficient: f32) -> f32 {
        1.0 - power(1.0 - upstream_coefficient, 1.0 / self.ratio())
    }

    pub(crate) fn per_block(self, upstream_coefficient: f32, frames: usize) -> f32 {
        let blocks = math::from_usize(frames) / (UPSTREAM_BLOCK * self.ratio());
        1.0 - power(1.0 - upstream_coefficient, blocks)
    }
}
