use lp_engine::command as cmd;
use lp_model::{
    ChordPart, ChordRhythm, ChordSpread, Key, Note, Pattern, PatternId, PitchClass, Project, RowId,
    TrackId, TrackKind, TrackRole, limits,
};
use lp_theory::chord::{Chord, Member};
use lp_theory::voicing::{self, Lowest, Spread, VoicingSpec};
use lp_theory::{key, span};

use crate::content::{Content, Problem};
use crate::edit::{self, Cell, Edit};
use crate::protocol::{GuideLevel, GuideRow, GuideWords, Reason};

pub(crate) const VOICES: u8 = 4;
pub(crate) const VELOCITY: u8 = 92;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Voiced {
    pub(crate) tick: u32,
    pub(crate) gate: u32,
    pub(crate) pitches: Vec<u8>,
}

fn spec(part: ChordPart) -> VoicingSpec {
    VoicingSpec {
        low: part.low,
        high: part.high,
        voices: VOICES,
        spread: match part.spread {
            ChordSpread::Close => Spread::Close,
            ChordSpread::Open => Spread::Open,
        },
        lowest: Lowest::Named,
    }
}

pub(crate) fn voiced(pattern: &Pattern, part: ChordPart) -> Vec<Voiced> {
    let spans = span::from_events(&pattern.chords, pattern.length_ticks());
    let chords: Vec<Chord> = spans.iter().map(|span| span.chord).collect();
    let voicings = voicing::lead(&chords, spec(part));
    match part.rhythm {
        ChordRhythm::Held => spans
            .iter()
            .zip(voicings)
            .filter(|(_, pitches)| !pitches.is_empty())
            .map(|(span, pitches)| Voiced {
                tick: span.start_tick,
                gate: span.end_tick - span.start_tick,
                pitches,
            })
            .collect(),
    }
}

pub(crate) fn voice(chord: Chord, part: ChordPart) -> Vec<u8> {
    voicing::lead(&[chord], spec(part)).into_iter().next().unwrap_or_default()
}

pub(crate) fn guide(content: &Content, key: Key, chord: Chord) -> Vec<GuideRow> {
    let words = &content.chord_words().guide;
    let named = chord.name(key);
    (0..12)
        .map(|semitones| {
            let class = PitchClass::of(semitones);
            let say = |text: &str, member: &str| {
                text.replace("{note}", &chord.note_name(key, class))
                    .replace("{chord}", &named)
                    .replace("{member}", member)
            };
            let member = chord.member(class);
            let (level, words) = match member {
                Some(Member::Root) => (GuideLevel::Root, say(&words.root, "")),
                Some(member) => (GuideLevel::Tone, say(&words.member, member_word(words, member))),
                None if chord.bass == Some(class) => (GuideLevel::Tone, say(&words.bass, "")),
                None if key::contains_class(key, class) => {
                    (GuideLevel::Scale, say(&words.scale, ""))
                }
                None => (GuideLevel::Outside, String::new()),
            };
            GuideRow { class, level, words }
        })
        .collect()
}

pub(crate) fn member_word(words: &GuideWords, member: Member) -> &str {
    match member {
        Member::Root => &words.members.root,
        Member::Second => &words.members.second,
        Member::Third => &words.members.third,
        Member::Fourth => &words.members.fourth,
        Member::Fifth => &words.members.fifth,
        Member::Sixth => &words.members.sixth,
        Member::Seventh => &words.members.seventh,
        Member::Ninth => &words.members.ninth,
    }
}

pub(crate) fn part_of(content: &Content, project: &Project) -> Option<ChordPart> {
    project.tracks.iter().find_map(lp_model::Track::chord_part).or_else(|| content.chord_part())
}

