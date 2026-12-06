use lp_model::{ChordQuality, PitchClass};

use super::{
    Context, Function, Triad, chord_term, continuation, depths, next, note_term, notes_term, over,
    progression, same_kind, shared, triad, why,
};
use crate::chord::{self, Chord, Depth};
use crate::diatonic::{self, Degree};
use crate::offer::Draft;
use crate::offer::technique::Technique;
use crate::offer::text::OfferText as O;
use crate::text::Slot;
use crate::{key, raised, region, roman, suggest};

pub(super) fn follows_a_chord(technique: Technique, context: &Context) -> bool {
    let Some(last) = context.last() else { return false };
    match technique {
        Technique::ChromaticMediant => {
            last.bass.is_none() && matches!(triad(last.quality), Triad::Major | Triad::Minor)
        }
        _ => true,
    }
}

fn targets(context: &Context) -> Vec<Chord> {
    region::secondary_dominants(context.key)
        .into_iter()
        .map(|pair| pair.target)
        .chain(
            diatonic::chords(context.tonal, Depth::Triad)
                .into_iter()
                .map(|d| d.chord)
                .filter(|chord| matches!(chord.quality, ChordQuality::Major | ChordQuality::Minor)),
        )
        .fold(Vec::new(), |mut kept, chord| {
            if kept.iter().all(|other: &Chord| other.root != chord.root) {
                kept.push(chord);
            }
            kept
        })
}

fn at_depth(context: &Context, chord: Chord) -> Chord {
    match context.degree(chord) {
        Some(degree) if diatonic::contains(context.tonal, chord) => context.on(degree),
        _ => chord,
    }
}

pub(super) fn secondary(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let from = (Slot::From, chord_term(last));
    if let Some(target) = roman::target_of(context.key, last) {
        let target = at_depth(context, target);
        let values = [
            from,
            (Slot::Chord, chord_term(target)),
            (Slot::Note, note_term(raised(target.root, 11), last)),
        ];
        return vec![next(target, why(O::SecondaryResolve, values))];
    }
    let mut drafts = Vec::new();
    for pair in region::secondary_dominants(context.key) {
        let target = at_depth(context, pair.target);
        let dominant = suggest::dominant_of(pair.target, context.depth);
        if dominant.root == last.root || target.root == last.root {
            continue;
        }
        let values = [
            from.clone(),
            (Slot::Chord, chord_term(dominant)),
            (Slot::Target, chord_term(target)),
            (Slot::Note, note_term(raised(target.root, 11), dominant)),
        ];
        drafts.push(next(dominant, why(O::SecondaryNext, values)));
        let values =
            [from.clone(), (Slot::Chord, chord_term(dominant)), (Slot::Target, chord_term(target))];
        drafts.push(continuation(
            context.finish(vec![dominant, target]),
            why(O::SecondaryContinue, values),
        ));
    }
    drafts
}

pub(super) fn leading_tone(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let from = (Slot::From, chord_term(last));
    targets(context)
        .into_iter()
        .map(|target| at_depth(context, target))
        .map(|target| (Chord::new(raised(target.root, 11), ChordQuality::Diminished7), target))
        .filter(|(leading, target)| target.root != last.root && leading.root != last.root)
        .flat_map(|(leading, target)| {
            let values = [
                from.clone(),
                (Slot::Chord, chord_term(leading)),
                (Slot::Target, chord_term(target)),
                (Slot::Note, note_term(leading.root, leading)),
            ];
            let one = next(leading, why(O::LeadingToneNext, values));
            let values = [
                from.clone(),
                (Slot::Chord, chord_term(leading)),
                (Slot::Target, chord_term(target)),
            ];
            let both = continuation(
                context.finish(vec![leading, target]),
                why(O::LeadingToneContinue, values),
            );
            [one, both]
        })
        .collect()
}

pub(crate) fn tritone_substitute(dominant: Chord) -> Chord {
    Chord::new(raised(dominant.root, 6), ChordQuality::Dominant7)
}

