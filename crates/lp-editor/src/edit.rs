use std::collections::BTreeMap;
use std::sync::Arc;

use lp_engine::module;
use lp_engine::params::{EQ, MIX, MIX_LEVEL, MIX_PAN, MIX_SEND_A, MIX_SEND_B, SHELL};
use lp_model::{
    ChordEvent, ChordPart, Clip, ClipId, Fx, InstrumentId, Lock, LockMode, Meter, ModKind,
    ModuleRef, Note, ParamId, ParamTarget, Pattern, PatternId, Project, RowId, Step, StepDiv,
    Swing, Track, TrackId, TrackKind, TrackRole, limits,
};
use lp_module::{Descriptor, Kind};

use crate::content::{Content, KIT_PITCH, Preset, Problem, default_level};
use crate::diff::Params;
use crate::patterns::pattern_mut;
use crate::protocol::{Action, ChordNotes, InsertAt, Limit, ParamAddress, Reason};
use crate::samples;
use crate::slots::{free_clip, put_clip, put_instrument};
use crate::steps;
use crate::view::clip_uses;
use crate::{beat, chain, chords, modulation, patterns, song_rows};

const LOUDEST: f32 = 127.0;
const ORDINARY_VELOCITY: u8 = 100;
const LENGTHS_PER_STEP: u16 = 4;

