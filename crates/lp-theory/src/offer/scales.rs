use lp_model::{Key, PitchClass, ScaleId};

use super::harmony::{chord_term, notes_term};
use super::technique::{Spice, Technique};
use super::text::OfferText as O;
use super::{Draft, Idea, Written};
use crate::chord::{Chord, Depth};
use crate::diatonic::{self, Degree};
use crate::region::{self, Relation};
use crate::text::{Reason, Slot};
use crate::{key, scale};

const FIT: i32 = 40;
const KEPT_CHORD: i32 = 6;
const CLASHING_CHORD: i32 = 10;

fn mood(scale: ScaleId) -> Option<O> {
    let text = match scale {
        ScaleId::Lydian => O::MoodLydian,
        ScaleId::Major => O::MoodMajor,
        ScaleId::MajorPentatonic => O::MoodMajorPentatonic,
        ScaleId::Mixolydian => O::MoodMixolydian,
        ScaleId::Dorian => O::MoodDorian,
        ScaleId::MinorPentatonic => O::MoodMinorPentatonic,
        ScaleId::HarmonicMinor => O::MoodHarmonicMinor,
        ScaleId::NaturalMinor => O::MoodNaturalMinor,
        ScaleId::Phrygian => O::MoodPhrygian,
        ScaleId::Chromatic => return None,
    };
    Some(text)
}

fn relation_text(relation: Relation) -> O {
    match relation {
        Relation::Relative => O::KeyRelative,
        Relation::Dominant => O::KeyDominant,
        Relation::Subdominant => O::KeySubdominant,
        Relation::Parallel => O::KeyParallel,
        Relation::RelativeOfDominant => O::KeyRelativeOfDominant,
        Relation::RelativeOfSubdominant => O::KeyRelativeOfSubdominant,
    }
}

fn tonic_chord(key: Key) -> Chord {
    diatonic::chord(key::harmony(key), Degree::First, Depth::Triad)
}

fn clashes(written: &Written, target: Key) -> usize {
    let fits = |chord: Chord| diatonic::contains(target, chord);
    written.spans.iter().filter(|span| !fits(span.chord)).count()
}

fn heat(clashing: usize) -> Spice {
    match clashing {
        0 => Spice::Safe,
        1 => Spice::Warm,
        2 => Spice::Bold,
        _ => Spice::Surprising,
    }
}

fn fit(written: &Written, clashing: usize) -> i32 {
    let kept = written.spans.len().saturating_sub(clashing);
    let as_number = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
    FIT + KEPT_CHORD * as_number(kept) - CLASHING_CHORD * as_number(clashing)
}

fn difference(of: Key, without: Key) -> Vec<PitchClass> {
    key::pitch_classes(of)
        .into_iter()
        .filter(|class| !key::contains_class(without, *class))
        .collect()
}

fn parallel_modes(written: &Written) -> Vec<(Draft, i32)> {
    let current = key::harmony(written.key);
    let home = tonic_chord(written.key);
    scale::BRIGHTEST_FIRST
        .into_iter()
        .filter(|scale| *scale != written.key.scale)
        .filter_map(|scale| {
            let target = Key { tonic: written.key.tonic, scale };
            let text = mood(scale)?;
            let pentatonic = key::pitch_classes(target).len() < key::pitch_classes(current).len();
            let values = if pentatonic {
                let left_out = difference(current, target);
                let subset = difference(target, current).is_empty();
                (subset && !left_out.is_empty()).then(|| {
                    vec![(Slot::Home, chord_term(home)), (Slot::Plain, notes_term(left_out, home))]
                })?
            } else {
                let added = difference(target, current);
                let replaced = difference(current, target);
                (!added.is_empty()).then(|| {
                    vec![
                        (Slot::Home, chord_term(home)),
                        (Slot::Note, notes_term(added, tonic_chord(target))),
                        (Slot::Plain, notes_term(replaced, home)),
                    ]
                })?
            };
            let clashing = clashes(written, target);
            let draft =
                Draft::new(Idea::Scale(target), Reason::new(text, values)).spiced(heat(clashing));
            Some((draft, fit(written, clashing)))
        })
        .collect()
}

fn related_keys(written: &Written) -> Vec<(Draft, i32)> {
    let home = tonic_chord(written.key);
    region::related(written.key)
        .into_iter()
        .map(|region| {
            let values = [
                (Slot::Home, chord_term(home)),
                (Slot::Target, chord_term(tonic_chord(region.key))),
            ];
            let clashing = clashes(written, region.key);
            let draft = Draft::new(
                Idea::Scale(region.key),
                Reason::new(relation_text(region.relation), values),
            )
            .spiced(heat(clashing).hotter());
            (draft, fit(written, clashing))
        })
        .collect()
}

pub(super) fn generate(technique: Technique, written: &Written) -> Vec<(Draft, i32)> {
    match technique {
        Technique::ParallelMode => parallel_modes(written),
        Technique::RelatedKey => related_keys(written),
        _ => Vec::new(),
    }
}