pub(super) fn tritone(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let stands = context.seventh_dominant();
    let substitute = tritone_substitute(stands);
    let common: Vec<PitchClass> =
        stands.pitch_classes().into_iter().filter(|class| substitute.contains(*class)).collect();
    let values = || {
        [
            (Slot::From, chord_term(last)),
            (Slot::Chord, chord_term(substitute)),
            (Slot::Stands, chord_term(stands)),
            (Slot::Shared, notes_term(common.clone(), stands)),
            (Slot::Home, chord_term(context.home())),
        ]
    };
    vec![
        next(substitute, why(O::TritoneNext, values())),
        continuation(
            context.finish(vec![substitute, context.tonic()]),
            why(O::TritoneContinue, values()),
        ),
    ]
}

pub(super) fn backdoor_applies(context: &Context) -> bool {
    !context.minor()
        && context
            .last()
            .is_some_and(|last| matches!(context.semitones(last), 0 | 2 | 5) && last.bass.is_none())
}

pub(super) fn backdoor(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let four_quality =
        if context.depth == Depth::Triad { ChordQuality::Minor } else { ChordQuality::Minor7 };
    let four = Chord::new(context.at(5), four_quality);
    let seven = Chord::new(context.at(10), ChordQuality::Dominant7);
    let home = (Slot::Home, chord_term(context.home()));
    let from = (Slot::From, chord_term(last));
    let climbs = (Slot::Note, note_term(seven.root, seven));
    let mut drafts = Vec::new();
    let formula = if same_kind(last, four) {
        let values = [from.clone(), (Slot::Chord, chord_term(seven)), climbs.clone(), home.clone()];
        drafts.push(next(seven, why(O::BackdoorSeven, values)));
        vec![seven, context.tonic()]
    } else {
        let values = [from.clone(), (Slot::Chord, chord_term(four)), home.clone()];
        drafts.push(next(four, why(O::BackdoorFour, values)));
        vec![four, seven, context.tonic()]
    };
    let values = [from, (Slot::Chord, chord_term(seven)), climbs, home];
    drafts.push(continuation(context.finish(formula), why(O::BackdoorContinue, values)));
    drafts
}

pub(super) fn borrowed_applies(_context: &Context) -> bool {
    true
}

fn altered(context: &Context, chord: Chord) -> Option<(Vec<PitchClass>, Vec<PitchClass>)> {
    let foreign = suggest::foreign_notes(context.key, chord);
    let plain: Vec<PitchClass> = foreign
        .iter()
        .filter_map(|class| suggest::plain_note(key::harmony(context.key), chord, *class))
        .collect();
    (!foreign.is_empty() && plain.len() == foreign.len()).then_some((foreign, plain))
}

pub(super) fn borrowed(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .flat_map(|depth| {
                let context = context.at_depth(depth);
                suggest::borrowed(context.tonal, depth)
                    .into_iter()
                    .filter(|chord| !context.in_key(*chord))
                    .filter_map(|chord| {
                        let (foreign, plain) = altered(&context, chord)?;
                        let before = if chord.root == context.on(Degree::Fourth).root {
                            context.on(Degree::Second)
                        } else {
                            context.on(Degree::Fourth)
                        };
                        let chords = vec![context.tonic(), chord, before, context.dominant()];
                        let values = [
                            (Slot::Home, chord_term(context.home())),
                            (Slot::Chord, chord_term(chord)),
                            (Slot::Note, notes_term(foreign, chord)),
                            (Slot::Plain, notes_term(plain, chord)),
                        ];
                        Some(progression(chords, why(O::BorrowedWhole, values)))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
    };
    suggest::borrowed(context.tonal, context.depth)
        .into_iter()
        .filter(|chord| !context.in_key(*chord) && chord.root != last.root)
        .filter_map(|chord| {
            let (foreign, plain) = altered(context, chord)?;
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(chord)),
                (Slot::Note, notes_term(foreign, chord)),
                (Slot::Plain, notes_term(plain, chord)),
            ];
            Some(next(chord, why(O::BorrowedNext, values)))
        })
        .collect()
}

pub(super) fn neapolitan_applies(context: &Context) -> bool {
    context.last().is_some_and(|last| {
        context.is_tonic(last)
            || (context.function(last) == Some(Function::Predominant)
                && context.semitones(last) != 1)
    })
}

pub(super) fn neapolitan(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let sixth = over(Chord::new(context.at(1), ChordQuality::Major), context.at(5));
    let dominant = context.dominant();
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(sixth)),
        (Slot::Note, note_term(context.at(5), sixth)),
        (Slot::Dominant, chord_term(dominant)),
    ];
    let one = next(sixth, why(O::NeapolitanNext, values));
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(sixth)),
        (Slot::Dominant, chord_term(dominant)),
        (Slot::Home, chord_term(context.home())),
    ];
    let whole = context.finish(vec![sixth, dominant, context.tonic()]);
    vec![one, continuation(whole, why(O::NeapolitanContinue, values))]
}

