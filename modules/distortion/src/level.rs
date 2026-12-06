use lp_dsp::math;

use crate::SAMPLE_RATE;

const FOLLOW_SECONDS: f32 = 0.3;
const QUIETEST_POWER: f32 = 1.0e-12;
const GAIN_RANGE_DB: (f32, f32) = (-24.0, 12.0);

#[derive(Debug, Clone, Copy)]
pub(crate) struct LevelMatch {
    follow: f32,
    lowest: f32,
    highest: f32,
    dry: f32,
    wet: f32,
    gain: f32,
}

impl Default for LevelMatch {
    fn default() -> Self {
        Self {
            follow: 1.0 - math::exp(-1.0 / (FOLLOW_SECONDS * SAMPLE_RATE)),
            lowest: math::db_to_gain(GAIN_RANGE_DB.0),
            highest: math::db_to_gain(GAIN_RANGE_DB.1),
            dry: 0.0,
            wet: 0.0,
            gain: 1.0,
        }
    }
}

impl LevelMatch {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn process(&mut self, dry_power: f32, left: f32, right: f32) -> (f32, f32) {
        self.dry = math::flush(self.dry + self.follow * (dry_power - self.dry));
        self.wet = math::flush(self.wet + self.follow * (left * left + right * right - self.wet));
        if self.dry > QUIETEST_POWER && self.wet > QUIETEST_POWER {
            self.gain = math::sqrt(self.dry / self.wet).clamp(self.lowest, self.highest);
        }
        (left * self.gain, right * self.gain)
    }
}
