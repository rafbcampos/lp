use lp_model::{Key, PitchClass};
use serde::{Deserialize, Serialize};

use crate::chord::Chord;
use crate::key;
use crate::span::{self, ChordSpan};
use crate::text::{Reason, Slot, Term, TextKey};

const HELD_OVER_TICKS: u32 = 240;
const LINE_BREAK_TICKS: u32 = lp_model::TICKS_PER_WHOLE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteRole {
    ChordTone,
    Passing,
    Neighbour,
    Leap,
    Resolution,
    Colour,
    Outside,
}

impl NoteRole {
    #[must_use]
    pub fn text(self) -> TextKey {
        match self {
            Self::ChordTone => TextKey::RoleChordTone,
            Self::Passing => TextKey::RolePassing,
            Self::Neighbour => TextKey::RoleNeighbour,
            Self::Leap => TextKey::RoleLeap,
            Self::Resolution => TextKey::RoleResolution,
            Self::Colour => TextKey::RoleColour,
            Self::Outside => TextKey::RoleOutside,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineNote {
    pub tick: u32,
    pub pitch: u8,
    pub gate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteAnalysis {
    pub role: NoteRole,
    pub span: usize,
    pub reason: Reason,
}

pub(crate) fn interval(from: u8, to: u8) -> i16 {
    i16::from(to) - i16::from(from)
}

pub(crate) fn is_step(interval: i16) -> bool {
    matches!(interval.abs(), 1 | 2)
}

fn embellishment(before: Option<u8>, pitch: u8, after: Option<u8>) -> Option<NoteRole> {
    let (arrival, departure) = (interval(before?, pitch), interval(pitch, after?));
    if !is_step(arrival) || !is_step(departure) {
        return None;
    }
    if arrival.signum() == departure.signum() {
        Some(NoteRole::Passing)
    } else {
        (before == after).then_some(NoteRole::Neighbour)
    }
}

pub(crate) fn embellishes(before: u8, pitch: u8, after: u8) -> bool {
    embellishment(Some(before), pitch, Some(after)).is_some()
}

struct Line<'a> {
    notes: &'a [LineNote],
    spans: &'a [ChordSpan],
    length: u32,
}

impl Line<'_> {
    fn nearest(&self, note: LineNote, distance: impl Fn(u32) -> u32) -> Option<LineNote> {
        let closest = self
            .notes
            .iter()
            .map(|other| distance(other.tick))
            .filter(|gap| *gap > 0)
            .min()
            .filter(|gap| *gap <= LINE_BREAK_TICKS)?;
        self.notes
            .iter()
            .filter(|other| distance(other.tick) == closest && other.tick != note.tick)
            .max_by_key(|other| other.pitch)
            .copied()
    }

    fn after(&self, note: LineNote) -> Option<LineNote> {
        self.nearest(note, |tick| (tick + self.length - note.tick) % self.length)
    }

    fn before(&self, note: LineNote) -> Option<LineNote> {
        self.nearest(note, |tick| (note.tick + self.length - tick) % self.length)
    }

    fn past_repeats(
        &self,
        note: LineNote,
        step: impl Fn(LineNote) -> Option<LineNote>,
    ) -> Option<LineNote> {
        let follow = |other: &LineNote| step(*other).filter(|next| next.tick != note.tick);
        std::iter::successors(step(note), follow)
            .take(self.notes.len())
            .find(|other| other.pitch != note.pitch)
    }

    fn heard(&self, note: LineNote) -> Option<(usize, &ChordSpan)> {
        span::heard(self.spans, note.tick, note.gate)
    }

    fn fits(&self, note: LineNote) -> bool {
        self.heard(note).is_some_and(|(_, span)| span.chord.contains(PitchClass::of(note.pitch)))
    }

    fn is_tense(&self, note: LineNote, next_tick: u32) -> bool {
        let reach = (next_tick + self.length - note.tick) % self.length;
        let held = note.gate.min(reach).saturating_sub(HELD_OVER_TICKS);
        let release = (note.tick + held) % self.length;
        let heard = self.heard(note);
        let ended = span::at(self.spans, release).filter(|(index, _)| {
            held > 0 && span::at(self.spans, note.tick).is_some_and(|(start, _)| start != *index)
        });
        ended.or(heard).is_some_and(|(_, span)| !span.chord.contains(PitchClass::of(note.pitch)))
    }

    fn same_span(&self, a: LineNote, b: LineNote) -> bool {
        self.heard(a).map(|(index, _)| index) == self.heard(b).map(|(index, _)| index)
    }

    fn repeats_chord_tone_from(&self, before: Option<LineNote>, note: LineNote) -> bool {
        before.is_some_and(|other| {
            other.pitch == note.pitch && self.fits(other) && !self.same_span(other, note)
        })
    }
}

struct Finding {
    role: NoteRole,
    text: TextKey,
    before: Option<u8>,
    after: Option<u8>,
    target: Option<Chord>,
}

impl Finding {
    fn plain(role: NoteRole, before: Option<u8>, after: Option<u8>) -> Self {
        Self { role, text: role.text(), before, after, target: None }
    }

    fn titled(self, text: TextKey) -> Self {
        Self { text, ..self }
    }
}

fn double_neighbour(line: &Line, note: LineNote) -> Option<u8> {
    let before = line.past_repeats(note, |n| line.before(n))?;
    let after = line.past_repeats(note, |n| line.after(n))?;
    let around = |centre: LineNote, other: LineNote| {
        let (here, there) =
            (interval(centre.pitch, note.pitch), interval(centre.pitch, other.pitch));
        is_step(here) && is_step(there) && here.signum() != there.signum() && line.fits(centre)
    };
    let opens = line
        .past_repeats(after, |n| line.after(n))
        .filter(|centre| centre.pitch == before.pitch && around(before, after));
    let closes = line
        .past_repeats(before, |n| line.before(n))
        .filter(|centre| centre.pitch == after.pitch && around(after, before));
    opens.or(closes).map(|centre| centre.pitch)
}

fn dissonance(key: Key, line: &Line, note: LineNote) -> Finding {
    let (direct_before, direct_after) = (line.before(note), line.after(note));
    let before = line.past_repeats(note, |n| line.before(n));
    let after = line.past_repeats(note, |n| line.after(n));
    let (left, right) = (before.map(|n| n.pitch), after.map(|n| n.pitch));
    let steps_out =
        after.is_some_and(|next| is_step(interval(note.pitch, next.pitch)) && line.fits(next));
    if line.repeats_chord_tone_from(direct_before, note) {
        return if steps_out && after.is_some_and(|next| line.same_span(note, next)) {
            Finding::plain(NoteRole::Neighbour, left, right).titled(TextKey::RoleSuspension)
        } else {
            Finding::plain(NoteRole::Colour, left, right).titled(TextKey::RolePedal)
        };
    }
    if line.repeats_chord_tone_from(direct_after, note) {
        let target = direct_after.and_then(|next| line.heard(next)).map(|(_, span)| span.chord);
        return Finding { target, ..Finding::plain(NoteRole::Neighbour, left, right) }
            .titled(TextKey::RoleAnticipation);
    }
    if let Some(role) = embellishment(left, note.pitch, right) {
        return Finding::plain(role, left, right);
    }
    if let Some(centre) = double_neighbour(line, note) {
        return Finding::plain(NoteRole::Neighbour, Some(centre), Some(centre));
    }
    let leapt = left.is_some_and(|pitch| interval(pitch, note.pitch).abs() > 2);
    if leapt && steps_out && after.is_some_and(|next| line.same_span(note, next)) {
        Finding::plain(NoteRole::Leap, left, right).titled(TextKey::RoleAppoggiatura)
    } else if !key::contains(key, note.pitch) {
        Finding::plain(NoteRole::Outside, left, right)
    } else if leapt {
        Finding::plain(NoteRole::Leap, left, right)
    } else {
        Finding::plain(NoteRole::Colour, left, right)
    }
}

fn consonance(line: &Line, note: LineNote) -> Finding {
    let before = line.before(note);
    let resolves = before.is_some_and(|other| {
        is_step(interval(other.pitch, note.pitch)) && line.is_tense(other, note.tick)
    });
    let role = if resolves { NoteRole::Resolution } else { NoteRole::ChordTone };
    Finding::plain(role, before.map(|other| other.pitch), None)
}

#[must_use]
pub fn roles(key: Key, notes: &[LineNote], spans: &[ChordSpan]) -> Vec<Option<NoteAnalysis>> {
    let length = span::length(spans);
    let sounding: Vec<LineNote> = notes.iter().copied().filter(|n| n.tick < length).collect();
    let line = Line { notes: &sounding, spans, length };
    notes
        .iter()
        .map(|note| {
            let (index, span) = line.heard(*note)?;
            let finding = if line.fits(*note) {
                consonance(&line, *note)
            } else {
                dissonance(key, &line, *note)
            };
            let reason = explain(&finding, *note, span.chord);
            Some(NoteAnalysis { role: finding.role, span: index, reason })
        })
        .collect()
}

fn explain(finding: &Finding, note: LineNote, chord: Chord) -> Reason {
    let term = |pitch: u8| Term::Note { class: PitchClass::of(pitch), over: Some(chord) };
    let values = finding.text.slots().iter().filter_map(|slot| {
        let value = match slot {
            Slot::Note => term(note.pitch),
            Slot::Chord => Term::Chord(chord),
            Slot::Before => term(finding.before?),
            Slot::After => term(finding.after?),
            Slot::Target => Term::Chord(finding.target?),
            _ => return None,
        };
        Some((*slot, value))
    });
    Reason::new(finding.text, values)
}
