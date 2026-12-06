use lp_model::{Key, PitchClass, TICKS_PER_QUARTER};

use super::harmony::{chord_term, note_term, notes_term};
use super::technique::Technique;
use super::text::OfferText as O;
use super::{Draft, Idea, Written};
use crate::chord::Chord;
use crate::melody::{self, LineNote};
use crate::rng::Rng;
use crate::span::{self, ChordSpan};
use crate::suggest::{self, MelodyNote, Motif, MotifHit, Range};
use crate::text::{Reason, Slot};
use crate::{diatonic, key};

const FIT: i32 = 40;
const VELOCITY: u8 = 92;
const ACCENT: u8 = 108;
const SEEDS: [u32; 6] = [0, 1, 2, 3, 4, 5];
const BELOW_CENTRE: i16 = 8;
const ABOVE_CENTRE: i16 = 6;
const WIDEST_MOVE: i16 = 7;

#[derive(Debug, Clone, Copy)]
struct Hit {
    tick: u32,
    gate: u32,
    strong: bool,
}

struct Grid {
    bar: u32,
    beat: u32,
    unit: u32,
    total: u32,
    strong: Vec<u32>,
}

impl Grid {
    fn of(written: &Written) -> Option<Self> {
        let beat = written.meter.beat_ticks();
        let total = span::length(written.spans);
        let bar = written.meter.bar_ticks();
        let strong: Vec<u32> = written
            .meter
            .grouping
            .iter()
            .scan(0, |at, group| {
                let start = *at;
                *at += u32::from(*group) * beat;
                Some(start)
            })
            .collect();
        (beat > 0 && bar > 0 && total >= bar).then(|| Self {
            bar,
            beat,
            unit: beat.min(TICKS_PER_QUARTER) / 2,
            total,
            strong,
        })
    }

    fn bars(&self) -> u32 {
        self.total / self.bar
    }

    fn rhythm(&self, seed: u32) -> Vec<Hit> {
        let mut rng = Rng::new(seed);
        let ticks: Vec<u32> = (0..self.bar / self.unit.max(1))
            .map(|slot| slot * self.unit)
            .filter(|tick| {
                let strong = self.strong.contains(tick);
                let on_beat = tick.is_multiple_of(self.beat);
                strong || (on_beat && rng.below(3) > 0) || rng.below(3) == 0
            })
            .collect();
        timed(&ticks, self.bar, self.beat, |tick| self.strong.contains(&tick))
    }

    fn echo(&self, onsets: &[u32]) -> Vec<Hit> {
        let mut ticks: Vec<u32> =
            onsets.iter().copied().filter(|tick| *tick < self.total).collect();
        ticks.sort_unstable();
        ticks.dedup();
        timed(&ticks, self.total, self.beat, |tick| self.strong.contains(&(tick % self.bar)))
    }
}

fn timed(ticks: &[u32], end: u32, longest: u32, strong: impl Fn(u32) -> bool) -> Vec<Hit> {
    ticks
        .iter()
        .zip(ticks.iter().skip(1).copied().chain([end]))
        .map(|(tick, next)| Hit {
            tick: *tick,
            gate: (next - tick).min(longest),
            strong: strong(*tick),
        })
        .collect()
}

struct Line<'a> {
    home: Key,
    spans: &'a [ChordSpan],
    range: Range,
}