pub(crate) type Edit = Result<(), Reason>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Selection {
    pub(crate) pattern: PatternId,
    pub(crate) focus: Option<TrackId>,
    pub(crate) row: Option<u16>,
    pub(crate) insert: Option<InsertAt>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Cell {
    pub(crate) pattern: PatternId,
    pub(crate) track: TrackId,
    pub(crate) row: RowId,
    pub(crate) step: u16,
}

pub(crate) fn apply(
    content: &Content,
    project: &mut Project,
    selection: &mut Selection,
    action: &Action,
) -> Edit {
    let pattern = selection.pattern;
    let cell = |track, row, step| Cell { pattern, track, row, step };
    let melodic_row = RowId(0);
    match *action {
        Action::SetTempo { cbpm, .. } => set_tempo(project, cbpm),
        Action::SetKey { key } => {
            patterns::set_key(project, key);
            Ok(())
        }
        Action::ApplyPatternTemplate { ref template, track } => {
            beat::apply(content, project, selection, template, track)
        }
        Action::PutChord { step, root, quality, bass } => {
            patterns::lengthen(project, pattern, step.saturating_add(1))?;
            let chord = ChordEvent { bass, ..ChordEvent::plain(step, root, quality) };
            patterns::put_chord(project, pattern, chord)
        }
        Action::WriteChordNotes { track, chords: ChordNotes::One { step } } => {
            chords::write_notes(content, project, pattern, track, Some(&[step]))
        }
        Action::WriteChordNotes { track, chords: ChordNotes::All } => {
            chords::write_notes(content, project, pattern, track, None)
        }
        Action::RemoveChord { step } => patterns::remove_chord(project, pattern, step),
        Action::MoveChord { step, to } => patterns::move_chord(project, pattern, step, to),
        Action::ToggleChordTone { step, pitch } => {
            patterns::toggle_chord_tone(project, pattern, step, pitch)
        }
        Action::SetChordBass { step, bass } => {
            patterns::set_chord_bass(project, pattern, step, bass)
        }
        Action::SetChordQuality { step, quality } => {
            patterns::set_chord_quality(project, pattern, step, quality)
        }
        Action::SetChordPart { track, part } => set_chord_part(project, track, part),
        Action::SetParam { address, value, .. } => set_param(project, address, value),
        Action::SetModSlot { instrument, slot, kind } => {
            set_mod_slot(project, instrument, slot, kind)
        }
        Action::SetModTarget { instrument, slot, target } => {
            modulation::set_target(instrument_mut(project, instrument)?, usize::from(slot), target)
        }
        Action::PutStep { track, row, step, velocity, .. } => {
            put_hit(project, cell(track, row, step), velocity.map(velocity_of).transpose()?)
        }
        Action::ClearStep { track, row, step, .. } => clear_step(project, cell(track, row, step)),
        Action::PutNote { track, step, pitch, velocity, .. } => {
            let velocity = velocity.map(velocity_of).transpose()?;
            write_note(project, cell(track, melodic_row, step), pitch, velocity)
        }
        Action::RemoveNote { track, step, pitch, .. } => {
            remove_note(project, cell(track, melodic_row, step), pitch)
        }
        Action::SetStepVelocity { track, row, step, pitch, velocity, .. } => {
            let velocity = velocity_of(velocity)?;
            change_notes(project, cell(track, row, step), pitch, |note| note.velocity = velocity)
        }
        Action::ResizeNote { track, row, step, pitch, length_steps, .. } => {
            resize_notes(project, cell(track, row, step), pitch, length_steps)
        }
        Action::WriteLock { track, row, step, target, param, value, mode, .. } => {
            let cell = cell(track, row, step);
            let known = existing_step(project, cell).ok().and_then(|step| {
                step.locks.iter().find(|lock| same_lock(lock, target, param)).copied()
            });
            let (ramp, random) = known.map_or((false, 0.0), |known| (known.ramp, known.random));
            write_lock(project, cell, Lock { target, param, value, mode, ramp, random })
        }
        Action::ClearLock { track, row, step, target, param } => {
            clear_lock(project, cell(track, row, step), target, param)
        }
        Action::SetEngine { instrument, ref module } => {
            set_engine(content, project, instrument, module)
        }
        Action::ApplyPreset { instrument, ref preset } => {
            let preset = content.preset(preset).and_then(Preset::instrument);
            apply_instrument(project, instrument, preset.ok_or(Reason::UnknownPreset)?)
        }
        Action::AddTrack { role } => add_track(content, project, selection, role),
        Action::RemoveTrack { track } => remove_track(project, track),
        Action::SetTrackMute { track, mute } => {
            used_track(project, track)?.mute = mute;
            Ok(())
        }
        Action::SetTrackSolo { track, solo } => {
            used_track(project, track)?.solo = solo;
            Ok(())
        }
        Action::NewPattern { ref meter, bars } => new_pattern(project, selection, meter, bars),
        Action::DuplicatePattern { pattern } => {
            let source = project.pattern(pattern).ok_or(Reason::UnknownPattern)?;
            let copy = Pattern::clone(source);
            push_pattern(project, selection, copy)
        }
        Action::MakeUnique { pattern, track } => make_unique(project, pattern, track),
        Action::SetSwing { pattern, percent, .. } => set_swing(project, pattern, percent),
        _ => chain::apply(content, project, action)
            .or_else(|| steps::apply(project, pattern, action))
            .unwrap_or_else(|| apply_to_song(project, selection, action)),
    }
}

fn apply_to_song(project: &mut Project, selection: &mut Selection, action: &Action) -> Edit {
    match *action {
        Action::AddSongRow { pattern, at } => {
            song_rows::add_row(project, pattern, at)?;
            selection.row = Some(at);
            Ok(())
        }
        Action::DuplicateSongRow { row } => {
            song_rows::duplicate_row(project, row)?;
            selection.row = row.checked_add(1);
            Ok(())
        }
        Action::RemoveSongRow { row } => {
            song_rows::remove_row(project, row)?;
            selection.row = None;
            Ok(())
        }
        Action::ShiftSongRepeats { row, by } => song_rows::shift_repeats(project, row, by),
        Action::RemoveKitRow { track, row } => crate::kits::remove_row(project, track, row),
        Action::ToggleSongMute { row, track } => song_rows::toggle_mute(project, row, track),
        Action::UseSample { instrument, sample } => {
            samples::use_sample(project, instrument, sample)
        }
        Action::SetSampleMode { instrument, mode } => samples::set_mode(project, instrument, mode),
        Action::SliceSample { instrument, by, .. } => samples::slice(project, instrument, by),
        Action::MoveSlice { instrument, slice, frame, snap, .. } => {
            samples::move_slice(project, instrument, slice, frame, snap)
        }
        Action::AddSlice { instrument, frame, snap } => {
            samples::add_slice(project, instrument, frame, snap)
        }
        Action::RemoveSlice { instrument, slice } => {
            samples::remove_slice(project, instrument, slice)
        }
        Action::ReverseSlice { instrument, slice, reversed } => {
            samples::reverse_slice(project, instrument, slice, reversed)
        }
        Action::SliceToPattern { track } => slice_to_pattern(project, selection.pattern, track),
        Action::RemoveSample { sample } => samples::remove_sample(project, sample),
        _ => Err(Reason::InvalidDocument),
    }
}

fn slice_to_pattern(project: &mut Project, pattern: PatternId, track: TrackId) -> Edit {
    let Some(TrackKind::Melodic { instrument, .. }) = project.track(track).map(|track| &track.kind)
    else {
        return Err(Reason::WrongTrackKind);
    };
    let used = samples::sampler(project, *instrument)?;
    if used.mode != lp_model::SampleMode::Sliced {
        return Err(Reason::OutOfRange);
    }
    let frames = project.samples.get(used.sample).ok_or(Reason::UnknownSample)?.frames;
    let parts = crate::view::slice_parts(used, frames);
    let firsts: Vec<u32> = parts.iter().map(|part| part.first).collect();
    let bar_ticks = project.pattern(pattern).ok_or(Reason::UnknownPattern)?.meter.bar_ticks();
    let laid = samples::laid_out(&firsts, frames, project.tempo_cbpm, bar_ticks);
    let cell = |step| Cell { pattern, track, row: RowId(0), step };
    let step_ticks = match clip_at(project, cell(0))? {
        Some(clip) => {
            let clip = project.clips.get_mut(clip.index()).ok_or(Reason::UnknownStep)?;
            Arc::make_mut(clip).lanes.iter_mut().for_each(BTreeMap::clear);
            u32::from(clip.step.ticks())
        }
        None => u32::from(StepDiv::Sixteenth.ticks()),
    };
    let sixteenths_per_bar = bar_ticks / u32::from(lp_model::ChordEvent::STEP.ticks());
    let wanted = u16::try_from(laid.bars * sixteenths_per_bar).unwrap_or(u16::MAX);
    if patterns::lengthen(project, pattern, wanted).is_err() {
        let most = u32::from(limits::STEPS) * step_ticks / bar_ticks.max(1);
        let fitting = u16::try_from(most * sixteenths_per_bar).unwrap_or(u16::MAX);
        patterns::lengthen(project, pattern, fitting).ok();
    }
    for (part, tick) in parts.iter().zip(&laid.ticks) {
        let Ok(step) = u16::try_from((tick + step_ticks / 2) / step_ticks) else { break };
        match write_note(project, cell(step), part.pitch, None) {
            Ok(()) | Err(Reason::UnknownStep | Reason::LimitReached { .. }) => {}
            Err(reason) => return Err(reason),
        }
    }
    Ok(())
}

pub(crate) fn check_tempo(cbpm: u32) -> Edit {
    in_range((limits::TEMPO_MIN..=limits::TEMPO_MAX).contains(&cbpm))
}

pub(crate) fn full(limit: Limit) -> Reason {
    Reason::LimitReached { limit }
}

pub(crate) fn in_range(ok: bool) -> Edit {
    if ok { Ok(()) } else { Err(Reason::OutOfRange) }
}

fn check_velocity(velocity: u8) -> Edit {
    in_range((1..=limits::MIDI_MAX).contains(&velocity))
}

fn check_gate(gate_ticks: u32) -> Edit {
    in_range((1..=limits::GATE_TICKS).contains(&gate_ticks))
}

fn check_note(note: Note) -> Edit {
    in_range(note.pitch <= limits::MIDI_MAX)?;
    check_velocity(note.velocity)?;
    check_gate(note.gate_ticks)
}

fn set_tempo(project: &mut Project, cbpm: u32) -> Edit {
    check_tempo(cbpm)?;
    project.tempo_cbpm = cbpm;
    Ok(())
}

fn used_track(project: &mut Project, id: TrackId) -> Result<&mut Track, Reason> {
    project
        .tracks
        .get_mut(id.index())
        .filter(|track| track.kind != TrackKind::Empty)
        .ok_or(Reason::UnknownTrack)
}

pub(crate) fn has_param(descriptor: &Descriptor, param: ParamId) -> Edit {
    if descriptor.params.iter().any(|known| ParamId::from(known.id) == param) {
        Ok(())
    } else {
        Err(Reason::UnknownParam)
    }
}

fn known_module(id: &str) -> Result<&'static Descriptor, Reason> {
    module(id).ok_or(Reason::UnknownModule)
}

