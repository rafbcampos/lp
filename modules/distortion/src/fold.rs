// Ported from the wavefolder of Warps by Emilie Gillet, Copyright 2014, 2015 Emilie Gillet, MIT licence, with stmlib's Interpolate, Copyright 2012 Emilie Gillet, MIT licence; see PROVENANCE.md.

use crate::fold_table::BIPOLAR_FOLD;

pub(crate) const RATIO: usize = 6;
const TAPS: usize = 48;
const UP_HISTORY: usize = TAPS / RATIO;
#[expect(clippy::excessive_precision, reason = "the filter as upstream printed it")]
const HALF: [f32; TAPS / 2] = [
    4.357_278_576e-04,
    -2.297_029_461e-03,
    -4.703_810_602e-03,
    -8.774_604_727e-03,
    -1.433_899_145e-02,
    -2.112_793_398e-02,
    -2.853_108_802e-02,
    -3.552_868_193e-02,
    -4.069_862_931e-02,
    -4.228_981_313e-02,
    -3.836_519_645e-02,
    -2.700_780_696e-02,
    -6.569_014_106e-03,
    2.407_089_704e-02,
    6.526_452_513e-02,
    1.164_165_703e-01,
    1.758_932_961e-01,
    2.410_483_237e-01,
    3.083_744_498e-01,
    3.737_697_127e-01,
    4.328_923_682e-01,
    4.815_728_403e-01,
    5.162_355_916e-01,
    5.342_582_974e-01,
];
#[expect(clippy::excessive_precision, reason = "the filter as upstream printed it")]
const DOWN_HALF: [f32; TAPS / 2] = [
    7.262_130_960e-05,
    -3.828_382_434e-04,
    -7.839_684_337e-04,
    -1.462_434_121e-03,
    -2.389_831_909e-03,
    -3.521_322_331e-03,
    -4.755_181_337e-03,
    -5.921_446_989e-03,
    -6.783_104_885e-03,
    -7.048_302_188e-03,
    -6.394_199_409e-03,
    -4.501_301_159e-03,
    -1.094_835_684e-03,
    4.011_816_173e-03,
    1.087_742_085e-02,
    1.940_276_171e-02,
    2.931_554_935e-02,
    4.017_472_062e-02,
    5.139_574_163e-02,
    6.229_495_212e-02,
    7.214_872_804e-02,
    8.026_214_006e-02,
    8.603_926_526e-02,
    8.904_304_957e-02,
];
const TABLE_CENTRE: usize = 2048;
const TABLE_SCALE: f32 = 2048.0 / ((1.0 + 1.0 + 0.25) * 1.02);
const FOLD_ALGORITHM: f32 = 1.0 / 8.0;
const LEAST_FOLD: f32 = 0.02;

pub(crate) fn mirrored(half: &[f32; TAPS / 2], index: usize) -> f32 {
    let index = if index >= TAPS / 2 { TAPS - 1 - index } else { index };
    half.get(index).copied().unwrap_or(0.0)
}

pub(crate) fn skewed(parameter: f32) -> f32 {
    parameter * (1.0 + FOLD_ALGORITHM * (parameter - 1.0))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "stmlib's MAKE_INTEGRAL_FRACTIONAL: a cast to int32_t toward zero and back"
)]
fn integral_fractional(index: f32) -> (i32, f32) {
    let integral = index as i32;
    (integral, index - integral as f32)
}

pub(crate) fn interpolate(table: &[f32], centre: usize, index: f32) -> f32 {
    let (index_integral, index_fractional) = integral_fractional(index);
    let at = |offset: i32| {
        let place = i32::try_from(centre).unwrap_or(0).saturating_add(offset);
        let last = table.len().saturating_sub(1);
        table.get(usize::try_from(place).unwrap_or(0).min(last)).copied().unwrap_or(0.0)
    };
    let a = at(index_integral);
    let b = at(index_integral.saturating_add(1));
    a + (b - a) * index_fractional
}

pub(crate) fn xmod_fold(x_1: f32, x_2: f32, parameter: f32) -> f32 {
    let mut sum = 0.0;
    sum += x_1;
    sum += x_2;
    sum += x_1 * x_2 * 0.25;
    sum *= LEAST_FOLD + parameter;
    interpolate(&BIPOLAR_FOLD, TABLE_CENTRE, sum * TABLE_SCALE)
}

#[derive(Debug, Clone, Copy)]
struct Channel {
    up: [f32; UP_HISTORY],
    down: [f32; TAPS],
    newest: usize,
}

impl Default for Channel {
    fn default() -> Self {
        Self { up: [0.0; UP_HISTORY], down: [0.0; TAPS], newest: 0 }
    }
}

impl Channel {
    fn push_down(&mut self, x: f32) {
        self.newest = (self.newest + 1) % TAPS;
        if let Some(slot) = self.down.get_mut(self.newest) {
            *slot = x;
        }
    }

    fn decimate(&self) -> f32 {
        (0..TAPS)
            .map(|age| {
                let place = (self.newest + TAPS - age) % TAPS;
                self.down.get(place).copied().unwrap_or(0.0) * mirrored(&DOWN_HALF, age)
            })
            .sum()
    }

    fn process(&mut self, x: f32, parameter: f32, step: f32) -> f32 {
        self.up.copy_within(..UP_HISTORY - 1, 1);
        if let Some(head) = self.up.first_mut() {
            *head = x;
        }
        let mut out = 0.0;
        for phase in 0..RATIO {
            let up: f32 = self
                .up
                .iter()
                .enumerate()
                .map(|(age, x)| x * mirrored(&HALF, phase + RATIO * age))
                .sum();
            let place = parameter + step * lp_dsp::math::from_usize(phase);
            self.push_down(xmod_fold(up, 0.0, place) - xmod_fold(0.0, 0.0, place));
            if phase == 0 {
                out = self.decimate();
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Fold {
    left: Channel,
    right: Channel,
}

impl Fold {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn process(
        &mut self,
        left: f32,
        right: f32,
        parameter: f32,
        step: f32,
    ) -> (f32, f32) {
        (self.left.process(left, parameter, step), self.right.process(right, parameter, step))
    }
}
