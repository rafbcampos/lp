use lp_model::ChordQuality;

use super::{
    Context, Function, PHRASE, chord_term, continuation, depths, next, note_term, notes_term, over,
    progression, same_kind, shared, why,
};
use crate::chord::{Chord, Depth, Member};
use crate::diatonic::Degree;
use crate::offer::Draft;
use crate::offer::text::OfferText as O;
use crate::text::Slot;

fn predominants(context: &Context) -> [Chord; 2] {
    [context.on(Degree::Second), context.on(Degree::Fourth)]
}

fn aways(context: &Context) -> [Chord; 4] {
    [
        context.on(Degree::Sixth),
        context.on(Degree::Third),
        context.on(Degree::Fourth),
        context.on(Degree::Second),
    ]
}

pub(super) fn functional_applies(context: &Context) -> bool {
    context.last().is_none_or(|last| context.function(last).is_some())
}

pub(super) fn functional(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .flat_map(|depth| functional_loops(&context.at_depth(depth)))
            .collect();
    };
    let from = (Slot::From, chord_term(last));
    let offered: Vec<(Chord, O)> = match context.function(last) {
        Some(Function::Tonic) => {
            predominants(context).into_iter().map(|chord| (chord, O::FunctionalAway)).collect()
        }
        Some(Function::Predominant) => vec![(context.dominant(), O::FunctionalTension)],
        Some(Function::Dominant) => vec![(context.tonic(), O::FunctionalHome)],
        None => Vec::new(),
    };
    offered
        .into_iter()
        .filter(|(chord, _)| chord.root != last.root)
        .map(|(chord, text)| {
            let home =
                (text == O::FunctionalTension).then(|| (Slot::Home, chord_term(context.home())));
            let values = [from.clone(), (Slot::Chord, chord_term(chord))].into_iter().chain(home);
            next(chord, why(text, values))
        })
        .collect()
}

fn functional_loops(context: &Context) -> Vec<Draft> {
    let tonic = context.tonic();
    let dominant = context.dominant();
    let mut loops = Vec::new();
    for away in aways(context) {
        for before in predominants(context) {
            if away.root != before.root {
                loops.push((vec![tonic, away, before, dominant], before));
            }
        }
    }
    for before in predominants(context) {
        for after in [context.on(Degree::Sixth), context.on(Degree::Third)] {
            loops.push((vec![tonic, before, dominant, after], before));
        }
    }
    loops
        .into_iter()
        .map(|(chords, before)| {
            let values = [
                (Slot::Home, chord_term(context.home())),
                (Slot::Before, chord_term(before)),
                (Slot::Dominant, chord_term(dominant)),
            ];
            progression(chords, why(O::FunctionalWhole, values))
        })
        .collect()
}

fn fifths_chain(context: &Context, start: Degree, length: usize) -> Vec<Chord> {
    (0..length).map(|step| context.on(start.above(3 * step))).collect()
}

pub(super) fn fifths_applies(context: &Context) -> bool {
    context.last().is_none_or(|last| context.degree(last).is_some())
}

pub(super) fn fifths(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else {
        let starts = [Degree::Sixth, Degree::Third, Degree::First, Degree::Fourth];
        return depths()
            .into_iter()
            .flat_map(|depth| {
                let context = context.at_depth(depth);
                starts.map(|start| {
                    let chords = fifths_chain(&context, start, PHRASE);
                    let ends = chords.first().copied().zip(chords.last().copied());
                    (chords, ends, context.home())
                })
            })
            .filter_map(|(chords, ends, home)| {
                let (first, last) = ends?;
                let values = [
                    (Slot::First, chord_term(first)),
                    (Slot::Last, chord_term(last)),
                    (Slot::Home, chord_term(home)),
                ];
                Some(progression(chords, why(O::FifthsWhole, values)))
            })
            .collect();
    };
    let Some(degree) = context.degree(last) else { return Vec::new() };
    let mut drafts = Vec::new();
    let following = context.on(degree.above(3));
    let common = shared(following, last);
    if following.root != last.root && !common.is_empty() {
        let values = [
            (Slot::From, chord_term(last)),
            (Slot::Chord, chord_term(following)),
            (Slot::Shared, notes_term(common, following)),
        ];
        drafts.push(next(following, why(O::FifthsNext, values)));
    }
    let steps = (1..=PHRASE).find(|steps| degree.above(3 * steps) == Degree::First);
    if let Some(steps) = steps.filter(|steps| *steps >= 2) {
        let chain: Vec<Chord> =
            (1..=steps).map(|step| context.on(degree.above(3 * step))).collect();
        let values = [(Slot::From, chord_term(last)), (Slot::Home, chord_term(context.home()))];
        drafts.push(continuation(chain, why(O::FifthsContinue, values)));
    }
    drafts
}