pub(super) fn minor_plagal_applies(context: &Context) -> bool {
    !context.minor()
        && context.last().is_none_or(|last| {
            matches!(context.semitones(last), 0 | 5)
                && chord::has_major_third(last.quality)
                && last.bass.is_none()
        })
}

pub(super) fn minor_plagal(context: &Context) -> Vec<Draft> {
    let darker = |context: &Context| {
        let quality =
            if context.depth == Depth::Triad { ChordQuality::Minor } else { ChordQuality::Minor7 };
        Chord::new(context.at(5), quality)
    };
    let (note, plain) = (context.at(8), context.at(9));
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .map(|depth| {
                let context = context.at_depth(depth);
                let four = darker(&context);
                let chords =
                    vec![context.tonic(), context.on(Degree::Fourth), four, context.tonic()];
                let values = [
                    (Slot::Home, chord_term(context.home())),
                    (Slot::Chord, chord_term(four)),
                    (Slot::Note, note_term(note, four)),
                    (Slot::Plain, note_term(plain, four)),
                ];
                progression(chords, why(O::MinorPlagalWhole, values))
            })
            .collect();
    };
    let four = darker(context);
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(four)),
        (Slot::Note, note_term(note, four)),
        (Slot::Plain, note_term(plain, four)),
    ];
    let one = next(four, why(O::MinorPlagalNext, values));
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(four)),
        (Slot::Note, note_term(note, four)),
        (Slot::Home, chord_term(context.home())),
    ];
    vec![
        one,
        continuation(
            context.finish(vec![four, context.tonic()]),
            why(O::MinorPlagalContinue, values),
        ),
    ]
}

pub(super) fn picardy_applies(context: &Context) -> bool {
    context.minor()
        && context.last().is_some_and(|last| {
            context.is_dominant(last) || matches!(context.semitones(last), 5 | 10)
        })
}

pub(super) fn picardy(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let bright = Chord::new(context.key.tonic, ChordQuality::Major);
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(bright)),
        (Slot::Note, note_term(context.at(4), bright)),
        (Slot::Plain, note_term(context.at(3), bright)),
    ];
    vec![next(bright, why(O::PicardyNext, values))]
}

fn aeolian_pair(context: &Context) -> [Chord; 2] {
    let six =
        if context.depth == Depth::Triad { ChordQuality::Major } else { ChordQuality::Major7 };
    [Chord::new(context.at(8), six), Chord::new(context.at(10), ChordQuality::Major)]
}

pub(super) fn aeolian_applies(context: &Context) -> bool {
    context.last().is_none_or(|last| context.semitones(last) != 8)
}

pub(super) fn aeolian(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .map(|depth| {
                let context = context.at_depth(depth);
                let [six, seven] = aeolian_pair(&context);
                let values =
                    [(Slot::Home, chord_term(context.home())), (Slot::Chord, chord_term(six))];
                progression(
                    vec![context.tonic(), six, seven, context.tonic()],
                    why(O::AeolianWhole, values),
                )
            })
            .collect();
    };
    let [six, seven] = aeolian_pair(context);
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(six)),
        (Slot::Home, chord_term(context.home())),
    ];
    vec![continuation(
        context.finish(vec![six, seven, context.tonic()]),
        why(O::AeolianContinue, values),
    )]
}

