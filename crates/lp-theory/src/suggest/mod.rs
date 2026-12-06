mod bass;
mod comp;
mod melody;
mod next;

pub use bass::{ApproachKind, BassHit, BassNote, BassPattern, BassSound, BassTone, bassline};
pub use comp::{CompHit, CompPattern, comp};
pub use melody::{MelodyNote, Motif, MotifHit, melody};
pub use next::{NextChord, next_chords};
pub(crate) use next::{borrowed, depth, dominant_of};

use lp_model::{Key, PitchClass, limits};
use serde::{Deserialize, Serialize};

use crate::chord::Chord;
use crate::text::Reason;
use crate::{diatonic, key};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion<T> {
    pub value: T,
    pub reason: Reason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub low: u8,
    pub high: u8,
}

impl Range {
    fn contains(self, pitch: i16) -> bool {
        (i16::from(self.low)..=i16::from(self.high.min(limits::MIDI_MAX))).contains(&pitch)
    }

    fn pitch(self, pitch: i16) -> Option<u8> {
        u8::try_from(pitch).ok().filter(|_| self.contains(pitch))
    }

    fn pitches(self) -> impl Iterator<Item = u8> {
        crate::pitches_in(self.low, self.high)
    }

    fn of_class(self, class: PitchClass) -> impl Iterator<Item = u8> {
        self.pitches().filter(move |pitch| PitchClass::of(*pitch) == class)
    }
}

fn starts<T>(
    hits: &[T],
    tick: impl Fn(&T) -> u32,
    pattern_ticks: u32,
    total_ticks: u32,
) -> Vec<(u32, &T)> {
    if pattern_ticks == 0 {
        return Vec::new();
    }
    let mut placed: Vec<(u32, &T)> = (0..total_ticks.div_ceil(pattern_ticks))
        .flat_map(|lap| {
            hits.iter().filter(|hit| tick(hit) < pattern_ticks).map(move |hit| (lap, hit))
        })
        .map(|(lap, hit)| (lap * pattern_ticks + tick(hit), hit))
        .filter(|(start, _)| *start < total_ticks)
        .collect();
    placed.sort_by_key(|(start, _)| *start);
    placed
}

fn one_voice<T>(mut placed: Vec<(u32, &T)>) -> Vec<(u32, &T)> {
    placed.dedup_by_key(|(start, _)| *start);
    placed
}

fn safe_velocity(velocity: u8) -> u8 {
    velocity.clamp(1, limits::MIDI_MAX)
}

pub(crate) fn plain_note(home: Key, over: Chord, class: PitchClass) -> Option<PitchClass> {
    let plain = diatonic::note(home, over.degree_of(home, class)?);
    (plain != class).then_some(plain)
}

pub(crate) fn foreign_notes(home: Key, chord: Chord) -> Vec<PitchClass> {
    let home = key::harmony(home);
    let outside = |class: &PitchClass| !key::contains_class(home, *class);
    chord.pitch_classes().into_iter().filter(outside).collect()
}

pub(crate) fn chord_scale(home: Key, over: Chord) -> Vec<PitchClass> {
    let altered: Vec<PitchClass> = over
        .pitch_classes()
        .into_iter()
        .filter(|class| !key::contains_class(home, *class))
        .collect();
    let replaced: Vec<PitchClass> =
        altered.iter().filter_map(|class| plain_note(home, over, *class)).collect();
    key::pitch_classes(home)
        .into_iter()
        .filter(|class| !replaced.contains(class) || over.contains(*class))
        .chain(altered)
        .collect()
}