fn axis_of(context: &Context) -> [Chord; 4] {
    if context.minor() {
        [
            context.tonic(),
            context.on(Degree::Sixth),
            context.on(Degree::Third),
            context.on(Degree::Seventh),
        ]
    } else {
        [context.tonic(), context.dominant(), context.on(Degree::Sixth), context.on(Degree::Fourth)]
    }
}

fn axis_position(context: &Context) -> Option<(usize, usize)> {
    let axis = axis_of(context);
    let chords = &context.chords;
    (2..=chords.len().min(PHRASE)).rev().find_map(|length| {
        let tail = chords.get(chords.len() - length..)?;
        (0..axis.len()).find_map(|start| {
            let matches = tail.iter().enumerate().all(|(offset, chord)| {
                axis.get((start + offset) % axis.len())
                    .is_some_and(|spoke| same_kind(*spoke, *chord))
            });
            matches.then_some((length, (start + length - 1) % axis.len()))
        })
    })
}

pub(super) fn axis_applies(context: &Context) -> bool {
    context.is_blank() || axis_position(context).is_some()
}

pub(super) fn axis(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .flat_map(|depth| {
                let context = context.at_depth(depth);
                let axis = axis_of(&context);
                (0..axis.len()).map(move |turn| {
                    let mut chords = axis.to_vec();
                    chords.rotate_left(turn);
                    let first = chords.first().copied().unwrap_or(context.home());
                    let values = [
                        (Slot::Home, chord_term(context.home())),
                        (Slot::First, chord_term(first)),
                    ];
                    progression(chords, why(O::AxisWhole, values))
                })
            })
            .collect();
    };
    let Some((length, position)) = axis_position(context) else { return Vec::new() };
    let axis = axis_of(context);
    let spoke = |offset: usize| axis.get((position + offset) % axis.len()).copied();
    let mut drafts = Vec::new();
    if let Some(chord) = spoke(1) {
        let values = [(Slot::From, chord_term(last)), (Slot::Chord, chord_term(chord))];
        drafts.push(next(chord, why(O::AxisNext, values)));
    }
    let rest: Vec<Chord> = (1..=PHRASE.saturating_sub(length)).filter_map(spoke).collect();
    if let (true, Some(end)) = (rest.len() >= 2, rest.last().copied()) {
        let values = [(Slot::From, chord_term(last)), (Slot::Last, chord_term(end))];
        drafts.push(continuation(rest, why(O::AxisContinue, values)));
    }
    drafts
}

pub(super) fn two_five_one_applies(context: &Context) -> bool {
    context.last().is_some_and(|last| !context.is_dominant(last))
}

pub(super) fn two_five_one(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let two = context.on(Degree::Second);
    let formula = if same_kind(two, last) || last.root == two.root {
        vec![context.dominant(), context.tonic()]
    } else {
        vec![two, context.dominant(), context.tonic()]
    };
    let lead = formula.first().copied().unwrap_or(two);
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(lead)),
        (Slot::Dominant, chord_term(context.dominant())),
        (Slot::Home, chord_term(context.home())),
    ];
    vec![continuation(context.finish(formula), why(O::TwoFiveOneContinue, values))]
}

pub(super) fn turnaround_applies(context: &Context) -> bool {
    context.chords.len() >= 2 && context.first().is_some_and(|first| context.is_tonic(first))
}

