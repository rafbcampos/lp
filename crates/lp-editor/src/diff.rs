use std::collections::BTreeMap;
use std::sync::Arc;

use lp_engine::command::{self as cmd, ChainPlace, Command, LockTarget, ParamPlace};
use lp_engine::params::{EQ, MIX, MIX_LEVEL, MIX_PAN, MIX_SEND_A, MIX_SEND_B, SHELL};
use lp_engine::{module, module_number};
use lp_model::{
    ArpMode, ChordEvent, ChordPart, Clip, Condition, Fx, Instrument, InstrumentId, KitRow, Lock,
    LockMode, ModKind, ModSlot, ModTarget, ParamId, ParamTarget, Pattern, PatternId, Project,
    SampleId, SampleMeta, SampleMode, SongRow, StepCommand, Track, TrackId, TrackKind,
};
use lp_module::Descriptor;

use crate::chords;
use crate::content::Content;
use crate::modulation;
use crate::protocol::{ChainAddress, Event, InsertAt, ParamAddress};
use crate::view::{self, UiState};

const RECORD_WINDOW_TICKS: u16 = 240;

pub(crate) type Params = BTreeMap<ParamId, f32>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) pattern: PatternId,
    pub(crate) serial: u32,
    pub(crate) song_row: Option<u16>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct EngineState {
    pub(crate) doc: Option<Arc<Project>>,
    pub(crate) run: Option<Run>,
    pub(crate) recording: Option<crate::protocol::ResampleSource>,
    pub(crate) armed: bool,
    pub(crate) fill: bool,
    pub(crate) focus: Option<TrackId>,
    pub(crate) metered: Option<InsertAt>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Snapshot {
    pub(crate) ui: UiState,
    pub(crate) engine: EngineState,
}

#[derive(Debug, Default)]
pub(crate) struct Diff {
    pub(crate) events: Vec<Event>,
    pub(crate) commands: Vec<Command>,
}

pub(crate) fn diff(content: &Content, old: &Snapshot, new: &Snapshot) -> Diff {
    Diff {
        events: view::events(content, &old.ui, &new.ui),
        commands: commands(&old.engine, &new.engine),
    }
}

pub(crate) fn values<'a>(
    descriptor: &'static Descriptor,
    params: &'a Params,
) -> impl Iterator<Item = (ParamId, f32)> + 'a {
    descriptor.params.iter().map(|param| {
        let id = ParamId::from(param.id);
        (id, params.get(&id).copied().unwrap_or(param.default))
    })
}

pub(crate) fn track_mix(track: &Track) -> Params {
    mix_params(track.level, track.pan, track.sends)
}

pub(crate) fn row_mix(row: &KitRow) -> Params {
    mix_params(row.level, row.pan, row.sends)
}

fn mix_params(level: f32, pan: f32, [send_a, send_b]: [f32; 2]) -> Params {
    [(MIX_LEVEL, level), (MIX_PAN, pan), (MIX_SEND_A, send_a), (MIX_SEND_B, send_b)]
        .map(|(id, value)| (ParamId::from(id), value))
        .into()
}

pub(crate) fn kit_rows(kind: &TrackKind) -> &[KitRow] {
    match kind {
        TrackKind::Kit { rows } => rows,
        TrackKind::Empty | TrackKind::Melodic { .. } | TrackKind::Chords { .. } => &[],
    }
}

fn set(place: ParamPlace, param: ParamId, value: f32) -> Command {
    Command::SetParam(cmd::SetParam { place, param: param.into(), value })
}

fn engine_track(track: TrackId) -> cmd::TrackId {
    cmd::TrackId(track.0)
}

fn engine_instrument(instrument: InstrumentId) -> cmd::InstrumentId {
    cmd::InstrumentId(instrument.0)
}

