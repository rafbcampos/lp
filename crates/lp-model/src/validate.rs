use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use crate::{
    ChordEvent, Clip, ClipId, Condition, Eq, Fx, Instrument, InstrumentId, Lock, LockMode,
    ModTarget, ParamId, ParamTarget, Pattern, PatternId, Project, RowId, SampleMeta, SampleMode,
    SampleUse, SliceBy, Step, StepCommand, Tones, Track, TrackId, TrackKind, limits,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelError {
    Tempo,
    TooMany(Entity),
    NoPattern,
    UnknownInstrument(InstrumentId),
    UnknownClip(ClipId),
    UnknownPattern(PatternId),
    SongRowRepeats(usize),
    TrackMix(TrackId),
    RowMix(TrackId, RowId),
    ChokeGroup(TrackId, RowId),
    Wet,
    Sidechain(TrackId),
    ParamValue(ParamId),
    SlotTarget(usize),
    Meter(PatternId),
    NoBars(PatternId),
    Swing(PatternId),
    Chord(PatternId, u16),
    ChordTones(PatternId, u16),
    WrongClip(PatternId, TrackId),
    ClipDoesNotFit(PatternId, TrackId),
    ClipLength(ClipId),
    Step(ClipId, u16, StepError),
    Sample(usize),
    SamplePool,
    SampleUse(usize),
    ChordPart(TrackId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entity {
    Instruments,
    Clips,
    Patterns,
    SongRows,
    Samples,
    KitRows,
    Inserts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepError {
    Position,
    NoteCount,
    Note,
    Instrument,
    Probability,
    Condition,
    LockCount,
    Lock,
    CommandCount,
    Command,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tempo => write!(f, "tempo out of range"),
            Self::TooMany(entity) => write!(f, "too many {entity:?}"),
            Self::NoPattern => write!(f, "no pattern"),
            Self::UnknownInstrument(id) => write!(f, "no instrument {}", id.0),
            Self::UnknownClip(id) => write!(f, "no clip {}", id.0),
            Self::UnknownPattern(id) => write!(f, "no pattern {}", id.0),
            Self::SongRowRepeats(row) => write!(f, "song row {row} never plays"),
            Self::TrackMix(track) => write!(f, "mix of track {} out of range", track.0),
            Self::RowMix(track, row) => {
                write!(f, "mix of track {} row {} out of range", track.0, row.0)
            }
            Self::ChokeGroup(track, row) => {
                write!(f, "no such choke group on track {} row {}", track.0, row.0)
            }
            Self::Wet => write!(f, "wet amount out of range"),
            Self::Sidechain(track) => write!(f, "no track {} to listen to", track.0),
            Self::ParamValue(param) => write!(f, "value of parameter {} out of range", param.0),
            Self::SlotTarget(slot) => write!(f, "modulation slot {slot} is aimed at no slot"),
            Self::Meter(pattern) => write!(f, "invalid meter in pattern {}", pattern.0),
            Self::NoBars(pattern) => write!(f, "pattern {} has no bars", pattern.0),
            Self::Swing(pattern) => write!(f, "invalid swing in pattern {}", pattern.0),
            Self::Chord(pattern, step) => {
                write!(f, "pattern {} has a misplaced chord at step {step}", pattern.0)
            }
            Self::ChordTones(pattern, step) => {
                write!(
                    f,
                    "pattern {} has a chord at step {step} with tones it cannot have",
                    pattern.0
                )
            }
            Self::WrongClip(pattern, track) => {
                write!(f, "pattern {} has the wrong clip on track {}", pattern.0, track.0)
            }
            Self::ClipDoesNotFit(pattern, track) => {
                write!(f, "clip on track {} does not fit pattern {}", track.0, pattern.0)
            }
            Self::ClipLength(clip) => write!(f, "length of clip {} out of range", clip.0),
            Self::Step(clip, step, error) => {
                write!(f, "clip {} step {step}: {error:?}", clip.0)
            }
            Self::Sample(sample) => write!(f, "invalid sample {sample}"),
            Self::SamplePool => write!(f, "samples hold more audio than the pool takes"),
            Self::SampleUse(instrument) => {
                write!(f, "instrument {instrument} plays a sample in a way that cannot be")
            }
            Self::ChordPart(track) => {
                write!(f, "track {} voices its chords in a range that cannot hold them", track.0)
            }
        }
    }
}

impl std::error::Error for ModelError {}

pub fn validate(project: &Project) -> Result<(), ModelError> {
    check(project, &Checked(None))
}

pub fn validate_change(valid: &Project, changed: &Project) -> Result<(), ModelError> {
    check(changed, &Checked(Some(valid)))
}

struct Checked<'a>(Option<&'a Project>);

impl Checked<'_> {
    fn instrument(&self, index: usize, instrument: &Arc<Instrument>) -> bool {
        self.0.is_some_and(|valid| {
            valid.instruments.get(index).is_some_and(|known| Arc::ptr_eq(known, instrument))
        })
    }

    fn clip(&self, project: &Project, index: usize, clip: &Arc<Clip>) -> bool {
        self.0.is_some_and(|valid| {
            valid.instruments.len() <= project.instruments.len()
                && valid.clips.get(index).is_some_and(|known| Arc::ptr_eq(known, clip))
        })
    }

    fn pattern(&self, index: usize, pattern: &Arc<Pattern>) -> bool {
        self.0.is_some_and(|valid| {
            valid.patterns.get(index).is_some_and(|known| Arc::ptr_eq(known, pattern))
        })
    }

    fn played(&self, project: &Project, track: usize, clip: ClipId) -> bool {
        let shape = |project: &Project| {
            project
                .tracks
                .get(track)
                .map(|track| (track.lanes(), matches!(track.kind, TrackKind::Kit { .. })))
        };
        self.0.is_some_and(|valid| {
            shape(valid) == shape(project)
                && valid
                    .clip(clip)
                    .zip(project.clip(clip))
                    .is_some_and(|(known, played)| Arc::ptr_eq(known, played))
        })
    }
}

