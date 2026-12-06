use crate::TICK_RATE_DIVISOR;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Clock {
    tick: u64,
    remainder: u64,
    tempo_cbpm: u32,
}

impl Clock {
    pub(crate) fn new(tempo_cbpm: u32) -> Self {
        Self { tick: 0, remainder: 0, tempo_cbpm }
    }

    pub(crate) fn tick(&self) -> u64 {
        self.tick
    }

    pub(crate) fn ticks_since(&self, origin: &Self) -> f64 {
        let whole = self.tick.abs_diff(origin.tick);
        let part = self.remainder.abs_diff(origin.remainder);
        let signed = |size: u64, negative: bool| {
            #[expect(clippy::cast_precision_loss, reason = "a song is far shorter than 2^52 ticks")]
            let size = size as f64;
            if negative { -size } else { size }
        };
        signed(whole, self.tick < origin.tick)
            + signed(part, self.remainder < origin.remainder) / f64::from(TICK_RATE_DIVISOR)
    }

    pub(crate) fn start_on_the_tick(&mut self) {
        self.remainder = 0;
    }

    pub(crate) fn ticks_to(&self, tick: u64) -> f64 {
        let at = Self { tick, remainder: 0, tempo_cbpm: self.tempo_cbpm };
        at.ticks_since(self)
    }

    pub(crate) fn tempo_cbpm(&self) -> u32 {
        self.tempo_cbpm
    }

    pub(crate) fn set_tempo(&mut self, tempo_cbpm: u32) {
        self.tempo_cbpm = tempo_cbpm;
    }

    pub(crate) fn advance(&mut self, frames: u32) {
        self.remainder += u64::from(frames) * u64::from(self.tempo_cbpm);
        self.tick += self.remainder / u64::from(TICK_RATE_DIVISOR);
        self.remainder %= u64::from(TICK_RATE_DIVISOR);
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn ticks_are_exact_however_frames_are_split(
            cbpm in 4_000_u32..=24_000,
            chunks in prop::collection::vec(1_u32..5_000, 1..60),
        ) {
            let mut clock = Clock::new(cbpm);
            let mut frames = 0_u64;
            for chunk in chunks {
                clock.advance(chunk);
                frames += u64::from(chunk);
            }
            prop_assert_eq!(clock.tick(), frames * u64::from(cbpm) / 300_000);
        }

        #[test]
        fn a_tempo_change_never_loses_or_repeats_time(
            first in 4_000_u32..=24_000, second in 4_000_u32..=24_000,
            a in 1_u32..100_000, b in 1_u32..100_000,
        ) {
            let mut clock = Clock::new(first);
            clock.advance(a);
            clock.set_tempo(second);
            clock.advance(b);
            let exact = u64::from(a) * u64::from(first) + u64::from(b) * u64::from(second);
            prop_assert_eq!(clock.tick(), exact / 300_000);
        }
    }

    #[test]
    fn one_second_at_120_bpm_is_1920_ticks() {
        let mut clock = Clock::new(12_000);
        clock.advance(48_000);
        assert_eq!(clock.tick(), 1_920);
    }
}
