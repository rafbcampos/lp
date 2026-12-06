use lp_model::PitchClass;

use super::harmony::{chord_term, note_term};
use super::technique::Technique;
use super::text::OfferText as O;
use super::{Draft, Idea, Written};
use crate::chord::{Chord, Member};
use crate::span::{self, ChordSpan};
use crate::suggest::{self, BassHit, BassNote, BassPattern, BassSound, BassTone, Range};
use crate::text::{Reason, Slot};

const FIT: i32 = 40;
const VELOCITY: u8 = 100;
const ACCENT: u8 = 112;
const SEEDS: [u32; 4] = [0, 1, 2, 3];

struct Grid {
    bar: u32,
    beat: u32,
    beats: u32,
    total: u32,
}

impl Grid {
    fn of(written: &Written) -> Option<Self> {
        let beat = written.meter.beat_ticks();
        let total = span::length(written.spans);
        (beat > 0 && total > 0).then(|| Self {
            bar: written.meter.bar_ticks(),
            beat,
            beats: u32::from(written.meter.numerator),
            total,
        })
    }

    fn half(&self) -> u32 {
        self.beat / 2
    }

    fn group_starts(&self, written: &Written) -> Vec<u32> {
        written
            .meter
            .grouping
            .iter()
            .scan(0, |at, group| {
                let start = *at;
                *at += u32::from(*group) * self.beat;
                Some(start)
            })
            .collect()
    }
}

fn hit(tick: u32, gate: u32, tone: BassTone) -> BassHit {
    BassHit { tick, gate, velocity: if tick == 0 { ACCENT } else { VELOCITY }, tone }
}

pub(super) fn applies(technique: Technique, written: &Written) -> bool {
    let changes = written.spans.len() >= 2;
    let any = !written.spans.is_empty();
    match technique {
        Technique::RootAndFifth | Technique::Octaves | Technique::OffBeatBass => any,
        Technique::WalkingBass | Technique::ApproachNotes => changes,
        Technique::KickLock => any && !written.onsets.is_empty(),
        _ => false,
    }
}

fn bar(grid: &Grid, hits: Vec<BassHit>) -> BassPattern {
    BassPattern { length_ticks: grid.bar, hits }
}

fn alternating(n: u32) -> BassTone {
    if n.is_multiple_of(2) { BassTone::Root } else { BassTone::Octave }
}

fn root_and_fifth(written: &Written, grid: &Grid) -> Vec<BassPattern> {
    let (beat, half) = (grid.beat, grid.half());
    let middle = grid.group_starts(written).get(1).copied().unwrap_or(grid.bar / 2);
    let late = grid.bar - beat;
    vec![
        bar(grid, vec![hit(0, middle - half, BassTone::Root), hit(middle, beat, BassTone::Fifth)]),
        bar(
            grid,
            vec![hit(0, late - half, BassTone::Root), hit(late, beat - half / 2, BassTone::Fifth)],
        ),
        bar(
            grid,
            vec![
                hit(0, beat, BassTone::Root),
                hit(beat + half, half, BassTone::Root),
                hit(middle, beat, BassTone::Fifth),
            ],
        ),
    ]
}

fn octaves(grid: &Grid) -> Vec<BassPattern> {
    let (beat, half) = (grid.beat, grid.half());
    vec![
        bar(
            grid,
            (0..grid.beats * 2).map(|n| hit(n * half, half - half / 4, alternating(n))).collect(),
        ),
        bar(
            grid,
            (0..grid.beats).map(|n| hit(n * beat, beat - half / 2, alternating(n))).collect(),
        ),
    ]
}

fn walking(grid: &Grid) -> Vec<BassPattern> {
    let orders: [[BassTone; 3]; 3] = [
        [BassTone::Third, BassTone::Fifth, BassTone::Octave],
        [BassTone::Fifth, BassTone::Third, BassTone::Fifth],
        [BassTone::Octave, BassTone::Fifth, BassTone::Third],
    ];
    let tone = |order: &[BassTone; 3], n: u32| match n {
        0 => BassTone::Root,
        n if n + 1 == grid.beats => BassTone::Approach,
        n => order
            .iter()
            .cycle()
            .nth(usize::try_from(n - 1).unwrap_or(0))
            .copied()
            .unwrap_or(BassTone::Fifth),
    };
    orders
        .iter()
        .map(|order| {
            let hits = (0..grid.beats)
                .map(|n| hit(n * grid.beat, grid.beat - grid.half() / 4, tone(order, n)));
            bar(grid, hits.collect())
        })
        .collect()
}