pub(crate) fn check_param(project: &Project, address: ParamAddress, value: f32) -> Edit {
    in_range((0.0..=1.0).contains(&value))?;
    let mut trial = Project::clone(project);
    set_param(&mut trial, address, value)
}

fn set_param(project: &mut Project, address: ParamAddress, value: f32) -> Edit {
    in_range((0.0..=1.0).contains(&value))?;
    let (params, param, descriptor): (&mut Params, ParamId, &Descriptor) = match address {
        ParamAddress::InstrumentSource { instrument, param } => {
            let instrument = instrument_mut(project, instrument)?;
            let descriptor = known_module(&instrument.source.module)?;
            (&mut instrument.source.params, param, descriptor)
        }
        ParamAddress::InstrumentShell { instrument, param } => {
            (&mut instrument_mut(project, instrument)?.shell, param, &SHELL)
        }
        ParamAddress::InstrumentSlot { instrument, slot, param } => {
            let slots = &mut instrument_mut(project, instrument)?.slots;
            let slot = slots.get_mut(usize::from(slot)).and_then(Option::as_mut);
            let slot = slot.ok_or(Reason::UnknownSlot)?;
            (&mut slot.params, param, modulation::descriptor(slot.kind))
        }
        ParamAddress::TrackEq { track, param } => {
            (&mut used_track(project, track)?.eq.params, param, &EQ)
        }
        ParamAddress::TrackInsert { track, slot, param } => {
            insert_params(&mut used_track(project, track)?.inserts, slot, param)?
        }
        ParamAddress::BusEq { bus, param } => {
            let bus = project.buses.get_mut(usize::from(bus)).ok_or(Reason::UnknownBus)?;
            (&mut bus.eq.params, param, &EQ)
        }
        ParamAddress::BusInsert { bus, slot, param } => {
            let bus = project.buses.get_mut(usize::from(bus)).ok_or(Reason::UnknownBus)?;
            insert_params(&mut bus.inserts, slot, param)?
        }
        ParamAddress::MasterEq { param } => (&mut project.master.eq.params, param, &EQ),
        ParamAddress::MasterInsert { slot, param } => {
            insert_params(&mut project.master.inserts, slot, param)?
        }
        ParamAddress::TrackMix { track, param } => {
            let track = used_track(project, track)?;
            return set_mix(&mut track.level, &mut track.pan, &mut track.sends, param, value);
        }
        ParamAddress::KitRowMix { track, row, param } => {
            let TrackKind::Kit { rows } = &mut used_track(project, track)?.kind else {
                return Err(Reason::WrongTrackKind);
            };
            let row = rows.get_mut(row.index()).ok_or(Reason::UnknownRow)?;
            return set_mix(&mut row.level, &mut row.pan, &mut row.sends, param, value);
        }
    };
    has_param(descriptor, param)?;
    params.insert(param, value);
    Ok(())
}

