use lp_model::{ChordQuality, PitchClass};

use super::{
    Context, Function, PHRASE, Triad, chord_term, continuation, depths, motion, next, note_term,
    notes_term, over, progression, same_kind, triad, why,
};
use crate::chord::{Chord, Member};
use crate::diatonic::Degree;
use crate::offer::Draft;
use crate::offer::text::OfferText as O;
use crate::text::Slot;
use crate::{key, raised, region, suggest};

const BEST_PER_STEP: usize = 2;

fn descent(context: &Context) -> [Chord; 4] {
    let root = if context.minor() { context.key.tonic } else { context.at(9) };
    let last = super::dominant_quality(context.depth);
    [
        Chord::new(root, ChordQuality::Minor),
        Chord::new(raised(root, 10), ChordQuality::Major),
        Chord::new(raised(root, 8), ChordQuality::Major),
        Chord::new(raised(root, 7), last),
    ]
}

fn matched_prefix(chords: &[Chord], pattern: &[Chord]) -> Option<usize> {
    (1..pattern.len()).rev().find(|length| {
        chords.len() >= *length
            && chords
                .get(chords.len() - length..)
                .zip(pattern.get(..*length))
                .is_some_and(|(tail, head)| tail.iter().zip(head).all(|(a, b)| same_kind(*a, *b)))
    })
}

pub(super) fn andalusian_applies(context: &Context) -> bool {
    context.is_blank() || matched_prefix(&context.chords, &descent(context)).is_some()
}

fn basses(chords: &[Chord]) -> Vec<PitchClass> {
    chords.iter().map(|chord| chord.lowest()).collect()
}

pub(super) fn andalusian(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .map(|depth| {
                let context = context.at_depth(depth);
                let chords = descent(&context);
                let [first, .., end] = chords;
                let values = [
                    (Slot::Home, chord_term(context.home())),
                    (Slot::First, chord_term(first)),
                    (Slot::Bass, notes_term(basses(&chords), first)),
                    (Slot::Last, chord_term(end)),
                ];
                progression(chords.to_vec(), why(O::AndalusianWhole, values))
            })
            .collect();
    };
    let chords = descent(context);
    let Some(matched) = matched_prefix(&context.chords, &chords) else { return Vec::new() };
    let Some(&following) = chords.get(matched) else { return Vec::new() };
    let [start, .., end] = chords;
    let walked = context.chords.get(context.chords.len() - matched..).map_or_default(basses);
    let mut drafts = Vec::new();
    if matched == 1 {
        let values = [
            (Slot::From, chord_term(last)),
            (Slot::Chord, chord_term(following)),
            (Slot::Target, chord_term(end)),
        ];
        drafts.push(next(following, why(O::AndalusianStart, values)));
    } else {
        let values = [
            (Slot::Bass, notes_term(walked.clone(), last)),
            (Slot::Note, note_term(following.lowest(), following)),
            (Slot::Chord, chord_term(following)),
            (Slot::Target, chord_term(start)),
        ];
        drafts.push(next(following, why(O::AndalusianNext, values)));
    }
    let rest: Vec<Chord> = chords.get(matched..).map_or_default(<[Chord]>::to_vec);
    if rest.len() >= 2 {
        let values = [
            (Slot::Bass, notes_term(walked, last)),
            (Slot::Last, chord_term(end)),
            (Slot::Target, chord_term(start)),
        ];
        drafts.push(continuation(rest, why(O::AndalusianContinue, values)));
    }
    drafts
}

pub(super) fn pedal(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .flat_map(|depth| {
                let context = context.at_depth(depth);
                let tonic = context.key.tonic;
                let dominant = context.at(7);
                let shapes = [
                    (tonic, [Degree::First, Degree::Fourth, Degree::Fifth, Degree::First]),
                    (tonic, [Degree::First, Degree::Second, Degree::Fourth, Degree::First]),
                    (dominant, [Degree::Fifth, Degree::First, Degree::Fourth, Degree::Fifth]),
                ];
                shapes.map(|(held, degrees)| {
                    let chords: Vec<Chord> =
                        degrees.iter().map(|degree| over(context.on(*degree), held)).collect();
                    let second = chords.get(1).copied().unwrap_or(context.home());
                    let values = [
                        (Slot::Home, chord_term(context.home())),
                        (Slot::Pedal, note_term(held, second)),
                        (Slot::Chord, chord_term(second)),
                    ];
                    progression(chords, why(O::PedalWhole, values))
                })
            })
            .collect();
    };
    let held = last.lowest();
    [5, 7, 2, 10]
        .into_iter()
        .filter_map(|offset| {
            let root = raised(last.root, offset);
            let degree = crate::diatonic::degree(context.tonal, root)?;
            let chord = over(context.on(degree), held);
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(chord)),
                (Slot::Pedal, note_term(held, chord)),
            ];
            (chord.root != last.root).then(|| next(chord, why(O::PedalNext, values)))
        })
        .collect()
}

