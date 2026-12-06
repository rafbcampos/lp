use std::collections::BTreeSet;
use std::sync::Arc;

use lp_engine::params::{EQ, MIX, SHELL};
use lp_engine::{TICK_RATE_DIVISOR, module};
use lp_model::{
    Clip, ClipId, Fx, Instrument, InstrumentId, Key, Note, ParamTarget, Pattern, PatternId,
    PitchClass, Project, RowId, SampleMode, SampleUse, StepDiv, Swing, Track, TrackId, TrackKind,
    limits,
};
use lp_module::Descriptor;
use lp_theory::spelling;

use crate::analysis::Derived;
use crate::content::{Content, KIT_PITCH};
use crate::diff::{Params, row_mix, same, track_mix, values};
use crate::edit::{ordinary_velocity, velocity_share};
use crate::protocol::{
    Approval, BusView, ClipView, Event, ExportStatus, FxView, Harmony, InstrumentView, KitRowView,
    MasterView, MidiKey, NoteRange, NoteView, Offers, PadBank, PadView, ParamValue, PatternMeta,
    PitchClassView, PitchView, Pitches, PlaySurface, Profile, ProjectMeta, Purpose, ResampleSource,
    SampleList, SampleUseView, SampleView, SlicePart, Song, SongEntry, SongId, SongList,
    SongRowView, StepView, SurfaceKind, TrackGrid, TrackKindView, TrackMix, Transport,
};
use crate::steps;

const KEY_COUNT: usize = 16;
const MIDDLE_KEY: i16 = 48;
const LOWEST_OCTAVE: i8 = -3;
const HIGHEST_OCTAVE: i8 = 4;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Reach {
    pub(crate) focus: Option<TrackId>,
    pub(crate) scale_lock: bool,
    pub(crate) octave: i8,
    pub(crate) bank: u8,
}

const PADS_IN_A_BANK: usize = crate::samples::PADS_IN_A_BANK;

fn sliced_parts(doc: &Project, track: Option<TrackId>) -> Option<Vec<SlicePart>> {
    let Some(TrackKind::Melodic { instrument, .. }) =
        track.and_then(|id| doc.track(id)).map(|t| &t.kind)
    else {
        return None;
    };
    let used = doc.instrument(*instrument)?.sample.as_ref()?;
    let frames = doc.samples.get(used.sample)?.frames;
    let parts = slice_parts(used, frames);
    (!parts.is_empty()).then_some(parts)
}

pub(crate) fn pad_banks(doc: &Project, track: Option<TrackId>) -> u8 {
    sliced_parts(doc, track).map_or(1, |parts| {
        u8::try_from(parts.len().div_ceil(PADS_IN_A_BANK)).unwrap_or(u8::MAX).max(1)
    })
}

pub(crate) fn shifted_bank(bank: u8, by: i8, banks: u8) -> u8 {
    let moved = i16::from(bank) + i16::from(by);
    u8::try_from(moved.clamp(0, i16::from(banks.saturating_sub(1)))).unwrap_or(0)
}

pub(crate) fn range_of(content: &Content, track: &Track) -> Option<NoteRange> {
    match track.kind {
        TrackKind::Chords { part, .. } => Some(NoteRange { low: part.low, high: part.high }),
        TrackKind::Empty | TrackKind::Melodic { .. } | TrackKind::Kit { .. } => {
            track.role().and_then(|role| content.range_of(role))
        }
    }
}

pub(crate) fn shifted_octave(octave: i8, by: i8) -> i8 {
    octave.saturating_add(by).clamp(LOWEST_OCTAVE, HIGHEST_OCTAVE)
}

const LOW_PART_OCTAVE: i8 = -2;
const OCTAVE: u8 = 12;
const HIGH_PART_OCTAVE: i8 = 1;

pub(crate) fn home_octave(
    content: &Content,
    doc: &Project,
    pattern: PatternId,
    track: Option<TrackId>,
) -> i8 {
    let Some((id, played)) = track.and_then(|id| Some((id, doc.track(id)?))) else {
        return 0;
    };
    let instrument = match played.kind {
        TrackKind::Melodic { instrument, .. } | TrackKind::Chords { instrument, .. } => instrument,
        TrackKind::Empty | TrackKind::Kit { .. } => return 0,
    };
    if let Some(lowest) = lowest_note(doc, pattern, id) {
        return octave_holding(doc.key, lowest);
    }
    let recorded_at =
        doc.instrument(instrument).and_then(|sound| match sound.sample.as_ref()?.mode {
            SampleMode::Pitched { root } => Some(root),
            SampleMode::Sliced => None,
        });
    if let Some(root) = recorded_at {
        return octave_holding(doc.key, root.saturating_sub(OCTAVE));
    }
    if let Some(range) = range_of(content, played) {
        return octave_holding(doc.key, range.low);
    }
    match doc.instrument(instrument).and_then(|sound| content.purpose_of(sound)) {
        Some(Purpose::Bass) => LOW_PART_OCTAVE,
        Some(Purpose::Lead) => HIGH_PART_OCTAVE,
        _ => 0,
    }
}

