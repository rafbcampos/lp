use lp_model::{ChordQuality, Key, PitchClass, ScaleId};
use serde::{Deserialize, Serialize};

use crate::chord::{self, Chord};
use crate::span::{self, ChordSpan};
use crate::text::{Reason, Slot, Term, TextKey};
use crate::{key, scale};

const PHRASE: usize = 4;
const PHRASE_BARS: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CadenceKind {
    Authentic,
    Half,
    Plagal,
    Deceptive,
    Modal,
}

impl CadenceKind {
    #[must_use]
    pub fn text(self) -> TextKey {
        match self {
            Self::Authentic => TextKey::CadenceAuthentic,
            Self::Half => TextKey::CadenceHalf,
            Self::Plagal => TextKey::CadencePlagal,
            Self::Deceptive => TextKey::CadenceDeceptive,
            Self::Modal => TextKey::CadenceModal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cadence {
    pub kind: CadenceKind,
    pub start: usize,
    pub arrival: usize,
    pub wraps: bool,
    from: Chord,
    to: Chord,
}

impl Cadence {
    #[must_use]
    pub fn reason(&self) -> Reason {
        Reason::new(
            self.kind.text(),
            [(Slot::From, Term::Chord(self.from)), (Slot::Chord, Term::Chord(self.to))],
        )
    }
}

fn step(key: Key, class: PitchClass) -> u8 {
    class.above(key.tonic)
}

fn rooted(chord: Chord) -> bool {
    chord.lowest() == chord.root
}

pub(crate) fn is_dominant(key: Key, chord: Chord) -> bool {
    step(key, chord.root) == 7
        && (chord.quality == ChordQuality::Major || chord::is_dominant(chord.quality))
}

pub(crate) fn is_tonic(key: Key, chord: Chord) -> bool {
    step(key, chord.root) == 0
        && !chord::is_dominant(chord.quality)
        && !chord::is_diminished(chord.quality)
        && (chord::is_minor(chord.quality) || chord::has_major_third(chord.quality))
}

fn prepares_dominant(key: Key, chord: Chord) -> bool {
    matches!(step(key, chord.root), 1 | 2 | 5 | 8)
}

pub(crate) fn is_leading_chord(key: Key, chord: Chord) -> bool {
    step(key, chord.root) == 11 && chord::is_diminished(chord.quality)
}

#[must_use]
pub fn between(key: Key, from: Chord, to: Chord) -> Option<CadenceKind> {
    if !rooted(from) || !rooted(to) {
        return None;
    }
    let (left, reached) = (step(key, from.root), step(key, to.root));
    let major = chord::has_major_third(from.quality);
    let home = is_tonic(key, to);
    let minor_home = home && chord::is_minor(to.quality);
    let to_phrygian_home = minor_home && scale::harmony(key.scale) == ScaleId::Phrygian;
    match (left, reached) {
        (7, 0) if home && is_dominant(key, from) => Some(CadenceKind::Authentic),
        (11, 0) if home && is_leading_chord(key, from) => Some(CadenceKind::Authentic),
        (7, 8) if is_dominant(key, from) && chord::has_major_third(to.quality) => {
            Some(CadenceKind::Deceptive)
        }
        (7, 9) if is_dominant(key, from) && chord::is_minor(to.quality) && !key::is_minor(key) => {
            Some(CadenceKind::Deceptive)
        }
        (5, 0) if home && (major || chord::is_minor(from.quality)) && from.contains(key.tonic) => {
            Some(CadenceKind::Plagal)
        }
        (10, 0) if home && major => Some(CadenceKind::Modal),
        (7, 0) if minor_home && chord::is_minor(from.quality) => Some(CadenceKind::Modal),
        (1, 0) if to_phrygian_home && major => Some(CadenceKind::Modal),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Stay {
    chord: Chord,
    first: usize,
    last: usize,
}

fn stays(chords: &[Chord]) -> Vec<Stay> {
    let mut stays: Vec<Stay> = Vec::new();
    for (index, chord) in chords.iter().enumerate() {
        match stays.last_mut() {
            Some(stay) if stay.chord.root == chord.root && stay.chord.bass == chord.bass => {
                stay.last = index;
                stay.chord = *chord;
            }
            _ => stays.push(Stay { chord: *chord, first: index, last: index }),
        }
    }
    stays
}

#[must_use]
pub fn detect(key: Key, chords: &[Chord]) -> Vec<Cadence> {
    let length = chords.len();
    let phrased = length >= 2 * PHRASE && length.is_multiple_of(PHRASE);
    let ends: Vec<bool> = (1..=length).map(|n| phrased && n.is_multiple_of(PHRASE)).collect();
    find(key, chords, &ends)
}

#[must_use]
pub fn detect_in_bars(key: Key, spans: &[ChordSpan], bar_ticks: u32) -> Vec<Cadence> {
    let phrase = bar_ticks.saturating_mul(PHRASE_BARS);
    let phrased = phrase > 0 && span::length(spans) >= phrase.saturating_mul(2);
    let chords: Vec<Chord> = spans.iter().map(|span| span.chord).collect();
    let ends: Vec<bool> =
        spans.iter().map(|span| phrased && span.end_tick.is_multiple_of(phrase)).collect();
    find(key, &chords, &ends)
}

fn find(key: Key, chords: &[Chord], phrase_ends: &[bool]) -> Vec<Cadence> {
    let stays = stays(chords);
    let length = chords.len();
    let ends_phrase = |index: usize| phrase_ends.get(index).copied().unwrap_or(false);
    let distinct = stays.iter().filter(|stay| {
        stays.iter().position(|other| other.chord.root == stay.chord.root)
            == stays.iter().position(|other| other.first == stay.first)
    });
    let has_phrases = distinct.count() >= 3;
    let mut found = Vec::new();
    for (index, stay) in stays.iter().enumerate() {
        let next = stays.get(index + 1).map(|next| (next, false));
        let wrapped = stays.first().map(|first| (first, true));
        let Some((next, wraps)) = next.or(wrapped) else { continue };
        if next.chord.root == stay.chord.root {
            continue;
        }
        let before = index.checked_sub(1).and_then(|i| stays.get(i));
        let half = Cadence {
            kind: CadenceKind::Half,
            start: before.map_or(stay.first, |b| b.last),
            arrival: stay.last,
            wraps: false,
            from: before.map_or(stay.chord, |b| b.chord),
            to: stay.chord,
        };
        let pauses = !wraps && ends_phrase(stay.last) && before.is_some();
        if pauses && is_dominant(key, stay.chord) {
            found.push(half);
            continue;
        }
        match between(key, stay.chord, next.chord) {
            Some(kind) => {
                let closes =
                    wraps || next.last + 1 == length || (next.first..=next.last).any(ends_phrase);
                let prepared = before.is_some_and(|b| prepares_dominant(key, b.chord))
                    && (is_dominant(key, stay.chord) || is_leading_chord(key, stay.chord));
                if closes || prepared {
                    let gesture = before.filter(|b| {
                        kind == CadenceKind::Modal
                            && step(key, stay.chord.root) == 10
                            && step(key, b.chord.root) == 8
                    });
                    found.push(Cadence {
                        kind,
                        start: gesture.map_or(stay.last, |b| b.last),
                        arrival: next.first,
                        wraps,
                        from: stay.chord,
                        to: next.chord,
                    });
                }
            }
            None if wraps && has_phrases && is_dominant(key, stay.chord) => found.push(half),
            None => {}
        }
    }
    found
}