fn set_mix(
    level: &mut f32,
    pan: &mut f32,
    [send_a, send_b]: &mut [f32; limits::BUSES],
    param: ParamId,
    value: f32,
) -> Edit {
    let fields = [(MIX_LEVEL, level), (MIX_PAN, pan), (MIX_SEND_A, send_a), (MIX_SEND_B, send_b)];
    for (id, field) in fields {
        if ParamId::from(id) == param {
            *field = value;
            return Ok(());
        }
    }
    Err(Reason::UnknownParam)
}

fn insert_params(
    inserts: &mut [Fx],
    slot: u8,
    param: ParamId,
) -> Result<(&mut Params, ParamId, &'static Descriptor), Reason> {
    let fx = inserts.get_mut(usize::from(slot)).ok_or(Reason::UnknownInsert)?;
    let descriptor = known_module(&fx.module.module)?;
    Ok((&mut fx.module.params, param, descriptor))
}

fn instrument_mut(
    project: &mut Project,
    id: InstrumentId,
) -> Result<&mut lp_model::Instrument, Reason> {
    project.instruments.get_mut(id.index()).map(Arc::make_mut).ok_or(Reason::UnknownInstrument)
}

pub(crate) fn clip_at(project: &Project, cell: Cell) -> Result<Option<ClipId>, Reason> {
    let lanes = project.track(cell.track).map_or(0, Track::lanes);
    if lanes == 0 {
        return Err(Reason::UnknownTrack);
    }
    if cell.row.index() >= lanes {
        return Err(Reason::UnknownRow);
    }
    let pattern = project.pattern(cell.pattern).ok_or(Reason::UnknownPattern)?;
    Ok(pattern.clips.get(cell.track.index()).copied().flatten())
}

pub(crate) fn grid_of(project: &Project, pattern: PatternId, track: TrackId) -> StepDiv {
    project
        .pattern(pattern)
        .and_then(|pattern| pattern.clips.get(track.index()).copied().flatten())
        .and_then(|id| project.clip(id))
        .map_or(StepDiv::Sixteenth, |clip| clip.step)
}

pub(crate) fn occupied(project: &Project, cell: Cell) -> bool {
    clip_at(project, cell)
        .ok()
        .flatten()
        .and_then(|id| project.clip(id))
        .and_then(|clip| clip.lanes.get(cell.row.index()))
        .is_some_and(|lane| lane.contains_key(&cell.step))
}

pub(crate) fn new_clip(project: &Project, track: TrackId) -> Clip {
    let lanes = project.track(track).map_or(0, Track::lanes);
    Clip { step: StepDiv::Sixteenth, length: None, lanes: vec![BTreeMap::new(); lanes] }
}

