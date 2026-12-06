// Ported from Open303 by Robin Schmidt (MIT licence, see PROVENANCE.md and credit.toml).

use crate::wide;

fn per_sample(time_ms: f64, sample_rate: f64) -> f64 {
    wide::exp(-1.0 / (0.001 * time_ms * sample_rate))
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct LeakyIntegrator {
    coefficient: f64,
    state: f64,
}

impl LeakyIntegrator {
    pub(crate) fn set_time_constant(&mut self, time_ms: f64, sample_rate: f64) {
        self.coefficient = if time_ms > 0.0 { per_sample(time_ms, sample_rate) } else { 0.0 };
    }

    pub(crate) fn set_state(&mut self, state: f64) {
        self.state = state;
    }

    pub(crate) fn process(&mut self, x: f64) -> f64 {
        self.state = x + self.coefficient * (self.state - x);
        self.state
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DecayEnvelope {
    coefficient: f64,
    start: f64,
    level: f64,
}

impl DecayEnvelope {
    pub(crate) fn set_time_constant(&mut self, time_ms: f64, sample_rate: f64) {
        if time_ms > 0.001 {
            self.coefficient = per_sample(time_ms, sample_rate);
            self.start = 1.0 / self.coefficient;
        }
    }

    pub(crate) fn trigger(&mut self) {
        self.level = self.start;
    }

    pub(crate) fn process(&mut self) -> f64 {
        self.level *= self.coefficient;
        self.level
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AnalogEnvelope {
    decay_ms: f64,
    sustain: f64,
    decay_coefficient: f64,
    release_coefficient: f64,
    increment_ms: f64,
    time_ms: f64,
    level: f64,
    held: bool,
}

impl AnalogEnvelope {
    pub(crate) fn new(decay_ms: f64, sustain: f64, sample_rate: f64) -> Self {
        Self {
            decay_ms,
            sustain,
            decay_coefficient: 1.0 - per_sample(decay_ms, sample_rate),
            increment_ms: 1_000.0 / sample_rate,
            ..Self::default()
        }
    }

    pub(crate) fn set_release(&mut self, release_ms: f64, sample_rate: f64) {
        self.release_coefficient = 1.0 - per_sample(release_ms, sample_rate);
    }

    pub(crate) fn note_on(&mut self) {
        self.time_ms = 0.0;
        self.held = true;
    }

    pub(crate) fn note_off(&mut self) {
        self.held = false;
        self.time_ms = self.decay_ms + self.increment_ms;
    }

    pub(crate) fn is_held(&self) -> bool {
        self.held
    }

    pub(crate) fn level(&self) -> f64 {
        self.level
    }

    pub(crate) fn process(&mut self) -> f64 {
        if self.time_ms <= 0.0 {
            self.level = 1.0;
            self.time_ms += self.increment_ms;
        } else if self.time_ms <= self.decay_ms {
            self.level += self.decay_coefficient * (self.sustain - self.level);
            self.time_ms += self.increment_ms;
        } else if self.held {
            self.level += self.decay_coefficient * (self.sustain - self.level);
        } else {
            self.level += self.release_coefficient * (0.0 - self.level);
            self.time_ms += self.increment_ms;
        }
        self.level
    }
}