struct Cliche {
    chords: [Chord; 4],
    line: [PitchClass; 4],
}

fn cliche_on(chord: Chord) -> Option<Cliche> {
    let root = chord.root;
    match (chord.quality, chord.bass) {
        (ChordQuality::Minor, None) => {
            let minor = Chord::new(root, ChordQuality::Minor);
            let line = [root, raised(root, 11), raised(root, 10), raised(root, 9)];
            Some(Cliche { chords: line.map(|bass| over(minor, bass)), line })
        }
        (ChordQuality::Major, None) => Some(Cliche {
            chords: [
                Chord::new(root, ChordQuality::Major),
                Chord::new(root, ChordQuality::Augmented),
                over(Chord::new(raised(root, 9), ChordQuality::Minor7), root),
                Chord::new(root, ChordQuality::Dominant7),
            ],
            line: [raised(root, 7), raised(root, 8), raised(root, 9), raised(root, 10)],
        }),
        _ => None,
    }
}

fn cliche_in_progress(context: &Context) -> Option<(Cliche, usize)> {
    let chords = &context.chords;
    (1..PHRASE).rev().find_map(|length| {
        let start = chords.len().checked_sub(length)?;
        let cliche = cliche_on(*chords.get(start)?)?;
        let matched = matched_prefix(chords, &cliche.chords)?;
        (matched == length).then_some((cliche, matched))
    })
}

pub(super) fn cliche_applies(context: &Context) -> bool {
    context.is_blank() || cliche_in_progress(context).is_some()
}

pub(super) fn cliche(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else {
        let homes = if context.minor() {
            [context.tonic(), context.on(Degree::Fourth)]
        } else {
            [context.tonic(), context.on(Degree::Sixth)]
        };
        return homes
            .into_iter()
            .filter_map(|home| {
                let Cliche { chords, line } = cliche_on(Chord::new(home.root, home.quality))?;
                let [first, ..] = chords;
                let values = [
                    (Slot::Home, chord_term(context.home())),
                    (Slot::First, chord_term(first)),
                    (Slot::Line, notes_term(line.to_vec(), first)),
                ];
                Some(progression(chords.to_vec(), why(O::ClicheWhole, values)))
            })
            .collect();
    };
    let Some((Cliche { chords, line }, matched)) = cliche_in_progress(context) else {
        return Vec::new();
    };
    let Some(&following) = chords.get(matched) else { return Vec::new() };
    let moved: Vec<PitchClass> = line.iter().take(matched + 1).copied().collect();
    let values = [
        (Slot::From, chord_term(last)),
        (Slot::Chord, chord_term(following)),
        (Slot::Line, notes_term(moved, following)),
    ];
    let mut drafts = vec![next(following, why(O::ClicheNext, values))];
    let rest: Vec<Chord> = chords.get(matched..).map_or_default(<[Chord]>::to_vec);
    if let (true, Some(end)) = (rest.len() >= 2, rest.last().copied()) {
        let values = [
            (Slot::From, chord_term(last)),
            (Slot::Last, chord_term(end)),
            (Slot::Line, notes_term(line.to_vec(), end)),
        ];
        drafts.push(continuation(rest, why(O::ClicheContinue, values)));
    }
    drafts
}

fn palette(context: &Context, chromatic: bool) -> Vec<Chord> {
    let mut chords: Vec<Chord> = Degree::ALL.into_iter().map(|degree| context.on(degree)).collect();
    if chromatic {
        chords.extend(suggest::borrowed(context.tonal, context.depth));
        for pair in region::secondary_dominants(context.key) {
            chords.push(suggest::dominant_of(pair.target, context.depth));
            chords.push(Chord::new(raised(pair.target.root, 11), ChordQuality::Diminished7));
        }
        chords.push(Chord::new(raised(context.key.tonic, 11), ChordQuality::Diminished7));
    }
    chords
}

