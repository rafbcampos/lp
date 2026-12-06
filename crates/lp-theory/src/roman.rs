use std::fmt;

use lp_model::{ChordQuality, Key, PitchClass, ScaleId};
use serde::{Deserialize, Serialize};

use crate::chord::{self, Chord, Depth, Member};
use crate::diatonic::{self, Degree};
use crate::spelling::{degree_letter, write_accidental};
use crate::{key, raised, scale};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub semitones: u8,
}

impl Step {
    fn letter_and_alteration(self, raises: bool) -> (u8, i8) {
        let semitones = self.semitones % 12;
        let letter = if raises && !scale::intervals(ScaleId::Major).contains(&semitones) {
            degree_letter(semitones - 1)
        } else {
            degree_letter(semitones)
        };
        let natural =
            scale::intervals(ScaleId::Major).get(usize::from(letter)).copied().unwrap_or(0);
        (letter, i8::try_from(semitones).unwrap_or(0) - i8::try_from(natural).unwrap_or(0))
    }

    fn roman(letter: u8, minor: bool) -> &'static str {
        match (letter, minor) {
            (0, false) => "I",
            (0, true) => "i",
            (1, false) => "II",
            (1, true) => "ii",
            (2, false) => "III",
            (2, true) => "iii",
            (3, false) => "IV",
            (3, true) => "iv",
            (4, false) => "V",
            (4, true) => "v",
            (5, false) => "VI",
            (5, true) => "vi",
            (_, false) => "VII",
            (_, true) => "vii",
        }
    }

    fn write(self, f: &mut fmt::Formatter<'_>, minor: bool, raises: bool) -> fmt::Result {
        let (letter, alteration) = self.letter_and_alteration(raises);
        write_accidental(f, alteration)?;
        write!(f, "{}", Self::roman(letter, minor))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied {
    pub step: Step,
    pub minor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Numeral {
    pub step: Step,
    pub quality: ChordQuality,
    pub bass: Option<Step>,
    pub of: Option<Applied>,
}

impl Numeral {
    #[must_use]
    pub fn of(key: Key, chord: Chord) -> Self {
        Self {
            step: Step { semitones: chord.root.above(key.tonic) },
            quality: chord.quality,
            bass: chord.bass.map(|bass| Step { semitones: bass.above(key.tonic) }),
            of: None,
        }
    }

    pub(crate) fn applied(key: Key, chord: Chord, target: Chord) -> Self {
        Self {
            step: Step { semitones: chord.root.above(target.root) },
            of: Some(Applied {
                step: Step { semitones: target.root.above(key.tonic) },
                minor: chord::is_minor(target.quality),
            }),
            ..Self::of(key, chord)
        }
    }

    #[must_use]
    pub fn chord(self, key: Key) -> Chord {
        let home = self.of.map_or(0, |applied| applied.step.semitones);
        Chord {
            bass: self.bass.map(|bass| raised(key.tonic, bass.semitones)),
            ..Chord::new(raised(raised(key.tonic, home), self.step.semitones), self.quality)
        }
    }

    fn bass_member(self) -> Option<Member> {
        let bass = self.bass?;
        self.chord(Key { tonic: PitchClass::C, scale: ScaleId::Major })
            .member(PitchClass::of(bass.semitones))
    }

    fn figure(self) -> &'static str {
        let triad = match self.quality {
            ChordQuality::Diminished => "°",
            ChordQuality::Augmented => "+",
            ChordQuality::Sus2 => "sus2",
            ChordQuality::Sus4 => "sus4",
            ChordQuality::Major7 => "maj7",
            ChordQuality::Minor7 | ChordQuality::Dominant7 => "7",
            ChordQuality::HalfDiminished7 => "ø7",
            ChordQuality::Diminished7 => "°7",
            ChordQuality::Major9 => "maj9",
            ChordQuality::Minor9 | ChordQuality::Dominant9 => "9",
            ChordQuality::Major | ChordQuality::Minor => "",
        };
        match (self.quality, self.bass_member()) {
            (ChordQuality::Major | ChordQuality::Minor, Some(Member::Third)) => "⁶",
            (ChordQuality::Major | ChordQuality::Minor, Some(Member::Fifth)) => "⁶₄",
            (ChordQuality::Diminished, Some(Member::Third)) => "°⁶",
            (ChordQuality::Minor7 | ChordQuality::Dominant7, Some(Member::Third)) => "⁶₅",
            (ChordQuality::Minor7 | ChordQuality::Dominant7, Some(Member::Fifth)) => "⁴₃",
            (ChordQuality::Minor7 | ChordQuality::Dominant7, Some(Member::Seventh)) => "⁴₂",
            (ChordQuality::HalfDiminished7, Some(Member::Third)) => "ø⁶₅",
            (ChordQuality::HalfDiminished7, Some(Member::Fifth)) => "ø⁴₃",
            (ChordQuality::HalfDiminished7, Some(Member::Seventh)) => "ø⁴₂",
            (ChordQuality::Diminished7, Some(Member::Third)) => "°⁶₅",
            (ChordQuality::Diminished7, Some(Member::Fifth)) => "°⁴₃",
            (ChordQuality::Diminished7, Some(Member::Seventh)) => "°⁴₂",
            (ChordQuality::Major7, Some(Member::Third)) => "maj⁶₅",
            (ChordQuality::Major7, Some(Member::Fifth)) => "maj⁴₃",
            (ChordQuality::Major7, Some(Member::Seventh)) => "maj⁴₂",
            _ => triad,
        }
    }

    fn figure_shows_bass(self) -> bool {
        let plain = Self { bass: None, ..self };
        self.bass_member() == Some(Member::Root) || self.figure() != plain.figure()
    }
}

impl fmt::Display for Numeral {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.step.write(
            f,
            chord::is_minor(self.quality),
            chord::is_diminished(self.quality) && self.step.semitones != 11,
        )?;
        write!(f, "{}", self.figure())?;
        if let Some(of) = self.of {
            write!(f, "/")?;
            of.step.write(f, of.minor, false)?;
        }
        if let Some(bass) = self.bass.filter(|_| !self.figure_shows_bass()) {
            let (letter, alteration) = bass.letter_and_alteration(false);
            write!(f, " over ")?;
            write_accidental(f, alteration)?;
            write!(f, "{}", letter + 1)?;
        }
        Ok(())
    }
}