fn check(project: &Project, checked: &Checked) -> Result<(), ModelError> {
    if !(limits::TEMPO_MIN..=limits::TEMPO_MAX).contains(&project.tempo_cbpm) {
        return Err(ModelError::Tempo);
    }
    let counts = [
        (project.instruments.len(), limits::INSTRUMENTS, Entity::Instruments),
        (project.clips.len(), limits::CLIPS, Entity::Clips),
        (project.patterns.len(), limits::PATTERNS, Entity::Patterns),
        (project.song.len(), limits::SONG_ROWS, Entity::SongRows),
        (project.samples.places(), limits::SAMPLES, Entity::Samples),
    ];
    for (count, limit, entity) in counts {
        if count > limit {
            return Err(ModelError::TooMany(entity));
        }
    }
    if project.patterns.is_empty() {
        return Err(ModelError::NoPattern);
    }
    for (index, instrument) in project.instruments.iter().enumerate() {
        if !checked.instrument(index, instrument) {
            check_instrument(instrument)?;
        }
    }
    for (index, track) in project.tracks.iter().enumerate() {
        if let Some(id) = TrackId::from_index(index) {
            check_track(project, id, track)?;
        }
    }
    for (index, clip) in project.clips.iter().enumerate() {
        if let Some(id) = ClipId::from_index(index)
            && !checked.clip(project, index, clip)
        {
            check_clip(project, id, clip)?;
        }
    }
    for (index, pattern) in project.patterns.iter().enumerate() {
        if let Some(id) = PatternId::from_index(index) {
            check_pattern(
                project,
                id,
                pattern,
                checked.pattern(index, pattern).then_some(checked),
            )?;
        }
    }
    for (index, row) in project.song.iter().enumerate() {
        if project.pattern(row.pattern).is_none() {
            return Err(ModelError::UnknownPattern(row.pattern));
        }
        if row.repeats == 0 {
            return Err(ModelError::SongRowRepeats(index));
        }
    }
    for bus in &project.buses {
        check_inserts(&bus.inserts)?;
        check_eq(&bus.eq)?;
    }
    check_inserts(&project.master.inserts)?;
    check_eq(&project.master.eq)?;
    for (sample, meta) in project.samples.iter() {
        if !is_sample(meta) {
            return Err(ModelError::Sample(sample.index()));
        }
    }
    if project.samples.pcm_bytes() > limits::SAMPLE_POOL_BYTES {
        return Err(ModelError::SamplePool);
    }
    for (index, instrument) in project.instruments.iter().enumerate() {
        if let Some(used) = &instrument.sample
            && !plays(project, used)
        {
            return Err(ModelError::SampleUse(index));
        }
    }
    Ok(())
}