fn lowest_note(doc: &Project, pattern: PatternId, track: TrackId) -> Option<u8> {
    let clip_in = |pattern: &Pattern| pattern.clips.get(track.index()).copied().flatten();
    let current = doc.pattern(pattern).and_then(|pattern| clip_in(pattern));
    let any = || doc.patterns.iter().find_map(|pattern| clip_in(pattern));
    let clip = doc.clip(current.or_else(any)?)?;
    clip.lanes
        .iter()
        .flat_map(|lane| lane.values())
        .flat_map(|step| &step.notes)
        .map(|note| note.pitch)
        .min()
}

fn octave_holding(key: Key, lowest: u8) -> i8 {
    let tonic = i16::from(lowest) - i16::from(PitchClass::of(lowest).above(key.tonic));
    let octave = (tonic - MIDDLE_KEY).div_euclid(12);
    i8::try_from(octave).map_or(LOWEST_OCTAVE, |octave| octave.clamp(LOWEST_OCTAVE, HIGHEST_OCTAVE))
}

#[derive(Debug, Clone)]
pub(crate) struct OpenState {
    pub(crate) song: SongId,
    pub(crate) doc: Arc<Project>,
    pub(crate) pattern: PatternId,
    pub(crate) scale_lock: bool,
    pub(crate) can_undo: bool,
    pub(crate) can_redo: bool,
    pub(crate) derived: Option<Derived>,
    pub(crate) offers: Option<Arc<Offers>>,
    pub(crate) row: Option<u16>,
    pub(crate) resampling: Option<ResampleSource>,
    pub(crate) lock_reach: Arc<LockReach>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ClipReach {
    lanes: u16,
    sounds: u64,
    buses: bool,
    master: bool,
}

const _: () = assert!(limits::INSTRUMENTS <= u64::BITS as usize);
const _: () = assert!(limits::KIT_ROWS <= u16::BITS as usize);

fn bit<T>(index: usize, shifted: impl Fn(u32) -> Option<T>) -> Option<T> {
    u32::try_from(index).ok().and_then(shifted)
}

impl ClipReach {
    fn of(clip: &Clip) -> Self {
        let mut reach = Self::default();
        for (lane, steps) in clip.lanes.iter().enumerate() {
            for step in steps.values().filter(|step| !step.locks.is_empty()) {
                match step.instrument {
                    Some(sound) => {
                        reach.sounds |= bit(sound.index(), |at| 1_u64.checked_shl(at)).unwrap_or(0);
                    }
                    None => reach.lanes |= bit(lane, |at| 1_u16.checked_shl(at)).unwrap_or(0),
                }
                for lock in &step.locks {
                    reach.buses |= matches!(lock.target, ParamTarget::BusInsert { .. });
                    reach.master |= matches!(lock.target, ParamTarget::MasterInsert { .. });
                }
            }
        }
        reach
    }

    fn is_locked(self) -> bool {
        self.lanes != 0 || self.sounds != 0
    }

    fn sounds_on(self, track: &Track) -> u64 {
        let lanes = (0..limits::KIT_ROWS).filter(|lane| self.lanes >> lane & 1 == 1);
        let played = lanes.filter_map(|lane| track.instrument(lane));
        played.fold(self.sounds, |sounds, sound| {
            sounds | bit(sound.index(), |at| 1_u64.checked_shl(at)).unwrap_or(0)
        })
    }
}

#[derive(Debug)]
pub(crate) struct LockReach {
    doc: Arc<Project>,
    clips: Vec<ClipReach>,
}

impl LockReach {
    pub(crate) fn of(doc: &Arc<Project>, known: Option<&Arc<Self>>) -> Arc<Self> {
        if let Some(known) = known.filter(|known| Arc::ptr_eq(&known.doc, doc)) {
            return Arc::clone(known);
        }
        let kept = |index: usize, clip: &Arc<Clip>| {
            let known = known?;
            let same = Arc::ptr_eq(known.doc.clips.get(index)?, clip);
            known.clips.get(index).copied().filter(|_| same)
        };
        let clips = doc.clips.iter().enumerate();
        let clips =
            clips.map(|(index, clip)| kept(index, clip).unwrap_or_else(|| ClipReach::of(clip)));
        Arc::new(Self { doc: Arc::clone(doc), clips: clips.collect() })
    }