pub(crate) fn target_of(key: Key, chord: Chord) -> Option<Chord> {
    let resolution = if chord::is_diminished(chord.quality) {
        raised(chord.root, 1)
    } else if matches!(chord.quality, ChordQuality::Major) || chord::is_dominant(chord.quality) {
        raised(chord.root, 5)
    } else {
        return None;
    };
    if diatonic::contains(key, chord) || resolution == key.tonic {
        return None;
    }
    let degree = diatonic::degree(key, resolution)?;
    let target = diatonic::chord(key, degree, Depth::Triad);
    matches!(target.quality, ChordQuality::Major | ChordQuality::Minor).then_some(target)
}

fn secondary(
    key: Key,
    chord: Chord,
    before: Option<Chord>,
    after: Option<Chord>,
) -> Option<Numeral> {
    let target = target_of(key, chord)?;
    let after = after?;
    let blues_tonic = chord.root == key.tonic && chord::is_dominant(after.quality);
    let arrives = after.root == target.root && !chord::is_diminished(after.quality) && !blues_tonic;
    let sixth = if target.quality == ChordQuality::Minor { 8 } else { 9 };
    let is_fifth_chord = !chord::is_diminished(chord.quality);
    let evades = is_fifth_chord
        && after.root == raised(target.root, sixth)
        && (target.quality == ChordQuality::Minor) == chord::has_major_third(after.quality);
    let prepared = is_fifth_chord
        && chord::is_dominant(chord.quality)
        && before.is_some_and(|before| {
            before.root == raised(chord.root, 7)
                && matches!(
                    before.quality,
                    ChordQuality::Minor7 | ChordQuality::HalfDiminished7 | ChordQuality::Minor9
                )
        });
    (arrives || evades || prepared).then(|| Numeral::applied(key, chord, target))
}

#[must_use]
pub fn analyse(key: Key, chords: &[Chord]) -> Vec<Numeral> {
    let neighbour = |chord: &Chord, mut around: Vec<&Chord>| {
        around.retain(|other| other.root != chord.root);
        around.first().copied().copied()
    };
    chords
        .iter()
        .enumerate()
        .map(|(index, chord)| {
            let (past, rest) = chords.split_at_checked(index).unwrap_or((chords, &[]));
            let after = neighbour(chord, rest.iter().chain(past).collect());
            let before = neighbour(chord, past.iter().rev().chain(rest.iter().rev()).collect());
            secondary(key, *chord, before, after).unwrap_or_else(|| Numeral::of(key, *chord))
        })
        .collect()
}

