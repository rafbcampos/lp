use crate::math;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ramp {
    value: f32,
    step: f32,
}

impl Ramp {
    #[must_use]
    pub fn new(start: f32, end: f32, frames: usize) -> Self {
        Self { value: start, step: (end - start) / math::from_usize(frames.max(1)) }
    }

    #[must_use]
    pub fn steady(&self) -> Option<f32> {
        (self.step == 0.0).then_some(self.value + self.step)
    }

    pub fn advance(&mut self) -> f32 {
        self.value += self.step;
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_evenly_and_lands_on_the_end() {
        let mut ramp = Ramp::new(1.0, 3.0, 4);
        assert_eq!(
            [1.5, 2.0, 2.5, 3.0].map(|x: f32| x.to_bits()),
            [(); 4].map(|()| ramp.advance().to_bits())
        );
    }

    #[test]
    fn a_steady_ramp_names_the_value_every_step_would_give() {
        for (start, end) in [(0.3, 0.3), (-0.0, -0.0), (0.0, -0.0), (-0.0, 0.0), (-2.5, -2.5)] {
            let ramp = Ramp::new(start, end, 16);
            let steady = ramp.steady().map(f32::to_bits);
            let mut stepping = ramp;
            assert!((0..16).all(|_| Some(stepping.advance().to_bits()) == steady), "{start}");
        }
        assert_eq!(Ramp::new(0.3, 0.4, 16).steady(), None);
    }

    #[test]
    fn an_unchanged_value_stays_exactly_as_it_is() {
        let mut ramp = Ramp::new(0.3, 0.3, 16);
        assert!((0..16).all(|_| ramp.advance().to_bits() == 0.3_f32.to_bits()));
    }
}
