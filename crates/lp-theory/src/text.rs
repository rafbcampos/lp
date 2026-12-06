use std::fmt;

use lp_model::{Key, PitchClass};
use serde::{Deserialize, Serialize};

use crate::chord::Chord;
use crate::roman::Numeral;
use crate::spelling;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    From,
    Chord,
    Target,
    First,
    Last,
    Note,
    Plain,
    Shared,
    Foreign,
    Before,
    After,
    Pivot,
    Dominant,
    Through,
    Peak,
    Final,
    Home,
    Bass,
    Pedal,
    Line,
    Stands,
}

impl fmt::Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::From => "from",
            Self::Chord => "chord",
            Self::Target => "target",
            Self::First => "first",
            Self::Last => "last",
            Self::Note => "note",
            Self::Plain => "plain",
            Self::Shared => "shared",
            Self::Foreign => "foreign",
            Self::Before => "before",
            Self::After => "after",
            Self::Pivot => "pivot",
            Self::Dominant => "dominant",
            Self::Through => "through",
            Self::Peak => "peak",
            Self::Final => "final",
            Self::Home => "home",
            Self::Bass => "bass",
            Self::Pedal => "pedal",
            Self::Line => "line",
            Self::Stands => "stands",
        })
    }
}

macro_rules! text_keys {
    ($count:literal; $($key:ident $kind:ident [$($slot:ident),*],)*) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(rename_all = "snake_case")]
        pub enum TextKey {
            $($key,)*
        }

        impl TextKey {
            pub const ALL: [Self; $count] = [$(Self::$key,)*];

            #[must_use]
            pub fn slots(self) -> &'static [Slot] {
                match self {
                    $(Self::$key => &[$(Slot::$slot,)*],)*
                }
            }

            #[must_use]
            pub fn is_term(self) -> bool {
                match self {
                    $(Self::$key => matches!(Kind::$kind, Kind::Term),)*
                }
            }
        }
    };
}

enum Kind {
    Term,
    Sentence,
}

text_keys! {
    67;
    ProgressionRepeat Term [From, Chord],
    ProgressionAscending Term [From, Chord],
    ProgressionDescending Term [From, Chord],
    ProgressionSuperstrong Term [From, Chord],
    ProgressionSuperstrongShared Term [From, Chord, Shared],
    ProgressionTritone Term [From, Chord],
    CadenceAuthentic Term [From, Chord],
    CadenceHalf Term [From, Chord],
    CadencePlagal Term [From, Chord],
    CadenceDeceptive Term [From, Chord],
    CadenceModal Term [From, Chord],
    RoleChordTone Term [Note, Chord],
    RolePassing Term [Note, Chord, Before, After],
    RoleNeighbour Term [Note, Chord, Before, After],
    RoleLeap Term [Note, Chord, Before],
    RoleResolution Term [Note, Chord, Before],
    RoleAppoggiatura Term [Note, Chord, Before, After],
    RoleSuspension Term [Note, Chord, After],
    RoleAnticipation Term [Note, Chord, Target],
    RolePedal Term [Note, Chord],
    RoleColour Term [Note, Chord],
    RoleOutside Term [Note, Chord],
    RegionRelative Term [From, Target],
    RegionDominant Term [From, Target],
    RegionSubdominant Term [From, Target],
    RegionParallel Term [From, Target],
    RegionRelativeOfDominant Term [From, Target],
    RegionRelativeOfSubdominant Term [From, Target],
    SecondaryDominant Term [Chord, Target, Note],
    ModulationPivot Sentence [From, Pivot, Before, After, Dominant, Target],
    ModulationChain Sentence [From, Pivot, Through, Target],
    NextOpensAtHome Sentence [Chord],
    NextOpensAway Sentence [Chord],
    NextResolvesDominant Sentence [From, Chord, Note],
    NextResolvesLeadingChord Sentence [From, Chord, Note],
    NextDeceptive Sentence [From, Chord, Target],
    NextResolvesSecondary Sentence [From, Chord, Note],
    NextPlagal Sentence [From, Chord],
    NextModalReturn Sentence [From, Chord],
    NextLeadsBack Sentence [From, Chord, First, Note],
    NextHalfway Sentence [From, Chord, Note],
    NextFourthUp Sentence [From, Chord],
    NextFourthUpShared Sentence [From, Chord, Shared],
    NextThirdDown Sentence [From, Chord],
    NextThirdDownShared Sentence [From, Chord, Shared],
    NextFifthUp Sentence [From, Chord],
    NextFifthUpShared Sentence [From, Chord, Shared],
    NextThirdUp Sentence [From, Chord],
    NextThirdUpShared Sentence [From, Chord, Shared],
    NextSecondUp Sentence [From, Chord],
    NextSecondDown Sentence [From, Chord],
    NextSecondUpShared Sentence [From, Chord, Shared],
    NextSecondDownShared Sentence [From, Chord, Shared],
    NextTritone Sentence [From, Chord],
    NextBorrowed Sentence [Chord, Note, Plain],
    NextBorrowedChromatic Sentence [From, Chord, Note, Plain],
    NextBorrowedSeveral Sentence [Chord, Note, Plain],
    NextSecondaryDominant Sentence [Chord, Target, Note],
    NextSecondaryDominantSeventh Sentence [Chord, Target, Note],
    NextSecondaryDominantSeveral Sentence [Chord, Target, Note, Foreign],
    NextRaisedSeventh Sentence [Chord, Target, Note, Plain],
    CompVoicings Sentence [First, Last],
    BassRoots Sentence [Chord],
    BassApproachScale Sentence [Note, Chord],
    BassApproachChromatic Sentence [Note, Chord],
    MelodySketch Sentence [First, Peak, Chord, Final, Last],
    MelodySketchOpen Sentence [First, Peak, Chord, Final, Last, Target],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    Chord(Chord),
    Note { class: PitchClass, over: Option<Chord> },
    Notes { classes: Vec<PitchClass>, over: Chord },
    Numeral(Numeral),
}

impl Term {
    #[must_use]
    pub fn render(&self, key: Key) -> String {
        match self {
            Self::Chord(chord) => chord.name(key),
            Self::Note { class, over: Some(chord) } => chord.note_name(key, *class),
            Self::Note { class, over: None } => spelling::note_name(key, *class),
            Self::Notes { classes, over } => {
                let names: Vec<String> =
                    classes.iter().map(|class| over.note_name(key, *class)).collect();
                names.join("–")
            }
            Self::Numeral(numeral) => numeral.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    pub slot: Slot,
    pub term: Term,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason<K = TextKey> {
    pub key: K,
    pub values: Vec<Value>,
}

impl<K> Reason<K> {
    #[must_use]
    pub fn new(key: K, values: impl IntoIterator<Item = (Slot, Term)>) -> Self {
        let values = values.into_iter().map(|(slot, term)| Value { slot, term }).collect();
        Self { key, values }
    }

    #[must_use]
    pub fn value(&self, slot: Slot) -> Option<&Term> {
        self.values.iter().find(|value| value.slot == slot).map(|value| &value.term)
    }

    #[must_use]
    pub fn fill(&self, template: &str, key: Key) -> String {
        self.values.iter().fold(template.to_owned(), |text, value| {
            text.replace(&format!("{{{}}}", value.slot), &value.term.render(key))
        })
    }
}