impl Line<'_> {
    fn chord(&self, tick: u32) -> Option<Chord> {
        span::at(self.spans, tick).map(|(_, span)| span.chord)
    }

    fn window(&self) -> impl Iterator<Item = u8> {
        let centre = i16::midpoint(i16::from(self.range.low), i16::from(self.range.high));
        let low = u8::try_from(centre - BELOW_CENTRE).unwrap_or(self.range.low).max(self.range.low);
        let high =
            u8::try_from(centre + ABOVE_CENTRE).unwrap_or(self.range.high).min(self.range.high);
        crate::pitches_in(low, high)
    }

    fn centre(&self) -> i16 {
        i16::midpoint(i16::from(self.range.low), i16::from(self.range.high))
    }

    fn tone_near(&self, chord: Chord, around: i16) -> Option<u8> {
        self.window()
            .filter(|pitch| chord.contains(PitchClass::of(*pitch)))
            .min_by_key(|pitch| ((i16::from(*pitch) - around).abs(), *pitch))
    }

    fn scale_pitches(&self, chord: Chord) -> Vec<u8> {
        let scale = suggest::chord_scale(self.home, chord);
        self.window().filter(|pitch| scale.contains(&PitchClass::of(*pitch))).collect()
    }

    fn between(&self, chord: Chord, from: u8, to: u8) -> Option<u8> {
        let steps = |a: u8, b: u8| matches!(i16::from(a).abs_diff(i16::from(b)), 1 | 2);
        self.scale_pitches(chord).into_iter().find(|pitch| {
            steps(from, *pitch) && steps(*pitch, to) && (from < *pitch) == (*pitch < to)
        })
    }

    fn neighbour(&self, chord: Chord, of: u8, upper: bool) -> Option<u8> {
        let scale = self.scale_pitches(chord);
        let above = scale.iter().copied().filter(|pitch| *pitch > of).min();
        let below = scale.iter().copied().filter(|pitch| *pitch < of).max();
        let near = |pitch: &u8| matches!(i16::from(*pitch).abs_diff(i16::from(of)), 1 | 2);
        if upper {
            above.filter(near).or(below.filter(near))
        } else {
            below.filter(near).or(above.filter(near))
        }
    }

    fn strong_walk(&self, hits: &[Hit], rng: &mut Rng) -> Vec<Option<u8>> {
        let mut previous: Option<u8> = None;
        hits.iter()
            .map(|hit| {
                if !hit.strong {
                    return None;
                }
                let chord = self.chord(hit.tick)?;
                let drift = i16::try_from(rng.below(7)).unwrap_or(3) - 3;
                let around = previous.map_or(self.centre() + drift, |p| i16::from(p) + drift);
                let chosen = self.tone_near(chord, around);
                previous = chosen.or(previous);
                chosen
            })
            .collect()
    }

    fn fill(&self, hits: &[Hit], mut pitches: Vec<Option<u8>>, upper: bool) -> Vec<Option<u8>> {
        for index in 0..hits.len() {
            let Some(hit) = hits.get(index) else { continue };
            if hit.strong || pitches.get(index).copied().flatten().is_some() {
                continue;
            }
            let Some(chord) = self.chord(hit.tick) else { continue };
            let before = index.checked_sub(1).and_then(|i| pitches.get(i).copied().flatten());
            let after = hits
                .get(index + 1)
                .filter(|next| next.strong)
                .and_then(|_| pitches.get(index + 1).copied().flatten());
            let chosen = match (before, after) {
                (Some(from), Some(to)) if from == to => self.neighbour(chord, from, upper),
                (Some(from), Some(to)) => self.between(chord, from, to),
                _ => None,
            }
            .or_else(|| self.tone_near(chord, before.map_or(self.centre(), i16::from)));
            if let Some(slot) = pitches.get_mut(index) {
                *slot = chosen;
            }
        }
        pitches
    }

    fn notes(&self, hits: &[Hit], pitches: &[Option<u8>]) -> Option<Vec<MelodyNote>> {
        let placed: Vec<(Hit, u8)> = hits
            .iter()
            .copied()
            .zip(pitches.iter().copied())
            .map(|(h, p)| Some((h, p?)))
            .collect::<Option<_>>()?;
        let line: Vec<LineNote> = placed
            .iter()
            .map(|(hit, pitch)| LineNote { tick: hit.tick, pitch: *pitch, gate: hit.gate })
            .collect();
        let roles = melody::roles(self.home, &line, self.spans);
        placed
            .iter()
            .zip(roles)
            .map(|((hit, pitch), analysis)| {
                Some(MelodyNote {
                    tick: hit.tick,
                    gate: hit.gate,
                    velocity: if hit.strong { ACCENT } else { VELOCITY },
                    pitch: *pitch,
                    strong: hit.strong,
                    role: analysis?.role,
                })
            })
            .collect()
    }
}

fn laps(hits: &[Hit], grid: &Grid) -> Vec<Vec<Hit>> {
    (0..grid.bars())
        .map(|bar| hits.iter().map(|hit| Hit { tick: hit.tick + bar * grid.bar, ..*hit }).collect())
        .collect()
}

fn scale_position(home: Key, pitch: u8) -> Option<i16> {
    let scale = key::pitch_classes(key::harmony(home));
    let count = i16::try_from(scale.len()).ok()?;
    let class = PitchClass::of(pitch);
    let index = i16::try_from(scale.iter().position(|other| *other == class)?).ok()?;
    let tonic_pitch = i16::from(pitch) - i16::from(class.above(home.tonic));
    Some(tonic_pitch.div_euclid(12) * count + index)
}

