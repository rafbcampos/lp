// Ported from Tube2 by Chris Johnson, Copyright (c) 2016 airwindows, MIT licence; see PROVENANCE.md.

use crate::numbers::{floor_index, unit};
use lp_dsp::math::wide;

const HIGH_RATE: f64 = 1.9;
const FUZZ_CEILING: f64 = 0.52;
const FUZZ_MAKEUP: f64 = 1.923_076_923_076_923;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) input: f64,
    pub(crate) tube: f64,
}

pub(crate) fn small_signal_gain(controls: &Controls) -> f64 {
    let powerfactor = floor_index((9.0 * (1.0 - controls.tube)) + 1.0);
    controls.input.min(1.0) * (1.0 + (1.0 / unit(powerfactor))) * FUZZ_MAKEUP
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Coefficients {
    high_rate: bool,
    input_pad: f64,
    powerfactor: usize,
    asym_pad: f64,
    gainscaling: f64,
    outputscaling: f64,
}

impl Coefficients {
    pub(crate) fn new(controls: &Controls, sample_rate: f64) -> Self {
        let iterations = 1.0 - controls.tube;
        let powerfactor = floor_index((9.0 * iterations) + 1.0);
        Self {
            high_rate: sample_rate / 44_100.0 > HIGH_RATE,
            input_pad: controls.input,
            powerfactor,
            asym_pad: unit(powerfactor),
            gainscaling: 1.0 / unit(powerfactor + 1),
            outputscaling: 1.0 + (1.0 / unit(powerfactor)),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Channel {
    before: f64,
    between: f64,
    after: f64,
}

impl Channel {
    fn average(previous: &mut f64, x: f64) -> f64 {
        let stored = x;
        let averaged = f64::midpoint(x, *previous);
        *previous = stored;
        averaged
    }

    fn process(&mut self, k: &Coefficients, mut x: f64) -> f64 {
        if k.input_pad < 1.0 {
            x *= k.input_pad;
        }
        if k.high_rate {
            x = Self::average(&mut self.before, x);
        }
        x = x.clamp(-1.0, 1.0);
        x /= k.asym_pad;
        let mut sharpen = -x;
        sharpen =
            if sharpen > 0.0 { 1.0 + wide::sqrt(sharpen) } else { 1.0 - wide::sqrt(-sharpen) };
        x -= x * x.abs() * sharpen * 0.25;
        x *= k.asym_pad;
        let mut factor = x;
        for _ in 0..k.powerfactor {
            factor *= x;
        }
        if k.powerfactor % 2 == 1 && x != 0.0 {
            factor = (factor / x) * x.abs();
        }
        factor *= k.gainscaling;
        x -= factor;
        x *= k.outputscaling;
        if k.high_rate {
            x = Self::average(&mut self.between, x);
        }
        let mut slew = self.after - x;
        if k.high_rate {
            x = Self::average(&mut self.after, x);
        } else {
            self.after = x;
        }
        slew = if slew > 0.0 {
            1.0 + (wide::sqrt(slew) * 0.5)
        } else {
            1.0 - (wide::sqrt(-slew) * 0.5)
        };
        x -= x * x.abs() * slew * k.gainscaling;
        x.clamp(-FUZZ_CEILING, FUZZ_CEILING) * FUZZ_MAKEUP
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Tube {
    left: Channel,
    right: Channel,
}

impl Tube {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn frame(&mut self, k: &Coefficients, left: f64, right: f64) -> (f64, f64) {
        (self.left.process(k, left), self.right.process(k, right))
    }
}