fn ensure_step(project: &mut Project, cell: Cell) -> Result<&mut Clip, Reason> {
    let existing = clip_at(project, cell)?;
    let id = match existing {
        Some(id) => id,
        None => create_clip(project, cell)?,
    };
    let pattern = project.pattern(cell.pattern).cloned().ok_or(Reason::UnknownPattern)?;
    let clip = project.clips.get_mut(id.index()).map(Arc::make_mut).ok_or(Reason::UnknownStep)?;
    let steps = clip.steps_in(&pattern).min(u32::from(limits::STEPS));
    if u32::from(cell.step) >= steps {
        return Err(Reason::UnknownStep);
    }
    Ok(clip)
}

fn create_clip(project: &mut Project, cell: Cell) -> Result<ClipId, Reason> {
    let id = free_clip(project).ok_or(full(Limit::Clips))?;
    let clip = new_clip(project, cell.track);
    put_clip(project, id, clip);
    let pattern = pattern_mut(project, cell.pattern)?;
    *pattern.clips.get_mut(cell.track.index()).ok_or(Reason::UnknownTrack)? = Some(id);
    Ok(id)
}

pub(crate) fn existing_step(project: &mut Project, cell: Cell) -> Result<&mut Step, Reason> {
    let id = clip_at(project, cell)?.ok_or(Reason::UnknownStep)?;
    project
        .clips
        .get_mut(id.index())
        .map(Arc::make_mut)
        .and_then(|clip| clip.lanes.get_mut(cell.row.index()))
        .and_then(|lane| lane.get_mut(&cell.step))
        .ok_or(Reason::UnknownStep)
}

pub(crate) fn require_kit(project: &Project, track: TrackId, kit: bool) -> Edit {
    match project.track(track).map(|track| &track.kind) {
        Some(TrackKind::Kit { .. }) if kit => Ok(()),
        Some(TrackKind::Melodic { .. }) if !kit => Ok(()),
        Some(TrackKind::Kit { .. } | TrackKind::Melodic { .. } | TrackKind::Chords { .. }) => {
            Err(Reason::WrongTrackKind)
        }
        Some(TrackKind::Empty) | None => Err(Reason::UnknownTrack),
    }
}

pub(crate) fn velocity_of(share: f32) -> Result<u8, Reason> {
    in_range(share.is_finite())?;
    let wanted = share * LOUDEST;
    Ok((1..limits::MIDI_MAX)
        .find(|known| f32::from(*known) + 0.5 > wanted)
        .unwrap_or(limits::MIDI_MAX))
}

pub(crate) fn ordinary_velocity() -> u8 {
    ORDINARY_VELOCITY
}

pub(crate) fn velocity_share(velocity: u8) -> f32 {
    f32::from(velocity) / LOUDEST
}

pub(crate) fn put_hit(project: &mut Project, cell: Cell, velocity: Option<u8>) -> Edit {
    require_kit(project, cell.track, true)?;
    let clip = ensure_step(project, cell)?;
    let gate_ticks = u32::from(clip.step.ticks());
    let lane = clip.lanes.get_mut(cell.row.index()).ok_or(Reason::UnknownRow)?;
    let ordinary =
        Note { pitch: KIT_PITCH, velocity: ORDINARY_VELOCITY, gate_ticks, offset_ticks: 0 };
    let step = lane.entry(cell.step).or_insert_with(|| Step::new(vec![ordinary]));
    for note in &mut step.notes {
        note.velocity = velocity.unwrap_or(note.velocity);
    }
    Ok(())
}

fn write_note(project: &mut Project, cell: Cell, pitch: u8, velocity: Option<u8>) -> Edit {
    require_kit(project, cell.track, false)?;
    in_range(pitch <= limits::MIDI_MAX)?;
    let clip = ensure_step(project, cell)?;
    let gate_ticks = u32::from(clip.step.ticks());
    let lane = clip.lanes.get_mut(cell.row.index()).ok_or(Reason::UnknownRow)?;
    let known = lane
        .get(&cell.step)
        .and_then(|step| step.notes.iter().find(|note| note.pitch == pitch).copied());
    let note =
        known.unwrap_or(Note { pitch, velocity: ORDINARY_VELOCITY, gate_ticks, offset_ticks: 0 });
    put_note(project, cell, Note { velocity: velocity.unwrap_or(note.velocity), ..note })
}

fn resize_notes(project: &mut Project, cell: Cell, pitch: Option<u8>, length_steps: f32) -> Edit {
    in_range(length_steps.is_finite())?;
    let id = clip_at(project, cell)?.ok_or(Reason::UnknownStep)?;
    let step_ticks = project.clip(id).ok_or(Reason::UnknownStep)?.step.ticks();
    let shortest_ticks = u32::from(step_ticks / LENGTHS_PER_STEP);
    let most = limits::GATE_TICKS / shortest_ticks;
    let count = nearest_count(length_steps * f32::from(LENGTHS_PER_STEP), most);
    change_notes(project, cell, pitch, |note| note.gate_ticks = count * shortest_ticks)
}

