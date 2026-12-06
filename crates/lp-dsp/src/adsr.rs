use crate::math;

const MINUS_80_DB: f32 = 1.0e-4;

const LN_OF_MINUS_80_DB: f32 = -9.210_34;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdsrRates {
    attack_step: f32,
    decay: f32,
    sustain: f32,
    release: f32,
}

impl AdsrRates {
    #[must_use]
    pub fn new(attack: f32, decay: f32, sustain: f32, release: f32, sample_rate: f32) -> Self {
        Self {
            attack_step: 1.0 / (attack * sample_rate).max(1.0),
            decay: fall(decay, sample_rate),
            sustain: sustain.clamp(0.0, 1.0),
            release: fall(release, sample_rate),
        }
    }
}

fn fall(seconds: f32, sample_rate: f32) -> f32 {
    math::exp(LN_OF_MINUS_80_DB / (seconds * sample_rate).max(1.0))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Release,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Adsr {
    stage: Stage,
    level: f32,
}

impl Adsr {
    pub fn gate_on(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn gate_off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    #[must_use]
    pub fn level(&self) -> f32 {
        self.level
    }

    pub fn next(&mut self, rates: &AdsrRates) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += rates.attack_step;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level = rates.sustain + (self.level - rates.sustain) * rates.decay;
                if rates.sustain < MINUS_80_DB {
                    self.stop_if_silent();
                }
            }
            Stage::Release => {
                self.level *= rates.release;
                self.stop_if_silent();
            }
        }
        self.level
    }

    fn stop_if_silent(&mut self) {
        if self.level < MINUS_80_DB {
            self.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn run(envelope: &mut Adsr, rates: &AdsrRates, frames: usize) -> f32 {
        for _ in 0..frames {
            envelope.next(rates);
        }
        envelope.level()
    }

    #[test]
    fn attack_is_linear_and_takes_its_time() {
        let rates = AdsrRates::new(0.01, 0.1, 0.5, 0.1, FS);
        let mut envelope = Adsr::default();
        envelope.gate_on();
        assert!((run(&mut envelope, &rates, 240) - 0.5).abs() < 0.01);
        assert!((run(&mut envelope, &rates, 240) - 1.0).abs() < 0.01);
    }

    #[test]
    fn decay_settles_on_the_sustain_and_stays_there() {
        let rates = AdsrRates::new(0.001, 0.05, 0.5, 0.1, FS);
        let mut envelope = Adsr::default();
        envelope.gate_on();
        assert!((run(&mut envelope, &rates, 2500) - 0.5).abs() < 0.001);
        assert!((run(&mut envelope, &rates, 480_000) - 0.5).abs() < 0.001);
        assert!(!envelope.is_idle());
    }

    #[test]
    fn release_reaches_exact_zero_in_its_time_and_goes_idle() {
        let rates = AdsrRates::new(0.001, 0.05, 1.0, 0.1, FS);
        let mut envelope = Adsr::default();
        envelope.gate_on();
        run(&mut envelope, &rates, 1000);
        envelope.gate_off();
        assert!(run(&mut envelope, &rates, 4600) > 0.0);
        assert!(!envelope.is_idle());
        assert_eq!(run(&mut envelope, &rates, 400).to_bits(), 0.0_f32.to_bits());
        assert!(envelope.is_idle());
    }

    #[test]
    fn retrigger_rises_from_the_current_level_without_a_jump() {
        let rates = AdsrRates::new(0.005, 0.1, 0.8, 0.3, FS);
        let mut envelope = Adsr::default();
        envelope.gate_on();
        run(&mut envelope, &rates, 5000);
        envelope.gate_off();
        let mut previous = run(&mut envelope, &rates, 1000);
        envelope.gate_on();
        for _ in 0..1000 {
            let level = envelope.next(&rates);
            assert!((level - previous).abs() <= 1.0 / 240.0 + 1.0e-5);
            previous = level;
        }
        assert!(previous > 0.8);
    }

    #[test]
    fn a_pluck_with_no_sustain_goes_idle_while_held() {
        let rates = AdsrRates::new(0.001, 0.05, 0.0, 0.1, FS);
        let mut envelope = Adsr::default();
        envelope.gate_on();
        assert_eq!(run(&mut envelope, &rates, 3000).to_bits(), 0.0_f32.to_bits());
        assert!(envelope.is_idle());
    }

    #[test]
    fn stays_silent_until_gated() {
        let rates = AdsrRates::new(0.0, 0.0, 0.5, 0.0, FS);
        let mut envelope = Adsr::default();
        assert!(envelope.is_idle());
        envelope.gate_off();
        assert_eq!(run(&mut envelope, &rates, 100).to_bits(), 0.0_f32.to_bits());
        envelope.gate_on();
        assert!((envelope.next(&rates) - 1.0).abs() < f32::EPSILON);
    }
}