fn from_position(home: Key, position: i16) -> Option<u8> {
    let scale = key::pitch_classes(key::harmony(home));
    let count = i16::try_from(scale.len()).ok()?;
    let class = *scale.get(usize::try_from(position.rem_euclid(count)).ok()?)?;
    let pitch = position.div_euclid(count) * 12
        + i16::from(home.tonic.semitones())
        + i16::from(class.above(home.tonic));
    u8::try_from(pitch).ok().filter(|pitch| *pitch <= lp_model::limits::MIDI_MAX)
}

fn scale_shift(home: Key, pitch: u8, steps: i16) -> Option<u8> {
    from_position(home, scale_position(home, pitch)? + steps)
}

pub(super) fn applies(technique: Technique, written: &Written) -> bool {
    let Some(grid) = Grid::of(written) else { return false };
    let several = grid.bars() >= 2;
    let all_diatonic = written.spans.iter().all(|span| diatonic::contains(written.key, span.chord));
    match technique {
        Technique::ChordToneLine | Technique::MotifRepeated | Technique::Arpeggio => true,
        Technique::MotifSequenced => several && all_diatonic,
        Technique::MotifAnswered => several,
        Technique::RhythmEcho => !written.onsets.is_empty(),
        _ => false,
    }
}

pub(super) fn generate(technique: Technique, written: &Written, range: Range) -> Vec<(Draft, i32)> {
    let Some(grid) = Grid::of(written) else { return Vec::new() };
    let line = Line { home: written.key, spans: written.spans, range };
    let Some(first) = written.spans.first().map(|span| span.chord) else { return Vec::new() };
    let ideas: Vec<(Vec<MelodyNote>, Reason<O>)> = match technique {
        Technique::ChordToneLine => {
            SEEDS.iter().filter_map(|seed| sketch(&line, &grid, *seed)).collect()
        }
        Technique::MotifRepeated => {
            SEEDS.iter().filter_map(|seed| repeated(&line, &grid, first, *seed)).collect()
        }
        Technique::MotifSequenced => {
            SEEDS.iter().filter_map(|seed| sequenced(&line, &grid, first, *seed)).collect()
        }
        Technique::MotifAnswered => {
            SEEDS.iter().filter_map(|seed| answered(&line, &grid, first, *seed)).collect()
        }
        Technique::Arpeggio => {
            [false, true].iter().filter_map(|turns| arpeggio(&line, &grid, first, *turns)).collect()
        }
        Technique::RhythmEcho => echo(&line, &grid, first, written.onsets).into_iter().collect(),
        _ => Vec::new(),
    };
    ideas
        .into_iter()
        .map(|(notes, reason)| (Draft::new(Idea::Melody(notes), reason), FIT))
        .collect()
}

fn sketch(line: &Line, grid: &Grid, seed: u32) -> Option<(Vec<MelodyNote>, Reason<O>)> {
    let hits = grid.rhythm(seed);
    let motif = Motif {
        length_ticks: grid.bar,
        hits: hits
            .iter()
            .map(|hit| MotifHit {
                tick: hit.tick,
                gate: hit.gate,
                velocity: if hit.strong { ACCENT } else { VELOCITY },
                strong: hit.strong,
            })
            .collect(),
    };
    let found = suggest::melody(line.home, line.spans, &motif, line.range, seed)?;
    let wanted = [Slot::First, Slot::Peak, Slot::Chord, Slot::Final, Slot::Last];
    let values = wanted.map(|slot| Some((slot, found.reason.value(slot)?.clone())));
    let values: Vec<(Slot, crate::text::Term)> = values.into_iter().collect::<Option<_>>()?;
    Some((found.value, Reason::new(O::ChordToneLine, values)))
}

fn figure(line: &Line, hits: &[Hit], seed: u32) -> Vec<Option<u8>> {
    let mut rng = Rng::new(seed);
    let strong = line.strong_walk(hits, &mut rng);
    line.fill(hits, strong, rng.below(2) == 0)
}

fn sequence(pitches: &[Option<u8>]) -> Vec<PitchClass> {
    let mut classes: Vec<PitchClass> =
        pitches.iter().flatten().map(|pitch| PitchClass::of(*pitch)).collect();
    classes.dedup();
    classes
}

