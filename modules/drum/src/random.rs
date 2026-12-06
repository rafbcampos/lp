use lp_dsp::noise::Noise;

const MULTIPLIER: u32 = 1_664_525;
const INCREMENT: u32 = 1_013_904_223;
const WORDS: f32 = 4_294_967_296.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Random {
    state: u32,
}

impl Random {
    pub(crate) fn seeded(seed: u32) -> Self {
        Self { state: Noise::new(seed).bits() }
    }

    #[cfg(test)]
    pub(crate) fn state(self) -> u32 {
        self.state
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "the source turns its word into a float with the same rounding"
    )]
    pub(crate) fn float(&mut self) -> f32 {
        self.state = self.state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
        self.state as f32 / WORDS
    }
}
