use std::collections::BTreeMap;
use std::sync::Arc;

use lp_model::{
    ChordEvent, ChordQuality, Clip, ClipId, Key, Pattern, PatternId, PitchClass, Project, StepDiv,
    TrackId, limits,
};
use lp_theory::chord::Chord;
use lp_theory::roman;

use crate::edit::Edit;
use crate::protocol::{Limit, Reason};
use crate::slots::{free_clip, put_clip};
use crate::view::clip_uses;

pub(crate) fn pattern_mut(project: &mut Project, id: PatternId) -> Result<&mut Pattern, Reason> {
    project.patterns.get_mut(id.index()).map(Arc::make_mut).ok_or(Reason::UnknownPattern)
}

pub(crate) fn put_part(project: &mut Project, id: PatternId, track: TrackId, clip: Clip) -> Edit {
    let current = project
        .pattern(id)
        .ok_or(Reason::UnknownPattern)?
        .clips
        .get(track.index())
        .copied()
        .ok_or(Reason::UnknownTrack)?;
    let own = match current {
        Some(own) if clip_uses(project, own) < 2 => own,
        _ => free_clip(project).ok_or(Reason::LimitReached { limit: Limit::Clips })?,
    };
    put_clip(project, own, clip);
    let slot = pattern_mut(project, id)?.clips.get_mut(track.index());
    *slot.ok_or(Reason::UnknownTrack)? = Some(own);
    Ok(())
}

pub(crate) type Replacing = Option<(TrackId, StepDiv)>;

pub(crate) fn fits(project: &Project, pattern: &Pattern, bars: u8) -> bool {
    fits_with(project, pattern, bars, None)
}

pub(crate) fn fits_with(
    project: &Project,
    pattern: &Pattern,
    bars: u8,
    replacing: Replacing,
) -> bool {
    let within = |step: StepDiv| {
        pattern
            .meter
            .steps_per_bar(step)
            .is_some_and(|steps| steps * u32::from(bars) <= u32::from(limits::STEPS))
    };
    let kept = |track: usize| replacing.is_none_or(|(replaced, _)| replaced.index() != track);
    bars > 0
        && within(ChordEvent::STEP)
        && replacing.is_none_or(|(_, grid)| within(grid))
        && pattern
            .clips
            .iter()
            .enumerate()
            .filter(|(track, _)| kept(*track))
            .filter_map(|(_, id)| id.and_then(|id| project.clip(id)))
            .all(|clip| within(clip.step))
}

pub(crate) fn lengthen(project: &mut Project, id: PatternId, steps: u16) -> Edit {
    lengthen_with(project, id, steps, None)
}

pub(crate) fn lengthen_with(
    project: &mut Project,
    id: PatternId,
    steps: u16,
    replacing: Replacing,
) -> Edit {
    let pattern = project.pattern(id).ok_or(Reason::UnknownPattern)?;
    if pattern.chord_steps() >= u32::from(steps) {
        return Ok(());
    }
    let per_bar = pattern.meter.steps_per_bar(ChordEvent::STEP).ok_or(Reason::OutOfRange)?;
    let bars = u8::try_from(u32::from(steps).div_ceil(per_bar)).map_err(|_| Reason::OutOfRange)?;
    if !fits_with(project, pattern, bars, replacing) {
        return Err(Reason::OutOfRange);
    }
    let before = project.clone();
    pattern_mut(project, id)?.bars = bars;
    keep_clip_lengths(&before, project, id)
}

type Slot = (PatternId, TrackId);

struct Version {
    clip: Clip,
    slots: Vec<Slot>,
}

fn slots_of(project: &Project) -> BTreeMap<ClipId, Vec<Slot>> {
    let mut slots: BTreeMap<ClipId, Vec<Slot>> = BTreeMap::new();
    for (index, pattern) in project.patterns.iter().enumerate() {
        for (track, clip) in pattern.clips.iter().enumerate() {
            let ids = (PatternId::from_index(index), TrackId::from_index(track));
            if let (Some(clip), (Some(pattern), Some(track))) = (clip, ids) {
                slots.entry(*clip).or_default().push((pattern, track));
            }
        }
    }
    slots
}

fn kept_length(before: &Project, project: &Project, old: &Clip, id: PatternId) -> Clip {
    match before.pattern(id).zip(project.pattern(id)) {
        Some((was, now)) if old.length.is_none() && was.length_ticks() != now.length_ticks() => {
            Clip { length: u16::try_from(old.steps_in(was)).ok(), ..old.clone() }
        }
        _ => old.clone(),
    }
}