pub(crate) fn write_notes(
    content: &Content,
    project: &mut Project,
    pattern: PatternId,
    track: TrackId,
    steps: Option<&[u16]>,
) -> Edit {
    edit::require_kit(project, track, false)?;
    let part = part_of(content, project).ok_or(Reason::InvalidDocument)?;
    let lane = project.pattern(pattern).ok_or(Reason::UnknownPattern)?;
    if let Some(steps) = steps
        && steps.iter().any(|step| lane.chords.iter().all(|chord| chord.step != *step))
    {
        return Err(Reason::UnknownChord);
    }
    let wanted = |tick: u32| {
        steps.is_none_or(|steps| {
            steps.iter().any(|step| u32::from(*step) * span::CHORD_STEP_TICKS == tick)
        })
    };
    let chosen: Vec<Voiced> =
        voiced(lane, part).into_iter().filter(|chord| wanted(chord.tick)).collect();
    let grid = edit::grid_of(project, pattern, track);
    let cells: Vec<(Cell, &Voiced)> = chosen
        .iter()
        .filter(|chord| chord.tick % u32::from(grid.ticks()) == 0)
        .filter_map(|chord| {
            let step = u16::try_from(chord.tick / u32::from(grid.ticks())).ok()?;
            Some((Cell { pattern, track, row: RowId(0), step }, chord))
        })
        .collect();
    if cells.iter().any(|(cell, _)| edit::occupied(project, *cell)) {
        return Err(Reason::StepsInTheWay);
    }
    for (cell, chord) in cells {
        for pitch in &chord.pitches {
            let gate_ticks = chord.gate.min(limits::GATE_TICKS);
            let note = Note { pitch: *pitch, velocity: VELOCITY, gate_ticks, offset_ticks: 0 };
            edit::put_note(project, cell, note)?;
        }
    }
    Ok(())
}

pub(crate) fn engine_clip(pattern: usize, track: TrackId) -> Option<cmd::ClipId> {
    let number = limits::CLIPS + pattern * limits::TRACKS + track.index();
    u16::try_from(number).ok().map(cmd::ClipId)
}

pub(crate) fn parts(project: &Project) -> [Option<ChordPart>; limits::TRACKS] {
    project.tracks.each_ref().map(lp_model::Track::chord_part)
}

pub(crate) fn heard_by(project: &Project) -> Option<TrackId> {
    let chords =
        project.tracks.iter().position(|track| matches!(track.kind, TrackKind::Chords { .. }));
    chords.and_then(TrackId::from_index)
}

pub(crate) fn with_a_sound_to_hear(content: &Content, project: &Project) -> Option<Project> {
    if heard_by(project).is_some() {
        return None;
    }
    let mut heard = project.clone();
    let index = content.add_part(&mut heard, TrackRole::Chords).ok()?;
    let track = heard.tracks.get_mut(index)?;
    if let TrackKind::Chords { instrument, .. } = track.kind {
        track.kind = TrackKind::Melodic { instrument, line: None };
    }
    Some(heard)
}

pub(crate) fn sound_slot(content: &Content, project: &Project) -> Option<TrackId> {
    heard_by(project).or_else(|| {
        let heard = with_a_sound_to_hear(content, project)?;
        let added = heard.tracks.iter().zip(&project.tracks).position(|(now, before)| {
            now.kind != TrackKind::Empty && before.kind == TrackKind::Empty
        })?;
        TrackId::from_index(added)
    })
}

pub(crate) fn ensure_heard(content: &Content, project: &mut Project) -> Edit {
    if heard_by(project).is_some() {
        return Ok(());
    }
    match content.add_part(project, TrackRole::Chords) {
        Ok(_) | Err(Problem::Full(_)) => Ok(()),
        Err(Problem::NoPreset(_) | Problem::Unusable(_)) => Err(Reason::InvalidDocument),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voiced_part_has_its_own_place_in_the_engine_after_the_songs_clips() {
        let last = TrackId::from_index(limits::TRACKS - 1).expect("a track");
        let place = engine_clip(limits::PATTERNS - 1, last).expect("a clip number");
        assert_eq!(usize::from(place.0) + 1, usize::from(lp_engine::Limits::FULL.clips));
        let first = engine_clip(0, TrackId(0)).expect("a clip number");
        assert_eq!(usize::from(first.0), limits::CLIPS);
    }
}