pub(crate) fn param_command(address: ParamAddress, value: f32) -> Command {
    let (place, param) = match address {
        ParamAddress::InstrumentSource { instrument, param } => {
            (ParamPlace::InstrumentSource(engine_instrument(instrument)), param)
        }
        ParamAddress::InstrumentShell { instrument, param } => {
            (ParamPlace::InstrumentShell(engine_instrument(instrument)), param)
        }
        ParamAddress::TrackMix { track, param } => {
            (ParamPlace::TrackMix(engine_track(track)), param)
        }
        ParamAddress::TrackEq { track, param } => (ParamPlace::TrackEq(engine_track(track)), param),
        ParamAddress::TrackInsert { track, slot, param } => {
            (ParamPlace::TrackInsert(engine_track(track), cmd::SlotId(slot)), param)
        }
        ParamAddress::KitRowMix { track, row, param } => {
            (ParamPlace::KitRowMix(engine_track(track), cmd::RowId(row.0)), param)
        }
        ParamAddress::BusEq { bus, param } => (ParamPlace::BusEq(cmd::BusId(bus)), param),
        ParamAddress::BusInsert { bus, slot, param } => {
            (ParamPlace::BusInsert(cmd::BusId(bus), cmd::SlotId(slot)), param)
        }
        ParamAddress::MasterEq { param } => (ParamPlace::MasterEq, param),
        ParamAddress::MasterInsert { slot, param } => {
            (ParamPlace::MasterInsert(cmd::SlotId(slot)), param)
        }
        ParamAddress::InstrumentSlot { instrument, slot, param } => {
            let instrument = engine_instrument(instrument);
            (ParamPlace::InstrumentSlot(instrument, cmd::ModSlotId(slot)), param)
        }
    };
    set(place, param, value)
}

fn engine_chain(chain: ChainAddress) -> ChainPlace {
    match chain {
        ChainAddress::Track { track } => ChainPlace::Track(engine_track(track)),
        ChainAddress::Bus { bus } => ChainPlace::Bus(cmd::BusId(bus)),
        ChainAddress::Master => ChainPlace::Master,
    }
}

pub(crate) fn wet_command(chain: ChainAddress, slot: u8, bypass: bool, wet: f32) -> Command {
    let chain = engine_chain(chain);
    Command::SetInsertMix(cmd::SetInsertMix { chain, slot: cmd::SlotId(slot), bypass, wet })
}

pub(crate) struct OfflineSong {
    pub(crate) setup: Vec<u8>,
    pub(crate) play: Vec<u8>,
}

pub(crate) fn offline_song(doc: &Arc<Project>, pattern: PatternId, serial: u32) -> OfflineSong {
    let encoded = |old: &EngineState, new: &EngineState| {
        let mut bytes = Vec::new();
        for command in commands(old, new) {
            command.encode(&mut bytes);
        }
        bytes
    };
    let loaded = EngineState { doc: Some(Arc::clone(doc)), ..EngineState::default() };
    let playing =
        EngineState { run: Some(Run { pattern, serial, song_row: Some(0) }), ..loaded.clone() };
    OfflineSong {
        setup: encoded(&EngineState::default(), &loaded),
        play: encoded(&loaded, &playing),
    }
}

pub(crate) fn same<T: PartialEq>(old: Option<&Arc<T>>, new: &Arc<T>) -> bool {
    old.is_some_and(|old| Arc::ptr_eq(old, new) || old == new)
}

fn changed_params(
    out: &mut Vec<Command>,
    place: ParamPlace,
    descriptor: &'static Descriptor,
    old: &Params,
    new: &Params,
) {
    for ((id, before), (_, after)) in values(descriptor, old).zip(values(descriptor, new)) {
        if before.to_bits() != after.to_bits() {
            out.push(set(place, id, after));
        }
    }
}

fn all_params(
    out: &mut Vec<Command>,
    place: ParamPlace,
    descriptor: &'static Descriptor,
    params: &Params,
) {
    out.extend(values(descriptor, params).map(|(id, value)| set(place, id, value)));
}