fn own_key(key: Key, degree: Degree) -> Key {
    let borrows = scale::harmony(key.scale) == ScaleId::HarmonicMinor && degree != Degree::Fifth;
    if borrows { Key { scale: ScaleId::NaturalMinor, ..key } } else { key }
}

fn own_chord(key: Key, degree: Degree, depth: Depth) -> Chord {
    diatonic::chord(own_key(key, degree), degree, depth)
}

fn own_degree(key: Key, root: PitchClass) -> Option<Degree> {
    Degree::ALL.into_iter().find(|degree| diatonic::note(own_key(key, *degree), *degree) == root)
}

fn keeps_its_sound(key: Key, chord: Chord) -> bool {
    let major = chord::has_major_third(chord.quality);
    let diminished = chord::is_diminished(chord.quality);
    match chord.root.above(key.tonic) {
        7 => {
            chord.quality == ChordQuality::Major
                || chord::is_dominant(chord.quality)
                || (chord::is_minor(chord.quality) && !diminished)
        }
        10 => major && chord.quality != ChordQuality::Augmented,
        11 => diminished,
        _ => false,
    }
}

fn degree_held(key: Key, chord: Chord) -> Option<Degree> {
    if keeps_its_sound(key, chord) {
        return None;
    }
    let borrowed = own_degree(key, chord.root)
        .filter(|degree| own_chord(key, *degree, chord.depth()).quality == chord.quality);
    borrowed.or_else(|| {
        diatonic::degree(key, chord.root)
            .filter(|degree| diatonic::chord(key, *degree, chord.depth()).quality == chord.quality)
    })
}

fn can_be_tonicised(key: Key, degree: Degree) -> bool {
    !matches!(degree, Degree::First | Degree::Fifth | Degree::Seventh)
        && matches!(
            own_chord(key, degree, Depth::Triad).quality,
            ChordQuality::Major | ChordQuality::Minor
        )
}

#[must_use]
pub fn transfer(chord: Chord, from: Key, to: Key) -> Chord {
    let transposed = Chord::new(raised(to.tonic, chord.root.above(from.tonic)), chord.quality);
    let moved = if scale::harmony(from.scale) == scale::harmony(to.scale) {
        transposed
    } else if let Some(degree) = degree_held(from, chord) {
        own_chord(to, degree, chord.depth())
    } else if let Some(root) = applied_root(chord, from, to) {
        Chord::new(root, chord.quality)
    } else if let Some(root) = suspended_root(chord, from, to) {
        Chord::new(root, chord.quality)
    } else {
        within_reach(transposed, to)
    };
    let moved = if chord.is_plain() {
        moved
    } else {
        Chord::of_tones(moved.root, moved.tones().joined(chord.added).except(chord.omitted))
    };
    let bass = chord.bass.and_then(|bass| match chord.member(bass) {
        Some(member) => moved.tone(member),
        None => Some(raised(moved.root, bass.above(chord.root))),
    });
    Chord { bass, ..moved }
}

fn within_reach(chord: Chord, key: Key) -> Chord {
    let natural_ninth = key::contains_class(key::harmony(key), raised(chord.root, 2));
    let dominant_ninth = chord.quality == ChordQuality::Dominant9;
    if dominant_ninth && chord.root.above(key.tonic) == 7 && !natural_ninth {
        Chord { quality: ChordQuality::Dominant7, ..chord }
    } else {
        chord
    }
}

fn suspended_root(chord: Chord, from: Key, to: Key) -> Option<PitchClass> {
    let suspended = matches!(chord.quality, ChordQuality::Sus2 | ChordQuality::Sus4);
    let degree = own_degree(from, chord.root)
        .filter(|degree| suspended && !matches!(degree, Degree::Fifth | Degree::Seventh))?;
    Some(diatonic::note(own_key(to, degree), degree))
}

fn applied_root(chord: Chord, from: Key, to: Key) -> Option<PitchClass> {
    let dominant = chord.quality == ChordQuality::Major || chord::is_dominant(chord.quality);
    if !dominant || keeps_its_sound(from, chord) {
        return None;
    }
    let target = own_degree(from, raised(chord.root, 5))
        .filter(|degree| can_be_tonicised(from, *degree) && can_be_tonicised(to, *degree))?;
    let root = raised(diatonic::note(own_key(to, target), target), 7);
    let moved = Chord::new(root, chord.quality);
    (degree_held(to, moved).is_none() && !keeps_its_sound(to, moved)).then_some(root)
}