    fn clip(&self, index: usize) -> ClipReach {
        self.clips.get(index).copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct UiState {
    pub(crate) profile: Option<Profile>,
    pub(crate) songs: Option<Vec<SongEntry>>,
    pub(crate) open: Option<OpenState>,
    pub(crate) transport: Option<Transport>,
    pub(crate) play: Option<PlaySurface>,
    pub(crate) export: ExportStatus,
    pub(crate) approval: Approval,
}

pub(crate) fn events(content: &Content, old: &UiState, new: &UiState) -> Vec<Event> {
    let mut out = Vec::new();
    if let Some(profile) = &new.profile
        && old.profile.as_ref() != Some(profile)
    {
        out.push(Event::Profile(profile.clone()));
    }
    if let Some(songs) = &new.songs
        && old.songs.as_ref() != Some(songs)
    {
        out.push(Event::SongList(SongList { songs: songs.clone() }));
    }
    match (&old.open, &new.open) {
        (Some(_), None) => out.push(Event::SongClosed),
        (None, None) => {}
        (old, Some(open)) => {
            let kept = old.as_ref().filter(|old| old.song == open.song);
            if kept.is_none() {
                out.push(Event::SongOpened { song: open.song });
            }
            song(&mut out, content, kept, open);
        }
    }
    if let Some(transport) = &new.transport
        && old.transport.as_ref() != Some(transport)
    {
        out.push(Event::Transport(transport.clone()));
    }
    if let Some(play) = &new.play
        && old.play.as_ref() != Some(play)
    {
        out.push(Event::PlaySurface(play.clone()));
    }
    if old.export != new.export {
        out.push(Event::Export { status: new.export });
    }
    if old.approval != new.approval {
        out.push(Event::Approval { approval: new.approval.clone() });
    }
    out
}

fn song(out: &mut Vec<Event>, content: &Content, old: Option<&OpenState>, new: &OpenState) {
    let meta = project_meta(content, new);
    if old.map(|old| project_meta(content, old)).as_ref() != Some(&meta) {
        out.push(Event::ProjectMeta(meta));
    }
    let before = old.map(|old| old.doc.as_ref());
    let offer = |open: &OpenState| (open.doc.key, open.scale_lock);
    if old.map(offer) != Some(offer(new)) {
        out.push(Event::Pitches(pitches(new.doc.key, new.scale_lock)));
    }
    let rows = |open: &OpenState| song_view(&open.doc, open.row);
    let view = rows(new);
    if old.map(rows).as_ref() != Some(&view) {
        out.push(Event::Song(view));
    }
    derived(out, old.and_then(|old| old.derived.as_ref()), new.derived.as_ref());
    if let Some(offers) = &new.offers {
        let known = old.and_then(|old| old.offers.as_ref());
        if known.is_none_or(|known| !Arc::ptr_eq(known, offers) && known != offers) {
            out.push(Event::Offers(Offers::clone(offers)));
        }
    }
    let samples_changed = old
        .is_none_or(|old| old.resampling != new.resampling || old.doc.samples != new.doc.samples);
    if samples_changed {
        out.push(Event::SampleMeta(sample_list(new)));
    }
    if before.is_some_and(|before| std::ptr::eq(before, new.doc.as_ref())) {
        return;
    }
    let doc = new.doc.as_ref();
    for (index, instrument) in doc.instruments.iter().enumerate() {
        if let Some(id) = InstrumentId::from_index(index)
            && !same(before.and_then(|before| before.instruments.get(index)), instrument)
        {
            out.push(Event::Instrument(instrument_view(content, doc, id, instrument)));
        }
    }
    for (index, track) in doc.tracks.iter().enumerate() {
        if let Some(id) = TrackId::from_index(index)
            && before.is_none_or(|before| {
                before.tracks.get(index) != Some(track) || plays_other_sounds(before, doc, track)
            })
        {
            out.push(Event::TrackMix(track_view(content, doc, id, track)));
        }
    }
    for (index, bus) in doc.buses.iter().enumerate() {
        if let Ok(number) = u8::try_from(index)
            && before.is_none_or(|before| before.buses.get(index) != Some(bus))
        {
            out.push(Event::Bus(BusView {
                bus: number,
                inserts: fx_views(content, &bus.inserts),
                eq: param_values(&EQ, &bus.eq.params),
            }));
        }
    }
    if before.is_none_or(|before| before.master != doc.master) {
        out.push(Event::Master(MasterView {
            inserts: fx_views(content, &doc.master.inserts),
            eq: param_values(&EQ, &doc.master.eq.params),
        }));
    }
    let locks = before.map(|before| LockSources::between(before, doc));
    let players = first_players(doc);
    let player = |index: usize| players.get(index).copied().flatten();
    for (index, clip) in doc.clips.iter().enumerate() {
        let Some(id) = ClipId::from_index(index) else { continue };
        let known = before.is_some_and(|before| same(before.clips.get(index), clip));
        let shown_as_before = known
            && locks.as_ref().is_none_or(|locks| {
                let reach = new.lock_reach.clip(index);
                locks.read_the_same(index, player(index), clip, reach)
            });
        if !shown_as_before {
            let track = player(index).and_then(|track| doc.tracks.get(track));
            out.push(Event::Clip(clip_view(content, doc, track, id, clip)));
        }
    }
    patterns(out, before, doc);
}

fn first_players(doc: &Project) -> Vec<Option<usize>> {
    let mut players = vec![None; doc.clips.len()];
    for pattern in &doc.patterns {
        for (track, used) in pattern.clips.iter().enumerate() {
            if let Some(player) = used.and_then(|clip| players.get_mut(clip.index()))
                && player.is_none()
            {
                *player = Some(track);
            }
        }
    }
    players
}

struct LockSources<'a> {
    before: &'a Project,
    doc: &'a Project,
    players_before: Option<Vec<Option<usize>>>,
    tracks: [bool; limits::TRACKS],
    sounds: u64,
    buses: bool,
    master: bool,
}

impl<'a> LockSources<'a> {
    fn between(before: &'a Project, doc: &'a Project) -> Self {
        let same_patterns = before.patterns.len() == doc.patterns.len()
            && before.patterns.iter().zip(&doc.patterns).all(|(old, new)| Arc::ptr_eq(old, new));
        let sounds = 0..before.instruments.len().max(doc.instruments.len());
        let changed = sounds.filter(|index| {
            match (before.instruments.get(*index), doc.instruments.get(*index)) {
                (old, Some(new)) => !same(old, new),
                (old, None) => old.is_some(),
            }
        });
        Self {
            before,
            doc,
            players_before: (!same_patterns).then(|| first_players(before)),
            tracks: std::array::from_fn(|track| before.tracks.get(track) != doc.tracks.get(track)),
            sounds: changed.fold(0, |sounds, index| {
                sounds | bit(index, |at| 1_u64.checked_shl(at)).unwrap_or(0)
            }),
            buses: before.buses != doc.buses,
            master: before.master != doc.master,
        }
    }