fn commands(old: &EngineState, new: &EngineState) -> Vec<Command> {
    let mut out = Vec::new();
    let restart = match (old.run, new.run) {
        (Some(old), Some(new)) => old.serial != new.serial,
        (Some(_), None) => true,
        (None, _) => false,
    };
    if restart {
        out.push(Command::Stop);
    }
    if let Some(doc) = &new.doc {
        let same_doc = old.doc.as_ref().is_some_and(|old| Arc::ptr_eq(old, doc));
        if !same_doc {
            document(&mut out, old.doc.as_deref(), doc);
        }
    }
    if old.focus != new.focus || old.metered != new.metered {
        let track = new.focus.map_or(cmd::TrackId::NONE, engine_track);
        let insert = new.metered.map(|at| (engine_chain(at.chain), cmd::SlotId(at.slot)));
        out.push(Command::SetFocus(cmd::SetFocus { track, insert }));
    }
    if old.recording != new.recording {
        out.push(match new.recording {
            Some(crate::protocol::ResampleSource::Master) => {
                Command::RecordStart(cmd::RecordStart { source: cmd::RecordSource::Master })
            }
            Some(crate::protocol::ResampleSource::Track { track }) => {
                let source = cmd::RecordSource::Track(engine_track(track));
                Command::RecordStart(cmd::RecordStart { source })
            }
            None => Command::RecordStop,
        });
    }
    if old.fill != new.fill {
        out.push(Command::SetFill(cmd::SetFill { held: u8::from(new.fill) }));
    }
    if old.armed != new.armed {
        out.push(Command::SetRecord(cmd::SetRecord {
            armed: u8::from(new.armed),
            window: RECORD_WINDOW_TICKS,
        }));
    }
    if let (Some(run), Some(doc)) = (new.run, &new.doc) {
        out.extend(run_command(old.run, run, doc));
    }
    if let (Some(old), Some(new)) = (&old.doc, &new.doc) {
        removals(&mut out, old, new);
    }
    out
}

fn run_command(old: Option<Run>, new: Run, doc: &Project) -> Option<Command> {
    let pattern = cmd::PatternId(new.pattern.0);
    match old {
        Some(old) if old == new => None,
        Some(old)
            if old.song_row == new.song_row
                && new.song_row.is_some()
                && old.serial == new.serial =>
        {
            None
        }
        Some(old) if old.serial == new.serial && doc.pattern(old.pattern).is_some() => {
            Some(Command::QueuePattern(cmd::QueuePattern { pattern }))
        }
        _ => Some(match new.song_row {
            Some(row) => Command::PlaySong(cmd::PlaySong { row, seed: doc.seed, run: new.serial }),
            None => Command::Play(cmd::Play { pattern, seed: doc.seed }),
        }),
    }
}

fn document(out: &mut Vec<Command>, old: Option<&Project>, new: &Project) {
    if old.is_none_or(|old| old.tempo_cbpm != new.tempo_cbpm) {
        out.push(Command::SetTempo(cmd::SetTempo { cbpm: new.tempo_cbpm }));
    }
    if let Some(old) = old {
        for (sample, before) in old.samples.iter() {
            if new.samples.get(sample).is_none_or(|now| now.hash != before.hash) {
                out.push(sample_free(sample));
            }
        }
    }
    for (index, instrument_now) in new.instruments.iter().enumerate() {
        let before = old.and_then(|old| old.instruments.get(index));
        let heard_before = old.zip(before).and_then(|(old, before)| audio(old, before));
        let heard_now = audio(new, instrument_now);
        if !same(before, instrument_now) || heard_before != heard_now {
            let kept = before.map(Arc::as_ref).filter(|_| heard_before == heard_now);
            let id = cmd::InstrumentId(number(index));
            instrument(out, id, kept, instrument_now);
        }
    }
    for (index, new) in new.clips.iter().enumerate() {
        if !same(old.and_then(|old| old.clips.get(index)), new) {
            clip(out, cmd::ClipId(number(index)), new);
        }
    }
    for ((index, new), id) in new.tracks.iter().enumerate().zip((0..).map(cmd::TrackId)) {
        track(out, id, old.and_then(|old| old.tracks.get(index)), new);
    }
    for ((index, new), id) in new.buses.iter().enumerate().zip((0..).map(cmd::BusId)) {
        let old = old.and_then(|old| old.buses.get(index));
        let chain = ChainPlace::Bus(id);
        inserts(out, chain, old.map_or(&[], |old| &old.inserts), &new.inserts);
        eq(out, ParamPlace::BusEq(id), old.map(|old| &old.eq.params), &new.eq.params);
    }
    let old_master = old.map(|old| &old.master);
    let old_inserts: &[Fx] = old_master.map_or(&[], |old| &old.inserts);
    inserts(out, ChainPlace::Master, old_inserts, &new.master.inserts);
    eq(out, ParamPlace::MasterEq, old_master.map(|old| &old.eq.params), &new.master.eq.params);
    let parts = chords::parts(new);
    let parts_changed = old.is_none_or(|old| chords::parts(old) != parts);
    for (index, pattern_now) in new.patterns.iter().enumerate() {
        if parts_changed || !same(old.and_then(|old| old.patterns.get(index)), pattern_now) {
            pattern(out, index, pattern_now, &parts);
        }
    }
    song(out, old.map_or(&[], |old| &old.song), &new.song);
}

