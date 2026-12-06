use std::cmp::Ordering;
use std::fmt;

use lp_model::{Key, PitchClass, ScaleId};

use crate::{key, scale};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Letter {
    const ALL: [Self; 7] = [Self::C, Self::D, Self::E, Self::F, Self::G, Self::A, Self::B];

    fn natural(self) -> PitchClass {
        match self {
            Self::C => PitchClass::C,
            Self::D => PitchClass::D,
            Self::E => PitchClass::E,
            Self::F => PitchClass::F,
            Self::G => PitchClass::G,
            Self::A => PitchClass::A,
            Self::B => PitchClass::B,
        }
    }

    fn above(self, steps: u8) -> Self {
        Self::ALL
            .into_iter()
            .cycle()
            .skip_while(|letter| *letter != self)
            .nth(usize::from(steps))
            .unwrap_or(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spelled {
    pub letter: Letter,
    pub accidental: i8,
}

impl Spelled {
    pub(crate) fn new(letter: Letter, class: PitchClass) -> Self {
        let up = i8::try_from(class.above(letter.natural())).unwrap_or(0);
        Self { letter, accidental: if up > 6 { up - 12 } else { up } }
    }

    fn plain(class: PitchClass, sharp: bool) -> Self {
        let natural = Letter::ALL.into_iter().find(|letter| letter.natural() == class);
        let neighbour = if sharp { 11 } else { 1 };
        let letter = natural.or_else(|| {
            let beside = crate::raised(class, neighbour);
            Letter::ALL.into_iter().find(|letter| letter.natural() == beside)
        });
        Self::new(letter.unwrap_or(Letter::C), class)
    }

    fn is_awkward(self) -> bool {
        self.accidental.abs() > 1
            || matches!(
                (self.letter, self.accidental),
                (Letter::E | Letter::B, 1) | (Letter::F | Letter::C, -1)
            )
    }

    pub(crate) fn single(self, class: PitchClass) -> Self {
        if self.accidental.abs() > 1 { Self::plain(class, self.accidental > 0) } else { self }
    }

    fn simplified(self, class: PitchClass) -> Self {
        if self.is_awkward() { Self::plain(class, self.accidental > 0) } else { self }
    }

    pub(crate) fn letters_above(self, steps: u8, class: PitchClass) -> Self {
        Self::new(self.letter.above(steps), class)
    }
}

impl fmt::Display for Spelled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.letter)?;
        write_accidental(f, self.accidental)
    }
}

pub(crate) fn write_accidental(f: &mut fmt::Formatter<'_>, accidental: i8) -> fmt::Result {
    let mark = if accidental > 0 { '♯' } else { '♭' };
    (0..accidental.abs()).try_for_each(|_| write!(f, "{mark}"))
}

#[must_use]
pub fn spell(key: Key, class: PitchClass) -> Spelled {
    if key.scale == ScaleId::Chromatic {
        return Spelled::plain(class, true);
    }
    let spelled = spell_from(tonic(key), key.tonic, class);
    if key::contains_class(key::harmony(key), class) { spelled } else { spelled.simplified(class) }
}

fn spell_from(tonic: Spelled, root: PitchClass, class: PitchClass) -> Spelled {
    tonic.letters_above(degree_letter(class.above(root)), class)
}

pub(crate) fn degree_letter(semitones: u8) -> u8 {
    match semitones {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        5 | 6 => 3,
        7 => 4,
        8 | 9 => 5,
        _ => 6,
    }
}

fn signature(key: Key) -> Key {
    let scale = match scale::harmony(key.scale) {
        ScaleId::HarmonicMinor => ScaleId::NaturalMinor,
        scale => scale,
    };
    Key { scale, ..key }
}

fn tonic(key: Key) -> Spelled {
    let accidentals = |tonic: Spelled| -> i8 {
        key::pitch_classes(signature(key))
            .into_iter()
            .map(|class| spell_from(tonic, key.tonic, class).accidental.abs())
            .sum()
    };
    let sharp = Spelled::plain(key.tonic, true);
    let flat = Spelled::plain(key.tonic, false);
    match accidentals(flat).cmp(&accidentals(sharp)) {
        Ordering::Less => flat,
        Ordering::Equal if key::is_minor(key) => flat,
        Ordering::Equal | Ordering::Greater => sharp,
    }
}

pub(crate) fn chord_root(key: Key, class: PitchClass) -> Spelled {
    if key.scale == ScaleId::Chromatic {
        return Spelled::plain(class, true);
    }
    let spelled = spell_from(tonic(key), key.tonic, class);
    if spelled.accidental.abs() > 1 { spell(key, class) } else { spelled }
}

pub(crate) fn chord_member(key: Key, root: Spelled, letters: u8, class: PitchClass) -> Spelled {
    let spelled = root.letters_above(letters, class);
    if spelled.accidental.abs() > 1 && !key::contains_class(key::harmony(key), class) {
        spelled.simplified(class)
    } else {
        spelled
    }
}

#[must_use]
pub fn note_name(key: Key, class: PitchClass) -> String {
    spell(key, class).to_string()
}

#[must_use]
pub fn note_names(key: Key) -> [String; 12] {
    PitchClass::ALL.map(|class| note_name(key, class))
}

#[must_use]
pub fn pitch_name(key: Key, pitch: u8) -> String {
    let spelled = spell(key, PitchClass::of(pitch));
    let octave = (i16::from(pitch) - i16::from(spelled.accidental)).div_euclid(12) - 1;
    format!("{spelled}{octave}")
}