fn standing_on(palette: &[Chord], bass: PitchClass) -> Vec<Chord> {
    palette
        .iter()
        .filter_map(|chord| match chord.member(bass) {
            Some(Member::Root) => Some(*chord),
            Some(Member::Third | Member::Fifth | Member::Seventh) => Some(over(*chord, bass)),
            _ => None,
        })
        .collect()
}

fn smoothest_on(palette: &[Chord], from: Chord, bass: PitchClass, avoid: &[Chord]) -> Vec<Chord> {
    let mut found: Vec<Chord> = standing_on(palette, bass)
        .into_iter()
        .filter(|chord| {
            chord.root != from.root && avoid.iter().all(|other| !same_kind(*other, *chord))
        })
        .collect();
    found.sort_by_key(|chord| (motion(from, *chord), chord.bass.is_some()));
    found.dedup_by(|a, b| same_kind(*a, *b));
    found
}

fn walk(context: &Context, palette: &[Chord], basses: &[PitchClass]) -> Option<Vec<Chord>> {
    let mut chords = vec![context.tonic()];
    for bass in basses.iter().skip(1) {
        let from = *chords.last()?;
        chords.push(*smoothest_on(palette, from, *bass, &chords).first()?);
    }
    Some(chords)
}

fn scale_step(context: &Context, from: PitchClass, upwards: bool) -> PitchClass {
    let scale = context.tonal;
    let order: Vec<u8> = if upwards { (1..12).collect() } else { (1..12).rev().collect() };
    order
        .into_iter()
        .map(|offset| raised(from, offset))
        .find(|class| key::contains_class(scale, *class))
        .unwrap_or(from)
}

fn bass_lines(context: &Context, chromatic: bool) -> Vec<Vec<PitchClass>> {
    let tonic = context.key.tonic;
    let line = |upwards: bool| -> Vec<PitchClass> {
        std::iter::successors(Some(tonic), |class| {
            Some(if chromatic {
                raised(*class, if upwards { 1 } else { 11 })
            } else {
                scale_step(context, *class, upwards)
            })
        })
        .take(PHRASE)
        .collect()
    };
    vec![line(false), line(true)]
}

