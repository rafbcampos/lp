use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spice {
    Safe,
    Warm,
    Bold,
    Surprising,
}

impl Spice {
    pub const ALL: [Self; 4] = [Self::Safe, Self::Warm, Self::Bold, Self::Surprising];

    #[must_use]
    pub fn hotter(self) -> Self {
        match self {
            Self::Safe => Self::Warm,
            Self::Warm => Self::Bold,
            Self::Bold | Self::Surprising => Self::Surprising,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Harmony,
    Bass,
    Melody,
    Scale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Weight(pub u16);

impl Weight {
    pub const NEUTRAL: Self = Self(100);
}

macro_rules! techniques {
    ($count:literal; $($technique:ident $family:ident $spice:ident $weight:literal,)*) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(rename_all = "snake_case")]
        pub enum Technique {
            $($technique,)*
        }

        impl Technique {
            pub const ALL: [Self; $count] = [$(Self::$technique,)*];

            #[must_use]
            pub fn family(self) -> Family {
                match self {
                    $(Self::$technique => Family::$family,)*
                }
            }

            #[must_use]
            pub fn spice(self) -> Spice {
                match self {
                    $(Self::$technique => Spice::$spice,)*
                }
            }

            #[must_use]
            pub fn weight(self) -> Weight {
                match self {
                    $(Self::$technique => Weight($weight),)*
                }
            }
        }
    };
}

techniques! {
    49;
    FunctionalLoop Harmony Safe 30,
    DescendingFifths Harmony Safe 26,
    AxisRotation Harmony Safe 24,
    AndalusianDescent Harmony Warm 22,
    Plagal Harmony Safe 22,
    MinorPlagal Harmony Warm 18,
    DeceptiveCadence Harmony Warm 20,
    SecondaryDominant Harmony Warm 24,
    LeadingToneChord Harmony Bold 14,
    TritoneSubstitution Harmony Bold 14,
    Backdoor Harmony Bold 14,
    BorrowedChord Harmony Warm 22,
    Neapolitan Harmony Bold 12,
    DorianVamp Harmony Warm 18,
    MixolydianVamp Harmony Warm 18,
    PhrygianVamp Harmony Bold 14,
    LydianVamp Harmony Bold 14,
    PedalPoint Harmony Warm 18,
    LineCliche Harmony Warm 18,
    ChromaticBass Harmony Bold 16,
    StepwiseBass Harmony Safe 22,
    SlashChord Harmony Warm 16,
    Suspension Harmony Safe 20,
    PassingDiminished Harmony Warm 18,
    ChromaticMediant Harmony Surprising 12,
    ParallelChords Harmony Surprising 12,
    CommonTone Harmony Safe 20,
    PivotModulation Harmony Bold 12,
    Turnaround Harmony Safe 22,
    CadentialSixFour Harmony Safe 14,
    TwoFiveOne Harmony Safe 24,
    AeolianCadence Harmony Warm 18,
    PicardyThird Harmony Bold 10,
    HalfStepApproach Harmony Surprising 12,
    HalfCadence Harmony Safe 16,
    RootAndFifth Bass Safe 24,
    Octaves Bass Safe 20,
    WalkingBass Bass Warm 20,
    OffBeatBass Bass Warm 20,
    KickLock Bass Safe 22,
    ApproachNotes Bass Bold 18,
    ChordToneLine Melody Safe 24,
    MotifRepeated Melody Safe 22,
    MotifSequenced Melody Warm 20,
    MotifAnswered Melody Warm 20,
    Arpeggio Melody Bold 16,
    RhythmEcho Melody Safe 20,
    ParallelMode Scale Warm 20,
    RelatedKey Scale Bold 14,
}
