use lp_model::limits;

const PAUSE_MS: f64 = 2_000.0;
const COUNTED_GAPS: usize = 8;
const LARGEST_DRIFT: f64 = 0.35;
const CBPM_MS: f64 = 6_000_000.0;

#[derive(Debug, Default)]
pub(crate) struct Taps {
    times_ms: Vec<f64>,
}

impl Taps {
    pub(crate) fn tap(&mut self, at_ms: f64) -> Option<u32> {
        if !self.continues(at_ms) {
            self.times_ms.clear();
        }
        self.times_ms.push(at_ms);
        let surplus = self.times_ms.len().saturating_sub(COUNTED_GAPS + 1);
        self.times_ms.drain(..surplus);
        self.average_gap_ms().map(tempo_cbpm)
    }

    pub(crate) fn running(&self) -> bool {
        self.times_ms.len() > 2
    }

    fn continues(&self, at_ms: f64) -> bool {
        let Some(last) = self.times_ms.last() else { return true };
        let gap = at_ms - last;
        let steady = self
            .average_gap_ms()
            .is_none_or(|average| (gap - average).abs() <= average * LARGEST_DRIFT);
        gap > 0.0 && gap <= PAUSE_MS && steady
    }

    fn average_gap_ms(&self) -> Option<f64> {
        let (first, last) = (self.times_ms.first()?, self.times_ms.last()?);
        let gaps = u32::try_from(self.times_ms.len() - 1).ok().filter(|gaps| *gaps > 0)?;
        Some((last - first) / f64::from(gaps))
    }
}

fn tempo_cbpm(gap_ms: f64) -> u32 {
    let closest = |cbpm: &u32| (CBPM_MS / f64::from(*cbpm) - gap_ms).abs();
    let (mut low, mut high) = (limits::TEMPO_MIN, limits::TEMPO_MAX);
    while high - low > 1 {
        let middle = low.midpoint(high);
        if CBPM_MS / f64::from(middle) > gap_ms {
            low = middle;
        } else {
            high = middle;
        }
    }
    if closest(&low) <= closest(&high) { low } else { high }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempo_after(times_ms: &[f64]) -> Option<u32> {
        let mut taps = Taps::default();
        times_ms.iter().fold(None, |_, at| taps.tap(*at))
    }

    #[test]
    fn steady_taps_give_their_tempo_from_the_second_tap() {
        assert_eq!(tempo_after(&[1_000.0]), None);
        assert_eq!(tempo_after(&[1_000.0, 1_500.0]), Some(12_000));
        assert_eq!(tempo_after(&[0.0, 500.0, 1_000.0, 1_500.0]), Some(12_000));
    }

    #[test]
    fn small_unevenness_is_averaged_away() {
        assert_eq!(tempo_after(&[0.0, 520.0, 1_000.0, 1_510.0, 2_000.0]), Some(12_000));
    }

    #[test]
    fn only_the_latest_gaps_count_so_a_drift_is_followed() {
        let mut times = vec![0.0];
        for _ in 0..8 {
            times.push(times[times.len() - 1] + 500.0);
        }
        for _ in 0..8 {
            times.push(times[times.len() - 1] + 400.0);
        }
        assert_eq!(tempo_after(&times), Some(15_000));
    }

    #[test]
    fn a_pause_or_a_far_off_tap_starts_again() {
        assert_eq!(tempo_after(&[0.0, 500.0, 5_000.0]), None);
        assert_eq!(tempo_after(&[0.0, 500.0, 5_000.0, 5_400.0]), Some(15_000));
        assert_eq!(tempo_after(&[0.0, 500.0, 1_000.0, 2_000.0]), None);
        assert_eq!(tempo_after(&[0.0, 500.0, 1_000.0, 2_000.0, 2_300.0]), Some(20_000));
        assert_eq!(tempo_after(&[1_000.0, 500.0]), None);
    }

    #[test]
    fn taps_beyond_the_tempo_limits_give_the_nearest_tempo() {
        assert_eq!(tempo_after(&[0.0, 1_900.0]), Some(limits::TEMPO_MIN));
        assert_eq!(tempo_after(&[0.0, 1.0]), Some(limits::TEMPO_MAX));
    }
}
