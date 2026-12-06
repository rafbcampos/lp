use lp_dsp::math;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Decay {
    level: f32,
}

impl Decay {
    pub(crate) fn restart(&mut self) {
        self.level = 1.0;
    }

    pub(crate) fn level(self) -> f32 {
        self.level
    }

    pub(crate) fn advance(&mut self, factor: f32) -> f32 {
        let level = self.level;
        self.level = math::flush(level * factor);
        level
    }
}

pub(crate) fn factor(time_constant_seconds: f32, sample_rate: f32) -> f32 {
    math::exp(-1.0 / (time_constant_seconds * sample_rate).max(1.0))
}
