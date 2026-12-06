use std::collections::BTreeSet;

use lp_model::{Key, PitchClass, ScaleId};

use super::{Context, chord_term, depths, next, note_term, progression, same_kind, why};
use crate::chord::{Chord, Depth};
use crate::diatonic::{self, Degree};
use crate::offer::Draft;
use crate::offer::technique::Technique;
use crate::offer::text::OfferText as O;
use crate::text::Slot;
use crate::{key, raised};

struct Mode {
    scale: ScaleId,
    turn: Degree,
    answer: Degree,
    colour: u8,
    whole: O,
    step: O,
}

fn mode(technique: Technique) -> Option<Mode> {
    let mode = match technique {
        Technique::DorianVamp => Mode {
            scale: ScaleId::Dorian,
            turn: Degree::Fourth,
            answer: Degree::Seventh,
            colour: 9,
            whole: O::DorianWhole,
            step: O::DorianNext,
        },
        Technique::MixolydianVamp => Mode {
            scale: ScaleId::Mixolydian,
            turn: Degree::Seventh,
            answer: Degree::Fourth,
            colour: 10,
            whole: O::MixolydianWhole,
            step: O::MixolydianNext,
        },
        Technique::PhrygianVamp => Mode {
            scale: ScaleId::Phrygian,
            turn: Degree::Second,
            answer: Degree::Third,
            colour: 1,
            whole: O::PhrygianWhole,
            step: O::PhrygianNext,
        },
        Technique::LydianVamp => Mode {
            scale: ScaleId::Lydian,
            turn: Degree::Second,
            answer: Degree::Seventh,
            colour: 6,
            whole: O::LydianWhole,
            step: O::LydianNext,
        },
        _ => return None,
    };
    Some(mode)
}

struct Vamp {
    key: Key,
    borrows: bool,
}

fn classes(key: Key) -> BTreeSet<PitchClass> {
    key::pitch_classes(key).into_iter().collect()
}

fn vamp_keys(context: &Context, mode: &Mode) -> Vec<Vamp> {
    let own = classes(context.tonal);
    let parallel = Key { tonic: context.key.tonic, scale: mode.scale };
    let inside = PitchClass::ALL
        .into_iter()
        .map(|tonic| Key { tonic, scale: mode.scale })
        .find(|candidate| classes(*candidate) == own);
    let mut vamps: Vec<Vamp> = inside.into_iter().map(|key| Vamp { key, borrows: false }).collect();
    if vamps.iter().all(|vamp| vamp.key != parallel) {
        vamps.push(Vamp { key: parallel, borrows: classes(parallel) != own });
    }
    vamps
}

fn pair(vamp: &Vamp, mode: &Mode, depth: Depth) -> (Chord, Chord) {
    (diatonic::chord(vamp.key, Degree::First, depth), diatonic::chord(vamp.key, mode.turn, depth))
}

pub(super) fn applies(technique: Technique, context: &Context) -> bool {
    let Some(mode) = mode(technique) else { return false };
    context.last().is_none_or(|last| {
        vamp_keys(context, &mode)
            .iter()
            .any(|vamp| same_kind(pair(vamp, &mode, context.depth).0, last))
    })
}

fn drafted(draft: Draft, borrows: bool) -> Draft {
    if borrows { draft.hotter() } else { draft }
}

pub(super) fn vamps(technique: Technique, context: &Context) -> Vec<Draft> {
    let Some(mode) = mode(technique) else { return Vec::new() };
    let vamps = vamp_keys(context, &mode);
    let Some(last) = context.last() else {
        return depths()
            .into_iter()
            .flat_map(|depth| vamps.iter().map(move |vamp| (vamp, depth)))
            .flat_map(|(vamp, depth)| {
                let (home, turn) = pair(vamp, &mode, depth);
                let answer = diatonic::chord(vamp.key, mode.answer, depth);
                let colour = raised(vamp.key.tonic, mode.colour);
                let values = || {
                    [
                        (Slot::Home, chord_term(context.home())),
                        (Slot::First, chord_term(home)),
                        (Slot::Chord, chord_term(turn)),
                        (Slot::Note, note_term(colour, turn)),
                    ]
                };
                [
                    drafted(progression(vec![home, turn], why(mode.whole, values())), vamp.borrows),
                    drafted(
                        progression(vec![home, turn, home, answer], why(mode.whole, values())),
                        vamp.borrows,
                    ),
                ]
            })
            .collect();
    };
    vamps
        .iter()
        .filter_map(|vamp| {
            let (home, turn) = pair(vamp, &mode, context.depth);
            let colour = raised(vamp.key.tonic, mode.colour);
            let values = [
                (Slot::From, chord_term(last)),
                (Slot::Chord, chord_term(turn)),
                (Slot::Note, note_term(colour, turn)),
            ];
            same_kind(home, last).then(|| drafted(next(turn, why(mode.step, values)), vamp.borrows))
        })
        .collect()
}