    fn read_the_same(
        &self,
        index: usize,
        player: Option<usize>,
        clip: &Clip,
        reach: ClipReach,
    ) -> bool {
        if !reach.is_locked() {
            return true;
        }
        let player_before = match &self.players_before {
            Some(players) => players.get(index).copied().flatten(),
            None => player,
        };
        let track_before = player_before.and_then(|track| self.before.tracks.get(track));
        let track = player.and_then(|track| self.doc.tracks.get(track));
        let sounds = track.map_or(reach.sounds, |track| reach.sounds_on(track));
        let moved = player_before != player
            || player.is_some_and(|track| self.tracks.get(track).copied().unwrap_or(true));
        let read = moved
            || sounds & self.sounds != 0
            || reach.buses && self.buses
            || reach.master && self.master;
        !read
            || clip.lanes.iter().enumerate().all(|(lane, steps)| {
                steps.values().all(|step| {
                    steps::lock_readings(self.before, track_before, lane, step)
                        .eq(steps::lock_readings(self.doc, track, lane, step))
                })
            })
    }
}

fn derived(out: &mut Vec<Event>, old: Option<&Derived>, new: Option<&Derived>) {
    let Some(new) = new else { return };
    let same_harmony =
        |old: &Derived| Arc::ptr_eq(&old.harmony, &new.harmony) || old.harmony == new.harmony;
    if !old.is_some_and(same_harmony) {
        out.push(Event::Harmony(Harmony::clone(&new.harmony)));
    }
}

fn song_view(doc: &Project, selected: Option<u16>) -> Song {
    let rows = doc.song.iter().zip(0_u16..).filter_map(|(row, number)| {
        let pattern = doc.pattern(row.pattern)?;
        let muted = (0..limits::TRACKS)
            .filter(|track| row.muted_tracks >> track & 1 == 1)
            .filter_map(TrackId::from_index)
            .collect();
        Some(SongRowView {
            row: number,
            pattern: row.pattern,
            name: pattern.name.clone(),
            bars: u16::from(pattern.bars),
            repeats: row.repeats,
            length_ticks: pattern.length_ticks() * u32::from(row.repeats),
            total_bars: u16::from(pattern.bars) * u16::from(row.repeats),
            muted,
            can_repeat_less: row.repeats > 1,
            can_repeat_more: row.repeats < u8::MAX,
            can_remove: doc.song.len() > 1,
        })
    });
    Song { rows: rows.collect(), selected, can_add: doc.song.len() < limits::SONG_ROWS }
}

fn patterns(out: &mut Vec<Event>, before: Option<&Project>, doc: &Project) {
    let unchanged = before.is_some_and(|before| {
        before.patterns.len() == doc.patterns.len()
            && before.clips.len() == doc.clips.len()
            && before.patterns.iter().zip(&doc.patterns).all(|(old, new)| same(Some(old), new))
            && before.clips.iter().zip(&doc.clips).all(|(old, new)| {
                Arc::ptr_eq(old, new) || (old.step, old.length) == (new.step, new.length)
            })
    });
    if unchanged {
        return;
    }
    for (index, pattern) in doc.patterns.iter().enumerate() {
        let Some(id) = PatternId::from_index(index) else { break };
        let meta = pattern_meta(doc, id, pattern);
        let old_meta = before.and_then(|before| {
            before.patterns.get(index).map(|pattern| pattern_meta(before, id, pattern))
        });
        if old_meta.as_ref() != Some(&meta) {
            out.push(Event::PatternMeta(meta));
        }
    }
}

pub(crate) fn length_seconds(project: &Project) -> f64 {
    let ticks = u32::try_from(project.length_ticks()).map_or(f64::from(u32::MAX), f64::from);
    ticks * f64::from(TICK_RATE_DIVISOR)
        / f64::from(project.tempo_cbpm)
        / f64::from(lp_module::SAMPLE_RATE)
}

fn project_meta(content: &Content, open: &OpenState) -> ProjectMeta {
    let doc = &open.doc;
    let tonic = spelling::note_name(doc.key, doc.key.tonic);
    ProjectMeta {
        song: open.song,
        name: doc.meta.name.clone(),
        tempo_cbpm: doc.tempo_cbpm,
        key: doc.key,
        key_name: format!("{tonic} {}", content.scale_name(doc.key.scale).to_lowercase()),
        current_pattern: open.pattern,
        patterns: (0..doc.patterns.len()).filter_map(PatternId::from_index).collect(),
        length_seconds: length_seconds(doc),
        can_undo: open.can_undo,
        can_redo: open.can_redo,
    }
}

fn pitches(key: Key, scale_lock: bool) -> Pitches {
    let pitches = (0..=limits::MIDI_MAX)
        .map(|pitch| {
            let class = PitchClass::of(pitch);
            PitchView {
                name: spelling::pitch_name(key, pitch),
                class,
                in_scale: lp_theory::key::contains(key, pitch),
                tonic: class == key.tonic,
                offered: lp_theory::key::contains(key, pitch) || !scale_lock,
            }
        })
        .collect();
    let classes = PitchClass::ALL
        .into_iter()
        .zip(spelling::note_names(key))
        .map(|(class, name)| PitchClassView { class, name })
        .collect();
    Pitches { pitches, classes }
}

pub(crate) fn param_values(descriptor: &'static Descriptor, params: &Params) -> Vec<ParamValue> {
    values(descriptor, params).map(|(param, value)| ParamValue { param, value }).collect()
}

fn sample_list(open: &OpenState) -> SampleList {
    let samples = open
        .doc
        .samples
        .iter()
        .map(|(sample, meta)| SampleView {
            sample,
            name: meta.name.clone(),
            frames: meta.frames,
            channels: meta.channels,
            peaks: meta.peaks.clone(),
        })
        .collect();
    SampleList { samples, resampling: open.resampling }
}

fn instrument_view(
    content: &Content,
    doc: &Project,
    id: InstrumentId,
    instrument: &Instrument,
) -> InstrumentView {
    let source = module(&instrument.source.module);
    InstrumentView {
        instrument: id,
        name: instrument.name.clone(),
        preset: content.preset_of(instrument),
        named_after: content.named_after(instrument),
        module: instrument.source.module.clone(),
        available: source.is_some(),
        source: source
            .map_or_else(Vec::new, |source| param_values(source, &instrument.source.params)),
        shell: param_values(&SHELL, &instrument.shell),
        slots: crate::modulation::views(instrument),
        sample: instrument.sample.as_ref().map(|used| SampleUseView {
            sample: used.sample,
            mode: used.mode,
            slices: used.slices.clone(),
            cut: used.cut,
            parts: doc
                .samples
                .get(used.sample)
                .map_or_else(Vec::new, |meta| slice_parts(used, meta.frames)),
            ways: crate::samples::ways(used, |step| content.grid_step_name(step)),
        }),
    }
}

pub(crate) fn slice_parts(used: &SampleUse, frames: u32) -> Vec<SlicePart> {
    if used.mode != SampleMode::Sliced {
        return Vec::new();
    }
    let firsts: Vec<u32> = if used.slices.is_empty() { vec![0] } else { used.slices.clone() };
    let ends = firsts.iter().skip(1).copied().chain([frames]);
    firsts
        .iter()
        .zip(ends)
        .zip(0_u8..)
        .filter_map(|((first, end), slice)| {
            Some(SlicePart {
                slice,
                number: slice.checked_add(1)?,
                pitch: lp_module::FIRST_SLICE_NOTE.checked_add(slice)?,
                first: *first,
                end,
                reversed: used.reversed.contains(&slice),
            })
        })
        .collect()
}

fn fx_views(content: &Content, inserts: &[Fx]) -> Vec<FxView> {
    inserts
        .iter()
        .map(|fx| {
            let descriptor = module(&fx.module.module);
            FxView {
                module: fx.module.module.clone(),
                available: descriptor.is_some(),
                bypass: fx.bypass,
                wet: fx.wet,
                sidechain: fx.sidechain,
                preset: content.preset_of_effect(fx),
                params: descriptor.map_or_else(Vec::new, |descriptor| {
                    param_values(descriptor, &fx.module.params)
                }),
            }
        })
        .collect()
}

fn plays_other_sounds(before: &Project, doc: &Project, track: &Track) -> bool {
    let TrackKind::Kit { rows } = &track.kind else { return false };
    let sound = |project: &Project, row: &lp_model::KitRow| {
        let instrument = project.instrument(row.instrument)?;
        let used = instrument.sample.as_ref();
        let recording = used.and_then(|used| project.samples.get(used.sample));
        let sample = recording.map(|recording| recording.hash.clone());
        Some((instrument.name.clone(), instrument.source.module.clone(), sample))
    };
    rows.iter().any(|row| {
        let untouched = match (before.instrument(row.instrument), doc.instrument(row.instrument)) {
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            _ => false,
        };
        !untouched && sound(before, row) != sound(doc, row)
    })
}

fn track_view(content: &Content, doc: &Project, id: TrackId, track: &Track) -> TrackMix {
    let kind = match &track.kind {
        TrackKind::Empty => TrackKindView::Empty,
        TrackKind::Melodic { instrument, line } => {
            TrackKindView::Melodic { instrument: *instrument, line: *line }
        }
        TrackKind::Chords { instrument, part } => {
            TrackKindView::Chords { instrument: *instrument, part: *part }
        }
        TrackKind::Kit { rows } => TrackKindView::Kit {
            rows: rows
                .iter()
                .map(|row| KitRowView {
                    name: row.name.clone(),
                    instrument: row.instrument,
                    pitch: KIT_PITCH,
                    mix: param_values(&MIX, &row_mix(row)),
                    choke_group: row.choke_group,
                })
                .collect(),
            kits: content.kits_in_use(doc, id),
        },
    };
    TrackMix {
        track: id,
        name: track.name.clone(),
        kind,
        role: track.role(),
        range: range_of(content, track),
        mix: param_values(&MIX, &track_mix(track)),
        eq: param_values(&EQ, &track.eq.params),
        inserts: fx_views(content, &track.inserts),
        mute: track.mute,
        solo: track.solo,
    }
}

fn gate_steps(gate_ticks: u32, step_ticks: u16) -> f32 {
    let gate = u16::try_from(gate_ticks).map_or(f32::from(u16::MAX), f32::from);
    gate / f32::from(step_ticks)
}

fn note_view(note: Note, step: StepDiv) -> NoteView {
    NoteView {
        pitch: note.pitch,
        velocity: note.velocity,
        level: velocity_share(note.velocity),
        gate_ticks: note.gate_ticks,
        gate_steps: gate_steps(note.gate_ticks, step.ticks()),
        offset_ticks: note.offset_ticks,
    }
}

pub(crate) fn play_surface(open: Option<&OpenState>, reach: Reach) -> PlaySurface {
    let velocity = ordinary_velocity();
    let sliced = open.and_then(|open| sliced_parts(&open.doc, reach.focus));
    let kit = open
        .and_then(|open| open.doc.track(reach.focus?))
        .is_some_and(|track| matches!(track.kind, TrackKind::Kit { .. }));
    let (kind, bank, pads, midi) = if let Some(parts) = &sliced {
        let (bank, pads) = slice_pads(parts, reach.bank, velocity);
        (SurfaceKind::SlicePads, Some(bank), pads, slice_keys(parts))
    } else {
        let kind = if kit { SurfaceKind::KitPads } else { SurfaceKind::Keys };
        let pads = open.map_or_else(Vec::new, |open| pads(open, reach, velocity));
        (kind, None, pads, open.map_or_else(Vec::new, |open| midi(open, reach)))
    };
    PlaySurface {
        track: open.and(reach.focus),
        kind,
        bank,
        pads,
        velocity,
        scale_lock: reach.scale_lock,
        octave: reach.octave,
        can_shift_down: reach.octave > LOWEST_OCTAVE,
        can_shift_up: reach.octave < HIGHEST_OCTAVE,
        midi,
    }
}

fn slice_pads(parts: &[SlicePart], bank: u8, velocity: u8) -> (PadBank, Vec<PadView>) {
    let banks = parts.len().div_ceil(PADS_IN_A_BANK).max(1);
    let number = usize::from(bank).min(banks - 1);
    let shown: Vec<&SlicePart> =
        parts.iter().skip(number * PADS_IN_A_BANK).take(PADS_IN_A_BANK).collect();
    let pads = shown
        .iter()
        .map(|part| PadView {
            row: RowId(0),
            slice: Some(part.slice),
            pitch: part.pitch,
            velocity,
            name: part.number.to_string(),
            in_scale: true,
            tonic: false,
        })
        .collect();
    let narrow = |count: usize| u8::try_from(count).unwrap_or(u8::MAX);
    let bank = PadBank {
        number: narrow(number),
        banks: narrow(banks),
        first: shown.first().map_or(0, |part| part.number),
        last: shown.last().map_or(0, |part| part.number),
        can_back: number > 0,
        can_forward: number + 1 < banks,
    };
    (bank, pads)
}

fn slice_keys(parts: &[SlicePart]) -> Vec<MidiKey> {
    parts
        .iter()
        .map(|part| MidiKey { note: part.pitch, row: RowId(0), pitch: part.pitch })
        .collect()
}

fn midi(open: &OpenState, reach: Reach) -> Vec<MidiKey> {
    let track = reach.focus.and_then(|track| open.doc.track(track));
    match track.map(|track| &track.kind) {
        Some(TrackKind::Kit { rows }) => (KIT_PITCH..=limits::MIDI_MAX)
            .zip(0..rows.len())
            .filter_map(|(note, row)| {
                Some(MidiKey { note, row: RowId::from_index(row)?, pitch: KIT_PITCH })
            })
            .collect(),
        Some(TrackKind::Melodic { .. } | TrackKind::Chords { .. }) => (0..=limits::MIDI_MAX)
            .map(|note| {
                let pitch = if reach.scale_lock { in_key(open.doc.key, note) } else { note };
                MidiKey { note, row: RowId(0), pitch }
            })
            .collect(),
        Some(TrackKind::Empty) | None => Vec::new(),
    }
}

fn in_key(key: Key, note: u8) -> u8 {
    let below = (0..=note).rev().find(|pitch| lp_theory::key::contains(key, *pitch));
    let above = (note..=limits::MIDI_MAX).find(|pitch| lp_theory::key::contains(key, *pitch));
    match (below, above) {
        (Some(below), Some(above)) if above - note < note - below => above,
        (Some(below), _) => below,
        (None, above) => above.unwrap_or(note),
    }
}

fn pads(open: &OpenState, reach: Reach, velocity: u8) -> Vec<PadView> {
    let track = reach.focus.and_then(|track| open.doc.track(track));
    match track.map(|track| &track.kind) {
        Some(TrackKind::Kit { rows }) => rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                Some(PadView {
                    row: RowId::from_index(index)?,
                    slice: None,
                    pitch: KIT_PITCH,
                    velocity,
                    name: row.name.clone(),
                    in_scale: true,
                    tonic: false,
                })
            })
            .collect(),
        Some(TrackKind::Melodic { .. } | TrackKind::Chords { .. }) => {
            let first = MIDDLE_KEY + i16::from(reach.octave) * 12;
            pitches(open.doc.key, reach.scale_lock)
                .pitches
                .into_iter()
                .zip(0_u8..)
                .skip_while(|(view, pitch)| i16::from(*pitch) < first || !view.tonic)
                .filter(|(view, _)| view.offered)
                .take(KEY_COUNT)
                .map(|(view, pitch)| PadView {
                    row: RowId(0),
                    slice: None,
                    pitch,
                    velocity,
                    name: view.name,
                    in_scale: view.in_scale,
                    tonic: view.tonic,
                })
                .collect()
        }
        Some(TrackKind::Empty) | None => Vec::new(),
    }
}