fn shift(old: &[SongRow], new: &[SongRow]) -> Option<cmd::ShiftSongRows> {
    let prefix = old.iter().zip(new).take_while(|(one, other)| one == other).count();
    let longest = old.len().min(new.len()) - prefix;
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(longest)
        .take_while(|(one, other)| one == other)
        .count();
    let by = i16::try_from(new.len()).ok()? - i16::try_from(old.len()).ok()?;
    let from = number(old.len() - suffix);
    (by != 0 && suffix > 0).then_some(cmd::ShiftSongRows { from, by })
}

fn song(out: &mut Vec<Command>, old: &[SongRow], new: &[SongRow]) {
    out.extend(shift(old, new).map(Command::ShiftSongRows));
    for (index, row) in new.iter().enumerate().filter(|(at, row)| old.get(*at) != Some(row)) {
        out.push(Command::SetSongRow(cmd::SetSongRow {
            row: number(index),
            pattern: cmd::PatternId(row.pattern.0),
            repeats: row.repeats,
            muted_tracks: row.muted_tracks,
            transpose: row.transpose,
            fill: u8::from(row.fill),
        }));
    }
    if old.len() != new.len() {
        out.push(Command::SetSongLength(cmd::SetSongLength { rows: number(new.len()) }));
    }
}

fn sample_free(sample: SampleId) -> Command {
    Command::SampleFree(cmd::SampleFree { sample: cmd::SampleId(sample.0) })
}

fn audio<'a>(project: &'a Project, instrument: &Instrument) -> Option<(SampleId, &'a str)> {
    let used = instrument.sample.as_ref()?;
    let meta = project.samples.get(used.sample)?;
    Some((used.sample, meta.hash.as_str()))
}

pub(crate) fn uploads<'a>(
    old: Option<&'a Project>,
    new: &'a Project,
) -> impl Iterator<Item = (SampleId, &'a SampleMeta)> + 'a {
    new.samples.iter().filter(move |(sample, meta)| {
        old.and_then(|old| old.samples.get(*sample)).is_none_or(|before| before.hash != meta.hash)
    })
}

fn sampler(out: &mut Vec<Command>, id: cmd::InstrumentId, new: &Instrument) {
    let Some(used) = &new.sample else { return };
    let mode = match used.mode {
        SampleMode::Pitched { root } => cmd::SampleMode::Pitched { root },
        SampleMode::Sliced => cmd::SampleMode::Sliced,
    };
    out.push(Command::SamplerBegin(cmd::SamplerBegin {
        instrument: id,
        sample: cmd::SampleId(used.sample.0),
        mode,
    }));
    let whole = [0];
    let slices = if used.slices.is_empty() && !used.reversed.is_empty() {
        &whole[..]
    } else {
        &used.slices[..]
    };
    out.extend(
        slices.iter().map(|frame| Command::SamplerSlice(cmd::SamplerSlice { frame: *frame })),
    );
    out.extend(
        used.reversed
            .iter()
            .map(|slice| Command::SamplerReverse(cmd::SamplerReverse { slice: *slice })),
    );
    out.push(Command::SamplerEnd);
}

fn number(index: usize) -> u16 {
    u16::try_from(index).unwrap_or(u16::MAX)
}

fn voiced_clips(project: &Project) -> Vec<cmd::ClipId> {
    let parts = chords::parts(project);
    let tracks: Vec<TrackId> = parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.is_some())
        .filter_map(|(track, _)| TrackId::from_index(track))
        .collect();
    project
        .patterns
        .iter()
        .enumerate()
        .filter(|(_, pattern)| !pattern.chords.is_empty())
        .flat_map(|(index, _)| {
            tracks.iter().filter_map(move |track| chords::engine_clip(index, *track))
        })
        .collect()
}