fn is_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[must_use]
pub fn is_sample(sample: &SampleMeta) -> bool {
    let onsets_inside = sample.onsets.len() <= limits::ONSETS
        && sample.onsets.iter().all(|onset| {
            onset.frame < sample.frames && onset.strength.is_finite() && normalised(onset.strength)
        });
    (1..=limits::SAMPLE_FRAMES).contains(&sample.frames)
        && (1..=2).contains(&sample.channels)
        && is_hash(&sample.hash)
        && sample.name.chars().count() <= limits::SAMPLE_NAME_CHARS
        && sample.peaks.len().is_multiple_of(2)
        && sample.peaks.len() <= 2 * limits::most_peak_pairs(sample.frames)
        && sample.crossings.len() <= limits::most_peak_pairs(sample.frames)
        && onsets_inside
}

fn plays(project: &Project, used: &SampleUse) -> bool {
    let Some(sample) = project.samples.get(used.sample) else { return false };
    let root_known = match used.mode {
        SampleMode::Pitched { root } => root <= limits::MIDI_MAX,
        SampleMode::Sliced => true,
    };
    let cut_known = match used.cut {
        None | Some(SliceBy::Grid { .. }) => true,
        Some(SliceBy::Onsets { sensitivity }) => normalised(sensitivity),
        Some(SliceBy::Equal { parts }) => (1..=limits::SLICES).contains(&usize::from(parts)),
    };
    let playable = used.slices.len().max(1);
    let reversed_known = used.reversed.windows(2).all(|pair| pair[0] < pair[1])
        && used.reversed.iter().all(|slice| usize::from(*slice) < playable);
    root_known
        && cut_known
        && reversed_known
        && used.slices.len() <= limits::SLICES
        && used.slices.windows(2).all(|pair| pair[0] < pair[1])
        && used.slices.iter().all(|frame| *frame < sample.frames)
}

fn normalised(value: f32) -> bool {
    (0.0..=1.0).contains(&value)
}

fn check_params(params: &BTreeMap<ParamId, f32>) -> Result<(), ModelError> {
    match params.iter().find(|(_, value)| !normalised(**value)) {
        Some((param, _)) => Err(ModelError::ParamValue(*param)),
        None => Ok(()),
    }
}

fn check_instrument(instrument: &Instrument) -> Result<(), ModelError> {
    check_params(&instrument.source.params)?;
    check_params(&instrument.shell)?;
    for (index, slot) in instrument.slots.iter().enumerate() {
        let Some(slot) = slot else { continue };
        check_params(&slot.params)?;
        if let ModTarget::Slot { slot: aimed, .. } = slot.target {
            let aimed = usize::from(aimed);
            if aimed == index || instrument.slots.get(aimed).is_none_or(Option::is_none) {
                return Err(ModelError::SlotTarget(index));
            }
        }
    }
    Ok(())
}

fn check_eq(eq: &Eq) -> Result<(), ModelError> {
    check_params(&eq.params)
}

fn check_inserts(inserts: &[Fx]) -> Result<(), ModelError> {
    if inserts.len() > limits::INSERTS {
        return Err(ModelError::TooMany(Entity::Inserts));
    }
    for fx in inserts {
        if !normalised(fx.wet) {
            return Err(ModelError::Wet);
        }
        if let Some(track) = fx.sidechain.filter(|track| track.index() >= limits::TRACKS) {
            return Err(ModelError::Sidechain(track));
        }
        check_params(&fx.module.params)?;
    }
    Ok(())
}