fn clip_view(
    content: &Content,
    doc: &Project,
    track: Option<&Track>,
    id: ClipId,
    clip: &Clip,
) -> ClipView {
    let steps = clip
        .lanes
        .iter()
        .enumerate()
        .filter_map(|(lane, steps)| Some((lane, RowId::from_index(lane)?, steps)))
        .flat_map(|(lane, row, steps)| {
            steps.iter().map(move |(position, step)| StepView {
                row,
                step: *position,
                notes: step.notes.iter().map(|note| note_view(*note, clip.step)).collect(),
                instrument: step.instrument,
                probability: step.probability,
                condition: step.condition,
                condition_text: content.steps().condition(step.condition),
                params: steps::params(step, clip),
                locks: steps::lock_views(doc, track, lane, step),
                commands: steps::command_views(step),
                strikes: steps::strikes(step),
            })
        })
        .collect();
    ClipView { clip: id, steps }
}

fn pattern_meta(doc: &Project, id: PatternId, pattern: &Pattern) -> PatternMeta {
    let max_delay = Swing::max_delay(pattern.swing.interval);
    let range = u32::from(max_delay);
    let percent = (u32::from(pattern.swing.delay_ticks) * 100 + range / 2) / range;
    PatternMeta {
        pattern: id,
        name: pattern.name.clone(),
        meter: pattern.meter.clone(),
        bars: pattern.bars,
        bar_ticks: pattern.meter.bar_ticks(),
        length_ticks: pattern.length_ticks(),
        swing: pattern.swing,
        swing_max_ticks: max_delay,
        swing_percent: u8::try_from(percent).unwrap_or(100),
        grids: pattern
            .clips
            .iter()
            .enumerate()
            .map(|(track, clip)| track_grid(doc, pattern, TrackId::from_index(track), *clip))
            .collect(),
    }
}