fn repeated(
    line: &Line,
    grid: &Grid,
    first: Chord,
    seed: u32,
) -> Option<(Vec<MelodyNote>, Reason<O>)> {
    let bar = grid.rhythm(seed);
    let stated = figure(line, &bar, seed);
    let mut hits = Vec::new();
    let mut pitches: Vec<Option<u8>> = Vec::new();
    let mut opening: Option<Vec<Option<u8>>> = None;
    for lap in laps(&bar, grid) {
        let kept: Vec<Option<u8>> = lap
            .iter()
            .zip(&stated)
            .map(|(hit, pitch)| {
                let chord = line.chord(hit.tick)?;
                let pitch = (*pitch)?;
                if !hit.strong {
                    return None;
                }
                if chord.contains(PitchClass::of(pitch)) {
                    Some(pitch)
                } else {
                    line.tone_near(chord, i16::from(pitch))
                }
            })
            .collect();
        let filled = line.fill(&lap, kept, true);
        opening.get_or_insert_with(|| filled.clone());
        pitches.extend(filled);
        hits.extend(lap);
    }
    let notes = line.notes(&hits, &pitches)?;
    let said = sequence(&opening?);
    let values = [(Slot::First, chord_term(first)), (Slot::Line, notes_term(said, first))];
    Some((notes, Reason::new(O::MotifRepeated, values)))
}

fn sequenced(
    line: &Line,
    grid: &Grid,
    first: Chord,
    seed: u32,
) -> Option<(Vec<MelodyNote>, Reason<O>)> {
    let bar = grid.rhythm(seed);
    let stated = figure(line, &bar, seed);
    let tonal = key::harmony(line.home);
    let degree = |chord: Chord| diatonic::degree(tonal, chord.root).map(|d| i16::from(d.number()));
    let start = degree(first)?;
    let mut hits = Vec::new();
    let mut pitches: Vec<Option<u8>> = Vec::new();
    let mut second: Option<(Chord, u8)> = None;
    for (index, lap) in laps(&bar, grid).into_iter().enumerate() {
        let chord = line.chord(lap.first()?.tick)?;
        let steps = (degree(chord)? - start + 3).rem_euclid(7) - 3;
        let moved: Vec<u8> = stated
            .iter()
            .map(|pitch| scale_shift(line.home, (*pitch)?, steps))
            .collect::<Option<_>>()?;
        let lowest = moved.iter().min().copied()?;
        let highest = moved.iter().max().copied()?;
        let lift: i16 = if lowest < line.range.low {
            12
        } else if highest > line.range.high {
            -12
        } else {
            0
        };
        let moved: Vec<u8> = moved
            .iter()
            .map(|pitch| u8::try_from(i16::from(*pitch) + lift).ok())
            .collect::<Option<_>>()?;
        if index == 1 {
            second = Some((chord, *moved.first()?));
        }
        pitches.extend(moved.into_iter().map(Some));
        hits.extend(lap);
    }
    let notes = line.notes(&hits, &pitches)?;
    let (chord, opening) = second?;
    let values = [
        (Slot::First, chord_term(first)),
        (Slot::Chord, chord_term(chord)),
        (Slot::Note, note_term(PitchClass::of(opening), chord)),
    ];
    Some((notes, Reason::new(O::MotifSequenced, values)))
}

fn mirrored(home: Key, pitches: &[Option<u8>]) -> Option<Vec<u8>> {
    let origin = scale_position(home, (*pitches.first()?)?)?;
    pitches
        .iter()
        .map(|pitch| from_position(home, 2 * origin - scale_position(home, (*pitch)?)?))
        .collect()
}

