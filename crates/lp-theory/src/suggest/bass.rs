use lp_model::{Key, PitchClass};
use serde::{Deserialize, Serialize};

use super::{Range, Suggestion, chord_scale, one_voice, safe_velocity, starts};
use crate::chord::{Chord, Member};
use crate::melody::interval;
use crate::rng::Rng;
use crate::span::{self, ChordSpan};
use crate::text::{Reason, Slot, Term, TextKey};
use crate::{key, raised};

const OCTAVE: i16 = 12;
const APPROACH_REACH: i16 = 2;
const LEAN: i16 = 7;
const MOVED_TONE: i32 = 8;
const MOVED_OPENING: i32 = 12;
const STRAIN: i32 = 10;
const TOO_FAR: i32 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BassTone {
    Root,
    Fifth,
    Octave,
    Third,
    Seventh,
    Approach,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BassPattern {
    pub length_ticks: u32,
    pub hits: Vec<BassHit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BassHit {
    pub tick: u32,
    pub gate: u32,
    pub velocity: u8,
    pub tone: BassTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApproachKind {
    Scale,
    Chromatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BassSound {
    Tone(BassTone),
    Approach(ApproachKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BassNote {
    pub tick: u32,
    pub gate: u32,
    pub velocity: u8,
    pub pitch: u8,
    pub sound: BassSound,
}

struct Place {
    tick: u32,
    gate: u32,
    velocity: u8,
    tone: BassTone,
    span: usize,
    chord: Chord,
    root: i16,
}

fn home_register(range: Range) -> i16 {
    i16::from(range.low) + (i16::from(range.high) - i16::from(range.low)) / 4
}

fn roots(spans: &[ChordSpan], range: Range) -> Vec<Option<i16>> {
    let home = home_register(range);
    let mut previous: Option<i16> = None;
    spans
        .iter()
        .map(|span| {
            let chosen = range.of_class(span.chord.lowest()).map(i16::from).min_by_key(|pitch| {
                let travel = previous.map_or(0, |p| (pitch - p).abs());
                2 * (pitch - home).abs() + travel
            });
            previous = chosen.or(previous);
            chosen
        })
        .collect()
}

fn sound_class(home: Key, chord: Chord, tone: BassTone) -> PitchClass {
    match tone {
        BassTone::Root | BassTone::Octave | BassTone::Approach => chord.lowest(),
        BassTone::Fifth => chord.tone(Member::Fifth).unwrap_or(chord.root),
        BassTone::Third => [Member::Third, Member::Second, Member::Fourth]
            .into_iter()
            .find_map(|member| chord.tone(member))
            .unwrap_or(chord.root),
        BassTone::Seventh => chord.tone(Member::Seventh).unwrap_or_else(|| {
            let minor = raised(chord.root, 10);
            let major = raised(chord.root, 11);
            let scale = key::harmony(home);
            if key::contains_class(scale, major) && !key::contains_class(scale, minor) {
                major
            } else {
                minor
            }
        }),
    }
}

fn pitch_near(range: Range, class: PitchClass, root: i16, octave: bool) -> Option<u8> {
    let steps = class.above(PitchClass::of(range.pitch(root)?));
    let above = root + if octave { 12 } else { i16::from(steps) };
    range.pitch(above).or_else(|| range.pitch(above - 12))
}

fn approach(
    home: Key,
    into: Chord,
    target: u8,
    before: Option<u8>,
    range: Range,
    rng: &mut Rng,
) -> Option<(u8, ApproachKind)> {
    let scale = chord_scale(home, into);
    let goal = i16::from(target);
    let from = before.map_or(goal, i16::from);
    let side = if from > goal { 1 } else { -1 };
    let kind = |pitch: u8| {
        if scale.contains(&PitchClass::of(pitch)) {
            ApproachKind::Scale
        } else {
            ApproachKind::Chromatic
        }
    };
    let options = |side: i16| -> Vec<(u8, ApproachKind)> {
        let within = |distance: i16| range.pitch(goal + side * distance);
        let near = within(1).map(|pitch| (pitch, kind(pitch)));
        let far = within(2)
            .map(|pitch| (pitch, kind(pitch)))
            .filter(|(_, kind)| *kind == ApproachKind::Scale);
        near.into_iter().chain(far).collect()
    };
    let mut choices = options(side);
    if choices.is_empty() {
        choices = options(-side);
    }
    let moving: Vec<_> =
        choices.iter().copied().filter(|(pitch, _)| Some(*pitch) != before).collect();
    let mut choices = if moving.is_empty() { choices } else { moving };
    let scale_steps: Vec<_> =
        choices.iter().copied().filter(|(_, kind)| *kind == ApproachKind::Scale).collect();
    if !scale_steps.is_empty() && rng.below(3) > 0 {
        choices = scale_steps;
    }
    rng.pick(&choices)
}

fn places(spans: &[ChordSpan], pattern: &BassPattern, range: Range) -> Vec<Place> {
    let total = span::length(spans);
    let roots = roots(spans, range);
    let placed = starts(&pattern.hits, |hit| hit.tick, pattern.length_ticks, total);
    let placed: Vec<_> = one_voice(placed).into_iter().filter(|(_, hit)| hit.gate > 0).collect();
    let next_start = placed.iter().skip(1).map(|(tick, _)| *tick).chain([total]);
    let mut opened = None;
    placed
        .iter()
        .zip(next_start)
        .filter_map(|((tick, hit), next)| {
            let (index, span) = span::at(spans, *tick)?;
            let root = (*roots.get(index)?)?;
            let opens = opened != Some(index);
            opened = Some(index);
            Some(Place {
                tick: *tick,
                gate: hit.gate.min(span.end_tick - tick).min(next - tick),
                velocity: safe_velocity(hit.velocity),
                tone: if opens { BassTone::Root } else { hit.tone },
                span: index,
                chord: span.chord,
                root,
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct Register {
    pitch: u8,
    cost: i32,
}

struct Station {
    index: usize,
    registers: Vec<Register>,
    leans: bool,
    limit: i16,
}

fn registers(range: Range, tone: BassTone, opens: bool, pitch: u8) -> Vec<Register> {
    let away = if opens && tone == BassTone::Root { MOVED_OPENING } else { MOVED_TONE };
    range
        .of_class(PitchClass::of(pitch))
        .map(|other| {
            let octaves = i32::from(interval(pitch, other).abs() / OCTAVE);
            Register { pitch: other, cost: octaves * away }
        })
        .collect()
}

fn stations(notes: &[Option<BassNote>], places: &[Place], range: Range) -> Vec<Station> {
    let mut opened = None;
    places
        .iter()
        .zip(notes)
        .enumerate()
        .filter(|(_, (place, _))| place.tone != BassTone::Approach)
        .filter_map(|(index, (place, note))| {
            let pitch = note.as_ref()?.pitch;
            let opens = opened != Some(place.span);
            opened = Some(place.span);
            let follower = places.get((index + 1) % places.len()).map(|next| next.tone);
            let approached = follower == Some(BassTone::Approach);
            Some(Station {
                index,
                registers: registers(range, place.tone, opens, pitch),
                leans: place.tone == BassTone::Seventh,
                limit: if approached { OCTAVE - APPROACH_REACH } else { OCTAVE },
            })
        })
        .collect()
}

fn jump_cost(from: &Station, a: Register, b: Register) -> i32 {
    let distance = interval(a.pitch, b.pitch).abs();
    i32::from(distance > from.limit) * TOO_FAR + i32::from(from.leans && distance > LEAN) * STRAIN
}

fn smoothest_registers(stations: &[Station], opening: Register) -> Option<(i32, Vec<u8>)> {
    let (first, rest) = stations.split_first()?;
    let mut paths = vec![(opening.cost, vec![opening])];
    let mut from = first;
    for station in rest {
        paths = station
            .registers
            .iter()
            .filter_map(|register| {
                paths
                    .iter()
                    .filter_map(|(cost, path)| {
                        let last = path.last()?;
                        Some((cost + register.cost + jump_cost(from, *last, *register), path))
                    })
                    .min_by_key(|(cost, _)| *cost)
                    .map(|(cost, path)| (cost, path.iter().copied().chain([*register]).collect()))
            })
            .collect();
        from = station;
    }
    paths
        .into_iter()
        .filter_map(|(cost, path)| {
            let seam = jump_cost(from, *path.last()?, opening);
            Some((cost + seam, path.iter().map(|register| register.pitch).collect()))
        })
        .min_by_key(|(cost, _)| *cost)
}

fn settle(notes: &mut [Option<BassNote>], places: &[Place], range: Range) {
    let stations = stations(notes, places, range);
    let Some(first) = stations.first() else { return };
    let path = first
        .registers
        .iter()
        .filter_map(|opening| smoothest_registers(&stations, *opening))
        .min_by_key(|(cost, _)| *cost)
        .map_or_default(|(_, path)| path);
    for (station, pitch) in stations.iter().zip(path) {
        if let Some(Some(note)) = notes.get_mut(station.index) {
            note.pitch = pitch;
        }
    }
}

#[must_use]
pub fn bassline(
    home: Key,
    spans: &[ChordSpan],
    pattern: &BassPattern,
    range: Range,
    seed: u32,
) -> Option<Suggestion<Vec<BassNote>>> {
    let mut rng = Rng::new(seed);
    let places = places(spans, pattern, range);
    let first_chord = places.first()?.chord;
    let mut notes: Vec<Option<BassNote>> = places
        .iter()
        .map(|place| {
            let class = sound_class(home, place.chord, place.tone);
            let octave = place.tone == BassTone::Octave;
            let pitch = pitch_near(range, class, place.root, octave)?;
            Some(BassNote {
                tick: place.tick,
                gate: place.gate,
                velocity: place.velocity,
                pitch,
                sound: BassSound::Tone(place.tone),
            })
        })
        .collect();
    settle(&mut notes, &places, range);
    let mut into = None;
    for (index, place) in places.iter().enumerate().rev() {
        if place.tone != BassTone::Approach {
            continue;
        }
        let following = (index + 1) % places.len();
        let next = notes.get(following).copied().flatten();
        let target = places.get(following).map(|place| place.chord);
        let before = index.checked_sub(1).and_then(|i| notes.get(i).copied().flatten());
        let found = next.zip(target).and_then(|(next, target)| {
            approach(home, target, next.pitch, before.map(|n| n.pitch), range, &mut rng)
                .map(|(pitch, kind)| (pitch, kind, target))
        });
        if let Some(note) = notes.get_mut(index) {
            *note = note.zip(found).map(|(note, (pitch, kind, target))| {
                let leads_on = places.get(following).is_some_and(|p| p.span != place.span);
                if leads_on {
                    into = Some((pitch, kind, target));
                }
                BassNote { pitch, sound: BassSound::Approach(kind), ..note }
            });
        }
    }
    let reason = match into {
        None => Reason::new(TextKey::BassRoots, [(Slot::Chord, Term::Chord(first_chord))]),
        Some((pitch, kind, target)) => Reason::new(
            match kind {
                ApproachKind::Scale => TextKey::BassApproachScale,
                ApproachKind::Chromatic => TextKey::BassApproachChromatic,
            },
            [
                (Slot::Note, Term::Note { class: PitchClass::of(pitch), over: Some(target) }),
                (Slot::Chord, Term::Chord(target)),
            ],
        ),
    };
    let value: Vec<BassNote> = notes.into_iter().flatten().collect();
    (!value.is_empty()).then_some(Suggestion { value, reason })
}