pub(crate) fn clip_uses(doc: &Project, clip: ClipId) -> usize {
    doc.patterns.iter().flat_map(|pattern| pattern.clips).filter(|used| *used == Some(clip)).count()
}

fn track_grid(
    doc: &Project,
    pattern: &Pattern,
    track: Option<TrackId>,
    id: Option<ClipId>,
) -> TrackGrid {
    let clip = id.and_then(|id| doc.clip(id));
    let step = clip.map_or(StepDiv::Sixteenth, |clip| clip.step);
    let ticks = u32::from(step.ticks());
    let pattern_steps = pattern.length_ticks() / ticks;
    let steps = clip.map_or(pattern_steps, |clip| clip.steps_in(pattern));
    let shown = steps.max(pattern_steps).min(u32::from(limits::STEPS));
    let first_step_at = |tick: u32| u16::try_from(tick.div_ceil(ticks)).ok();
    let in_view = |step: &u16| u32::from(*step) < shown;
    let bar = pattern.meter.bar_ticks();
    let bars = shown * ticks / bar.max(1) + 1;
    let group_offsets: Vec<u32> = pattern
        .meter
        .grouping
        .iter()
        .scan(0, |beats, group| {
            let start = *beats;
            *beats += u32::from(*group);
            Some(start * pattern.meter.beat_ticks())
        })
        .collect();
    let group_starts: BTreeSet<u16> = (0..bars)
        .flat_map(|number| group_offsets.iter().map(move |offset| number * bar + offset))
        .filter_map(first_step_at)
        .filter(in_view)
        .collect();
    let columns =
        (0..shown).filter_map(|column| u16::try_from(column % steps.max(1)).ok()).collect();
    TrackGrid {
        clip: id,
        shared: id.is_some_and(|id| clip_uses(doc, id) > 1),
        step,
        step_ticks: step.ticks(),
        steps: u16::try_from(steps).unwrap_or(u16::MAX),
        steps_per_bar: u16::try_from(bar / ticks).unwrap_or(u16::MAX),
        bar_starts: (0..bars)
            .filter_map(|number| first_step_at(number * bar))
            .filter(in_view)
            .collect(),
        group_starts: group_starts.into_iter().collect(),
        columns,
        takes_any_meter: track.is_some_and(|track| crate::beat::meter_open(doc, pattern, track)),
    }
}