fn removals(out: &mut Vec<Command>, old: &Project, new: &Project) {
    let kept = voiced_clips(new);
    for clip in voiced_clips(old).into_iter().filter(|clip| !kept.contains(clip)) {
        out.push(Command::ClipRemove(cmd::ClipRemove { clip }));
    }
    for index in new.patterns.len()..old.patterns.len() {
        out.push(Command::SetPattern(cmd::SetPattern {
            pattern: cmd::PatternId(number(index)),
            length: 0,
            bar: 1,
            swing_interval: 0,
            swing_delay: 0,
            clips: [cmd::ClipId::NONE; cmd::TRACKS],
        }));
    }
    for index in new.clips.len()..old.clips.len() {
        out.push(Command::ClipRemove(cmd::ClipRemove { clip: cmd::ClipId(number(index)) }));
    }
    for index in new.instruments.len()..old.instruments.len() {
        out.push(Command::SetInstrument(cmd::SetInstrument {
            instrument: cmd::InstrumentId(number(index)),
            module: cmd::ModuleNumber::NONE,
        }));
    }
}

fn instrument(
    out: &mut Vec<Command>,
    id: cmd::InstrumentId,
    old: Option<&Instrument>,
    new: &Instrument,
) {
    let source = module(&new.source.module);
    let kept = old.filter(|old| old.source.module == new.source.module);
    if kept.is_none() {
        let module = module_number(&new.source.module).unwrap_or(cmd::ModuleNumber::NONE);
        out.push(Command::SetInstrument(cmd::SetInstrument { instrument: id, module }));
    }
    let (source_place, shell_place) =
        (ParamPlace::InstrumentSource(id), ParamPlace::InstrumentShell(id));
    match (kept, source) {
        (Some(old), Some(source)) => {
            changed_params(out, source_place, source, &old.source.params, &new.source.params);
            changed_params(out, shell_place, &SHELL, &old.shell, &new.shell);
        }
        (Some(old), None) => changed_params(out, shell_place, &SHELL, &old.shell, &new.shell),
        (None, source) => {
            if let Some(source) = source {
                all_params(out, source_place, source, &new.source.params);
            }
            all_params(out, shell_place, &SHELL, &new.shell);
        }
    }
    for ((index, slot), number) in new.slots.iter().enumerate().zip((0..).map(cmd::ModSlotId)) {
        let old = kept.and_then(|old| old.slots.get(index)).and_then(Option::as_ref);
        mod_slot(out, id, number, old, slot.as_ref());
    }
    if kept.is_none_or(|old| old.sample != new.sample) {
        sampler(out, id, new);
    }
}

fn mod_slot(
    out: &mut Vec<Command>,
    instrument: cmd::InstrumentId,
    slot: cmd::ModSlotId,
    old: Option<&ModSlot>,
    new: Option<&ModSlot>,
) {
    let shape = |slot: &ModSlot| (slot.kind, slot.target);
    let place = ParamPlace::InstrumentSlot(instrument, slot);
    let Some(new) = new else {
        if old.is_some() {
            let target = cmd::ModTarget::Shell(lp_engine::params::CUTOFF);
            let kind = cmd::ModKind::None;
            out.push(Command::SetModSlot(cmd::SetModSlot { instrument, slot, kind, target }));
        }
        return;
    };
    let descriptor = modulation::descriptor(new.kind);
    let kept = old.filter(|old| old.kind == new.kind);
    if old.map(shape) != Some(shape(new)) {
        let kind = match new.kind {
            ModKind::Lfo => cmd::ModKind::Lfo,
            ModKind::Envelope => cmd::ModKind::Envelope,
        };
        let target = match new.target {
            ModTarget::Source { param } => cmd::ModTarget::Source(param.into()),
            ModTarget::Shell { param } => cmd::ModTarget::Shell(param.into()),
            ModTarget::Slot { slot, param } => {
                cmd::ModTarget::Slot(cmd::ModSlotId(slot), param.into())
            }
        };
        out.push(Command::SetModSlot(cmd::SetModSlot { instrument, slot, kind, target }));
    }
    match kept {
        Some(old) => changed_params(out, place, descriptor, &old.params, &new.params),
        None => all_params(out, place, descriptor, &new.params),
    }
}

