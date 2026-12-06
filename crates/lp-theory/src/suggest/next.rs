use lp_model::{ChordQuality, Key, PitchClass, ScaleId};

use super::{Suggestion, foreign_notes, plain_note};
use crate::cadence::{self, CadenceKind};
use crate::chord::{self, Chord, Depth};
use crate::diatonic::{self, Degree};
use crate::progression::{self, RootMotion};
use crate::rng::Rng;
use crate::roman::{self, Numeral};
use crate::text::{Reason, Slot, Term, TextKey};
use crate::{key, raised, region, voice_leading};

const PHRASE_CHORDS: usize = 4;
const OFFERS_PER_COLOUR: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextChord {
    pub chord: Chord,
    pub numeral: Numeral,
    pub motion: Option<RootMotion>,
    pub cadence: Option<CadenceKind>,
    pub colour: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Diatonic,
    Borrowed,
    SecondaryDominant { target: Chord },
    RaisedSeventh,
}

#[derive(Debug, Clone, Copy)]
struct Candidate {
    chord: Chord,
    source: Source,
}

pub(crate) fn depth(chords: &[Chord]) -> Depth {
    let share = |depth| chords.iter().filter(|chord| chord.depth() >= depth).count() * 2;
    [Depth::Ninth, Depth::Seventh]
        .into_iter()
        .find(|depth| share(*depth) > chords.len())
        .unwrap_or(Depth::Triad)
}

pub(crate) fn dominant_of(target: Chord, depth: Depth) -> Chord {
    let quality = match depth {
        Depth::Triad => ChordQuality::Major,
        Depth::Ninth if !chord::is_minor(target.quality) => ChordQuality::Dominant9,
        Depth::Seventh | Depth::Ninth => ChordQuality::Dominant7,
    };
    Chord::new(raised(target.root, 7), quality)
}

pub(crate) fn borrowed(home: Key, depth: Depth) -> Vec<Chord> {
    let from = |scale, degrees: &[Degree]| -> Vec<Chord> {
        let parallel = Key { scale, ..home };
        degrees.iter().map(|degree| diatonic::chord(parallel, *degree, depth)).collect()
    };
    if key::is_minor(home) {
        let mut chords = from(ScaleId::Dorian, &[Degree::Fourth]);
        chords.extend(from(ScaleId::Phrygian, &[Degree::Second]));
        chords
    } else {
        from(
            ScaleId::NaturalMinor,
            &[Degree::Fourth, Degree::Sixth, Degree::Seventh, Degree::Third],
        )
    }
}

fn candidates(home: Key, chords: &[Chord]) -> Vec<Candidate> {
    let depth = depth(chords);
    let mut list: Vec<Candidate> = diatonic::chords(home, depth)
        .into_iter()
        .map(|d| Candidate { chord: d.chord, source: Source::Diatonic })
        .collect();
    let mut add = |chord: Chord, source| {
        if !diatonic::contains(home, chord) && list.iter().all(|c| c.chord != chord) {
            list.push(Candidate { chord, source });
        }
    };
    if key::is_minor(home) {
        let tonic = diatonic::chord(home, Degree::First, Depth::Triad);
        add(dominant_of(tonic, depth), Source::RaisedSeventh);
    }
    for chord in borrowed(home, depth) {
        add(chord, Source::Borrowed);
    }
    for pair in region::secondary_dominants(home) {
        let target = pair.target;
        add(dominant_of(target, depth), Source::SecondaryDominant { target });
    }
    list
}

fn note_over(chord: Chord, class: PitchClass) -> Term {
    Term::Note { class, over: Some(chord) }
}

struct Context<'a> {
    home: Key,
    chords: &'a [Chord],
    last: Option<Chord>,
}