fn bass_walks(context: &Context, chromatic: bool) -> Vec<Draft> {
    let (whole, step) = if chromatic {
        (O::ChromaticBassWhole, O::ChromaticBassNext)
    } else {
        (O::StepwiseBassWhole, O::StepwiseBassNext)
    };
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .flat_map(|depth| {
                let context = context.at_depth(depth);
                let palette = palette(&context, chromatic);
                bass_lines(&context, chromatic)
                    .into_iter()
                    .filter_map(|line| {
                        let chords = walk(&context, &palette, &line)?;
                        let values = [
                            (Slot::Home, chord_term(context.home())),
                            (Slot::Bass, notes_term(line, context.home())),
                        ];
                        Some(progression(chords, why(whole, values)))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
    };
    let palette = palette(context, chromatic);
    let steps: Vec<PitchClass> = if chromatic {
        vec![raised(last.lowest(), 11), raised(last.lowest(), 1)]
    } else {
        vec![scale_step(context, last.lowest(), false), scale_step(context, last.lowest(), true)]
    };
    steps
        .into_iter()
        .flat_map(|bass| {
            smoothest_on(&palette, last, bass, &[last])
                .into_iter()
                .take(BEST_PER_STEP)
                .map(move |chord| (bass, chord))
        })
        .map(|(bass, chord)| {
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(chord)),
                (Slot::Bass, notes_term(vec![last.lowest(), bass], chord)),
            ];
            next(chord, why(step, values))
        })
        .collect()
}

pub(super) fn chromatic_bass(context: &Context) -> Vec<Draft> {
    bass_walks(context, true)
}

pub(super) fn stepwise_bass(context: &Context) -> Vec<Draft> {
    bass_walks(context, false)
}

fn dominant_slashes(context: &Context) -> Vec<Chord> {
    let bass = context.at(7);
    if context.minor() {
        vec![over(Chord::new(context.at(5), ChordQuality::Minor7), bass)]
    } else {
        vec![
            over(Chord::new(context.at(5), ChordQuality::Major), bass),
            over(Chord::new(context.at(2), ChordQuality::Minor7), bass),
        ]
    }
}

pub(super) fn slash_applies(context: &Context) -> bool {
    context.last().is_some_and(|last| {
        matches!(context.function(last), Some(Function::Tonic | Function::Predominant))
    })
}

pub(super) fn slash(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    dominant_slashes(context)
        .into_iter()
        .flat_map(|chord| {
            let values = || {
                [
                    (Slot::From, chord_term(last)),
                    (Slot::Chord, chord_term(chord)),
                    (Slot::Note, note_term(chord.lowest(), chord)),
                    (Slot::Home, chord_term(context.home())),
                ]
            };
            [
                next(chord, why(O::SlashDominant, values())),
                continuation(
                    context.finish(vec![chord, context.tonic()]),
                    why(O::SlashContinue, values()),
                ),
            ]
        })
        .collect()
}

fn suspended(chord: Chord) -> Option<PitchClass> {
    match chord.quality {
        ChordQuality::Sus4 => Some(raised(chord.root, 5)),
        ChordQuality::Sus2 => Some(raised(chord.root, 2)),
        _ => None,
    }
}

pub(super) fn suspension_applies(context: &Context) -> bool {
    context.last().is_some_and(|last| suspended(last).is_some()) || context.dominant_due()
}

pub(super) fn suspension(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    if let Some(held) = suspended(last) {
        let resolved = match crate::diatonic::degree(context.tonal, last.root) {
            Some(Degree::Fifth) | None => Chord::new(last.root, ChordQuality::Major),
            Some(degree) => {
                let plain =
                    crate::diatonic::chord(context.tonal, degree, crate::chord::Depth::Triad);
                if matches!(triad(plain.quality), Triad::Major | Triad::Minor) {
                    plain
                } else {
                    Chord::new(last.root, ChordQuality::Major)
                }
            }
        };
        let Some(third) = resolved.tone(Member::Third) else { return Vec::new() };
        let values = [
            (Slot::From, chord_term(last)),
            (Slot::Chord, chord_term(resolved)),
            (Slot::Note, note_term(held, last)),
            (Slot::After, note_term(third, resolved)),
        ];
        return vec![next(resolved, why(O::SuspensionResolve, values))];
    }
    let held = Chord::new(context.at(7), ChordQuality::Sus4);
    let values = || {
        [
            (Slot::From, chord_term(last)),
            (Slot::Chord, chord_term(held)),
            (Slot::Note, note_term(context.key.tonic, held)),
            (Slot::Home, chord_term(context.home())),
        ]
    };
    let whole = vec![held, context.dominant(), context.tonic()];
    vec![
        next(held, why(O::SuspensionPrepare, values())),
        continuation(context.finish(whole), why(O::SuspensionContinue, values())),
    ]
}

fn passing_pairs(context: &Context, last: Chord) -> Vec<(Chord, Chord)> {
    [(2, 1), (10, 11)]
        .into_iter()
        .filter_map(|(target_offset, passing_offset)| {
            let target_root = raised(last.root, target_offset);
            let degree = crate::diatonic::degree(context.tonal, target_root)?;
            let target = context.on(degree);
            let passing = Chord::new(raised(last.root, passing_offset), ChordQuality::Diminished7);
            let usable = matches!(triad(target.quality), Triad::Major | Triad::Minor);
            usable.then_some((passing, target))
        })
        .collect()
}

pub(super) fn passing_applies(context: &Context) -> bool {
    context.last().is_some_and(|last| {
        last.bass.is_none()
            && context.degree(last).is_some()
            && !passing_pairs(context, last).is_empty()
    })
}

pub(super) fn passing(context: &Context) -> Vec<Draft> {
    let Some(last) = context.last() else { return Vec::new() };
    passing_pairs(context, last)
        .into_iter()
        .flat_map(|(passing, target)| {
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(passing)),
                (Slot::Target, chord_term(target)),
                (Slot::Bass, notes_term(vec![last.lowest(), passing.root], passing)),
            ];
            let one = next(passing, why(O::PassingDimNext, values));
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(passing)),
                (Slot::Target, chord_term(target)),
                (Slot::Bass, notes_term(vec![last.lowest(), passing.root, target.root], passing)),
            ];
            [one, continuation(vec![passing, target], why(O::PassingDimContinue, values))]
        })
        .collect()
}