fn track(out: &mut Vec<Command>, id: cmd::TrackId, old: Option<&Track>, new: &Track) {
    let shape = |track: &Track| match track.kind {
        TrackKind::Empty => (cmd::TRACK_EMPTY, cmd::InstrumentId::NONE),
        TrackKind::Melodic { instrument, .. } | TrackKind::Chords { instrument, .. } => {
            (cmd::TRACK_MELODIC, engine_instrument(instrument))
        }
        TrackKind::Kit { .. } => (cmd::TRACK_KIT, cmd::InstrumentId::NONE),
    };
    let old_shape = old.map(shape);
    let (kind, instrument) = shape(new);
    if old_shape.unwrap_or((cmd::TRACK_EMPTY, cmd::InstrumentId::NONE)) != (kind, instrument) {
        out.push(Command::SetTrack(cmd::SetTrack { track: id, kind, instrument }));
    }
    let new_kind = old_shape.is_none_or(|(old_kind, _)| old_kind != kind);
    rows(out, id, if new_kind { &[] } else { old.map_or(&[], |old| kit_rows(&old.kind)) }, new);
    if new_kind {
        let stale = old.map_or(0, |old| kit_rows(&old.kind).len());
        for row in kit_rows(&new.kind).len()..stale {
            out.extend(no_row(id, row));
        }
    }
    inserts(out, ChainPlace::Track(id), old.map_or(&[], |old| &old.inserts), &new.inserts);
    eq(out, ParamPlace::TrackEq(id), old.map(|old| &old.eq.params), &new.eq.params);
    let old_mix = old.map_or_else(Params::new, track_mix);
    changed_params(out, ParamPlace::TrackMix(id), &MIX, &old_mix, &track_mix(new));
    if old.map_or((false, false), |old| (old.mute, old.solo)) != (new.mute, new.solo) {
        out.push(Command::SetTrackState(cmd::SetTrackState {
            track: id,
            mute: u8::from(new.mute),
            solo: u8::from(new.solo),
        }));
    }
}

fn no_row(track: cmd::TrackId, row: usize) -> Option<Command> {
    Some(Command::SetKitRow(cmd::SetKitRow {
        track,
        row: cmd::RowId::from_index(row)?,
        instrument: cmd::InstrumentId::NONE,
        choke: cmd::ChokeGroup::NONE,
    }))
}

fn rows(out: &mut Vec<Command>, track: cmd::TrackId, old: &[KitRow], new: &Track) {
    let new = kit_rows(&new.kind);
    for ((index, new), id) in new.iter().enumerate().zip((0..).map(cmd::RowId)) {
        let shape = |row: &KitRow| (row.instrument, row.choke_group);
        let place = ParamPlace::KitRowMix(track, id);
        let old = old.get(index);
        if let Some(old) = old.filter(|old| shape(old) == shape(new)) {
            changed_params(out, place, &MIX, &row_mix(old), &row_mix(new));
        } else {
            out.push(Command::SetKitRow(cmd::SetKitRow {
                track,
                row: id,
                instrument: engine_instrument(new.instrument),
                choke: new.choke_group.map_or(cmd::ChokeGroup::NONE, cmd::ChokeGroup),
            }));
            all_params(out, place, &MIX, &row_mix(new));
        }
    }
    out.extend((new.len()..old.len()).filter_map(|row| no_row(track, row)));
}

