/// A warp of tick time that delays the middle of every pair of intervals and
/// stretches time linearly on either side.
///
/// Every `i64` is a valid position: results beyond its range saturate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Swing {
    /// Ticks of the swung division; 0 for no swing.
    pub interval: u16,
    /// Ticks the middle of each pair is delayed. More than half the interval
    /// counts as half of it.
    pub delay: u16,
}

impl Swing {
    fn pair(self) -> Option<(i64, i64)> {
        let delay = self.delay.min(self.interval / 2);
        (self.interval > 0).then(|| (i64::from(self.interval), i64::from(delay)))
    }

    /// When an event written at `tick` sounds.
    #[must_use]
    pub fn warp(self, tick: i64) -> i64 {
        let Some((interval, delay)) = self.pair() else { return tick };
        let phase = tick.rem_euclid(2 * interval);
        let late = if phase < interval {
            phase * delay / interval
        } else {
            let after_middle = phase - interval;
            interval + delay + after_middle * (interval - delay) / interval - phase
        };
        tick.saturating_add(late)
    }

    /// The earliest written tick that sounds at `tick` or later.
    #[must_use]
    pub fn unwarp(self, tick: i64) -> i64 {
        let Some((interval, delay)) = self.pair() else { return tick };
        let phase = tick.rem_euclid(2 * interval);
        let middle = interval + delay;
        let written = if phase < middle {
            rounded_up(phase * interval, middle)
        } else {
            interval + rounded_up((phase - middle) * interval, interval - delay)
        };
        tick.saturating_add(written - phase)
    }
}

fn rounded_up(amount: i64, divisor: i64) -> i64 {
    (amount + divisor - 1) / divisor
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn swing() -> impl Strategy<Value = Swing> {
        (1_u16..=960)
            .prop_flat_map(|interval| (Just(interval), 0..=interval / 2))
            .prop_map(|(interval, delay)| Swing { interval, delay })
    }

    fn any_swing() -> impl Strategy<Value = Swing> {
        (any::<u16>(), any::<u16>()).prop_map(|(interval, delay)| Swing { interval, delay })
    }

    fn any_tick() -> impl Strategy<Value = i64> {
        prop_oneof![
            any::<i64>(),
            i64::MIN..i64::MIN + 200_000,
            i64::MAX - 200_000..=i64::MAX,
            -200_000_i64..200_000,
        ]
    }

    proptest! {
        #[test]
        fn swing_never_reorders_time(swing in swing(), position in -100_000_i64..100_000) {
            prop_assert!(swing.warp(position) <= swing.warp(position + 1));
        }

        #[test]
        fn unwarp_is_the_first_position_that_sounds_by_then(
            swing in swing(), position in -100_000_i64..100_000,
        ) {
            let nominal = swing.unwarp(position);
            prop_assert!(swing.warp(nominal) >= position);
            prop_assert!(swing.warp(nominal - 1) < position);
        }

        #[test]
        fn pairs_keep_their_boundaries(swing in swing(), pair in -200_i64..200) {
            let boundary = pair * 2 * i64::from(swing.interval);
            prop_assert_eq!(swing.warp(boundary), boundary);
            let middle = boundary + i64::from(swing.interval);
            prop_assert_eq!(swing.warp(middle), middle + i64::from(swing.delay));
        }

        #[test]
        fn any_swing_keeps_any_time_in_order(swing in any_swing(), tick in any_tick()) {
            let next = tick.saturating_add(1);
            prop_assert!(swing.warp(tick) <= swing.warp(next));
            prop_assert!(swing.unwarp(tick) <= swing.unwarp(next));
            let furthest = u64::from(swing.interval);
            prop_assert!(swing.warp(tick).abs_diff(tick) <= furthest);
            prop_assert!(swing.unwarp(tick).abs_diff(tick) <= furthest);
        }
    }

    #[test]
    fn eighty_ticks_on_sixteenths_is_triplet_feel() {
        let swing = Swing { interval: 240, delay: 80 };
        assert_eq!([0, 240, 480, 720, 960].map(|t| swing.warp(t)), [0, 320, 480, 800, 960]);
        assert_eq!([0, 320, 480, 800].map(|t| swing.unwarp(t)), [0, 240, 480, 720]);
    }

    #[test]
    fn no_swing_leaves_time_alone() {
        for swing in [Swing::default(), Swing { interval: 240, delay: 0 }] {
            for position in [i64::MIN, -241, 0, 1, 239, 240, 241, 5_000, i64::MAX] {
                assert_eq!(swing.warp(position), position);
                assert_eq!(swing.unwarp(position), position);
            }
        }
    }

    #[test]
    fn the_ends_of_time_saturate() {
        let swing = Swing { interval: 480, delay: 240 };
        for tick in [i64::MIN, i64::MIN + 1, i64::MAX - 1, i64::MAX] {
            assert!(swing.warp(tick).abs_diff(tick) <= 240);
            assert!(swing.unwarp(tick).abs_diff(tick) <= 240);
        }
        assert!((0..960).any(|back| swing.warp(i64::MAX - back) == i64::MAX));
    }
}
