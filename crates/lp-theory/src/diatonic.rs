use lp_model::{Key, PitchClass};
use serde::{Deserialize, Serialize};

use crate::chord::{Chord, Depth, QUALITIES};
use crate::{key, raised, scale, spelling};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Degree {
    First,
    Second,
    Third,
    Fourth,
    Fifth,
    Sixth,
    Seventh,
}

impl Degree {
    pub const ALL: [Self; 7] = [
        Self::First,
        Self::Second,
        Self::Third,
        Self::Fourth,
        Self::Fifth,
        Self::Sixth,
        Self::Seventh,
    ];

    #[must_use]
    pub fn number(self) -> u8 {
        self as u8 + 1
    }

    pub(crate) fn holding(semitones: u8) -> Self {
        Self::First.above(usize::from(spelling::degree_letter(semitones % 12)))
    }

    pub(crate) fn above(self, steps: usize) -> Self {
        Self::ALL.into_iter().cycle().nth(usize::from(self.number()) - 1 + steps).unwrap_or(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DegreeChord {
    pub degree: Degree,
    pub chord: Chord,
}

#[must_use]
pub fn note(key: Key, degree: Degree) -> PitchClass {
    let intervals = scale::intervals(scale::harmony(key.scale));
    let interval = intervals.get(usize::from(degree.number()) - 1).copied().unwrap_or(0);
    raised(key.tonic, interval)
}

#[must_use]
pub fn degree(key: Key, class: PitchClass) -> Option<Degree> {
    Degree::ALL.into_iter().find(|degree| note(key, *degree) == class)
}

#[must_use]
pub fn chord(key: Key, degree: Degree, depth: Depth) -> Chord {
    let root = note(key, degree);
    let stack = [2, 4, 6, 8].map(|steps| note(key, degree.above(steps)).above(root));
    let sizes = match depth {
        Depth::Triad => 2..=2,
        Depth::Seventh => 2..=3,
        Depth::Ninth => 2..=4,
    };
    sizes
        .rev()
        .find_map(|size| {
            QUALITIES.into_iter().map(|quality| Chord::new(root, quality)).find(|chord| {
                let thirds = chord.intervals().into_iter().skip(1).map(|i| i % 12);
                thirds.eq(stack.into_iter().take(size))
            })
        })
        .unwrap_or(Chord::new(root, lp_model::ChordQuality::Major))
}

#[must_use]
pub fn chords(key: Key, depth: Depth) -> Vec<DegreeChord> {
    Degree::ALL
        .into_iter()
        .map(|degree| DegreeChord { degree, chord: chord(key, degree, depth) })
        .collect()
}

#[must_use]
pub fn contains(key: Key, chord: Chord) -> bool {
    let key = key::harmony(key);
    chord.pitch_classes().into_iter().all(|class| key::contains_class(key, class))
}
