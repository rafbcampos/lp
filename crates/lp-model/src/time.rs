use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const TICKS_PER_QUARTER: u32 = 960;
pub const TICKS_PER_WHOLE: u32 = 4 * TICKS_PER_QUARTER;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StepDiv {
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl StepDiv {
    #[must_use]
    pub fn ticks(self) -> u16 {
        match self {
            Self::Eighth => 480,
            Self::EighthTriplet => 320,
            Self::Sixteenth => 240,
            Self::SixteenthTriplet => 160,
            Self::ThirtySecond => 120,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Meter {
    pub numerator: u8,
    pub denominator: u8,
    pub grouping: Vec<u8>,
}

impl Meter {
    #[must_use]
    pub fn four_four() -> Self {
        Self { numerator: 4, denominator: 4, grouping: vec![1, 1, 1, 1] }
    }

    #[must_use]
    pub fn is_valid(&self) -> bool {
        (2..=15).contains(&self.numerator)
            && matches!(self.denominator, 4 | 8 | 16)
            && self.grouping.iter().all(|group| *group > 0)
            && self.grouping.iter().map(|group| u32::from(*group)).sum::<u32>()
                == u32::from(self.numerator)
    }

    #[must_use]
    pub fn bar_ticks(&self) -> u32 {
        u32::from(self.numerator) * self.beat_ticks()
    }

    #[must_use]
    pub fn beat_ticks(&self) -> u32 {
        TICKS_PER_WHOLE.checked_div(u32::from(self.denominator)).unwrap_or(0)
    }

    #[must_use]
    pub fn steps_per_bar(&self, step: StepDiv) -> Option<u32> {
        let bar = self.bar_ticks();
        let ticks = u32::from(step.ticks());
        (bar > 0 && bar.is_multiple_of(ticks)).then(|| bar / ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Swing {
    pub interval: StepDiv,
    pub delay_ticks: u16,
}

impl Swing {
    #[must_use]
    pub fn straight() -> Self {
        Self { interval: StepDiv::Sixteenth, delay_ticks: 0 }
    }

    #[must_use]
    pub fn max_delay(interval: StepDiv) -> u16 {
        interval.ticks() / 2
    }

    #[must_use]
    pub fn is_valid(self) -> bool {
        matches!(self.interval, StepDiv::Eighth | StepDiv::Sixteenth)
            && self.delay_ticks <= Self::max_delay(self.interval)
    }

    fn warping(self) -> lp_module::Swing {
        lp_module::Swing {
            interval: self.interval.ticks(),
            delay: self.delay_ticks.min(Self::max_delay(self.interval)),
        }
    }

    #[must_use]
    pub fn warp(self, tick: i64) -> i64 {
        self.warping().warp(tick)
    }

    #[must_use]
    pub fn unwarp(self, tick: i64) -> i64 {
        self.warping().unwarp(tick)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn step_lengths_divide_the_whole_note_as_named() {
        let per_whole = [
            (StepDiv::Eighth, 8),
            (StepDiv::EighthTriplet, 12),
            (StepDiv::Sixteenth, 16),
            (StepDiv::SixteenthTriplet, 24),
            (StepDiv::ThirtySecond, 32),
        ];
        for (step, count) in per_whole {
            assert_eq!(u32::from(step.ticks()) * count, TICKS_PER_WHOLE);
        }
    }

    #[test]
    fn bars_hold_the_right_number_of_steps() {
        let steps = |numerator, denominator, step| {
            Meter { numerator, denominator, grouping: vec![] }.steps_per_bar(step)
        };
        assert_eq!(steps(4, 4, StepDiv::Sixteenth), Some(16));
        assert_eq!(steps(4, 4, StepDiv::EighthTriplet), Some(12));
        assert_eq!(steps(7, 8, StepDiv::Sixteenth), Some(14));
        assert_eq!(steps(7, 8, StepDiv::EighthTriplet), None);
        assert_eq!(steps(3, 16, StepDiv::Eighth), None);
        assert_eq!(steps(4, 0, StepDiv::Eighth), None);
    }

    #[test]
    fn grouping_must_sum_to_the_numerator() {
        let valid = |numerator, denominator, grouping: &[u8]| {
            Meter { numerator, denominator, grouping: grouping.to_vec() }.is_valid()
        };
        assert!(valid(7, 8, &[2, 2, 3]));
        assert!(!valid(7, 8, &[2, 2, 2]));
        assert!(!valid(4, 4, &[4, 0]));
        assert!(!valid(4, 5, &[4]));
        assert!(!valid(1, 4, &[1]));
        assert!(!valid(16, 4, &[16]));
    }

    #[test]
    fn eighty_ticks_of_sixteenth_swing_is_a_triplet() {
        let swing = Swing { interval: StepDiv::Sixteenth, delay_ticks: 80 };
        assert_eq!([0, 240, 480, 720, 960].map(|t| swing.warp(t)), [0, 320, 480, 800, 960]);
        assert_eq!([0, 320, 480, 800].map(|t| swing.unwarp(t)), [0, 240, 480, 720]);
        assert_eq!([120, 360].map(|t| swing.warp(t)), [160, 400]);
    }

    #[test]
    fn a_delay_beyond_half_the_interval_is_invalid() {
        assert!(Swing { interval: StepDiv::Sixteenth, delay_ticks: 120 }.is_valid());
        assert!(!Swing { interval: StepDiv::Sixteenth, delay_ticks: 121 }.is_valid());
        assert!(Swing { interval: StepDiv::Eighth, delay_ticks: 240 }.is_valid());
        assert!(!Swing { interval: StepDiv::EighthTriplet, delay_ticks: 0 }.is_valid());
    }

    fn swings() -> impl Strategy<Value = Swing> {
        prop_oneof![
            (0_u16..=240).prop_map(|delay_ticks| Swing { interval: StepDiv::Eighth, delay_ticks }),
            (0_u16..=120)
                .prop_map(|delay_ticks| Swing { interval: StepDiv::Sixteenth, delay_ticks }),
        ]
    }

    fn extreme_ticks() -> impl Strategy<Value = i64> {
        prop_oneof![any::<i64>(), i64::MIN..i64::MIN + 2_000, i64::MAX - 2_000..=i64::MAX,]
    }

    proptest! {
        #[test]
        fn swing_never_reorders_time(swing in swings(), tick in -100_000_i64..100_000) {
            prop_assert!(swing.warp(tick) <= swing.warp(tick + 1));
            prop_assert!(swing.unwarp(tick) <= swing.unwarp(tick + 1));
        }

        #[test]
        fn every_tick_has_a_place_in_time(swing in swings(), tick in extreme_ticks()) {
            prop_assert!(swing.warp(tick) <= swing.warp(tick.saturating_add(1)));
            prop_assert!(swing.unwarp(tick) <= swing.unwarp(tick.saturating_add(1)));
        }

        #[test]
        fn unwarp_undoes_warp(swing in swings(), tick in -100_000_i64..100_000) {
            let sounded = swing.warp(tick);
            let back = swing.unwarp(sounded);
            prop_assert_eq!(swing.warp(back), sounded);
            prop_assert!((back - tick).abs() <= 1);
        }

        #[test]
        fn swing_keeps_the_ends_of_each_pair_in_place(
            swing in swings(),
            pair in -100_i64..100,
        ) {
            let span = 2 * i64::from(swing.interval.ticks());
            prop_assert_eq!(swing.warp(pair * span), pair * span);
        }
    }
}