pub(super) fn mediant(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let quality = match triad(last.quality) {
        Triad::Minor => ChordQuality::Minor,
        _ => ChordQuality::Major,
    };
    [3, 4, 8, 9]
        .into_iter()
        .map(|offset| Chord::new(raised(last.root, offset), quality))
        .filter(|chord| !context.in_key(*chord))
        .filter_map(|chord| {
            let common = shared(chord, last);
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(chord)),
                (Slot::Shared, notes_term(common.clone(), last)),
            ];
            (!common.is_empty()).then(|| next(chord, why(O::MediantNext, values)))
        })
        .collect()
}

fn slid(chord: Chord, offset: u8) -> Chord {
    Chord {
        root: raised(chord.root, offset),
        bass: chord.bass.map(|bass| raised(bass, offset)),
        ..chord
    }
}

pub(super) fn parallel(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return parallel_whole(context) };
    [2, 10, 3, 9]
        .into_iter()
        .map(|offset| slid(last, offset))
        .map(|chord| {
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(chord)),
                (Slot::Bass, notes_term(vec![last.lowest(), chord.lowest()], chord)),
            ];
            next(chord, why(O::ParallelNext, values))
        })
        .collect()
}

fn parallel_whole(context: &Context) -> Vec<Draft> {
    let shapes: [[u8; 4]; 2] = [[0, 10, 8, 10], [0, 2, 0, 10]];
    depths()
        .into_iter()
        .flat_map(|depth| {
            let context = context.at_depth(depth);
            let tonic = context.tonic();
            shapes.map(|shape| {
                let chords: Vec<Chord> = shape.iter().map(|offset| slid(tonic, *offset)).collect();
                let roots: Vec<PitchClass> = chords.iter().map(|chord| chord.root).collect();
                let values = [
                    (Slot::Home, chord_term(context.home())),
                    (Slot::Bass, notes_term(roots, tonic)),
                ];
                progression(chords, why(O::ParallelWhole, values))
            })
        })
        .collect()
}

pub(super) fn half_step(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    [context.tonic(), context.on(Degree::Second), context.on(Degree::Fourth), context.dominant()]
        .into_iter()
        .filter(|target| target.root != last.root)
        .filter_map(|target| {
            let approach = Chord::new(raised(target.root, 1), target.quality);
            let fresh = !context.in_key(approach) && approach.root != last.root;
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(approach)),
                (Slot::Target, chord_term(target)),
            ];
            fresh.then(|| continuation(vec![approach, target], why(O::HalfStepContinue, values)))
        })
        .collect()
}

pub(super) fn common_tone(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    let mut drafts: Vec<Draft> = Degree::ALL
        .into_iter()
        .map(|degree| context.on(degree))
        .filter(|chord| chord.root != last.root && shared(*chord, last).len() >= 2)
        .map(|chord| {
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(chord)),
                (Slot::Shared, notes_term(shared(last, chord), last)),
            ];
            next(chord, why(O::CommonToneNext, values))
        })
        .collect();
    if chord::has_major_third(last.quality) && last.bass.is_none() {
        let diminished = Chord::new(last.root, ChordQuality::Diminished7);
        let values = [
            (Slot::From, chord_term(last)),
            (Slot::Chord, chord_term(diminished)),
            (Slot::Shared, notes_term(shared(last, diminished), last)),
        ];
        drafts.push(next(diminished, why(O::CommonToneDim, values)).hotter());
    }
    drafts
}

pub(super) fn pivot(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    region::related(context.key)
        .into_iter()
        .filter_map(|region| {
            let route = region::routes(context.key, region.key)
                .into_iter()
                .find(|route| route.pivots.len() == 1)?;
            let pivot = route.pivots.first()?;
            let target = diatonic::chord(pivot.to, Degree::First, Depth::Triad);
            let dominant = Chord::new(raised(pivot.to.tonic, 7), ChordQuality::Dominant7);
            let chords: Vec<Chord> = [pivot.chord, dominant, target]
                .into_iter()
                .skip_while(|chord| chord.root == last.root && chord.bass == last.bass)
                .collect();
            if chords.len() < 2 {
                return None;
            }
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Pivot, chord_term(pivot.chord)),
                (Slot::Dominant, chord_term(dominant)),
                (Slot::Target, chord_term(target)),
            ];
            Some(continuation(chords, why(O::PivotContinue, values)))
        })
        .collect()
}