fn eq(out: &mut Vec<Command>, place: ParamPlace, old: Option<&Params>, new: &Params) {
    changed_params(out, place, &EQ, old.unwrap_or(&Params::new()), new);
}

fn inserts(out: &mut Vec<Command>, chain: ChainPlace, old: &[Fx], new: &[Fx]) {
    for ((index, fx), slot) in new.iter().enumerate().zip((0..).map(cmd::SlotId)) {
        insert(out, chain, slot, old.get(index), fx);
    }
    for slot in (new.len()..old.len()).filter_map(cmd::SlotId::from_index) {
        let module = cmd::ModuleNumber::NONE;
        out.push(Command::SetInsert(cmd::SetInsert { chain, slot, module }));
    }
}

fn insert(
    out: &mut Vec<Command>,
    chain: ChainPlace,
    slot: cmd::SlotId,
    old: Option<&Fx>,
    new: &Fx,
) {
    let place = match chain {
        ChainPlace::Track(track) => ParamPlace::TrackInsert(track, slot),
        ChainPlace::Bus(bus) => ParamPlace::BusInsert(bus, slot),
        ChainPlace::Master => ParamPlace::MasterInsert(slot),
    };
    let kept = old.filter(|old| old.module.module == new.module.module);
    if kept.is_none() {
        let module = module_number(&new.module.module).unwrap_or(cmd::ModuleNumber::NONE);
        out.push(Command::SetInsert(cmd::SetInsert { chain, slot, module }));
    }
    if let Some(descriptor) = module(&new.module.module) {
        match kept {
            Some(old) => {
                changed_params(out, place, descriptor, &old.module.params, &new.module.params);
            }
            None => all_params(out, place, descriptor, &new.module.params),
        }
    }
    if kept.and_then(|old| old.sidechain) != new.sidechain {
        let source = new.sidechain.map_or(cmd::TrackId::NONE, engine_track);
        out.push(Command::SetInsertSidechain(cmd::SetInsertSidechain { chain, slot, source }));
    }
    let balance = |fx: &Fx| (fx.bypass, fx.wet.to_bits());
    if kept.map(balance) != Some(balance(new)) {
        let (bypass, wet) = (new.bypass, new.wet);
        out.push(Command::SetInsertMix(cmd::SetInsertMix { chain, slot, bypass, wet }));
    }
}

fn pattern(
    out: &mut Vec<Command>,
    index: usize,
    pattern: &Pattern,
    parts: &[Option<ChordPart>; lp_model::limits::TRACKS],
) {
    let mut clips =
        pattern.clips.map(|clip| clip.map_or(cmd::ClipId::NONE, |clip| cmd::ClipId(clip.0)));
    for ((track, part), slot) in parts.iter().enumerate().zip(&mut clips) {
        let (Some(part), Some(track)) = (part, TrackId::from_index(track)) else { continue };
        let voiced = chords::voiced(pattern, *part);
        let Some(id) = chords::engine_clip(index, track).filter(|_| !voiced.is_empty()) else {
            continue;
        };
        voiced_clip(out, id, &voiced);
        *slot = id;
    }
    out.push(Command::SetPattern(cmd::SetPattern {
        pattern: cmd::PatternId(number(index)),
        length: pattern.length_ticks(),
        bar: pattern.meter.bar_ticks(),
        swing_interval: pattern.swing.interval.ticks(),
        swing_delay: pattern.swing.delay_ticks,
        clips,
    }));
}

fn voiced_clip(out: &mut Vec<Command>, clip: cmd::ClipId, voiced: &[chords::Voiced]) {
    let lane = cmd::RowId(0);
    out.push(Command::ClipBegin(cmd::ClipBegin { clip, length: 0 }));
    for chord in voiced {
        let tick = i32::try_from(chord.tick).unwrap_or(i32::MAX);
        out.push(Command::ClipStep(cmd::ClipStep {
            lane,
            tick,
            length: ChordEvent::STEP.ticks(),
            probability: 100,
            condition: cmd::Condition::Always,
        }));
        out.extend(chord.pitches.iter().map(|pitch| {
            Command::ClipNote(cmd::ClipNote {
                lane,
                pitch: *pitch,
                velocity: chords::VELOCITY,
                tick,
                gate: chord.gate,
                instrument: cmd::InstrumentId::NONE,
            })
        }));
    }
    out.push(Command::ClipEnd);
}