fn nearest_count(wanted: f32, most: u32) -> u32 {
    let (mut low, mut high) = (1, most);
    while low < high {
        let middle = low.midpoint(high);
        if f64::from(middle) + 0.5 > f64::from(wanted) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low
}

fn clear_step(project: &mut Project, cell: Cell) -> Edit {
    existing_step(project, cell)?;
    remove_step(project, cell)
}

pub(crate) fn remove_step(project: &mut Project, cell: Cell) -> Edit {
    let id = clip_at(project, cell)?.ok_or(Reason::UnknownStep)?;
    let clip = project.clips.get_mut(id.index()).map(Arc::make_mut);
    let lane = clip.and_then(|clip| clip.lanes.get_mut(cell.row.index()));
    lane.and_then(|lane| lane.remove(&cell.step)).map(|_| ()).ok_or(Reason::UnknownStep)
}

pub(crate) fn put_note(project: &mut Project, cell: Cell, note: Note) -> Edit {
    require_kit(project, cell.track, false)?;
    check_note(note)?;
    let clip = ensure_step(project, cell)?;
    let lane = clip.lanes.get_mut(cell.row.index()).ok_or(Reason::UnknownRow)?;
    let step = lane.entry(cell.step).or_insert_with(|| Step::new(Vec::new()));
    let same_pitch = |known: &Note| known.pitch == note.pitch;
    put_limited(&mut step.notes, (limits::NOTES, Limit::Notes), note, same_pitch)
}

pub(crate) fn put_limited<T>(
    list: &mut Vec<T>,
    (limit, kind): (usize, Limit),
    value: T,
    replaces: impl Fn(&T) -> bool,
) -> Edit {
    if let Some(position) = list.iter().position(replaces) {
        if let Some(known) = list.get_mut(position) {
            *known = value;
        }
    } else if list.len() < limit {
        list.push(value);
    } else {
        return Err(full(kind));
    }
    Ok(())
}

fn remove_note(project: &mut Project, cell: Cell, pitch: u8) -> Edit {
    require_kit(project, cell.track, false)?;
    let step = existing_step(project, cell)?;
    let before = step.notes.len();
    step.notes.retain(|note| note.pitch != pitch);
    if step.notes.len() == before {
        return Err(Reason::UnknownNote);
    }
    if step.notes.is_empty() { remove_step(project, cell) } else { Ok(()) }
}

fn change_notes(
    project: &mut Project,
    cell: Cell,
    pitch: Option<u8>,
    change: impl Fn(&mut Note),
) -> Edit {
    let step = existing_step(project, cell)?;
    let mut changed = false;
    for note in step.notes.iter_mut().filter(|note| pitch.is_none_or(|p| p == note.pitch)) {
        change(note);
        changed = true;
    }
    if changed { Ok(()) } else { Err(Reason::UnknownNote) }
}

fn lock_descriptor(
    project: &Project,
    cell: Cell,
    target: ParamTarget,
) -> Result<&'static Descriptor, Reason> {
    let track = project.track(cell.track).ok_or(Reason::UnknownTrack)?;
    let effect = |inserts: &[Fx], slot: u8| {
        let fx = inserts.get(usize::from(slot)).ok_or(Reason::UnknownInsert)?;
        known_module(&fx.module.module)
    };
    match target {
        ParamTarget::Source => known_module(&instrument_playing(project, cell)?.source.module),
        ParamTarget::Shell => Ok(&SHELL),
        ParamTarget::ModSlot { slot } => {
            let slots = &instrument_playing(project, cell)?.slots;
            let slot = slots.get(usize::from(slot)).and_then(Option::as_ref);
            Ok(modulation::descriptor(slot.ok_or(Reason::UnknownSlot)?.kind))
        }
        ParamTarget::Insert { slot } => effect(&track.inserts, slot),
        ParamTarget::TrackMix => Ok(&MIX),
        ParamTarget::TrackEq => Ok(&EQ),
        ParamTarget::BusInsert { bus, slot } => {
            let bus = project.buses.get(usize::from(bus)).ok_or(Reason::UnknownBus)?;
            effect(&bus.inserts, slot)
        }
        ParamTarget::MasterInsert { slot } => effect(&project.master.inserts, slot),
    }
}

fn instrument_playing(project: &Project, cell: Cell) -> Result<&lp_model::Instrument, Reason> {
    let track = project.track(cell.track).ok_or(Reason::UnknownTrack)?;
    let clip = clip_at(project, cell)?.and_then(|id| project.clip(id));
    let step = clip
        .and_then(|clip| clip.lanes.get(cell.row.index()))
        .and_then(|lane| lane.get(&cell.step));
    let id = step
        .and_then(|step| step.instrument)
        .or_else(|| track.instrument(cell.row.index()))
        .ok_or(Reason::UnknownInstrument)?;
    project.instrument(id).map(Arc::as_ref).ok_or(Reason::UnknownInstrument)
}

