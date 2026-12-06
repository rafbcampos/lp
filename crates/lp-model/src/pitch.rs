use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PitchClass {
    C,
    Cs,
    D,
    Ds,
    E,
    F,
    Fs,
    G,
    Gs,
    A,
    As,
    B,
}

impl PitchClass {
    pub const ALL: [Self; 12] = [
        Self::C,
        Self::Cs,
        Self::D,
        Self::Ds,
        Self::E,
        Self::F,
        Self::Fs,
        Self::G,
        Self::Gs,
        Self::A,
        Self::As,
        Self::B,
    ];

    #[must_use]
    pub fn of(pitch: u8) -> Self {
        Self::ALL[usize::from(pitch % 12)]
    }

    #[must_use]
    pub fn semitones(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn above(self, root: Self) -> u8 {
        (self.semitones() + 12 - root.semitones()) % 12
    }
}

#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    TS,
    JsonSchema,
)]
pub struct Tones(u16);

impl Tones {
    pub const NONE: Self = Self(0);
    pub const ROOT: Self = Self(1);
    const EVERY: u16 = (1 << 12) - 1;

    #[must_use]
    pub fn of(semitones: impl IntoIterator<Item = u8>) -> Self {
        semitones.into_iter().fold(Self::NONE, Self::with)
    }

    #[must_use]
    pub fn with(self, semitones: u8) -> Self {
        Self(self.0 | 1 << (semitones % 12))
    }

    #[must_use]
    pub fn without(self, semitones: u8) -> Self {
        Self(self.0 & !(1 << (semitones % 12)))
    }

    #[must_use]
    pub fn contains(self, semitones: u8) -> bool {
        self.0 & 1 << (semitones % 12) != 0
    }

    #[must_use]
    pub fn joined(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[must_use]
    pub fn except(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    #[must_use]
    pub fn shared(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    #[must_use]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[must_use]
    pub fn len(self) -> u32 {
        self.0.count_ones()
    }

    #[must_use]
    pub fn is_within_an_octave(self) -> bool {
        self.0 & !Self::EVERY == 0
    }

    pub fn semitones(self) -> impl Iterator<Item = u8> {
        (0..12).filter(move |semitones| self.contains(*semitones))
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ScaleId {
    Major,
    NaturalMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    HarmonicMinor,
    MinorPentatonic,
    MajorPentatonic,
    Chromatic,
}

impl ScaleId {
    pub const ALL: [Self; 10] = [
        Self::Major,
        Self::NaturalMinor,
        Self::Dorian,
        Self::Phrygian,
        Self::Lydian,
        Self::Mixolydian,
        Self::HarmonicMinor,
        Self::MinorPentatonic,
        Self::MajorPentatonic,
        Self::Chromatic,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct Key {
    pub tonic: PitchClass,
    pub scale: ScaleId,
}