impl Context<'_> {
    fn closes_phrase(&self) -> bool {
        self.chords.len() % PHRASE_CHORDS == PHRASE_CHORDS - 1
    }

    fn pending_target(&self) -> Option<Chord> {
        self.last.and_then(|last| roman::target_of(self.home, last))
    }

    fn resolves_secondary(&self, chord: Chord) -> bool {
        self.pending_target().is_some_and(|target| target.root == chord.root)
    }

    fn cadence(&self, chord: Chord) -> Option<CadenceKind> {
        self.last.and_then(|last| cadence::between(self.home, last, chord))
    }

    fn is_allowed(&self, candidate: Candidate) -> bool {
        self.last.is_none_or(|last| {
            let same_root = last.root == candidate.chord.root;
            !same_root || (candidate.source != Source::Diatonic && last != candidate.chord)
        })
    }

    fn score(&self, candidate: Candidate) -> i32 {
        let chord = candidate.chord;
        let motion = match self.last.map(|last| progression::classify(self.home, last, chord)) {
            None if candidate.source != Source::Diatonic => -60,
            None if cadence::is_tonic(self.home, chord) => 100,
            None => 0,
            Some(RootMotion::Repeat) => 25,
            Some(RootMotion::FourthUp) => 42,
            Some(RootMotion::ThirdDown) => 36,
            Some(RootMotion::SecondUp) => 30,
            Some(RootMotion::SecondDown) => 26,
            Some(RootMotion::FifthUp) => 20,
            Some(RootMotion::ThirdUp) => 14,
            Some(RootMotion::Tritone) => 6,
        };
        let cadence = match self.cadence(chord) {
            Some(CadenceKind::Authentic) => 60,
            Some(CadenceKind::Modal) => 40,
            Some(CadenceKind::Plagal) => 24,
            Some(CadenceKind::Deceptive) => 22,
            Some(CadenceKind::Half) | None => 0,
        };
        let resolution = if self.resolves_secondary(chord) {
            90
        } else if self.pending_target().is_some() {
            -20
        } else {
            0
        };
        let returns = if !self.closes_phrase() {
            0
        } else if cadence::is_dominant(self.home, chord) {
            30
        } else if key::is_minor(self.home) && chord.root.above(self.home.tonic) == 10 {
            22
        } else {
            0
        };
        let recent = self
            .chords
            .iter()
            .rev()
            .skip_while(|other| Some(other.root) == self.last.map(|l| l.root))
            .take(PHRASE_CHORDS - 2);
        let heard = recent.filter(|other| other.root == chord.root).count();
        let staleness = if heard > 0 && cadence == 0 { -18 } else { 0 };
        let quality = match chord.quality {
            ChordQuality::Augmented => -45,
            _ if chord::is_diminished(chord.quality) => -35,
            _ => 0,
        };
        let colour = match candidate.source {
            Source::Diatonic | Source::RaisedSeventh => 0,
            Source::SecondaryDominant { target }
                if self.last.is_some_and(|l| l.root == target.root) =>
            {
                -24
            }
            Source::SecondaryDominant { .. } => -10,
            Source::Borrowed => -12,
        };
        motion + cadence + resolution + returns + staleness + quality + colour
    }

    fn reason(&self, candidate: Candidate) -> Reason {
        let chord = candidate.chord;
        match candidate.source {
            Source::Borrowed => self.borrowed_reason(chord),
            Source::SecondaryDominant { target } => self.applied_reason(chord, target),
            Source::RaisedSeventh if foreign_notes(self.home, chord).len() > 1 => {
                self.applied_reason(chord, self.tonic_chord())
            }
            Source::RaisedSeventh => Reason::new(
                TextKey::NextRaisedSeventh,
                [
                    (Slot::Chord, Term::Chord(chord)),
                    (Slot::Target, Term::Chord(self.tonic_chord())),
                    (Slot::Note, note_over(chord, raised(self.home.tonic, 11))),
                    (Slot::Plain, note_over(chord, raised(self.home.tonic, 10))),
                ],
            ),
            Source::Diatonic => self.diatonic_reason(chord),
        }
    }

    fn borrowed_reason(&self, chord: Chord) -> Reason {
        let named = (Slot::Chord, Term::Chord(chord));
        let foreign = foreign_notes(self.home, chord);
        let plain: Vec<PitchClass> = foreign
            .iter()
            .filter_map(|class| plain_note(key::harmony(self.home), chord, *class))
            .collect();
        let (&[note], &[replaced]) = (foreign.as_slice(), plain.as_slice()) else {
            let notes = |classes| Term::Notes { classes, over: chord };
            let values = [named, (Slot::Note, notes(foreign)), (Slot::Plain, notes(plain))];
            return Reason::new(TextKey::NextBorrowedSeveral, values);
        };
        let values =
            [(Slot::Note, note_over(chord, note)), (Slot::Plain, note_over(chord, replaced))];
        match self.last.filter(|last| last.contains(replaced)) {
            Some(last) => Reason::new(
                TextKey::NextBorrowedChromatic,
                [(Slot::From, Term::Chord(last)), named].into_iter().chain(values),
            ),
            None => Reason::new(TextKey::NextBorrowed, [named].into_iter().chain(values)),
        }
    }

    fn applied_reason(&self, chord: Chord, target: Chord) -> Reason {
        let foreign = foreign_notes(self.home, chord);
        let leading = raised(target.root, 11);
        let named = (Slot::Chord, Term::Chord(chord));
        let goal = (Slot::Target, Term::Chord(target));
        match foreign.as_slice() {
            [note] if *note == leading => Reason::new(
                TextKey::NextSecondaryDominant,
                [named, goal, (Slot::Note, note_over(chord, leading))],
            ),
            [note] if *note == raised(target.root, 5) => Reason::new(
                TextKey::NextSecondaryDominantSeventh,
                [named, goal, (Slot::Note, note_over(chord, *note))],
            ),
            _ => Reason::new(
                TextKey::NextSecondaryDominantSeveral,
                [
                    named,
                    goal,
                    (Slot::Note, note_over(chord, leading)),
                    (Slot::Foreign, Term::Notes { classes: foreign, over: chord }),
                ],
            ),
        }
    }

    fn tonic_chord(&self) -> Chord {
        diatonic::chord(self.home, Degree::First, Depth::Triad)
    }

    fn diatonic_reason(&self, chord: Chord) -> Reason {
        let named = (Slot::Chord, Term::Chord(chord));
        let Some(last) = self.last else {
            let key = if cadence::is_tonic(self.home, chord) {
                TextKey::NextOpensAtHome
            } else {
                TextKey::NextOpensAway
            };
            return Reason::new(key, [named]);
        };
        let from = (Slot::From, Term::Chord(last));
        let leading = |target: PitchClass, over| {
            (Slot::Note, Term::Note { class: raised(target, 11), over: Some(over) })
        };
        if self.resolves_secondary(chord) {
            return Reason::new(
                TextKey::NextResolvesSecondary,
                [from, named, leading(chord.root, last)],
            );
        }
        match self.cadence(chord) {
            Some(CadenceKind::Authentic) if cadence::is_leading_chord(self.home, last) => {
                let root = (Slot::Note, note_over(last, last.root));
                return Reason::new(TextKey::NextResolvesLeadingChord, [from, named, root]);
            }
            Some(CadenceKind::Authentic) => {
                return Reason::new(
                    TextKey::NextResolvesDominant,
                    [from, named, leading(chord.root, last)],
                );
            }
            Some(CadenceKind::Deceptive) => {
                let home = (Slot::Target, Term::Chord(self.tonic_chord()));
                return Reason::new(TextKey::NextDeceptive, [from, named, home]);
            }
            Some(CadenceKind::Plagal) => return Reason::new(TextKey::NextPlagal, [from, named]),
            Some(CadenceKind::Modal) => {
                return Reason::new(TextKey::NextModalReturn, [from, named]);
            }
            Some(CadenceKind::Half) | None => {}
        }
        if self.closes_phrase() && cadence::is_dominant(self.home, chord) {
            let note = leading(self.home.tonic, chord);
            let first = self.chords.first().filter(|c| cadence::is_tonic(self.home, **c));
            return match first {
                Some(first) => Reason::new(
                    TextKey::NextLeadsBack,
                    [from, named, (Slot::First, Term::Chord(*first)), note],
                ),
                None => Reason::new(TextKey::NextHalfway, [from, named, note]),
            };
        }
        self.motion_reason(last, chord)
    }

    fn motion_reason(&self, last: Chord, chord: Chord) -> Reason {
        let motion = progression::classify(self.home, last, chord);
        let softened = progression::softened(last, chord).is_some();
        let classes = voice_leading::shared_classes(&chord.pitch_classes(), &last.pitch_classes());
        let overlaps = !classes.is_empty();
        let key = match (motion, overlaps) {
            (RootMotion::Repeat, _) => return motion.reason(last, chord),
            (RootMotion::FourthUp, true) => TextKey::NextFourthUpShared,
            (RootMotion::FourthUp, false) => TextKey::NextFourthUp,
            (RootMotion::ThirdDown, true) => TextKey::NextThirdDownShared,
            (RootMotion::ThirdDown, false) => TextKey::NextThirdDown,
            (RootMotion::FifthUp, true) => TextKey::NextFifthUpShared,
            (RootMotion::FifthUp, false) => TextKey::NextFifthUp,
            (RootMotion::ThirdUp, true) => TextKey::NextThirdUpShared,
            (RootMotion::ThirdUp, false) => TextKey::NextThirdUp,
            (RootMotion::Tritone, _) => TextKey::NextTritone,
            (RootMotion::SecondUp, _) if softened => TextKey::NextSecondUpShared,
            (RootMotion::SecondDown, _) if softened => TextKey::NextSecondDownShared,
            (RootMotion::SecondUp, _) => TextKey::NextSecondUp,
            (RootMotion::SecondDown, _) => TextKey::NextSecondDown,
        };
        let shared = key
            .slots()
            .contains(&Slot::Shared)
            .then_some((Slot::Shared, Term::Notes { classes, over: chord }));
        let ends = [(Slot::From, Term::Chord(last)), (Slot::Chord, Term::Chord(chord))];
        Reason::new(key, ends.into_iter().chain(shared))
    }

    fn suggestion(&self, candidate: Candidate) -> Suggestion<NextChord> {
        let chord = candidate.chord;
        let numeral = match candidate.source {
            Source::SecondaryDominant { target } => Numeral::applied(self.home, chord, target),
            _ => Numeral::of(self.home, chord),
        };
        Suggestion {
            value: NextChord {
                chord,
                numeral,
                motion: self.last.map(|last| progression::classify(self.home, last, chord)),
                cadence: self.cadence(chord),
                colour: candidate.source != Source::Diatonic,
            },
            reason: self.reason(candidate),
        }
    }
}

