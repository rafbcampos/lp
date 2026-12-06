use crate::params::Transfer;

pub(crate) const MAKEUP_REFERENCE_DB: f32 = -10.0;
pub(crate) const MAKEUP_SHARE: f32 = 0.65;

impl Transfer {
    pub(crate) fn reduction_db(&self, level_db: f32) -> f32 {
        let over = level_db - self.threshold_db;
        let slope = 1.0 - 1.0 / self.ratio;
        let knee = self.knee_db;
        if 2.0 * over <= -knee {
            0.0
        } else if 2.0 * over >= knee {
            slope * over
        } else {
            let into = over + knee / 2.0;
            slope * into * into / (2.0 * knee)
        }
    }

    pub(crate) fn makeup_db(&self) -> f32 {
        self.reduction_db(MAKEUP_REFERENCE_DB) * MAKEUP_SHARE
    }
}
