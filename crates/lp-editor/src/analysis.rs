use std::sync::Arc;

use lp_model::{
    ChordEvent, Clip, Key, Pattern, PatternId, PitchClass, Project, TrackId, TrackKind,
};
use lp_theory::chord::Chord;
use lp_theory::melody::{self, LineNote, NoteAnalysis, NoteRole};
use lp_theory::span::{self, ChordSpan};
use lp_theory::text::{Reason, TextKey};
use lp_theory::{cadence, palette, progression, roman, suggest};

use crate::content::Content;
use crate::protocol::{
    Action, Chip, ChordColour, ChordFunction, ChordOpening, ChordView, Harmony, NoteRoleView,
    OutNote, Palette, PaletteChord, PalettePad, RoleKind, TermView,
};
use crate::{chords, shaper};

const ALTERNATIVES: usize = 6;

#[derive(Debug, Clone)]
pub(crate) struct Derived {
    doc: Arc<Project>,
    pattern: PatternId,
    pub(crate) harmony: Arc<Harmony>,
}

impl Derived {
    pub(crate) fn of(
        content: &Content,
        doc: &Arc<Project>,
        id: PatternId,
        before: Option<&Self>,
    ) -> Option<Self> {
        let kept = before.filter(|before| before.pattern == id);
        if let Some(kept) = kept.filter(|kept| only_sound_changed(&kept.doc, doc)) {
            return Some(Self { doc: Arc::clone(doc), ..kept.clone() });
        }
        let pattern = doc.pattern(id)?;
        let harmony = harmony(content, doc, id, pattern);
        Some(Self { doc: Arc::clone(doc), pattern: id, harmony: Arc::new(harmony) })
    }
}

fn only_sound_changed(old: &Project, new: &Project) -> bool {
    let kinds = |project: &Project| project.tracks.clone().map(|track| track.kind);
    old.patterns == new.patterns
        && old.key == new.key
        && old.seed == new.seed
        && old.clips.len() == new.clips.len()
        && old.clips.iter().zip(&new.clips).all(|(one, other)| Arc::ptr_eq(one, other))
        && kinds(old) == kinds(new)
}

fn key_of(project: &Project, pattern: &Pattern) -> Key {
    pattern.key.unwrap_or(project.key)
}

struct Line<'a> {
    track: TrackId,
    clip: &'a Clip,
}

fn lines<'a>(project: &'a Project, pattern: &Pattern) -> Vec<Line<'a>> {
    pattern
        .clips
        .iter()
        .enumerate()
        .filter_map(|(index, clip)| {
            let track = TrackId::from_index(index)?;
            let melodic = matches!(project.track(track)?.kind, TrackKind::Melodic { .. });
            let clip: &Arc<Clip> = project.clip((*clip)?)?;
            let steps = clip.lanes.iter().any(|lane| !lane.is_empty());
            (melodic && steps).then_some(Line { track, clip })
        })
        .collect()
}

struct Played {
    step: u16,
    pitch: u8,
    tick: u32,
    analysis: Option<NoteAnalysis>,
    alone: bool,
}

fn kind(role: NoteRole) -> RoleKind {
    match role {
        NoteRole::ChordTone => RoleKind::ChordTone,
        NoteRole::Passing => RoleKind::Passing,
        NoteRole::Neighbour => RoleKind::Neighbour,
        NoteRole::Leap => RoleKind::Leap,
        NoteRole::Resolution => RoleKind::Resolution,
        NoteRole::Colour => RoleKind::Colour,
        NoteRole::Outside => RoleKind::Outside,
    }
}

fn played(key: Key, clip: &Clip, spans: &[ChordSpan], length: u32) -> Vec<Played> {
    let grid = u32::from(clip.step.ticks());
    let mut notes: Vec<(u16, LineNote, bool)> = clip
        .lanes
        .iter()
        .flatten()
        .flat_map(|(at, step)| {
            let alone = step.notes.len() == 1;
            step.notes.iter().map(move |note| {
                let tick = (u32::from(*at) * grid)
                    .saturating_add_signed(i32::from(note.offset_ticks))
                    .min(length.saturating_sub(1));
                (*at, LineNote { tick, pitch: note.pitch, gate: note.gate_ticks }, alone)
            })
        })
        .collect();
    notes.sort_by_key(|(_, note, _)| (note.tick, note.pitch));
    let line: Vec<LineNote> = notes.iter().map(|(_, note, _)| *note).collect();
    let analysed = melody::roles(key, &line, spans);
    notes
        .into_iter()
        .zip(analysed)
        .map(|((step, note, alone), analysis)| Played {
            step,
            pitch: note.pitch,
            tick: note.tick,
            analysis,
            alone,
        })
        .collect()
}