fn same_colour(a: Chord, b: Chord) -> bool {
    let within = |inner: Chord, outer: Chord| {
        inner.pitch_classes().into_iter().all(|class| outer.contains(class))
    };
    a.root == b.root && (within(a, b) || within(b, a))
}

#[must_use]
pub fn next_chords(
    home: Key,
    chords: &[Chord],
    count: usize,
    seed: u32,
) -> Vec<Suggestion<NextChord>> {
    let mut rng = Rng::new(seed);
    let context = Context { home, chords, last: chords.last().copied() };
    let mut ranked: Vec<(i32, Candidate)> = candidates(home, chords)
        .into_iter()
        .filter(|candidate| context.is_allowed(*candidate))
        .map(|candidate| {
            let jitter = i32::try_from(rng.below(8)).unwrap_or(0);
            (context.score(candidate) + jitter, candidate)
        })
        .collect();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let mut distinct: Vec<(i32, Candidate)> = Vec::new();
    for (score, candidate) in ranked {
        if distinct.iter().all(|(_, kept)| !same_colour(kept.chord, candidate.chord)) {
            distinct.push((score, candidate));
        }
    }
    let (plain, colour): (Vec<_>, Vec<_>) =
        distinct.into_iter().partition(|(_, c)| c.source == Source::Diatonic);
    let most_colours = (count / 2).min(colour.len());
    let fewest_colours = (count / OFFERS_PER_COLOUR).min(colour.len());
    let plain_wanted = count.saturating_sub(fewest_colours);
    let worst_plain = plain.get(plain_wanted.saturating_sub(1)).map(|(score, _)| *score);
    let strong = colour.iter().filter(|(score, _)| Some(*score) > worst_plain).count();
    let spare = count.saturating_sub(plain.len()).min(colour.len());
    let colours = strong.clamp(fewest_colours, most_colours).max(spare);
    let plains = count.saturating_sub(colours);
    let mut offers: Vec<(i32, Candidate)> =
        plain.into_iter().take(plains).chain(colour.into_iter().take(colours)).collect();
    offers.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    offers.into_iter().map(|(_, candidate)| context.suggestion(candidate)).collect()
}
