use lp_dsp::math;
use mi_plaits_dsp::drums::analog_bass_drum::AnalogBassDrum;

use crate::voice::Hit;

pub(crate) const BASE_HZ: f32 = 50.0;
pub(crate) const LEVEL: f32 = 1.52;
const SHORTEST_DECAY: f32 = 0.25;
const LONGEST_DECAY: f32 = 0.78;
const ATTACK_FM_SHARE_OF_SNAP: f32 = 4.0;
const DRIVE_SHARE_OF_SNAP: f32 = 2.0;
const DRIVE_FADES_BY_F0: f32 = 16.0;
const SELF_FM_ADDED_BY_GRIT: f32 = 3.0;

#[derive(Debug, Clone, Default)]
pub(crate) struct AnalogKick {
    body: AnalogBassDrum,
}

impl AnalogKick {
    pub(crate) fn started(sample_rate: f32) -> Self {
        let mut kick = Self::default();
        kick.body.init(sample_rate);
        kick
    }

    pub(crate) fn render(&mut self, hit: &Hit, f0: f32, out: &mut [f32]) {
        let settings = hit.settings;
        let harmonics = settings.snap;
        self.body.render(
            false,
            hit.begins,
            hit.accent,
            f0,
            settings.tone,
            math::lerp(SHORTEST_DECAY, LONGEST_DECAY, settings.decay),
            (harmonics * ATTACK_FM_SHARE_OF_SNAP).min(1.0),
            (harmonics * ATTACK_FM_SHARE_OF_SNAP - 1.0).clamp(0.0, 1.0)
                + settings.grit * SELF_FM_ADDED_BY_GRIT,
            out,
        );
    }
}

pub(crate) fn own_drive(snap: f32, f0: f32) -> f32 {
    (snap * DRIVE_SHARE_OF_SNAP - 1.0).max(0.0) * (1.0 - DRIVE_FADES_BY_F0 * f0).max(0.0)
}
