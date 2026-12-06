// Ported from Mackity by Chris Johnson, Copyright (c) 2016 airwindows, MIT licence; see PROVENANCE.md.

use lp_dsp::math::wide;

const IIR_A: f64 = 0.001_860_867;
const IIR_B: f64 = 0.000_287_496;
const CORNER_HZ: f64 = 19_160.0;
const REZ_BEFORE: f64 = 0.431_684_981_684_982;
const REZ_AFTER: f64 = 1.158_229_8;
const FIFTH: f64 = 0.1768;
const TINY: f64 = 1.18e-37;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) in_trim: f64,
    pub(crate) out_pad: f64,
}

pub(crate) fn small_signal_gain(controls: &Controls) -> f64 {
    let trim = controls.in_trim * 10.0;
    trim * trim * controls.out_pad
}

#[derive(Debug, Clone, Copy, Default)]
struct LowPass {
    a0: f64,
    a1: f64,
    a2: f64,
    b1: f64,
    b2: f64,
}

impl LowPass {
    fn new(frequency: f64, reso: f64) -> Self {
        let k = wide::tan(core::f64::consts::PI * frequency);
        let norm = 1.0 / (1.0 + k / reso + k * k);
        let a0 = k * k * norm;
        Self {
            a0,
            a1: 2.0 * a0,
            a2: a0,
            b1: 2.0 * (k * k - 1.0) * norm,
            b2: (1.0 - k / reso + k * k) * norm,
        }
    }

    fn process(&self, state: &mut [f64; 4], x: f64) -> f64 {
        let y = self.a0 * x + self.a1 * state[0] + self.a2 * state[1]
            - self.b1 * state[2]
            - self.b2 * state[3];
        state[1] = state[0];
        state[0] = x;
        state[3] = state[2];
        state[2] = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Coefficients {
    in_trim: f64,
    out_pad: f64,
    iir_amount_a: f64,
    iir_amount_b: f64,
    before: LowPass,
    after: LowPass,
}

impl Coefficients {
    pub(crate) fn new(controls: &Controls, sample_rate: f64) -> Self {
        let overallscale = sample_rate / 44_100.0;
        let trim = controls.in_trim * 10.0;
        Self {
            in_trim: trim * trim,
            out_pad: controls.out_pad,
            iir_amount_a: IIR_A / overallscale,
            iir_amount_b: IIR_B / overallscale,
            before: LowPass::new(CORNER_HZ / sample_rate, REZ_BEFORE),
            after: LowPass::new(CORNER_HZ / sample_rate, REZ_AFTER),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Channel {
    iir_a: f64,
    iir_b: f64,
    before: [f64; 4],
    after: [f64; 4],
}

impl Channel {
    fn process(&mut self, k: &Coefficients, mut x: f64) -> f64 {
        if self.iir_a.abs() < TINY {
            self.iir_a = 0.0;
        }
        self.iir_a = (self.iir_a * (1.0 - k.iir_amount_a)) + (x * k.iir_amount_a);
        x -= self.iir_a;
        x *= k.in_trim;
        x = k.before.process(&mut self.before, x);
        x = x.clamp(-1.0, 1.0);
        x -= wide::pow(x, 5.0) * FIFTH;
        x = k.after.process(&mut self.after, x);
        if self.iir_b.abs() < TINY {
            self.iir_b = 0.0;
        }
        self.iir_b = (self.iir_b * (1.0 - k.iir_amount_b)) + (x * k.iir_amount_b);
        x -= self.iir_b;
        x *= k.out_pad;
        x
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Console {
    left: Channel,
    right: Channel,
}

impl Console {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn frame(&mut self, k: &Coefficients, left: f64, right: f64) -> (f64, f64) {
        (self.left.process(k, left), self.right.process(k, right))
    }
}