fn check_track(project: &Project, id: TrackId, track: &Track) -> Result<(), ModelError> {
    let mix = [track.level, track.pan].into_iter().chain(track.sends);
    if !mix.into_iter().all(normalised) {
        return Err(ModelError::TrackMix(id));
    }
    check_inserts(&track.inserts)?;
    check_eq(&track.eq)?;
    if track.lanes() > limits::KIT_ROWS {
        return Err(ModelError::TooMany(Entity::KitRows));
    }
    if let TrackKind::Kit { rows } = &track.kind {
        for (index, row) in rows.iter().enumerate() {
            let row_id = RowId::from_index(index).unwrap_or(RowId(u8::MAX));
            let mix = [row.level, row.pan].into_iter().chain(row.sends);
            if !mix.into_iter().all(normalised) {
                return Err(ModelError::RowMix(id, row_id));
            }
            if row.choke_group.is_some_and(|group| usize::from(group) >= limits::CHOKE_GROUPS) {
                return Err(ModelError::ChokeGroup(id, row_id));
            }
        }
    }
    if track.chord_part().is_some_and(|part| !part.is_valid()) {
        return Err(ModelError::ChordPart(id));
    }
    match track.instruments().find(|instrument| project.instrument(*instrument).is_none()) {
        Some(instrument) => Err(ModelError::UnknownInstrument(instrument)),
        None => Ok(()),
    }
}

fn check_pattern(
    project: &Project,
    id: PatternId,
    pattern: &Pattern,
    checked: Option<&Checked>,
) -> Result<(), ModelError> {
    if !pattern.meter.is_valid() {
        return Err(ModelError::Meter(id));
    }
    if pattern.bars == 0 {
        return Err(ModelError::NoBars(id));
    }
    if !pattern.swing.is_valid() {
        return Err(ModelError::Swing(id));
    }
    if let Some(step) = misplaced_chord(pattern) {
        return Err(ModelError::Chord(id, step));
    }
    if let Some(chord) = pattern.chords.iter().find(|chord| !has_tones_it_can_have(chord)) {
        return Err(ModelError::ChordTones(id, chord.step));
    }
    for (index, (clip, track)) in pattern.clips.iter().zip(&project.tracks).enumerate() {
        let (Some(clip_id), Some(track_id)) = (*clip, TrackId::from_index(index)) else { continue };
        if checked.is_some_and(|checked| checked.played(project, index, clip_id)) {
            continue;
        }
        let clip = project.clip(clip_id).ok_or(ModelError::UnknownClip(clip_id))?;
        let lanes = track.lanes();
        if lanes == 0 || clip.lanes.len() != lanes {
            return Err(ModelError::WrongClip(id, track_id));
        }
        if matches!(track.kind, TrackKind::Kit { .. })
            && clip
                .lanes
                .iter()
                .flat_map(BTreeMap::values)
                .any(|step| step.notes.len() != 1 || step.instrument.is_some())
        {
            return Err(ModelError::WrongClip(id, track_id));
        }
        let fits = pattern
            .meter
            .steps_per_bar(clip.step)
            .is_some_and(|steps| steps * u32::from(pattern.bars) <= u32::from(limits::STEPS));
        if !fits {
            return Err(ModelError::ClipDoesNotFit(id, track_id));
        }
        if let Some(position) = step_past(clip, clip.steps_in(pattern)) {
            return Err(ModelError::Step(clip_id, position, StepError::Position));
        }
    }
    Ok(())
}

fn misplaced_chord(pattern: &Pattern) -> Option<u16> {
    let mut previous = None;
    pattern.chords.iter().map(|chord| chord.step).find(|step| {
        let after = previous.replace(*step).is_none_or(|previous| *step > previous);
        !(after && u32::from(*step) < pattern.chord_steps())
    })
}

fn has_tones_it_can_have(chord: &ChordEvent) -> bool {
    chord.added.is_within_an_octave()
        && chord.omitted.is_within_an_octave()
        && chord.added.shared(chord.omitted).is_empty()
        && chord.omitted.shared(Tones::ROOT).is_empty()
}