fn stands_out(spans: &[ChordSpan], note: &Played) -> bool {
    let under = spans.iter().find(|span| span.contains(note.tick));
    let in_chord = |chord: Chord| chord.contains(PitchClass::of(note.pitch));
    match (&note.analysis, under) {
        (_, None) => false,
        (_, Some(span)) if in_chord(span.chord) => false,
        (_, Some(_)) if !note.alone => true,
        (Some(analysis), Some(_)) => {
            let unexplained =
                matches!(analysis.role, NoteRole::Outside | NoteRole::Leap | NoteRole::Colour);
            unexplained
                && !matches!(analysis.reason.key, TextKey::RolePedal | TextKey::RoleAppoggiatura)
        }
        (None, Some(_)) => true,
    }
}

fn alternatives(
    content: &Content,
    key: Key,
    before: &[Chord],
    step: u16,
    standing: Option<Chord>,
    seed: u32,
) -> Vec<Chip> {
    suggest::next_chords(key, before, ALTERNATIVES + standing.iter().len(), seed)
        .into_iter()
        .filter(|suggestion| standing != Some(suggestion.value.chord))
        .take(ALTERNATIVES)
        .map(|suggestion| {
            let chord = suggestion.value.chord;
            let ChordEvent { root, quality, bass, .. } = chord.at_step(step);
            Chip {
                name: chord.name(key),
                detail: suggestion.value.numeral.to_string(),
                why: content.theory().fill(&suggestion.reason, key),
                current: false,
                action: Action::PutChord { step, root, quality, bass },
            }
        })
        .collect()
}

fn leading_to(chords: &[Chord], index: usize) -> &[Chord] {
    let range = if index == 0 { chords.get(1..) } else { chords.get(..index) };
    range.unwrap_or(&[])
}

fn harmony(content: &Content, project: &Project, id: PatternId, pattern: &Pattern) -> Harmony {
    let key = key_of(project, pattern);
    let length = pattern.length_ticks();
    let spans = span::from_events(&pattern.chords, length);
    let chords: Vec<Chord> = spans.iter().map(|span| span.chord).collect();
    let numerals = roman::analyse(key, &chords);
    let cadences = cadence::detect_in_bars(key, &spans, pattern.meter.bar_ticks());
    let heard: Vec<(Line, Vec<Played>)> = lines(project, pattern)
        .into_iter()
        .map(|line| {
            let notes = played(key, line.clip, &spans, length);
            (line, notes)
        })
        .collect();
    let term = |reason: &Reason| content.theory().term(reason, key);
    let part = chords::part_of(content, project);
    let mut views = Vec::new();
    for (index, span) in spans.iter().enumerate() {
        let step = pattern.chords.get(index).map_or(0, |event| event.step);
        let previous = index.checked_sub(1).or(chords.len().checked_sub(1));
        let previous = previous.filter(|at| *at != index).and_then(|at| chords.get(at)).copied();
        let motion: Option<TermView> = previous.map(|from| {
            let motion = progression::classify(key, from, span.chord);
            term(&motion.reason(from, span.chord))
        });
        let arrival = cadences.iter().find(|cadence| cadence.arrival == index);
        let out = heard.iter().flat_map(|(line, notes)| {
            notes
                .iter()
                .filter(|note| span.contains(note.tick) && stands_out(&spans, note))
                .map(|note| OutNote { track: line.track, step: note.step, pitch: note.pitch })
        });
        views.push(ChordView {
            step,
            steps: u16::try_from((span.end_tick - span.start_tick) / span::CHORD_STEP_TICKS)
                .unwrap_or(u16::MAX),
            start_tick: span.start_tick,
            end_tick: span.end_tick,
            name: span.chord.name(key),
            root: span.chord.root,
            quality: span.chord.quality,
            bass: span.chord.bass,
            numeral: numerals.get(index).map_or_else(String::new, ToString::to_string),
            tones: span.chord.pitch_classes(),
            guide: chords::guide(content, key, span.chord),
            motion,
            cadence: arrival.map(|cadence| term(&cadence.reason())),
            out: out.collect(),
            alternatives: alternatives(
                content,
                key,
                leading_to(&chords, index),
                step,
                Some(span.chord),
                project.seed,
            ),
            shape: shaper::shape(content, key, span.chord),
            inversions: shaper::inversions(content, key, span.chord),
            said: shaper::said(content, key, span.chord),
            pitches: part.map_or_else(Vec::new, |part| chords::voice(span.chord, part)),
            kinds: shaper::kinds(content, key, span.chord),
        });
    }
    let notes = heard.iter().flat_map(|(line, notes)| {
        notes.iter().filter(|note| note.alone).filter_map(|note| {
            let analysis = note.analysis.as_ref()?;
            let TermView { name, text } = term(&analysis.reason);
            Some(NoteRoleView {
                track: line.track,
                step: note.step,
                pitch: note.pitch,
                kind: kind(analysis.role),
                name,
                text,
            })
        })
    });
    let notes = notes.collect();
    Harmony {
        pattern: id,
        chords: views,
        openings: openings(content, project, pattern, key, &spans),
        notes,
        palette: palette(content, project, key),
    }
}