#[cfg(test)]
mod tests {
    use lp_model::{Meter, ScaleId};

    use super::*;

    fn pattern(meter: Meter, bars: u8) -> Pattern {
        Pattern {
            name: String::new(),
            meter,
            bars,
            swing: Swing::straight(),
            key: None,
            chords: Vec::new(),
            clips: [None; limits::TRACKS],
        }
    }

    fn grid(meter: Meter, bars: u8) -> TrackGrid {
        let pattern = pattern(meter, bars);
        let doc = crate::content::Content::load().new_song();
        track_grid(&doc, &pattern, None, None)
    }

    #[test]
    fn grids_group_steps_by_the_meter() {
        let four = grid(Meter::four_four(), 2);
        assert_eq!((four.steps, four.steps_per_bar), (32, 16));
        assert_eq!(four.bar_starts, [0, 16]);
        assert_eq!(four.group_starts, [0, 4, 8, 12, 16, 20, 24, 28]);
        let seven = Meter { numerator: 7, denominator: 8, grouping: vec![2, 2, 3] };
        let seven = grid(seven, 2);
        assert_eq!((seven.steps, seven.steps_per_bar), (28, 14));
        assert_eq!(seven.group_starts, [0, 4, 8, 14, 18, 22]);
    }

    fn grid_on(meter: Meter, bars: u8, step: StepDiv) -> TrackGrid {
        let mut pattern = pattern(meter, bars);
        let mut doc = crate::content::Content::load().new_song();
        let id = ClipId::from_index(doc.clips.len()).expect("a clip id");
        doc.clips.push(std::sync::Arc::new(Clip { step, length: None, lanes: vec![] }));
        pattern.clips[0] = Some(id);
        track_grid(&doc, &pattern, TrackId::from_index(0), Some(id))
    }