fn keep_clip_lengths(before: &Project, project: &mut Project, changed: PatternId) -> Edit {
    for (id, slots) in slots_of(before) {
        if !slots.iter().any(|(pattern, _)| *pattern == changed) {
            continue;
        }
        let Some(old) = before.clip(id) else { continue };
        let mut versions: Vec<Version> = Vec::new();
        for slot in slots {
            let clip = kept_length(before, project, old, slot.0);
            match versions.iter_mut().find(|version| version.clip == clip) {
                Some(version) => version.slots.push(slot),
                None => versions.push(Version { clip, slots: vec![slot] }),
            }
        }
        let kept = versions.iter().position(|version| version.clip == **old).unwrap_or(0);
        for (index, version) in versions.into_iter().enumerate() {
            if index == kept {
                if version.clip != **old {
                    put_clip(project, id, version.clip);
                }
                continue;
            }
            let own = free_clip(project).ok_or(Reason::LimitReached { limit: Limit::Clips })?;
            put_clip(project, own, version.clip);
            for (pattern, track) in version.slots {
                let slot = pattern_mut(project, pattern)?.clips.get_mut(track.index());
                *slot.ok_or(Reason::UnknownTrack)? = Some(own);
            }
        }
    }
    Ok(())
}

pub(crate) fn put_chord(project: &mut Project, id: PatternId, chord: ChordEvent) -> Edit {
    let pattern = pattern_mut(project, id)?;
    let last = pattern.chord_steps().min(u32::from(limits::STEPS));
    if u32::from(chord.step) >= last {
        return Err(Reason::OutOfRange);
    }
    match pattern.chords.binary_search_by_key(&chord.step, |known| known.step) {
        Ok(at) => {
            if let Some(known) = pattern.chords.get_mut(at) {
                *known = chord;
            }
        }
        Err(at) => pattern.chords.insert(at, chord),
    }
    Ok(())
}

pub(crate) fn remove_chord(project: &mut Project, id: PatternId, step: u16) -> Edit {
    let pattern = pattern_mut(project, id)?;
    let at = pattern.chords.binary_search_by_key(&step, |known| known.step);
    pattern.chords.remove(at.map_err(|_| Reason::UnknownChord)?);
    Ok(())
}

fn reshape_chord(
    project: &mut Project,
    id: PatternId,
    step: u16,
    reshape: impl FnOnce(Chord) -> Result<Chord, Reason>,
) -> Edit {
    let pattern = pattern_mut(project, id)?;
    let at = pattern.chords.binary_search_by_key(&step, |known| known.step);
    let known = pattern.chords.get_mut(at.map_err(|_| Reason::UnknownChord)?);
    let known = known.ok_or(Reason::UnknownChord)?;
    *known = reshape(Chord::from(*known))?.at_step(step);
    Ok(())
}

pub(crate) fn toggle_chord_tone(
    project: &mut Project,
    id: PatternId,
    step: u16,
    pitch: PitchClass,
) -> Edit {
    let key = pattern_mut(project, id)?.key.unwrap_or(project.key);
    reshape_chord(project, id, step, |chord| {
        let root = || chord.note_name(key, chord.root);
        chord.toggled(pitch).ok_or_else(|| Reason::ChordKeepsItsRoot { root: root() })
    })
}

pub(crate) fn set_chord_bass(
    project: &mut Project,
    id: PatternId,
    step: u16,
    bass: Option<PitchClass>,
) -> Edit {
    reshape_chord(project, id, step, |chord| Ok(chord.over(bass)))
}

pub(crate) fn set_chord_quality(
    project: &mut Project,
    id: PatternId,
    step: u16,
    quality: ChordQuality,
) -> Edit {
    reshape_chord(project, id, step, |chord| Ok(chord.with_quality(quality)))
}

pub(crate) fn move_chord(project: &mut Project, id: PatternId, step: u16, to: u16) -> Edit {
    let pattern = pattern_mut(project, id)?;
    let at = pattern.chords.binary_search_by_key(&step, |known| known.step);
    let moved =
        *pattern.chords.get(at.map_err(|_| Reason::UnknownChord)?).ok_or(Reason::UnknownChord)?;
    if to == step {
        return Ok(());
    }
    let taken = pattern.chords.iter().any(|known| known.step == to);
    if taken || u32::from(to) >= pattern.chord_steps() {
        return Err(Reason::OutOfRange);
    }
    remove_chord(project, id, step)?;
    put_chord(project, id, ChordEvent { step: to, ..moved })
}

pub(crate) fn set_key(project: &mut Project, key: Key) {
    let from = std::mem::replace(&mut project.key, key);
    for pattern in &mut project.patterns {
        if pattern.key.is_some() || pattern.chords.is_empty() {
            continue;
        }
        for event in &mut Arc::make_mut(pattern).chords {
            *event = roman::transfer(Chord::from(*event), from, key).at_step(event.step);
        }
    }
}
