// Ported from Open303 by Robin Schmidt (MIT licence, see PROVENANCE.md and credit.toml).

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use crate::wide::{self, PI};

pub(crate) const TABLE_LENGTH: usize = 2048;
pub(crate) const TABLES: usize = 12;
const GUARDED_LENGTH: usize = TABLE_LENGTH + 4;
const RISING: usize = TABLE_LENGTH / 2;
const SQUARE_DRIVE_DB: f64 = 36.9;
const SQUARE_OFFSET: f64 = 4.37;
const SQUARE_SHIFT: usize = TABLE_LENGTH / 2;

type Table = [f32; GUARDED_LENGTH];

pub(crate) struct WaveTable {
    tables: Box<[Table]>,
}

impl WaveTable {
    pub(crate) fn saw() -> Self {
        Self::band_limited(&saw_prototype())
    }

    pub(crate) fn square() -> Self {
        let drive = wide::db_to_gain(SQUARE_DRIVE_DB);
        let shaped: Vec<f64> =
            saw_prototype().iter().map(|x| -wide::tanh(drive * x + SQUARE_OFFSET)).collect();
        let mut shifted = vec![0.0; TABLE_LENGTH];
        for (index, x) in shaped.iter().enumerate() {
            if let Some(place) = shifted.get_mut((index + SQUARE_SHIFT) % TABLE_LENGTH) {
                *place = *x;
            }
        }
        Self::band_limited(&shifted)
    }

    fn band_limited(prototype: &[f64]) -> Self {
        let mut tables = vec![[0.0; GUARDED_LENGTH]; TABLES].into_boxed_slice();
        if let Some(first) = tables.first_mut() {
            fill(first, prototype);
        }
        let mut re: Vec<f64> = prototype.to_vec();
        let mut im = vec![0.0; TABLE_LENGTH];
        fft(&mut re, &mut im, false);
        for (index, table) in tables.iter_mut().enumerate().skip(1) {
            let harmonics = (TABLE_LENGTH / 2) >> index;
            let mut band_re = vec![0.0; TABLE_LENGTH];
            let mut band_im = vec![0.0; TABLE_LENGTH];
            for harmonic in 1..harmonics {
                for bin in [harmonic, TABLE_LENGTH - harmonic] {
                    if let (Some(r), Some(i), Some(to_r), Some(to_i)) =
                        (re.get(bin), im.get(bin), band_re.get_mut(bin), band_im.get_mut(bin))
                    {
                        *to_r = *r;
                        *to_i = *i;
                    }
                }
            }
            fft(&mut band_re, &mut band_im, true);
            let scaled: Vec<f64> = band_re.iter().map(|x| x / count(TABLE_LENGTH)).collect();
            fill(table, &scaled);
        }
        Self { tables }
    }

    pub(crate) fn value(&self, table: usize, whole: usize, fraction: f64) -> f64 {
        let Some(table) = self.tables.get(table.min(TABLES - 1)) else { return 0.0 };
        let here = table.get(whole).copied().unwrap_or(0.0);
        let next = table.get(whole + 1).copied().unwrap_or(0.0);
        (1.0 - fraction) * f64::from(here) + fraction * f64::from(next)
    }
}

fn fill(table: &mut Table, signal: &[f64]) {
    for (place, x) in table.iter_mut().zip(signal.iter().cycle()) {
        *place = wide::narrow(*x);
    }
}

fn count(length: usize) -> f64 {
    f64::from(u32::try_from(length).unwrap_or(u32::MAX))
}

fn saw_prototype() -> Vec<f64> {
    let rise = 1.0 / count(RISING - 1);
    let fall = 1.0 / count(TABLE_LENGTH - RISING);
    (0..TABLE_LENGTH)
        .map(|n| if n < RISING { rise * count(n) } else { -1.0 + fall * count(n - RISING) })
        .collect()
}

fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let length = re.len().min(im.len());
    let mut j = 0;
    for i in 1..length {
        let mut bit = length >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut size = 2;
    while size <= length {
        let half = size / 2;
        for k in 0..half {
            let angle = sign * 2.0 * PI * count(k) / count(size);
            let (w_re, w_im) = (wide::cos(angle), wide::sin(angle));
            for start in (0..length).step_by(size) {
                let (a, b) = (start + k, start + k + half);
                let (Some(&b_re), Some(&b_im)) = (re.get(b), im.get(b)) else { continue };
                let (Some(&a_re), Some(&a_im)) = (re.get(a), im.get(a)) else { continue };
                let t_re = w_re * b_re - w_im * b_im;
                let t_im = w_re * b_im + w_im * b_re;
                if let (Some(x), Some(y)) = (re.get_mut(b), im.get_mut(b)) {
                    *x = a_re - t_re;
                    *y = a_im - t_im;
                }
                if let (Some(x), Some(y)) = (re.get_mut(a), im.get_mut(a)) {
                    *x = a_re + t_re;
                    *y = a_im + t_im;
                }
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn harmonic_amplitude(table: &WaveTable, index: usize, harmonic: usize) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for n in 0..TABLE_LENGTH {
            let angle = 2.0 * PI * count(harmonic * n) / count(TABLE_LENGTH);
            let x = table.value(index, n, 0.0);
            re += x * wide::cos(angle % (2.0 * PI));
            im += x * wide::sin(angle % (2.0 * PI));
        }
        2.0 * f64::from(lp_dsp::math::sqrt(wide::narrow(re * re + im * im))) / count(TABLE_LENGTH)
    }

    #[test]
    fn each_table_keeps_the_harmonics_below_its_band_and_drops_the_rest() {
        let saw = WaveTable::saw();
        for index in 1..TABLES - 2 {
            let top = (TABLE_LENGTH / 2) >> index;
            let kept = harmonic_amplitude(&saw, index, top - 1);
            let dropped = harmonic_amplitude(&saw, index, top);
            let expected =
                2.0 / (count(TABLE_LENGTH) * wide::sin(PI * count(top - 1) / count(TABLE_LENGTH)));
            assert!((kept - expected).abs() < 0.02 * expected, "table {index}: {kept}");
            assert!(dropped < 1.0e-5, "table {index} keeps harmonic {top}: {dropped}");
        }
    }

    #[test]
    fn the_saw_rises_through_the_cycle_and_the_square_sits_on_two_levels() {
        let saw = WaveTable::saw();
        assert!(saw.value(0, 10, 0.0) < saw.value(0, 1000, 0.0));
        let square = WaveTable::square();
        let level = |n| square.value(1, n, 0.0);
        assert!((level(512) - level(400)).abs() < 0.05);
        assert!((level(1536) - level(1700)).abs() < 0.05);
        assert!((level(512) - level(1536)).abs() > 1.5);
    }
}