fn clip(out: &mut Vec<Command>, id: cmd::ClipId, clip: &Clip) {
    let step_ticks = clip.step.ticks();
    out.push(Command::ClipBegin(cmd::ClipBegin {
        clip: id,
        length: clip.length.map_or(0, |steps| u32::from(steps) * u32::from(step_ticks)),
    }));
    for (steps, lane) in clip.lanes.iter().zip((0..).map(cmd::RowId)) {
        for (position, step) in steps {
            let grid_tick = i32::from(*position) * i32::from(step_ticks);
            out.push(Command::ClipStep(cmd::ClipStep {
                lane,
                tick: grid_tick,
                length: step_ticks,
                probability: step.probability,
                condition: condition(step.condition),
            }));
            for note in &step.notes {
                out.push(Command::ClipNote(cmd::ClipNote {
                    lane,
                    pitch: note.pitch,
                    velocity: note.velocity,
                    tick: grid_tick + i32::from(note.offset_ticks),
                    gate: note.gate_ticks,
                    instrument: step.instrument.map_or(cmd::InstrumentId::NONE, engine_instrument),
                }));
            }
            out.extend(step.locks.iter().map(lock));
            out.extend(step.commands.iter().map(step_command));
        }
    }
    out.push(Command::ClipEnd);
}

fn step_command(command: &StepCommand) -> Command {
    Command::ClipCommand(match *command {
        StepCommand::Glide { time } => cmd::StepCommand::Glide { time },
        StepCommand::Bend { semitones, shape } => cmd::StepCommand::Bend { semitones, shape },
        StepCommand::Vibrato { rate, depth } => cmd::StepCommand::Vibrato { rate, depth },
        StepCommand::Retrig { count, velocity_ramp } => {
            cmd::StepCommand::Retrig { count, velocity_ramp }
        }
        StepCommand::Arp { mode, rate } => cmd::StepCommand::Arp {
            mode: match mode {
                ArpMode::Up => cmd::ArpMode::Up,
                ArpMode::Down => cmd::ArpMode::Down,
                ArpMode::UpDown => cmd::ArpMode::UpDown,
                ArpMode::AsPlayed => cmd::ArpMode::AsPlayed,
                ArpMode::Random => cmd::ArpMode::Random,
            },
            rate: rate.ticks(),
        },
    })
}

fn condition(condition: Condition) -> cmd::Condition {
    match condition {
        Condition::Always => cmd::Condition::Always,
        Condition::Nth { play, of } => cmd::Condition::Nth { play, of },
        Condition::First => cmd::Condition::First,
        Condition::NotFirst => cmd::Condition::NotFirst,
        Condition::Fill => cmd::Condition::Fill,
        Condition::NotFill => cmd::Condition::NotFill,
    }
}

fn lock(lock: &Lock) -> Command {
    let target = match lock.target {
        ParamTarget::Source => LockTarget::Source,
        ParamTarget::Shell => LockTarget::Shell,
        ParamTarget::ModSlot { slot } => LockTarget::ModSlot(cmd::ModSlotId(slot)),
        ParamTarget::Insert { slot } => LockTarget::Insert(cmd::SlotId(slot)),
        ParamTarget::TrackMix => LockTarget::TrackMix,
        ParamTarget::TrackEq => LockTarget::TrackEq,
        ParamTarget::BusInsert { bus, slot } => {
            LockTarget::BusInsert(cmd::BusId(bus), cmd::SlotId(slot))
        }
        ParamTarget::MasterInsert { slot } => LockTarget::MasterInsert(cmd::SlotId(slot)),
    };
    Command::ClipLock(cmd::ClipLock {
        target,
        param: lock.param.into(),
        value: lock.value,
        relative: lock.mode == LockMode::Relative,
        ramp: lock.ramp,
        random: lock.random,
    })
}