fn check_clip(project: &Project, id: ClipId, clip: &Clip) -> Result<(), ModelError> {
    if clip.length.is_some_and(|length| !(1..=limits::STEPS).contains(&length)) {
        return Err(ModelError::ClipLength(id));
    }
    if clip.lanes.len() > limits::KIT_ROWS {
        return Err(ModelError::TooMany(Entity::KitRows));
    }
    if let Some(position) = step_past(clip, u32::from(clip.length.unwrap_or(limits::STEPS))) {
        return Err(ModelError::Step(id, position, StepError::Position));
    }
    for (position, step) in clip.lanes.iter().flatten() {
        if let Some(error) = step_error(project, clip, step) {
            return Err(ModelError::Step(id, *position, error));
        }
    }
    Ok(())
}

fn step_past(clip: &Clip, steps: u32) -> Option<u16> {
    clip.lanes.iter().flat_map(BTreeMap::keys).copied().find(|at| u32::from(*at) >= steps)
}

fn step_error(project: &Project, clip: &Clip, step: &Step) -> Option<StepError> {
    let half = clip.step.ticks() / 2;
    let note_ok = |note: &crate::Note| {
        note.pitch <= limits::MIDI_MAX
            && (1..=limits::MIDI_MAX).contains(&note.velocity)
            && (1..=limits::GATE_TICKS).contains(&note.gate_ticks)
            && note.offset_ticks.unsigned_abs() <= half
    };
    let condition_ok = match step.condition {
        Condition::Nth { play, of } => (1..=of).contains(&play),
        _ => true,
    };
    if !(1..=limits::NOTES).contains(&step.notes.len()) {
        Some(StepError::NoteCount)
    } else if !step.notes.iter().all(note_ok) {
        Some(StepError::Note)
    } else if step.instrument.is_some_and(|id| project.instrument(id).is_none()) {
        Some(StepError::Instrument)
    } else if !(1..=100).contains(&step.probability) {
        Some(StepError::Probability)
    } else if !condition_ok {
        Some(StepError::Condition)
    } else if step.locks.len() > limits::LOCKS {
        Some(StepError::LockCount)
    } else if !step.locks.iter().all(lock_ok) {
        Some(StepError::Lock)
    } else if step.commands.len() > limits::COMMANDS {
        Some(StepError::CommandCount)
    } else if !step.commands.iter().all(command_ok) {
        Some(StepError::Command)
    } else {
        None
    }
}

fn lock_ok(lock: &Lock) -> bool {
    let slot_ok = |slot: u8| usize::from(slot) < limits::INSERTS;
    let target_ok = match lock.target {
        ParamTarget::Source | ParamTarget::Shell | ParamTarget::TrackMix | ParamTarget::TrackEq => {
            true
        }
        ParamTarget::ModSlot { slot } => usize::from(slot) < limits::MOD_SLOTS,
        ParamTarget::Insert { slot } | ParamTarget::MasterInsert { slot } => slot_ok(slot),
        ParamTarget::BusInsert { bus, slot } => usize::from(bus) < limits::BUSES && slot_ok(slot),
    };
    let value_ok = match lock.mode {
        LockMode::Absolute => normalised(lock.value),
        LockMode::Relative => (-1.0..=1.0).contains(&lock.value),
    };
    target_ok && value_ok && normalised(lock.random)
}

fn command_ok(command: &StepCommand) -> bool {
    match *command {
        StepCommand::Glide { time } => normalised(time),
        StepCommand::Bend { semitones, shape } => {
            semitones.abs() <= limits::BEND_SEMITONES && normalised(shape)
        }
        StepCommand::Vibrato { rate, depth } => normalised(rate) && normalised(depth),
        StepCommand::Retrig { count, velocity_ramp } => {
            (1..=limits::RETRIG_HITS).contains(&count) && (-1.0..=1.0).contains(&velocity_ramp)
        }
        StepCommand::Arp { .. } => true,
    }
}
