use serde::{Deserialize, Serialize};

use super::{Suggestion, safe_velocity, starts};
use crate::chord::Chord;
use crate::span::{self, ChordSpan};
use crate::text::{Reason, Slot, Term, TextKey};
use crate::voicing::{self, VoicingSpec};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompPattern {
    pub length_ticks: u32,
    pub hits: Vec<CompHit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompHit {
    pub tick: u32,
    pub gate: u32,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompNote {
    pub tick: u32,
    pub gate: u32,
    pub velocity: u8,
    pub pitch: u8,
}

#[must_use]
pub fn comp(
    spans: &[ChordSpan],
    pattern: &CompPattern,
    spec: VoicingSpec,
) -> Option<Suggestion<Vec<CompNote>>> {
    let chords: Vec<Chord> = spans.iter().map(|span| span.chord).collect();
    let (first, last) = (chords.first().copied()?, chords.last().copied()?);
    let voicings = voicing::lead(&chords, spec);
    let placed = starts(&pattern.hits, |hit| hit.tick, pattern.length_ticks, span::length(spans));
    let placed = super::one_voice(placed);
    let next_start = placed.iter().skip(1).map(|(tick, _)| *tick).chain([span::length(spans)]);
    let notes: Vec<CompNote> = placed
        .iter()
        .zip(next_start)
        .filter_map(|((tick, hit), next)| {
            let (index, span) = span::at(spans, *tick)?;
            let voicing = voicings.get(index)?;
            let gate = hit.gate.min(span.end_tick - tick).min(next - tick);
            let velocity = safe_velocity(hit.velocity);
            let note = move |pitch: &u8| CompNote { tick: *tick, gate, velocity, pitch: *pitch };
            (gate > 0).then(|| voicing.iter().map(note))
        })
        .flatten()
        .collect();
    let values = [(Slot::First, Term::Chord(first)), (Slot::Last, Term::Chord(last))];
    (!notes.is_empty())
        .then(|| Suggestion { value: notes, reason: Reason::new(TextKey::CompVoicings, values) })
}