pub(super) fn turnaround(context: &Context) -> Vec<Draft> {
    let (Some(first), Some(last)) = (context.first(), context.last()) else { return Vec::new() };
    let dominant = context.seventh_dominant();
    let two = context.on(Degree::Second);
    let six = context.on(Degree::Sixth);
    let applied_six = crate::suggest::dominant_of(two, Depth::Seventh);
    let mut forms: Vec<Vec<Chord>> = vec![vec![two, dominant], vec![six, two, dominant]];
    if crate::chord::is_diminished(two.quality) {
        forms.push(vec![context.on(Degree::Fourth), dominant]);
        forms.push(vec![context.on(Degree::Third), six, two, dominant]);
    } else {
        forms.push(vec![applied_six, two, dominant]);
        forms.push(vec![context.on(Degree::Third), applied_six, two, dominant]);
    }
    forms
        .into_iter()
        .filter(|form| form.first().is_some_and(|lead| lead.root != last.root))
        .map(|form| {
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Dominant, chord_term(dominant)),
                (Slot::First, chord_term(first)),
            ];
            continuation(context.finish(form), why(O::TurnaroundContinue, values))
        })
        .collect()
}

pub(super) fn half_cadence_applies(context: &Context) -> bool {
    context.last().is_some_and(|last| !context.is_dominant(last))
}

pub(super) fn half_cadence(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let dominant = context.dominant();
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Dominant, chord_term(dominant)),
        (Slot::Home, chord_term(context.home())),
    ];
    vec![continuation(context.finish(vec![dominant]), why(O::HalfCadenceContinue, values))]
}

pub(super) fn cadential_six_four(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let home = context.home();
    let Some(fifth) = home.tone(Member::Fifth) else { return Vec::new() };
    let six_four = over(home, fifth);
    let dominant = context.dominant();
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(six_four)),
        (Slot::Dominant, chord_term(dominant)),
    ];
    let chords = vec![six_four, dominant, context.tonic()];
    vec![continuation(chords, why(O::CadentialContinue, values))]
}

fn subdominant(context: &Context) -> Chord {
    context.on(Degree::Fourth)
}

fn is_subdominant(context: &Context, chord: Chord) -> bool {
    context.semitones(chord) == 5
        && chord.bass.is_none()
        && !matches!(chord.quality, ChordQuality::Dominant7 | ChordQuality::Dominant9)
}

pub(super) fn plagal_applies(context: &Context) -> bool {
    context.last().is_none_or(|last| context.is_tonic(last) || is_subdominant(context, last))
}

pub(super) fn plagal(context: &Context) -> Vec<Draft> {
    let tonic_note = context.key.tonic;
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .map(|depth| {
                let context = context.at_depth(depth);
                let four = subdominant(&context);
                let values =
                    [(Slot::Home, chord_term(context.home())), (Slot::Chord, chord_term(four))];
                progression(vec![context.tonic(), four], why(O::PlagalWhole, values))
            })
            .collect();
    };
    let four = subdominant(context);
    let from = (Slot::From, chord_term(last));
    let mut drafts = Vec::new();
    if is_subdominant(context, last) {
        let tonic = context.tonic();
        let values = [
            from.clone(),
            (Slot::Chord, chord_term(tonic)),
            (Slot::Note, note_term(tonic_note, last)),
        ];
        drafts.push(next(tonic, why(O::PlagalHome, values)));
    } else {
        let values = [
            from.clone(),
            (Slot::Chord, chord_term(four)),
            (Slot::Note, note_term(tonic_note, four)),
        ];
        drafts.push(next(four, why(O::PlagalAway, values)));
        let values = [
            from,
            (Slot::Chord, chord_term(four)),
            (Slot::Home, chord_term(context.home())),
            (Slot::Note, note_term(tonic_note, four)),
        ];
        drafts.push(continuation(
            context.finish(vec![four, context.tonic()]),
            why(O::PlagalContinue, values),
        ));
    }
    drafts
}

pub(super) fn deceptive_applies(context: &Context) -> bool {
    context.last().is_some_and(|last| context.is_dominant(last)) || context.dominant_due()
}

pub(super) fn deceptive(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let six = context.on(Degree::Sixth);
    let home = (Slot::Home, chord_term(context.home()));
    if context.is_dominant(last) {
        let values = [(Slot::From, chord_term(last)), (Slot::Chord, chord_term(six)), home];
        return vec![next(six, why(O::DeceptiveNext, values))];
    }
    let dominant = context.dominant();
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Dominant, chord_term(dominant)),
        (Slot::Chord, chord_term(six)),
        home,
    ];
    vec![continuation(context.finish(vec![dominant, six]), why(O::DeceptiveContinue, values))]
}
