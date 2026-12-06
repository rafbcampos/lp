use lp_model::Key;
use serde::{Deserialize, Serialize};

use crate::chord::{self, Chord};
use crate::text::{Reason, Slot, Term, TextKey};
use crate::{diatonic, raised, voice_leading};

const HELD_ENOUGH: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    Repeat,
    Ascending,
    Descending,
    Superstrong,
    Tritone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RootMotion {
    Repeat,
    FourthUp,
    ThirdDown,
    FifthUp,
    ThirdUp,
    SecondUp,
    SecondDown,
    Tritone,
}

impl RootMotion {
    #[must_use]
    pub fn class(self) -> Class {
        match self {
            Self::Repeat => Class::Repeat,
            Self::FourthUp | Self::ThirdDown => Class::Ascending,
            Self::FifthUp | Self::ThirdUp => Class::Descending,
            Self::SecondUp | Self::SecondDown => Class::Superstrong,
            Self::Tritone => Class::Tritone,
        }
    }

    #[must_use]
    pub fn reason(self, from: Chord, to: Chord) -> Reason {
        let ends = [(Slot::From, Term::Chord(from)), (Slot::Chord, Term::Chord(to))];
        match softened(from, to).filter(|_| self.class() == Class::Superstrong) {
            Some(shared) => Reason::new(
                TextKey::ProgressionSuperstrongShared,
                ends.into_iter().chain([(Slot::Shared, shared)]),
            ),
            None => Reason::new(self.class().text(), ends),
        }
    }
}

pub(crate) fn softened(from: Chord, to: Chord) -> Option<Term> {
    let classes = voice_leading::shared_classes(&to.pitch_classes(), &from.pitch_classes());
    (classes.len() >= HELD_ENOUGH).then_some(Term::Notes { classes, over: to })
}

impl Class {
    #[must_use]
    pub fn text(self) -> TextKey {
        match self {
            Self::Repeat => TextKey::ProgressionRepeat,
            Self::Ascending => TextKey::ProgressionAscending,
            Self::Descending => TextKey::ProgressionDescending,
            Self::Superstrong => TextKey::ProgressionSuperstrong,
            Self::Tritone => TextKey::ProgressionTritone,
        }
    }
}

#[must_use]
pub fn classify(key: Key, from: Chord, to: Chord) -> RootMotion {
    let semitones = to.root.above(from.root);
    let (left, reached) = (from.root_degree(key).number(), to.root_degree(key).number());
    let letters = (reached + 7 - left) % 7;
    let leading = |chord: Chord| {
        chord::is_diminished(chord.quality)
            && raised(chord.root, 1) == key.tonic
            && !diatonic::contains(key, chord)
    };
    let in_key = |chord: Chord| diatonic::degree(key, chord.root).is_some();
    let by_letter = (in_key(from) && in_key(to)) || leading(from) || leading(to);
    match (semitones, letters) {
        (6, _) => RootMotion::Tritone,
        (3, 1) if by_letter => RootMotion::SecondUp,
        (9, 6) if by_letter => RootMotion::SecondDown,
        (4, 3) if by_letter => RootMotion::FourthUp,
        (8, 4) if by_letter => RootMotion::FifthUp,
        (0, _) => RootMotion::Repeat,
        (1 | 2, _) => RootMotion::SecondUp,
        (3 | 4, _) => RootMotion::ThirdUp,
        (5, _) => RootMotion::FourthUp,
        (7, _) => RootMotion::FifthUp,
        (8 | 9, _) => RootMotion::ThirdDown,
        _ => RootMotion::SecondDown,
    }
}