fn off_beats(grid: &Grid) -> Vec<BassPattern> {
    let (beat, half) = (grid.beat, grid.half());
    let lifted = |n: u32| if n + 1 == grid.beats { BassTone::Octave } else { BassTone::Root };
    vec![
        bar(grid, (0..grid.beats).map(|n| hit(n * beat + half, half, BassTone::Root)).collect()),
        bar(
            grid,
            (0..grid.beats).map(|n| hit(n * beat + half, half - half / 4, lifted(n))).collect(),
        ),
    ]
}

fn locked(written: &Written, grid: &Grid) -> Vec<BassPattern> {
    let mut onsets: Vec<u32> =
        written.onsets.iter().copied().filter(|tick| *tick < grid.total).collect();
    onsets.sort_unstable();
    onsets.dedup();
    let ends = onsets.iter().skip(1).copied().chain([grid.total]);
    let gates: Vec<u32> =
        onsets.iter().zip(ends).map(|(tick, next)| (next - tick).min(grid.beat)).collect();
    [false, true]
        .into_iter()
        .map(|lifts| {
            let tone = |n: usize| {
                if lifts { alternating(u32::try_from(n).unwrap_or(0)) } else { BassTone::Root }
            };
            let hits = onsets
                .iter()
                .zip(&gates)
                .enumerate()
                .map(|(n, (tick, gate))| hit(*tick, *gate, tone(n)));
            BassPattern { length_ticks: grid.total, hits: hits.collect() }
        })
        .collect()
}

fn approaches(written: &Written, grid: &Grid) -> Vec<BassPattern> {
    let half = grid.half();
    let middle = grid.group_starts(written).get(1).copied().unwrap_or(grid.bar / 2);
    let lead = hit(grid.bar - half, half, BassTone::Approach);
    vec![
        bar(grid, vec![hit(0, grid.bar - grid.beat, BassTone::Root), lead]),
        bar(
            grid,
            vec![
                hit(0, middle - half, BassTone::Root),
                hit(middle, grid.beat, BassTone::Fifth),
                lead,
            ],
        ),
    ]
}

fn patterns(technique: Technique, written: &Written, grid: &Grid) -> Vec<BassPattern> {
    match technique {
        Technique::RootAndFifth => root_and_fifth(written, grid),
        Technique::Octaves => octaves(grid),
        Technique::WalkingBass => walking(grid),
        Technique::OffBeatBass => off_beats(grid),
        Technique::KickLock => locked(written, grid),
        Technique::ApproachNotes => approaches(written, grid),
        _ => Vec::new(),
    }
}

fn approach_into(notes: &[BassNote], spans: &[ChordSpan]) -> Option<(PitchClass, Chord)> {
    notes.iter().zip(notes.iter().skip(1)).find_map(|(note, following)| {
        let moves_on = span::at(spans, note.tick).map(|(i, _)| i)
            != span::at(spans, following.tick).map(|(i, _)| i);
        let approaches = matches!(note.sound, BassSound::Approach(_));
        let (_, target) = span::at(spans, following.tick)?;
        (approaches && moves_on).then_some((PitchClass::of(note.pitch), target.chord))
    })
}

fn reason(
    technique: Technique,
    first: Chord,
    notes: &[BassNote],
    spans: &[ChordSpan],
) -> Option<Reason<O>> {
    let named = (Slot::First, chord_term(first));
    let root = (Slot::Note, note_term(first.lowest(), first));
    let reason = match technique {
        Technique::RootAndFifth => {
            let fifth = first.tone(Member::Fifth).unwrap_or(first.root);
            Reason::new(O::BassRootFifth, [named, (Slot::Note, note_term(fifth, first))])
        }
        Technique::Octaves => Reason::new(O::BassOctaves, [named, root]),
        Technique::OffBeatBass => Reason::new(O::BassOffBeat, [named, root]),
        Technique::KickLock => Reason::new(O::BassKickLock, [named, root]),
        Technique::WalkingBass | Technique::ApproachNotes => {
            let (note, target) = approach_into(notes, spans)?;
            let text =
                if technique == Technique::WalkingBass { O::BassWalking } else { O::BassApproach };
            Reason::new(
                text,
                [named, (Slot::Note, note_term(note, target)), (Slot::Chord, chord_term(target))],
            )
        }
        _ => return None,
    };
    Some(reason)
}

pub(super) fn generate(technique: Technique, written: &Written, range: Range) -> Vec<(Draft, i32)> {
    let (Some(grid), Some(first)) = (Grid::of(written), written.spans.first()) else {
        return Vec::new();
    };
    patterns(technique, written, &grid)
        .iter()
        .flat_map(|pattern| SEEDS.map(|seed| (pattern, seed)))
        .filter_map(|(pattern, seed)| {
            let line = suggest::bassline(written.key, written.spans, pattern, range, seed)?;
            let reason = reason(technique, first.chord, &line.value, written.spans)?;
            Some((Draft::new(Idea::Bass(line.value), reason), FIT))
        })
        .collect()
}