    #[test]
    fn triplet_and_thirty_second_grids_keep_the_bars_and_groups_of_the_meter() {
        let twelve = Meter { numerator: 12, denominator: 8, grouping: vec![3, 3, 3, 3] };
        let triplets = grid_on(twelve.clone(), 1, StepDiv::SixteenthTriplet);
        assert_eq!((triplets.steps, triplets.steps_per_bar), (36, 36));
        assert_eq!(triplets.group_starts, [0, 9, 18, 27]);
        let eighths = grid_on(twelve, 2, StepDiv::Eighth);
        assert_eq!(eighths.bar_starts, [0, 12]);
        assert_eq!(eighths.group_starts, [0, 3, 6, 9, 12, 15, 18, 21]);
        let fine = grid_on(Meter::four_four(), 2, StepDiv::ThirtySecond);
        assert_eq!((fine.steps, fine.steps_per_bar), (64, 32));
        assert_eq!(fine.group_starts, [0, 8, 16, 24, 32, 40, 48, 56]);
        let waltz = Meter { numerator: 3, denominator: 4, grouping: vec![1, 1, 1] };
        let swung = grid_on(waltz, 1, StepDiv::EighthTriplet);
        assert_eq!((swung.steps, swung.group_starts.clone()), (9, vec![0, 3, 6]));
        assert!(swung.takes_any_meter, "a pattern holding only this beat may change its meter");
    }

    fn grid_of_length(bars: u8, steps: u16) -> TrackGrid {
        let mut pattern = pattern(Meter::four_four(), bars);
        let mut doc = crate::content::Content::load().new_song();
        let id = ClipId::from_index(doc.clips.len()).expect("a clip id");
        let clip = Clip { step: StepDiv::Sixteenth, length: Some(steps), lanes: vec![] };
        doc.clips.push(std::sync::Arc::new(clip));
        pattern.clips[0] = Some(id);
        track_grid(&doc, &pattern, TrackId::from_index(0), Some(id))
    }

    #[test]
    fn a_clip_shorter_than_its_pattern_spans_the_pattern_and_repeats_its_own_steps() {
        let short = grid_of_length(4, 16);
        assert_eq!(short.steps, 16, "the clip's own steps are the ones that can be written");
        assert_eq!(short.columns.len(), 64);
        assert_eq!(short.bar_starts, [0, 16, 32, 48]);
        assert_eq!(short.group_starts.len(), 16);
        assert_eq!(
            short.columns[..18],
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1]
        );
        assert_eq!(short.columns[63], 15);
    }

    #[test]
    fn a_clip_as_long_as_or_longer_than_its_pattern_shows_each_of_its_steps_once() {
        let whole = grid_of_length(2, 32);
        assert_eq!(whole.columns, (0..32).collect::<Vec<u16>>());
        let longer = grid_of_length(1, 32);
        assert_eq!(longer.columns, (0..32).collect::<Vec<u16>>());
        assert_eq!(longer.bar_starts, [0, 16]);
        assert_eq!(grid(Meter::four_four(), 2).columns.len(), 32);
    }

    #[test]
    fn notes_are_spelled_to_suit_the_key() {
        let name = |tonic, scale, pitch: usize| {
            pitches(Key { tonic, scale }, true).pitches[pitch].name.clone()
        };
        assert_eq!(name(PitchClass::C, ScaleId::Major, 60), "C4");
        assert_eq!(name(PitchClass::E, ScaleId::Major, 66), "F♯4");
        assert_eq!(name(PitchClass::D, ScaleId::NaturalMinor, 70), "B♭4");
        assert_eq!(name(PitchClass::F, ScaleId::Dorian, 63), "E♭4");
        assert_eq!(name(PitchClass::C, ScaleId::Major, 0), "C-1");
    }
}