pub(crate) fn write_lock(project: &mut Project, cell: Cell, lock: Lock) -> Edit {
    let lowest = match lock.mode {
        LockMode::Absolute => 0.0,
        LockMode::Relative => -1.0,
    };
    in_range((lowest..=1.0).contains(&lock.value))?;
    existing_step(project, cell)?;
    has_param(lock_descriptor(project, cell, lock.target)?, lock.param)?;
    let locks = &mut existing_step(project, cell)?.locks;
    let same = |known: &Lock| same_lock(known, lock.target, lock.param);
    put_limited(locks, (limits::LOCKS, Limit::Locks), lock, same)
}

fn same_lock(lock: &Lock, target: ParamTarget, param: ParamId) -> bool {
    lock.target == target && lock.param == param
}

fn clear_lock(project: &mut Project, cell: Cell, target: ParamTarget, param: ParamId) -> Edit {
    let locks = &mut existing_step(project, cell)?.locks;
    let before = locks.len();
    locks.retain(|lock| !same_lock(lock, target, param));
    if locks.len() == before { Err(Reason::UnknownLock) } else { Ok(()) }
}

fn set_engine(content: &Content, project: &mut Project, id: InstrumentId, module_id: &str) -> Edit {
    let descriptor = known_module(module_id)?;
    if descriptor.kind != Kind::Source {
        return Err(Reason::UnknownModule);
    }
    let instrument = project.instrument(id).ok_or(Reason::UnknownInstrument)?;
    let name = content
        .first_sound(module_id)
        .map_or_else(|| descriptor.name.to_owned(), |first| first.name.clone());
    let mut replacement = lp_model::Instrument {
        name,
        source: ModuleRef {
            module: module_id.to_owned(),
            version: descriptor.version,
            params: Params::new(),
        },
        ..lp_model::Instrument::clone(instrument)
    };
    modulation::settle(&mut replacement);
    apply_instrument(project, id, replacement)
}

pub(crate) fn apply_instrument(
    project: &mut Project,
    id: InstrumentId,
    mut replacement: lp_model::Instrument,
) -> Edit {
    let instrument = project.instrument(id).ok_or(Reason::UnknownInstrument)?;
    replacement.sample = if replacement.source.module == samples::SAMPLER {
        replacement.sample.or_else(|| instrument.sample.clone())
    } else {
        None
    };
    let new_source = instrument.source.module != replacement.source.module;
    let kinds = |instrument: &lp_model::Instrument| {
        instrument.slots.each_ref().map(|slot| slot.as_ref().map(|slot| slot.kind))
    };
    let (before, after) = (kinds(instrument), kinds(&replacement));
    drop_locks(project, id, |lock| match lock.target {
        ParamTarget::Source => new_source,
        ParamTarget::ModSlot { slot } => {
            let slot = usize::from(slot);
            before.get(slot) != after.get(slot)
        }
        _ => false,
    });
    put_instrument(project, id, replacement);
    Ok(())
}

fn set_mod_slot(project: &mut Project, id: InstrumentId, slot: u8, kind: Option<ModKind>) -> Edit {
    let instrument = project.instrument(id).ok_or(Reason::UnknownInstrument)?;
    let mut replacement = lp_model::Instrument::clone(instrument);
    modulation::set_kind(&mut replacement, usize::from(slot), kind)?;
    apply_instrument(project, id, replacement)
}

fn drop_locks(project: &mut Project, id: InstrumentId, stale: impl Fn(&Lock) -> bool) {
    let Project { patterns, tracks, clips, .. } = project;
    for pattern in patterns.iter() {
        for (clip, track) in pattern.clips.iter().zip(tracks.iter()) {
            let Some(clip) = clip.and_then(|clip| clips.get_mut(clip.index())) else { continue };
            let affected = |lane: usize, step: &Step| {
                step.instrument.or_else(|| track.instrument(lane)) == Some(id)
                    && step.locks.iter().any(&stale)
            };
            let any = clip
                .lanes
                .iter()
                .enumerate()
                .any(|(lane, steps)| steps.values().any(|step| affected(lane, step)));
            if !any {
                continue;
            }
            for (lane, steps) in Arc::make_mut(clip).lanes.iter_mut().enumerate() {
                for step in steps.values_mut().filter(|step| affected(lane, step)) {
                    step.locks.retain(|lock| !stale(lock));
                }
            }
        }
    }
}

