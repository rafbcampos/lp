// Ported from Open303 by Robin Schmidt (MIT licence, see PROVENANCE.md and credit.toml),
// with the feedback shaper as in Daniel Oberhoff's fork.

use core::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

use crate::filters::OnePole;
use crate::wide;

const LOWEST_CUTOFF: f64 = 200.0;
const HIGHEST_CUTOFF: f64 = 20_000.0;
const FEEDBACK_HIGHPASS_HZ: f64 = 150.0;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Ladder {
    sample_rate: f64,
    cutoff: f64,
    resonance: f64,
    b0: f64,
    k: f64,
    g: f64,
    y1: f64,
    y2: f64,
    y3: f64,
    y4: f64,
    feedback_highpass: OnePole,
}

impl Ladder {
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            feedback_highpass: OnePole::highpass(FEEDBACK_HIGHPASS_HZ, sample_rate),
            ..Self::default()
        }
    }

    pub(crate) fn set_resonance(&mut self, percent: f64) {
        let raw = 0.01 * percent;
        let skewed = (1.0 - wide::exp(-3.0 * raw)) / (1.0 - wide::exp(-3.0));
        if skewed.to_bits() != self.resonance.to_bits() {
            self.resonance = skewed;
            self.calculate();
        }
    }

    pub(crate) fn set_cutoff(&mut self, hz: f64) {
        let hz = hz.clamp(LOWEST_CUTOFF, HIGHEST_CUTOFF);
        if hz.to_bits() != self.cutoff.to_bits() {
            self.cutoff = hz;
            self.calculate();
        }
    }

    fn calculate(&mut self) {
        let r = self.resonance;
        let fx = self.cutoff / self.sample_rate * FRAC_1_SQRT_2;
        self.b0 =
            (0.000_455_223_46 + 6.192_218_9 * fx) / (1.0 + 12.358_354 * fx + 4.415_634_5 * fx * fx);
        let k = fx
            * (fx
                * (fx * (fx * (fx * (fx + 7_198.699_7) - 5_837.791_7) - 476.473_08) + 614.956_11)
                + 213.871_26)
            + 16.998_792;
        let g = (k / 17.0 - 1.0) * r + 1.0;
        self.g = g * (1.0 + r);
        self.k = k * r;
    }

    pub(crate) fn process(&mut self, x: f64) -> f64 {
        let y0 = x - self.feedback_highpass.process(self.k * shape(self.y4));
        self.y1 += 2.0 * self.b0 * (y0 - self.y1 + self.y2);
        self.y2 += self.b0 * (self.y1 - 2.0 * self.y2 + self.y3);
        self.y3 += self.b0 * (self.y2 - 2.0 * self.y3 + self.y4);
        self.y4 += self.b0 * (self.y3 - 2.0 * self.y4);
        2.0 * self.g * self.y4
    }
}

fn shape(x: f64) -> f64 {
    let x = x.clamp(-SQRT_2, SQRT_2);
    x - x * x * x / 6.0
}
