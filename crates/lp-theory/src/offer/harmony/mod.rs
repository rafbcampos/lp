mod colour;
mod functional;
mod lines;
mod modal;

use lp_model::{ChordQuality, Key, PitchClass};

use super::technique::Technique;
use super::text::OfferText;
use super::{Draft, Idea};
use crate::chord::{self, Chord, Depth};
use crate::diatonic::{self, Degree};
use crate::text::{Reason, Slot, Term};
use crate::{cadence, key, raised, roman, suggest, voice_leading};

pub(crate) const PHRASE: usize = 4;
const BASE_FIT: i32 = 40;
const SMOOTHEST: i32 = 24;
const RESOLVES: i32 = 20;
const LEFT_HANGING: i32 = 10;
const CLOSES: i32 = 15;
const FOREIGN_NOTE: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Function {
    Tonic,
    Predominant,
    Dominant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Triad {
    Major,
    Minor,
    Diminished,
    Augmented,
    Suspended(ChordQuality),
}

fn triad(quality: ChordQuality) -> Triad {
    match quality {
        ChordQuality::Sus2 | ChordQuality::Sus4 => Triad::Suspended(quality),
        ChordQuality::Augmented => Triad::Augmented,
        _ if chord::is_diminished(quality) => Triad::Diminished,
        _ if chord::is_minor(quality) => Triad::Minor,
        _ => Triad::Major,
    }
}

pub(crate) fn same_kind(a: Chord, b: Chord) -> bool {
    a.root == b.root && a.lowest() == b.lowest() && triad(a.quality) == triad(b.quality)
}

pub(crate) fn dominant_quality(depth: Depth) -> ChordQuality {
    if depth == Depth::Triad { ChordQuality::Major } else { ChordQuality::Dominant7 }
}

pub(crate) fn over(chord: Chord, bass: PitchClass) -> Chord {
    Chord { bass: (bass != chord.root).then_some(bass), ..chord }
}

pub(crate) fn chord_term(chord: Chord) -> Term {
    Term::Chord(chord)
}

pub(crate) fn note_term(class: PitchClass, chord: Chord) -> Term {
    Term::Note { class, over: Some(chord) }
}

pub(crate) fn notes_term(classes: Vec<PitchClass>, chord: Chord) -> Term {
    Term::Notes { classes, over: chord }
}

pub(crate) fn shared(a: Chord, b: Chord) -> Vec<PitchClass> {
    voice_leading::shared_classes(&a.pitch_classes(), &b.pitch_classes())
}

fn distance(a: PitchClass, b: PitchClass) -> i32 {
    let up = i32::from(a.above(b));
    up.min(12 - up)
}

pub(crate) fn motion(from: Chord, to: Chord) -> i32 {
    let held = from.pitch_classes();
    let upper: i32 = to
        .pitch_classes()
        .into_iter()
        .map(|class| held.iter().map(|other| distance(class, *other)).min().unwrap_or(6))
        .sum();
    upper + distance(from.lowest(), to.lowest())
}

pub(crate) struct Context {
    pub(crate) key: Key,
    pub(crate) tonal: Key,
    pub(crate) chords: Vec<Chord>,
    pub(crate) depth: Depth,
}

impl Context {
    pub(crate) fn new(key: Key, chords: Vec<Chord>) -> Self {
        let depth = suggest::depth(&chords);
        Self { key, tonal: key::harmony(key), chords, depth }
    }

    pub(crate) fn at_depth(&self, depth: Depth) -> Self {
        Self { key: self.key, tonal: self.tonal, chords: self.chords.clone(), depth }
    }

    pub(crate) fn minor(&self) -> bool {
        key::is_minor(self.key)
    }

    pub(crate) fn last(&self) -> Option<Chord> {
        self.chords.last().copied()
    }

    pub(crate) fn first(&self) -> Option<Chord> {
        self.chords.first().copied()
    }

    pub(crate) fn is_blank(&self) -> bool {
        self.chords.is_empty()
    }

    pub(crate) fn home(&self) -> Chord {
        diatonic::chord(self.tonal, Degree::First, Depth::Triad)
    }

    pub(crate) fn at(&self, semitones: u8) -> PitchClass {
        raised(self.key.tonic, semitones)
    }

    pub(crate) fn on(&self, degree: Degree) -> Chord {
        if degree == Degree::Fifth {
            return self.dominant();
        }
        diatonic::chord(self.tonal, degree, self.depth)
    }

    pub(crate) fn tonic(&self) -> Chord {
        self.on(Degree::First)
    }

    pub(crate) fn dominant(&self) -> Chord {
        Chord::new(self.at(7), dominant_quality(self.depth))
    }

    pub(crate) fn seventh_dominant(&self) -> Chord {
        Chord::new(self.at(7), ChordQuality::Dominant7)
    }

    pub(crate) fn semitones(&self, chord: Chord) -> u8 {
        chord.root.above(self.key.tonic)
    }

    pub(crate) fn degree(&self, chord: Chord) -> Option<Degree> {
        diatonic::degree(self.tonal, chord.root)
    }

    pub(crate) fn in_key(&self, chord: Chord) -> bool {
        diatonic::contains(self.key, chord)
    }

    pub(crate) fn is_tonic(&self, chord: Chord) -> bool {
        cadence::is_tonic(self.key, chord)
    }

    pub(crate) fn is_dominant(&self, chord: Chord) -> bool {
        cadence::is_dominant(self.key, chord)
    }

    pub(crate) fn function(&self, chord: Chord) -> Option<Function> {
        if chord::is_diminished(chord.quality) {
            return Some(Function::Dominant);
        }
        let function = match (self.semitones(chord), self.minor()) {
            (0, _) if chord::is_dominant(chord.quality) => Function::Predominant,
            (0, _) | (4 | 9, false) | (3 | 8, true) => Function::Tonic,
            (1 | 2 | 5, _) | (8 | 10, false) => Function::Predominant,
            (7 | 11, _) | (10, true) => Function::Dominant,
            _ => return None,
        };
        Some(function)
    }

    pub(crate) fn dominant_due(&self) -> bool {
        self.last().and_then(|last| self.function(last)) == Some(Function::Predominant)
    }

    fn room(&self) -> usize {
        PHRASE - self.chords.len() % PHRASE
    }

    pub(crate) fn fifth_above(&self, chord: Chord) -> Chord {
        match self.degree(chord) {
            Some(degree) if self.in_key(chord) || degree == Degree::First => {
                self.on(degree.above(4))
            }
            _ => suggest::dominant_of(chord, self.depth),
        }
    }

    pub(crate) fn finish(&self, formula: Vec<Chord>) -> Vec<Chord> {
        let Some(first) = formula.first().copied() else { return formula };
        let target = self.room().max(formula.len());
        let fifths: Vec<Chord> =
            std::iter::successors(Some(first), |chord| Some(self.fifth_above(*chord)))
                .skip(1)
                .take(target + PHRASE)
                .collect();
        (0..=fifths.len())
            .map(|fill| self.led_in(fifths.iter().take(fill).copied(), &formula))
            .find(|chords| chords.len() >= target)
            .unwrap_or_default()
    }

    pub(crate) fn reaches_the_phrase_end(&self, idea: &Idea) -> bool {
        match idea {
            Idea::Continuation(chords) => chords.len() >= self.room(),
            _ => true,
        }
    }

    fn led_in(&self, fifths: impl Iterator<Item = Chord>, formula: &[Chord]) -> Vec<Chord> {
        let mut lead_in: Vec<Chord> = fifths.collect();
        lead_in.reverse();
        let last = self.last();
        let mut chords: Vec<Chord> = lead_in
            .into_iter()
            .skip_while(|chord| last.is_some_and(|last| last.root == chord.root))
            .chain(formula.iter().copied())
            .collect();
        chords.dedup();
        chords
    }

    fn pulls(&self, chord: Chord) -> bool {
        self.is_dominant(chord)
            || roman::target_of(self.key, chord).is_some()
            || chord::is_dominant(chord.quality)
            || chord::is_diminished(chord.quality)
    }

    fn resolves(&self, from: Chord, to: Chord) -> bool {
        to.root == raised(from.root, 5)
            || to.root == raised(from.root, 11)
            || (chord::is_diminished(from.quality) && to.root == raised(from.root, 1))
            || cadence::between(self.key, from, to) == Some(cadence::CadenceKind::Deceptive)
    }

    fn closes(&self, chords: &[Chord]) -> bool {
        let whole: Vec<Chord> = self.chords.iter().chain(chords).copied().collect();
        let ending = match whole.as_slice() {
            [.., before, last] => Some((*before, *last)),
            _ => None,
        };
        let wrap = (self.is_blank()).then(|| chords.last().copied().zip(chords.first().copied()));
        let pair = wrap.flatten().or(ending.filter(|_| whole.len().is_multiple_of(PHRASE)));
        pair.is_some_and(|(from, to)| {
            from.root != to.root && cadence::between(self.key, from, to).is_some()
        })
    }

    pub(crate) fn fit(&self, chords: &[Chord]) -> i32 {
        let Some(first) = chords.first().copied() else { return 0 };
        let smooth =
            self.last().map_or(SMOOTHEST / 2, |last| (SMOOTHEST - 2 * motion(last, first)).max(0));
        let moves: Vec<i32> = chords
            .windows(2)
            .filter_map(|pair| match pair {
                [from, to] => Some(motion(*from, *to)),
                _ => None,
            })
            .collect();
        let count = i32::try_from(moves.len()).unwrap_or(1).max(1);
        let inner = (SMOOTHEST / 2 - moves.iter().sum::<i32>() / count).max(0);
        let pending = self
            .last()
            .filter(|last| self.pulls(*last))
            .map_or(0, |last| if self.resolves(last, first) { RESOLVES } else { -LEFT_HANGING });
        let closes = if self.closes(chords) { CLOSES } else { 0 };
        let foreign: usize =
            chords.iter().map(|chord| suggest::foreign_notes(self.key, *chord).len()).sum();
        let foreign = i32::try_from(foreign).unwrap_or(0) * FOREIGN_NOTE;
        BASE_FIT + smooth + inner + pending + closes - foreign
    }
}

pub(crate) fn why(
    text: OfferText,
    values: impl IntoIterator<Item = (Slot, Term)>,
) -> Reason<OfferText> {
    Reason::new(text, values)
}

pub(crate) fn next(chord: Chord, reason: Reason<OfferText>) -> Draft {
    Draft::new(Idea::Next(chord), reason)
}

pub(crate) fn continuation(chords: Vec<Chord>, reason: Reason<OfferText>) -> Draft {
    Draft::new(Idea::Continuation(chords), reason)
}

pub(crate) fn progression(chords: Vec<Chord>, reason: Reason<OfferText>) -> Draft {
    Draft::new(Idea::Progression(chords), reason)
}

pub(crate) fn depths() -> [Depth; 2] {
    [Depth::Triad, Depth::Seventh]
}

#[must_use]
pub(crate) fn applies(technique: Technique, context: &Context) -> bool {
    use Technique as T;
    match technique {
        T::FunctionalLoop => functional::functional_applies(context),
        T::DescendingFifths => functional::fifths_applies(context),
        T::AxisRotation => functional::axis_applies(context),
        T::TwoFiveOne => functional::two_five_one_applies(context),
        T::Turnaround => functional::turnaround_applies(context),
        T::HalfCadence => functional::half_cadence_applies(context),
        T::CadentialSixFour | T::TritoneSubstitution => context.dominant_due(),
        T::Plagal => functional::plagal_applies(context),
        T::DeceptiveCadence => functional::deceptive_applies(context),
        T::SecondaryDominant
        | T::LeadingToneChord
        | T::ChromaticMediant
        | T::HalfStepApproach
        | T::CommonTone => colour::follows_a_chord(technique, context),
        T::ParallelChords | T::PedalPoint | T::ChromaticBass | T::StepwiseBass => true,
        T::Backdoor => colour::backdoor_applies(context),
        T::BorrowedChord => colour::borrowed_applies(context),
        T::Neapolitan => colour::neapolitan_applies(context),
        T::MinorPlagal => colour::minor_plagal_applies(context),
        T::PicardyThird => colour::picardy_applies(context),
        T::AeolianCadence => colour::aeolian_applies(context),
        T::PivotModulation => context.chords.len() >= 2,
        T::AndalusianDescent => lines::andalusian_applies(context),
        T::LineCliche => lines::cliche_applies(context),
        T::SlashChord => lines::slash_applies(context),
        T::Suspension => lines::suspension_applies(context),
        T::PassingDiminished => lines::passing_applies(context),
        T::DorianVamp | T::MixolydianVamp | T::PhrygianVamp | T::LydianVamp => {
            modal::applies(technique, context)
        }
        _ => false,
    }
}

pub(crate) fn generate(technique: Technique, context: &Context) -> Vec<Draft> {
    use Technique as T;
    match technique {
        T::FunctionalLoop => functional::functional(context),
        T::DescendingFifths => functional::fifths(context),
        T::AxisRotation => functional::axis(context),
        T::TwoFiveOne => functional::two_five_one(context),
        T::Turnaround => functional::turnaround(context),
        T::HalfCadence => functional::half_cadence(context),
        T::CadentialSixFour => functional::cadential_six_four(context),
        T::Plagal => functional::plagal(context),
        T::DeceptiveCadence => functional::deceptive(context),
        T::SecondaryDominant => colour::secondary(context),
        T::LeadingToneChord => colour::leading_tone(context),
        T::TritoneSubstitution => colour::tritone(context),
        T::Backdoor => colour::backdoor(context),
        T::BorrowedChord => colour::borrowed(context),
        T::Neapolitan => colour::neapolitan(context),
        T::MinorPlagal => colour::minor_plagal(context),
        T::PicardyThird => colour::picardy(context),
        T::AeolianCadence => colour::aeolian(context),
        T::ChromaticMediant => colour::mediant(context),
        T::ParallelChords => colour::parallel(context),
        T::HalfStepApproach => colour::half_step(context),
        T::CommonTone => colour::common_tone(context),
        T::PivotModulation => colour::pivot(context),
        T::AndalusianDescent => lines::andalusian(context),
        T::PedalPoint => lines::pedal(context),
        T::LineCliche => lines::cliche(context),
        T::ChromaticBass => lines::chromatic_bass(context),
        T::StepwiseBass => lines::stepwise_bass(context),
        T::SlashChord => lines::slash(context),
        T::Suspension => lines::suspension(context),
        T::PassingDiminished => lines::passing(context),
        T::DorianVamp | T::MixolydianVamp | T::PhrygianVamp | T::LydianVamp => {
            modal::vamps(technique, context)
        }
        _ => Vec::new(),
    }
}
