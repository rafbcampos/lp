use serde::{Deserialize, Serialize};

use super::technique::Technique;
use crate::text::Slot;

macro_rules! offer_texts {
    ($count:literal; $($key:ident $technique:ident [$($slot:ident),*],)*) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(rename_all = "snake_case")]
        pub enum OfferText {
            $($key,)*
        }

        impl OfferText {
            pub const ALL: [Self; $count] = [$(Self::$key,)*];

            #[must_use]
            pub fn slots(self) -> &'static [Slot] {
                match self {
                    $(Self::$key => &[$(Slot::$slot,)*],)*
                }
            }

            #[must_use]
            pub fn technique(self) -> Technique {
                match self {
                    $(Self::$key => Technique::$technique,)*
                }
            }
        }
    };
}

offer_texts! {
    102;
    FunctionalWhole FunctionalLoop [Home, Before, Dominant],
    FunctionalAway FunctionalLoop [From, Chord],
    FunctionalTension FunctionalLoop [From, Chord, Home],
    FunctionalHome FunctionalLoop [From, Chord],
    FifthsWhole DescendingFifths [First, Last, Home],
    FifthsNext DescendingFifths [From, Chord, Shared],
    FifthsContinue DescendingFifths [From, Home],
    AxisWhole AxisRotation [Home, First],
    AxisNext AxisRotation [From, Chord],
    AxisContinue AxisRotation [From, Last],
    AndalusianWhole AndalusianDescent [Home, First, Bass, Last],
    AndalusianStart AndalusianDescent [From, Chord, Target],
    AndalusianNext AndalusianDescent [Bass, Note, Chord, Target],
    AndalusianContinue AndalusianDescent [Bass, Last, Target],
    PlagalWhole Plagal [Home, Chord],
    PlagalAway Plagal [From, Chord, Note],
    PlagalHome Plagal [From, Chord, Note],
    PlagalContinue Plagal [From, Chord, Home, Note],
    MinorPlagalWhole MinorPlagal [Home, Chord, Note, Plain],
    MinorPlagalNext MinorPlagal [From, Chord, Note, Plain],
    MinorPlagalContinue MinorPlagal [From, Chord, Note, Home],
    DeceptiveNext DeceptiveCadence [From, Chord, Home],
    DeceptiveContinue DeceptiveCadence [From, Dominant, Chord, Home],
    SecondaryNext SecondaryDominant [From, Chord, Target, Note],
    SecondaryResolve SecondaryDominant [From, Chord, Note],
    SecondaryContinue SecondaryDominant [From, Chord, Target],
    LeadingToneNext LeadingToneChord [From, Chord, Target, Note],
    LeadingToneContinue LeadingToneChord [From, Chord, Target],
    TritoneNext TritoneSubstitution [From, Chord, Stands, Shared, Home],
    TritoneContinue TritoneSubstitution [From, Chord, Stands, Shared, Home],
    BackdoorFour Backdoor [From, Chord, Home],
    BackdoorSeven Backdoor [From, Chord, Note, Home],
    BackdoorContinue Backdoor [From, Chord, Note, Home],
    BorrowedWhole BorrowedChord [Home, Chord, Note, Plain],
    BorrowedNext BorrowedChord [From, Chord, Note, Plain],
    NeapolitanNext Neapolitan [From, Chord, Note, Dominant],
    NeapolitanContinue Neapolitan [From, Chord, Dominant, Home],
    DorianWhole DorianVamp [Home, First, Chord, Note],
    DorianNext DorianVamp [From, Chord, Note],
    MixolydianWhole MixolydianVamp [Home, First, Chord, Note],
    MixolydianNext MixolydianVamp [From, Chord, Note],
    PhrygianWhole PhrygianVamp [Home, First, Chord, Note],
    PhrygianNext PhrygianVamp [From, Chord, Note],
    LydianWhole LydianVamp [Home, First, Chord, Note],
    LydianNext LydianVamp [From, Chord, Note],
    PedalWhole PedalPoint [Home, Pedal, Chord],
    PedalNext PedalPoint [From, Chord, Pedal],
    ClicheWhole LineCliche [Home, First, Line],
    ClicheNext LineCliche [From, Chord, Line],
    ClicheContinue LineCliche [From, Last, Line],
    ChromaticBassWhole ChromaticBass [Home, Bass],
    ChromaticBassNext ChromaticBass [From, Chord, Bass],
    StepwiseBassWhole StepwiseBass [Home, Bass],
    StepwiseBassNext StepwiseBass [From, Chord, Bass],
    SlashDominant SlashChord [From, Chord, Note, Home],
    SlashContinue SlashChord [From, Chord, Note, Home],
    SuspensionResolve Suspension [From, Chord, Note, After],
    SuspensionPrepare Suspension [From, Chord, Note, Home],
    SuspensionContinue Suspension [From, Chord, Note, Home],
    PassingDimNext PassingDiminished [From, Chord, Target, Bass],
    PassingDimContinue PassingDiminished [From, Chord, Target, Bass],
    MediantNext ChromaticMediant [From, Chord, Shared],
    ParallelWhole ParallelChords [Home, Bass],
    ParallelNext ParallelChords [From, Chord, Bass],
    CommonToneNext CommonTone [From, Chord, Shared],
    CommonToneDim CommonTone [From, Chord, Shared],
    PivotContinue PivotModulation [From, Pivot, Dominant, Target],
    TurnaroundContinue Turnaround [From, Dominant, First],
    CadentialContinue CadentialSixFour [From, Chord, Dominant],
    TwoFiveOneContinue TwoFiveOne [From, Chord, Dominant, Home],
    AeolianWhole AeolianCadence [Home, Chord],
    AeolianContinue AeolianCadence [From, Chord, Home],
    PicardyNext PicardyThird [From, Chord, Note, Plain],
    HalfStepContinue HalfStepApproach [From, Chord, Target],
    HalfCadenceContinue HalfCadence [From, Dominant, Home],
    BassRootFifth RootAndFifth [First, Note],
    BassOctaves Octaves [First, Note],
    BassWalking WalkingBass [First, Note, Chord],
    BassOffBeat OffBeatBass [First, Note],
    BassKickLock KickLock [First, Note],
    BassApproach ApproachNotes [First, Note, Chord],
    ChordToneLine ChordToneLine [First, Peak, Chord, Final, Last],
    MotifRepeated MotifRepeated [First, Line],
    MotifSequenced MotifSequenced [First, Chord, Note],
    MotifAnswered MotifAnswered [First, Final, Last],
    Arpeggio Arpeggio [First, Line],
    RhythmEcho RhythmEcho [First, Note],
    MoodLydian ParallelMode [Home, Note, Plain],
    MoodMajor ParallelMode [Home, Note, Plain],
    MoodMajorPentatonic ParallelMode [Home, Plain],
    MoodMixolydian ParallelMode [Home, Note, Plain],
    MoodDorian ParallelMode [Home, Note, Plain],
    MoodMinorPentatonic ParallelMode [Home, Plain],
    MoodHarmonicMinor ParallelMode [Home, Note, Plain],
    MoodNaturalMinor ParallelMode [Home, Note, Plain],
    MoodPhrygian ParallelMode [Home, Note, Plain],
    KeyRelative RelatedKey [Home, Target],
    KeyDominant RelatedKey [Home, Target],
    KeySubdominant RelatedKey [Home, Target],
    KeyParallel RelatedKey [Home, Target],
    KeyRelativeOfDominant RelatedKey [Home, Target],
    KeyRelativeOfSubdominant RelatedKey [Home, Target],
}
