#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Phasor {
    phase: f32,
}

impl Phasor {
    #[must_use]
    pub fn increment(hz: f32, sample_rate: f32) -> f32 {
        hz / sample_rate
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    pub fn tick(&mut self, increment: f32) -> f32 {
        let phase = self.phase;
        let mut next = phase + increment;
        if next >= 1.0 {
            next -= 1.0;
        }
        self.phase = next;
        phase
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_zero_and_stays_inside_one_turn() {
        let mut phasor = Phasor::default();
        let increment = Phasor::increment(19_000.0, 48_000.0);
        assert!(phasor.tick(increment).abs() < f32::EPSILON);
        for _ in 0..10_000 {
            let phase = phasor.tick(increment);
            assert!((0.0..1.0).contains(&phase));
        }
    }

    #[test]
    fn completes_one_cycle_per_period() {
        let mut phasor = Phasor::default();
        let increment = Phasor::increment(480.0, 48_000.0);
        let mut wraps = 0;
        let mut previous = phasor.tick(increment);
        for _ in 0..48_000 {
            let phase = phasor.tick(increment);
            if phase < previous {
                wraps += 1;
            }
            previous = phase;
        }
        assert!((479..=481).contains(&wraps), "{wraps} cycles in one second at 480 Hz");
    }

    #[test]
    fn reset_returns_to_phase_zero() {
        let mut phasor = Phasor::default();
        phasor.tick(0.3);
        phasor.reset();
        assert!(phasor.tick(0.3).abs() < f32::EPSILON);
    }
}