fn palette(content: &Content, project: &Project, key: Key) -> Palette {
    let track = chords::sound_slot(content, project);
    let part = chords::part_of(content, project);
    let entry = |chord: Chord, colour: ChordColour| PaletteChord {
        name: chord.name(key),
        colour,
        root: chord.root,
        quality: chord.quality,
        bass: chord.bass,
        numeral: roman::Numeral::of(key, chord).to_string(),
        pitches: part.map_or_else(Vec::new, |part| chords::voice(chord, part)),
    };
    let pads = palette::pads(key)
        .into_iter()
        .map(|pad| PalettePad {
            chord: entry(pad.chord, ChordColour::Plain),
            function: match pad.function {
                palette::Function::Home => ChordFunction::Home,
                palette::Function::Away => ChordFunction::Away,
                palette::Function::Tense => ChordFunction::Tense,
            },
            borrowed: pad.borrowed,
            colours: palette::colours(key, pad.chord)
                .into_iter()
                .map(|coloured| {
                    let colour = match coloured.colour {
                        palette::Colour::Seventh => ChordColour::Seventh,
                        palette::Colour::Ninth => ChordColour::Ninth,
                        palette::Colour::Sus2 => ChordColour::Sus2,
                        palette::Colour::Sus4 => ChordColour::Sus4,
                        palette::Colour::ThirdInBass => ChordColour::ThirdInBass,
                        palette::Colour::FifthInBass => ChordColour::FifthInBass,
                    };
                    entry(coloured.chord, colour)
                })
                .collect(),
        })
        .collect();
    Palette { track, pads }
}

fn openings(
    content: &Content,
    project: &Project,
    pattern: &Pattern,
    key: Key,
    spans: &[ChordSpan],
) -> Vec<ChordOpening> {
    let bar = pattern.meter.bar_ticks();
    (0..u32::from(pattern.bars))
        .map(|number| number * bar)
        .filter(|tick| tick.is_multiple_of(span::CHORD_STEP_TICKS))
        .filter(|tick| spans.iter().all(|span| span.start_tick != *tick))
        .filter_map(|start_tick| {
            let step = u16::try_from(start_tick / span::CHORD_STEP_TICKS).ok()?;
            let before: Vec<Chord> = spans
                .iter()
                .filter(|span| span.start_tick < start_tick)
                .map(|span| span.chord)
                .collect();
            let alternatives = alternatives(content, key, &before, step, None, project.seed);
            let next = spans.iter().map(|span| span.start_tick).find(|tick| *tick > start_tick);
            let end_tick = next.unwrap_or(u32::MAX).min(start_tick + bar);
            Some(ChordOpening { step, start_tick, end_tick, alternatives })
        })
        .collect()
}