fn add_track(
    content: &Content,
    project: &mut Project,
    selection: &mut Selection,
    role: TrackRole,
) -> Edit {
    let index = content.add_part(project, role).map_err(Problem::reason)?;
    selection.focus = TrackId::from_index(index);
    Ok(())
}

fn set_chord_part(project: &mut Project, track: TrackId, part: ChordPart) -> Edit {
    in_range(part.is_valid())?;
    match &mut used_track(project, track)?.kind {
        TrackKind::Chords { part: own, .. } => {
            *own = part;
            Ok(())
        }
        TrackKind::Empty | TrackKind::Melodic { .. } | TrackKind::Kit { .. } => {
            Err(Reason::WrongTrackKind)
        }
    }
}

fn remove_track(project: &mut Project, id: TrackId) -> Edit {
    *used_track(project, id)? = Track::empty(default_level());
    chain::forget_source(project, id);
    for pattern in &mut project.patterns {
        let has_clip = pattern.clips.get(id.index()).is_some_and(Option::is_some);
        if has_clip && let Some(clip) = Arc::make_mut(pattern).clips.get_mut(id.index()) {
            *clip = None;
        }
    }
    Ok(())
}

fn pattern_name(index: usize) -> String {
    let letter = u8::try_from(index % 26).map_or('A', |offset| char::from(b'A' + offset));
    match index / 26 {
        0 => letter.to_string(),
        round => format!("{letter}{round}"),
    }
}

pub(crate) fn push_pattern(
    project: &mut Project,
    selection: &mut Selection,
    pattern: Pattern,
) -> Edit {
    let index = project.patterns.len();
    if index >= limits::PATTERNS {
        return Err(full(Limit::Patterns));
    }
    let id = PatternId::from_index(index).ok_or(full(Limit::Patterns))?;
    project.patterns.push(Arc::new(Pattern { name: pattern_name(index), ..pattern }));
    selection.pattern = id;
    Ok(())
}

fn new_pattern(project: &mut Project, selection: &mut Selection, meter: &Meter, bars: u8) -> Edit {
    in_range(meter.is_valid() && bars > 0)?;
    let steps = meter.steps_per_bar(StepDiv::Sixteenth).ok_or(Reason::OutOfRange)?;
    in_range(steps * u32::from(bars) <= u32::from(limits::STEPS))?;
    let swing = project.pattern(selection.pattern).map_or(Swing::straight(), |p| p.swing);
    let pattern = Pattern {
        name: String::new(),
        meter: meter.clone(),
        bars,
        swing,
        key: None,
        chords: Vec::new(),
        clips: [None; limits::TRACKS],
    };
    push_pattern(project, selection, pattern)
}

fn make_unique(project: &mut Project, id: PatternId, track: TrackId) -> Edit {
    let pattern = project.pattern(id).ok_or(Reason::UnknownPattern)?;
    let clip = pattern.clips.get(track.index()).ok_or(Reason::UnknownTrack)?;
    let shared = clip.ok_or(Reason::UnknownStep)?;
    if clip_uses(project, shared) < 2 {
        return Ok(());
    }
    let copy = project.clip(shared).map(|clip| Clip::clone(clip)).ok_or(Reason::UnknownStep)?;
    let own = free_clip(project).ok_or(full(Limit::Clips))?;
    put_clip(project, own, copy);
    if let Some(slot) = pattern_mut(project, id)?.clips.get_mut(track.index()) {
        *slot = Some(own);
    }
    Ok(())
}

fn set_swing(project: &mut Project, id: PatternId, percent: u8) -> Edit {
    in_range(percent <= 100)?;
    let swing = &mut pattern_mut(project, id)?.swing;
    let range = u32::from(Swing::max_delay(swing.interval));
    let delay = (range * u32::from(percent) + 50) / 100;
    swing.delay_ticks = u16::try_from(delay).map_err(|_| Reason::OutOfRange)?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Recorded {
    pub(crate) pattern: PatternId,
    pub(crate) track: TrackId,
    pub(crate) row: RowId,
    pub(crate) step: u16,
    pub(crate) note: Note,
}

pub(crate) fn record(project: &mut Project, recorded: Recorded) -> Edit {
    let Recorded { pattern, track, row, step, note } = recorded;
    let cell = Cell { pattern, track, row, step };
    if require_kit(project, track, true).is_err() {
        return put_note(project, cell, note);
    }
    put_hit(project, cell, Some(note.velocity))?;
    for hit in &mut existing_step(project, cell)?.notes {
        hit.pitch = note.pitch;
        hit.offset_ticks = note.offset_ticks;
    }
    Ok(())
}
