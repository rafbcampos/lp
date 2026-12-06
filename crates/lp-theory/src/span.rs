use lp_model::ChordEvent;
use serde::{Deserialize, Serialize};

use crate::chord::Chord;

pub const CHORD_STEP_TICKS: u32 = 240;
const ANTICIPATION_TICKS: u32 = 480;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordSpan {
    pub chord: Chord,
    pub start_tick: u32,
    pub end_tick: u32,
}

impl ChordSpan {
    #[must_use]
    pub fn contains(&self, tick: u32) -> bool {
        (self.start_tick..self.end_tick).contains(&tick)
    }
}

#[must_use]
pub fn from_events(events: &[ChordEvent], length_ticks: u32) -> Vec<ChordSpan> {
    let mut events = events.to_vec();
    events.sort_by_key(|event| event.step);
    let start = |event: &ChordEvent| u32::from(event.step) * CHORD_STEP_TICKS;
    let ends = events.iter().skip(1).map(start).chain([length_ticks]);
    events
        .iter()
        .zip(ends)
        .map(|(event, end)| ChordSpan {
            chord: Chord::from(*event),
            start_tick: start(event),
            end_tick: end.min(length_ticks),
        })
        .filter(|span| span.start_tick < span.end_tick)
        .collect()
}

#[must_use]
pub fn length(spans: &[ChordSpan]) -> u32 {
    spans.iter().map(|span| span.end_tick).max().unwrap_or(0)
}

pub(crate) fn at(spans: &[ChordSpan], tick: u32) -> Option<(usize, &ChordSpan)> {
    spans.iter().enumerate().find(|(_, span)| span.contains(tick))
}

pub(crate) fn after(spans: &[ChordSpan], index: usize) -> Option<(usize, &ChordSpan)> {
    let current = spans.get(index)?;
    let next = spans.get(index + 1).map(|span| (index + 1, span));
    match next {
        Some((_, span)) => next.filter(|_| span.start_tick == current.end_tick),
        None => spans.first().filter(|span| span.start_tick == 0).map(|span| (0, span)),
    }
}

pub(crate) fn heard(spans: &[ChordSpan], tick: u32, gate: u32) -> Option<(usize, &ChordSpan)> {
    let (index, span) = at(spans, tick)?;
    let before_change = span.end_tick - tick;
    let into_next = gate.saturating_sub(before_change);
    let anticipates = before_change <= ANTICIPATION_TICKS && into_next >= before_change;
    if anticipates { after(spans, index).or(Some((index, span))) } else { Some((index, span)) }
}