fn answered(
    line: &Line,
    grid: &Grid,
    first: Chord,
    seed: u32,
) -> Option<(Vec<MelodyNote>, Reason<O>)> {
    let bar = grid.rhythm(seed);
    let stated = figure(line, &bar, seed);
    let mut call_turn = turn(&stated)?;
    let reply = mirrored(line.home, &stated)?;
    let mut hits = Vec::new();
    let mut pitches = Vec::new();
    let mut ending: Option<(u8, Chord)> = None;
    let laps = laps(&bar, grid);
    for (index, lap) in laps.iter().enumerate() {
        let answers = index % 2 == 1;
        let source: Vec<Option<u8>> =
            if answers { reply.iter().copied().map(Some).collect() } else { stated.clone() };
        let last_index = lap.len().saturating_sub(1);
        let mut kept: Vec<Option<u8>> = Vec::new();
        for (position, (hit, pitch)) in lap.iter().zip(&source).enumerate() {
            let chord = line.chord(hit.tick)?;
            let pitch = (*pitch)?;
            let closing = answers && position == last_index;
            let fixed = if closing || hit.strong {
                if chord.contains(PitchClass::of(pitch)) {
                    Some(pitch)
                } else {
                    line.tone_near(chord, i16::from(pitch))
                }
            } else {
                None
            };
            kept.push(fixed);
        }
        let filled = line.fill(lap, kept, true);
        if answers {
            if turn(&filled)? != -call_turn {
                return None;
            }
            if ending.is_none() {
                let closing = lap.last()?;
                ending = Some(((*filled.last()?)?, line.chord(closing.tick)?));
            }
        } else {
            call_turn = turn(&filled)?;
        }
        pitches.extend(filled);
        hits.extend(lap.iter().copied());
    }
    let notes = line.notes(&hits, &pitches)?;
    let (final_pitch, last) = ending?;
    let values = [
        (Slot::First, chord_term(first)),
        (Slot::Final, note_term(PitchClass::of(final_pitch), last)),
        (Slot::Last, chord_term(last)),
    ];
    Some((notes, Reason::new(O::MotifAnswered, values)))
}

fn turn(pitches: &[Option<u8>]) -> Option<i16> {
    let first = (*pitches.first()?)?;
    let moved = pitches
        .iter()
        .flatten()
        .map(|pitch| i16::from(*pitch) - i16::from(first))
        .find(|step| *step != 0)?;
    Some(moved.signum())
}

fn arpeggio(
    line: &Line,
    grid: &Grid,
    first: Chord,
    turns: bool,
) -> Option<(Vec<MelodyNote>, Reason<O>)> {
    let ticks: Vec<u32> = (0..grid.total / grid.unit.max(1)).map(|slot| slot * grid.unit).collect();
    let hits =
        timed(&ticks, grid.total, grid.unit, |tick| grid.strong.contains(&(tick % grid.bar)));
    let mut pitches: Vec<Option<u8>> = Vec::new();
    let mut opening: Vec<PitchClass> = Vec::new();
    for span in line.spans {
        let tones: Vec<u8> =
            line.window().filter(|pitch| span.chord.contains(PitchClass::of(*pitch))).collect();
        let lowest = line.tone_near(span.chord, line.centre() - BELOW_CENTRE / 2)?;
        let rising: Vec<u8> =
            tones.iter().copied().filter(|pitch| *pitch >= lowest).take(4).collect();
        let shape: Vec<u8> = if turns {
            rising
                .iter()
                .chain(rising.iter().rev().skip(1).take(rising.len().saturating_sub(2)))
                .copied()
                .collect()
        } else {
            rising.clone()
        };
        if opening.is_empty() {
            opening = rising.iter().map(|pitch| PitchClass::of(*pitch)).collect();
        }
        let inside = hits.iter().filter(|hit| span.contains(hit.tick)).count();
        pitches.extend(shape.iter().cycle().take(inside).map(|pitch| Some(*pitch)));
    }
    if pitches.len() != hits.len() || pitches.windows(2).any(|pair| matches!(pair, [Some(a), Some(b)] if i16::from(*a).abs_diff(i16::from(*b)) > WIDEST_MOVE.unsigned_abs() + 5)) {
        return None;
    }
    let notes = line.notes(&hits, &pitches)?;
    let values = [(Slot::First, chord_term(first)), (Slot::Line, notes_term(opening, first))];
    Some((notes, Reason::new(O::Arpeggio, values)))
}

fn echo(
    line: &Line,
    grid: &Grid,
    first: Chord,
    onsets: &[u32],
) -> Option<(Vec<MelodyNote>, Reason<O>)> {
    let hits = grid.echo(onsets);
    let mut hits_strong = hits.clone();
    if hits_strong.iter().all(|hit| !hit.strong)
        && let Some(opening) = hits_strong.first_mut()
    {
        opening.strong = true;
    }
    let pitches = figure(line, &hits_strong, 0);
    let notes = line.notes(&hits_strong, &pitches)?;
    let opening = notes.first()?;
    let chord = line.chord(opening.tick)?;
    let values = [
        (Slot::First, chord_term(first)),
        (Slot::Note, note_term(PitchClass::of(opening.pitch), chord)),
    ];
    Some((notes, Reason::new(O::RhythmEcho, values)))
}
