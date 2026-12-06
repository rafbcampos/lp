// Ported from Open303 by Robin Schmidt (MIT licence, see PROVENANCE.md and credit.toml).

use crate::tables::{TABLE_LENGTH, TABLES, WaveTable};
use crate::wide;

const LENGTH: f64 = 2_048.0;
const HIGHEST_HZ: f64 = 20_000.0;
const SQUARE_SCALE: f64 = 0.5;
const OCTAVES_BELOW_THE_TABLE: i32 = 2;

pub(crate) struct Waves {
    pub(crate) saw: WaveTable,
    pub(crate) square: WaveTable,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BlendOscillator {
    sample_rate: f64,
    frequency: f64,
    increment: f64,
    table: usize,
    phase: f64,
}

impl BlendOscillator {
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self { sample_rate, ..Self::default() }
    }

    pub(crate) fn set_frequency(&mut self, hz: f64) {
        if hz > 0.0 && hz < HIGHEST_HZ {
            self.frequency = hz;
        }
        self.increment = LENGTH * self.frequency / self.sample_rate;
        let table = (wide::binary_exponent(self.increment) + OCTAVES_BELOW_THE_TABLE)
            .clamp(0, i32::try_from(TABLES - 1).unwrap_or(0));
        self.table = usize::try_from(table).unwrap_or(0);
    }

    pub(crate) fn next(&mut self, waves: &Waves, blend: f64) -> f64 {
        let table = self.table;
        while self.phase >= LENGTH {
            self.phase -= LENGTH;
        }
        let (whole, fraction) = wide::whole_and_fraction(self.phase);
        let whole = whole.min(TABLE_LENGTH - 1);
        let saw = (1.0 - blend) * waves.saw.value(table, whole, fraction);
        let square = blend * waves.square.value(table, whole, fraction) * SQUARE_SCALE;
        self.phase += self.increment;
        saw + square
    }
}
