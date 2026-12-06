use lp_dsp::ladder::OversampledLadder;
use lp_dsp::math;
use lp_dsp::ramp::Ramp;
use lp_dsp::shape::Saturator;
use lp_dsp::svf::{Svf, SvfOut};

use crate::params::{Settings, Weights};

const FLAT: f32 = 0.0;

#[derive(Debug, Default)]
pub(crate) struct Side {
    first: Svf,
    second: Svf,
    ladder: OversampledLadder,
    tuned: [f32; 4],
}

fn mixed(out: SvfOut, low: f32, high: f32, band: f32) -> f32 {
    low * out.low + high * out.high + band * out.band
}

impl Side {
    pub(crate) fn reset(&mut self) {
        self.first.reset();
        self.second.reset();
        self.ladder.reset();
    }

    pub(crate) fn tune(&mut self, settings: &Settings, sample_rate: f32) {
        let wanted = [settings.hz, settings.resonance, settings.ladder_resonance, settings.drive];
        if math::identical(&self.tuned, &wanted) {
            return;
        }
        self.tuned = wanted;
        self.first.set(settings.hz, settings.resonance, sample_rate);
        self.second.set(settings.hz, FLAT, sample_rate);
        self.ladder.set(settings.hz, settings.ladder_resonance, settings.drive, sample_rate);
    }

    pub(crate) fn tune_like(&mut self, other: &Self) {
        self.tuned = other.tuned;
        self.first.copy_coefficients(&other.first);
        self.second.copy_coefficients(&other.second);
        self.ladder.copy_coefficients(&other.ladder);
    }

    pub(crate) fn process(&mut self, (from, to): (Weights, Weights), drive: f32, io: &mut [f32]) {
        let frames = io.len();
        let state_variable = from.ladder < 1.0 || to.ladder < 1.0;
        let ladder = from.ladder > 0.0 || to.ladder > 0.0;
        let mut low = Ramp::new(from.low, to.low, frames);
        let mut high = Ramp::new(from.high, to.high, frames);
        let mut band = Ramp::new(from.band, to.band, frames);
        let mut steep = Ramp::new(from.steep, to.steep, frames);
        let mut blend = Ramp::new(from.ladder, to.ladder, frames);
        let saturator = Saturator::new(drive);
        for x in io {
            let (low, high, band) = (low.advance(), high.advance(), band.advance());
            let (steep, blend) = (steep.advance(), blend.advance());
            let clean = if state_variable {
                let once = mixed(self.first.process(saturator.process(*x)), low, high, band);
                let twice = mixed(self.second.process(once), low, high, band);
                math::lerp(once, twice, steep)
            } else {
                0.0
            };
            let warm = if ladder { self.ladder.process(*x) } else { 0.0 };
            *x = math::lerp(clean, warm, blend);
        }
    }
}
