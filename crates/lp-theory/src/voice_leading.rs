use lp_model::PitchClass;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerfectInterval {
    Fifth,
    Octave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parallel {
    pub lower: usize,
    pub upper: usize,
    pub interval: PerfectInterval,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub parallels: Vec<Parallel>,
    pub common_tones: usize,
    pub motion: u32,
    pub out_of_range: Vec<usize>,
}

fn perfect(lower: u8, upper: u8) -> Option<PerfectInterval> {
    match (upper.abs_diff(lower) % 12, upper == lower) {
        (7, _) => Some(PerfectInterval::Fifth),
        (0, false) => Some(PerfectInterval::Octave),
        _ => None,
    }
}

fn parallels(from: &[u8], to: &[u8]) -> Vec<Parallel> {
    let moves: Vec<(u8, u8)> = from.iter().copied().zip(to.iter().copied()).collect();
    let mut found = Vec::new();
    for (lower, (low_from, low_to)) in moves.iter().enumerate() {
        for (upper, (high_from, high_to)) in moves.iter().enumerate().skip(lower + 1) {
            let same_direction = low_from != low_to
                && high_from != high_to
                && (low_from < low_to) == (high_from < high_to);
            let interval = perfect(*low_from, *high_from);
            if same_direction && interval == perfect(*low_to, *high_to) {
                found.extend(interval.map(|interval| Parallel { lower, upper, interval }));
            }
        }
    }
    found
}

#[must_use]
pub fn motion(from: &[u8], to: &[u8]) -> u32 {
    if from.len() == to.len() {
        return from.iter().zip(to).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
    }
    let (fewer, more) = if from.len() < to.len() { (from, to) } else { (to, from) };
    more.iter()
        .filter_map(|pitch| fewer.iter().map(|other| u32::from(pitch.abs_diff(*other))).min())
        .sum()
}

#[must_use]
pub fn check(from: &[u8], to: &[u8], low: u8, high: u8) -> Report {
    Report {
        parallels: parallels(from, to),
        common_tones: common_tones(from, to),
        motion: motion(from, to),
        out_of_range: to
            .iter()
            .enumerate()
            .filter(|(_, pitch)| !(low..=high).contains(pitch))
            .map(|(voice, _)| voice)
            .collect(),
    }
}

#[must_use]
pub fn common_tones(from: &[u8], to: &[u8]) -> usize {
    from.iter().filter(|pitch| to.contains(pitch)).count()
}

#[must_use]
pub fn shared_classes(from: &[PitchClass], to: &[PitchClass]) -> Vec<PitchClass> {
    from.iter().copied().filter(|class| to.contains(class)).collect()
}
