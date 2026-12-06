// Ported from Open303 by Robin Schmidt (MIT licence, see PROVENANCE.md and credit.toml).

use crate::wide::{self, PI, TINY};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct OnePole {
    b0: f64,
    b1: f64,
    a1: f64,
    x1: f64,
    y1: f64,
}

impl OnePole {
    pub(crate) fn highpass(cutoff: f64, sample_rate: f64) -> Self {
        let x = wide::exp(-2.0 * PI * cutoff / sample_rate);
        let b0 = f64::midpoint(1.0, x);
        Self { b0, b1: -b0, a1: x, ..Self::default() }
    }

    pub(crate) fn allpass(cutoff: f64, sample_rate: f64) -> Self {
        let t = wide::tan(PI * cutoff / sample_rate);
        let x = (t - 1.0) / (t + 1.0);
        Self { b0: x, b1: 1.0, a1: -x, ..Self::default() }
    }

    pub(crate) fn process(&mut self, x: f64) -> f64 {
        self.y1 = self.b0 * x + self.b1 * self.x1 + self.a1 * self.y1 + TINY;
        self.x1 = x;
        self.y1
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

struct Angle {
    sin: f64,
    cos: f64,
    one_minus_cos: f64,
    radians: f64,
}

impl Angle {
    fn of(frequency: f64, sample_rate: f64) -> Self {
        let radians = 2.0 * PI * frequency / sample_rate;
        let half_sin = wide::sin(0.5 * radians);
        let one_minus_cos = 2.0 * half_sin * half_sin;
        Self { sin: wide::sin(radians), cos: 1.0 - one_minus_cos, one_minus_cos, radians }
    }
}

impl Biquad {
    pub(crate) fn lowpass(frequency: f64, gain_db: f64, sample_rate: f64) -> Self {
        let w = Angle::of(frequency, sample_rate);
        let q = wide::db_to_gain(gain_db);
        let alpha = w.sin / (2.0 * q);
        let scale = 1.0 / (1.0 + alpha);
        let b1 = w.one_minus_cos * scale;
        Self {
            a1: 2.0 * w.cos * scale,
            a2: (alpha - 1.0) * scale,
            b0: 0.5 * b1,
            b1,
            b2: 0.5 * b1,
            ..Self::default()
        }
    }

    pub(crate) fn band_reject(frequency: f64, octaves: f64, sample_rate: f64) -> Self {
        let w = Angle::of(frequency, sample_rate);
        let alpha = w.sin * sinh(0.5 * core::f64::consts::LN_2 * octaves * w.radians / w.sin);
        let scale = 1.0 / (1.0 + alpha);
        Self {
            a1: 2.0 * w.cos * scale,
            a2: (alpha - 1.0) * scale,
            b0: scale,
            b1: -2.0 * w.cos * scale,
            b2: scale,
            ..Self::default()
        }
    }

    pub(crate) fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x
            + self.b1 * self.x1
            + self.b2 * self.x2
            + self.a1 * self.y1
            + self.a2 * self.y2
            + TINY;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

fn sinh(x: f64) -> f64 {
    0.5 * (wide::exp(x) - wide::exp(-x))
}

const ORDER: usize = 12;

const A: [f64; ORDER] = [
    -9.189_160_465_218_947,
    40.177_553_696_870_5,
    -110.116_366_617_711_78,
    210.185_066_120_781_95,
    -293.847_447_719_032_4,
    308.163_455_583_592_34,
    -244.067_867_803_842_43,
    144.818_779_113_927_38,
    -62.770_692_151_724_2,
    18.867_762_095_902_137,
    -3.532_709_423_055_184_8,
    0.311_831_892_752_031_5,
];

const B0: f64 = 0.000_136_717_320_999_456_28;

const B: [f64; ORDER] = [
    -0.000_555_385_012_656_063_8,
    0.001_368_188_763_629_638_7,
    -0.002_215_856_649_071_185_2,
    0.002_832_009_100_727_832_2,
    -0.002_977_693_315_109_041_3,
    0.003_028_362_824_351_499,
    -0.002_977_693_315_109_041_3,
    0.002_832_009_100_727_833,
    -0.002_215_856_649_071_186,
    0.001_368_188_763_629_639_3,
    -0.000_555_385_012_656_063_8,
    0.000_136_717_320_999_456_36,
];

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct QuarterBand {
    w: [f64; ORDER],
}

impl QuarterBand {
    pub(crate) fn push(&mut self, x: f64) {
        let state = self.state_for(x);
        self.shift_in(state);
    }

    pub(crate) fn push_and_read(&mut self, x: f64) -> f64 {
        let state = self.state_for(x);
        let feedforward: f64 = B.iter().zip(&self.w).map(|(b, w)| b * w).sum();
        self.shift_in(state);
        B0 * state + feedforward
    }

    fn state_for(&self, x: f64) -> f64 {
        let feedback: f64 = A.iter().zip(&self.w).map(|(a, w)| a * w).sum();
        x + TINY - feedback
    }

    fn shift_in(&mut self, state: f64) {
        self.w.copy_within(0..ORDER - 1, 1);
        if let Some(first) = self.w.first_mut() {
            *first = state;
        }
    }
}
