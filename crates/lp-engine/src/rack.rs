use alloc::boxed::Box;
use alloc::vec;

use lp_dsp::adsr::Adsr;
use lp_dsp::math;
use lp_module::{Block, Limits, MAX_PARAMS, NoteOn, ParamBlock, ParamId, Status, Stereo};

use crate::bank::{Bank, Holding, Lock, LockValue};
use crate::chain::{Chain, ChainLevels, Limiter, Processor, Slot};
use crate::chance;
use crate::clip::{Moves, STEP_LOCKS};
use crate::command::{
    ChainPlace, ChokeGroup, InstrumentId, LockTarget, ParamPlace, RowId, SetKitRow, SetModSlot,
    SetParam, SetTrack, SlotId, TRACK_EMPTY, TRACK_KIT, TRACK_MELODIC, TRACKS, TrackId,
};
use crate::frames::{FRAMES, Pair, peak};
use crate::instrument::{Instrument, SAMPLE_RATE, ShellSettings};
use crate::modulation::{Aim, MOD_SLOTS, ModSlot, Mover, SlotSettings, Span};
use crate::params::{
    COMMAND_FIRST, COMMAND_SECOND, MAX_GLIDE, MIX, MIX_LEVEL, MIX_PAN, MIX_SEND_A, VIBRATO_COMMAND,
    real_value,
};
use crate::registry::{Shared, Voice as SourceVoice};
use crate::reply::{CHAIN_STAGES, NO_PLAYHEAD, PLAYHEADS, STAGE_BUSES};
use crate::shell_filter::ShellFilter;

const SHORT_FADE: u16 = 16;
const LONG_FADE: u16 = 144;
const GATE_STEP: f32 = 1.0 / 15.0;
const RECENT_LIVE: usize = 8;
const MIDI_MAX: i16 = 127;
const OCTAVE: i16 = 12;
const TOP_OCTAVE: i16 = MIDI_MAX + 1 - OCTAVE;
const SEED_STRIDE: u32 = 0x9E37_79B9;
const BEND_CURVE_OCTAVES: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Culled {
    Nothing,
    Released,
    Held,
}

pub(crate) enum Garbage {
    Instrument(Box<Instrument>),
    Shared(Box<Shared>),
    Processor(Box<Processor>),
    Clip(Box<crate::clip::ClipData>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Free,
    Held,
    Released,
    Fading { left: u16, total: u16, from: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LockPlace {
    Source,
    Shell,
    Slot(u8),
}

#[derive(Debug, Clone, Copy)]
struct VoiceLock {
    place: LockPlace,
    index: u16,
    here: LockValue,
    toward: LockValue,
    ramp_ticks: f32,
}

const NOWHERE: LockValue = LockValue { value: 0.0, relative: false };

const NO_LOCK: VoiceLock = VoiceLock {
    place: LockPlace::Source,
    index: 0,
    here: NOWHERE,
    toward: NOWHERE,
    ramp_ticks: 0.0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RampTo {
    pub(crate) value: LockValue,
    pub(crate) until: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FiredLock {
    pub(crate) target: LockTarget,
    pub(crate) param: ParamId,
    pub(crate) here: LockValue,
    pub(crate) toward: Option<RampTo>,
}

impl FiredLock {
    pub(crate) const NONE: Self =
        Self { target: LockTarget::Source, param: ParamId(0), here: NOWHERE, toward: None };
}

type Movers = [Mover; MOD_SLOTS];

#[derive(Debug, Clone, Copy)]
struct Start {
    track: TrackId,
    row: RowId,
    instrument: InstrumentId,
    pitch: u8,
    velocity: u8,
    off_tick: u64,
    seed: u32,
    slides_from: Option<f32>,
    at: f64,
    step_began: f64,
    moves: Moves,
    gate_ticks: f32,
    locks: [VoiceLock; STEP_LOCKS],
    lock_count: u8,
}

impl Start {
    fn locks(&self) -> &[VoiceLock] {
        self.locks.get(..usize::from(self.lock_count)).unwrap_or(&[])
    }

    fn locked(&self, base: f32, lock: &VoiceLock, now: f64) -> f32 {
        let here = lock.here.over(base);
        if lock.ramp_ticks <= 0.0 {
            return here;
        }
        #[expect(clippy::cast_possible_truncation, reason = "a share of one ramp, between 0 and 1")]
        let progress =
            ((now - self.step_began) / f64::from(lock.ramp_ticks)).clamp(0.0, 1.0) as f32;
        math::lerp(here, lock.toward.over(base), progress)
    }

    fn glide(&self, shell: &ShellSettings) -> f32 {
        self.moves.glide.map_or(shell.glide, |time| time * MAX_GLIDE)
    }

    fn starting(&self) -> Span {
        Span { from: self.at, to: self.at }
    }
}

struct Voice {
    source: SourceVoice,
    state: State,
    note: Start,
    queued: Option<Start>,
    outgoing: bool,
    started: u64,
    level: f32,
    amp: Adsr,
    filter: ShellFilter,
    gain: f32,
    pitch: f32,
    glide_step: f32,
    bent: f32,
    vibrato_phase: f32,
    movers: Movers,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct NoteAt {
    pub(crate) track: TrackId,
    pub(crate) row: RowId,
    pub(crate) pitch: u8,
    pub(crate) velocity: u8,
    pub(crate) instrument: InstrumentId,
    pub(crate) off_tick: u64,
    pub(crate) seed: Option<u32>,
    pub(crate) at: f64,
    pub(crate) step_began: f64,
    pub(crate) continues_its_step: bool,
    pub(crate) moves: Moves,
    pub(crate) gate_ticks: f32,
}

#[derive(Debug, Clone, Copy)]
struct LiveNote {
    row: RowId,
    pitch: u8,
    tick: u64,
}

#[derive(Debug, Clone, Copy)]
struct HeldLock {
    place: ParamPlace,
    param: ParamId,
    ramp: Option<(f64, f64)>,
}

impl HeldLock {
    fn is_ramping_at(&self, now: f64) -> bool {
        self.ramp.is_some_and(|(_, until)| now < until)
    }
}

struct Row {
    instrument: InstrumentId,
    choke: ChokeGroup,
    mix: Bank,
}

struct Track {
    kind: u8,
    instrument: InstrumentId,
    rows: Box<[Row]>,
    mix: Bank,
    chain: Chain,
    mute: bool,
    solo: bool,
    gate: (f32, f32),
    bus: Pair,
    fed: bool,
    peak: f32,
    last_pitch: Option<f32>,
    held: Box<[Option<HeldLock>]>,
    held_count: usize,
    held_tick: u64,
    recent: [Option<LiveNote>; RECENT_LIVE],
    next_recent: usize,
}

impl Track {
    fn new(limits: &Limits) -> Self {
        Self {
            kind: TRACK_EMPTY,
            instrument: InstrumentId::NONE,
            rows: (0..limits.kit_rows)
                .map(|_| Row {
                    instrument: InstrumentId::NONE,
                    choke: ChokeGroup::NONE,
                    mix: Bank::new(&MIX),
                })
                .collect(),
            mix: Bank::lockable(&MIX),
            chain: Chain::new(limits.inserts),
            mute: false,
            solo: false,
            gate: (1.0, 1.0),
            bus: Pair::SILENT,
            fed: false,
            peak: 0.0,
            last_pitch: None,
            held: vec![None; usize_of(limits.kit_rows).max(1) * STEP_LOCKS].into_boxed_slice(),
            held_count: 0,
            held_tick: 0,
            recent: [None; RECENT_LIVE],
            next_recent: 0,
        }
    }
}

impl Track {
    fn can_hold(&self) -> bool {
        self.held_count < self.held.len()
    }

    fn hold(&mut self, lock: HeldLock) {
        if let Some(place) = self.held.get_mut(self.held_count) {
            *place = Some(lock);
            self.held_count += 1;
        }
    }

    fn let_go(&mut self) -> Option<HeldLock> {
        self.held_count = self.held_count.checked_sub(1)?;
        self.held.get_mut(self.held_count).and_then(Option::take)
    }

    fn let_go_at(&mut self, index: usize) -> Option<HeldLock> {
        let last = self.held_count.checked_sub(1)?;
        self.held.swap(index, last);
        self.let_go()
    }

    fn held(&self, index: usize) -> Option<HeldLock> {
        self.held.get(index).copied().flatten().filter(|_| index < self.held_count)
    }

    fn hold_again(&mut self, lock: HeldLock) {
        let mut held = self.held.iter_mut().take(self.held_count).flatten();
        if let Some(same) = held.find(|held| (held.place, held.param) == (lock.place, lock.param)) {
            *same = lock;
        }
    }

    fn open_gate(&mut self, soloed: bool) {
        let audible = !self.mute && (self.solo || !soloed);
        let target = if audible { 1.0 } else { 0.0 };
        let from = if self.fed || !self.chain.is_silent() { self.gate.1 } else { target };
        let to = if target > from {
            (from + GATE_STEP).min(target)
        } else {
            (from - GATE_STEP).max(target)
        };
        self.gate = (from, to);
    }
}

struct Bus {
    chain: Chain,
    input: Pair,
}

struct Seat {
    current: Option<Box<Instrument>>,
    outgoing: Option<Box<Instrument>>,
    sounding: bool,
    fading_out: bool,
}

impl Seat {
    fn instrument_for(&self, voice: &Voice) -> Option<&Instrument> {
        if voice.outgoing { self.outgoing.as_deref() } else { self.current.as_deref() }
    }

    fn instrument_for_mut(&mut self, voice: &Voice) -> Option<&mut Instrument> {
        if voice.outgoing { self.outgoing.as_deref_mut() } else { self.current.as_deref_mut() }
    }

    fn rings(&self) -> bool {
        [&self.current, &self.outgoing].into_iter().flatten().any(|instrument| instrument.rings())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Stages {
    pub(crate) track: ChainLevels,
    pub(crate) fader: f32,
    pub(crate) buses: [ChainLevels; STAGE_BUSES],
    pub(crate) master: ChainLevels,
}

impl Stages {
    const AT_REST: Self = Self {
        track: [0.0; CHAIN_STAGES],
        fader: 0.0,
        buses: [[0.0; CHAIN_STAGES]; STAGE_BUSES],
        master: [0.0; CHAIN_STAGES],
    };
}

pub(crate) struct Rack {
    limits: Limits,
    seats: Box<[Seat]>,
    voices: Box<[Voice]>,
    tracks: Box<[Track]>,
    buses: Box<[Bus]>,
    heard: [Pair; TRACKS],
    played: [Pair; TRACKS],
    master: Chain,
    limiter: Limiter,
    next_start: u64,
    moment: u32,
    starts_at_moment: u32,
    next_lock: u64,
    pub(crate) focus: Option<usize>,
    pub(crate) metered: Option<(ChainPlace, SlotId)>,
    pub(crate) scope: Pair,
    stages: Stages,
}

fn usize_of(value: u16) -> usize {
    usize::from(value)
}

fn moved_by<'a>(
    instrument: &'a Instrument,
    movers: Option<&'a Movers>,
) -> impl Iterator<Item = (Aim, &'a Mover)> {
    let slots = instrument.slots.iter().zip(movers.into_iter().flatten());
    slots.filter(|(slot, _)| slot.is_moving()).filter_map(|(slot, mover)| Some((slot.aim?, mover)))
}

fn nudged(value: f32, by: f32) -> f32 {
    (value + by).clamp(0.0, 1.0)
}

fn shell_of(
    instrument: &Instrument,
    note: &Start,
    movers: Option<&Movers>,
    span: Span,
) -> ShellSettings {
    let locks = note.locks();
    let is_moved = moved_by(instrument, movers).any(|(aim, _)| matches!(aim, Aim::Shell(_)));
    if !is_moved && !locks.iter().any(|lock| lock.place == LockPlace::Shell) {
        return instrument.settings;
    }
    let base = instrument.shell_values();
    let mut values = base;
    for lock in locks.iter().filter(|lock| lock.place == LockPlace::Shell) {
        if let Some(value) = values.get_mut(usize::from(lock.index)) {
            *value = note.locked(*value, lock, span.to);
        }
    }
    for (aim, mover) in moved_by(instrument, movers) {
        if let Aim::Shell(index) = aim
            && let Some(value) = values.get_mut(index)
        {
            *value = nudged(*value, mover.amount * mover.signal);
        }
    }
    instrument.settings.moved(&base, &values)
}

fn slot_settings(
    instrument: &Instrument,
    number: usize,
    slot: &ModSlot,
    note: &Start,
    before: &Movers,
    span: Span,
) -> SlotSettings {
    let aimed_here = |aim: Aim| matches!(aim, Aim::Slot(aimed, _) if aimed == number);
    let on_this_slot = |lock: &&VoiceLock| matches!(lock.place, LockPlace::Slot(slot) if usize::from(slot) == number);
    let is_locked = note.locks().iter().any(|lock| on_this_slot(&lock));
    let is_moved = moved_by(instrument, Some(before)).any(|(aim, _)| aimed_here(aim));
    if !is_locked && !is_moved {
        return slot.settings;
    }
    let mut values = slot.values();
    for lock in note.locks().iter().filter(on_this_slot) {
        if let Some(value) = values.get_mut(usize::from(lock.index)) {
            *value = note.locked(*value, lock, span.to);
        }
    }
    for (aim, mover) in moved_by(instrument, Some(before)) {
        if let Aim::Slot(aimed, index) = aim
            && aimed == number
            && let Some(value) = values.get_mut(index)
        {
            *value = nudged(*value, mover.amount * mover.signal);
        }
    }
    SlotSettings::read(slot.kind(), &values)
}

struct LockedSource {
    start: [f32; MAX_PARAMS],
    end: [f32; MAX_PARAMS],
    len: usize,
}

impl LockedSource {
    const EMPTY: Self = Self { start: [0.0; MAX_PARAMS], end: [0.0; MAX_PARAMS], len: 0 };

    fn fill(&mut self, instrument: &Instrument, note: &Start, movers: Option<&Movers>, span: Span) {
        self.len = instrument.source.len().min(MAX_PARAMS);
        let slots = self.start.iter_mut().zip(self.end.iter_mut()).take(self.len);
        for (index, (start, end)) in slots.enumerate() {
            (*start, *end) = instrument.source.ramp(index);
        }
        for lock in note.locks().iter().filter(|lock| lock.place == LockPlace::Source) {
            for (side, now) in [(&mut self.start, span.from), (&mut self.end, span.to)] {
                if let Some(value) = side.get_mut(usize::from(lock.index)) {
                    *value = note.locked(*value, lock, now);
                }
            }
        }
        for (aim, mover) in moved_by(instrument, movers) {
            if let Aim::Source(index) = aim
                && let (Some(start), Some(end)) =
                    (self.start.get_mut(index), self.end.get_mut(index))
            {
                *start = nudged(*start, mover.amount * mover.from);
                *end = nudged(*end, mover.amount * mover.signal);
            }
        }
    }
}

fn source_of<'a>(
    instrument: &'a Instrument,
    note: &Start,
    movers: Option<&Movers>,
    span: Span,
    scratch: &'a mut LockedSource,
) -> ParamBlock<'a> {
    let is_moved = moved_by(instrument, movers).any(|(aim, _)| matches!(aim, Aim::Source(_)));
    if !is_moved && !note.locks().iter().any(|lock| lock.place == LockPlace::Source) {
        return instrument.source.block();
    }
    scratch.fill(instrument, note, movers, span);
    ParamBlock {
        start: scratch.start.get(..scratch.len).unwrap_or(&[]),
        end: scratch.end.get(..scratch.len).unwrap_or(&[]),
    }
}

impl Voice {
    fn new() -> Self {
        Self {
            source: SourceVoice::default(),
            state: State::Free,
            note: Start {
                track: TrackId(0),
                row: RowId(0),
                instrument: InstrumentId::NONE,
                pitch: 0,
                velocity: 0,
                off_tick: u64::MAX,
                seed: 0,
                slides_from: None,
                at: 0.0,
                step_began: 0.0,
                moves: Moves::default(),
                gate_ticks: 0.0,
                locks: [NO_LOCK; STEP_LOCKS],
                lock_count: 0,
            },
            queued: None,
            outgoing: false,
            started: 0,
            level: 0.0,
            amp: Adsr::default(),
            filter: ShellFilter::new(),
            gain: 0.0,
            pitch: 0.0,
            glide_step: 0.0,
            bent: 0.0,
            vibrato_phase: 0.0,
            movers: [Mover::default(); MOD_SLOTS],
        }
    }

    fn is_sounding(&self) -> bool {
        matches!(self.state, State::Held | State::Released)
    }

    fn is_on(&self, track: TrackId) -> bool {
        self.is_sounding() && self.note.track == track
    }

    fn fade(&mut self, frames: u16) {
        let from = match self.state {
            State::Free => return,
            State::Held | State::Released => 1.0,
            State::Fading { left, .. } if left <= frames => return,
            State::Fading { left, total, from } => from * f32::from(left) / f32::from(total.max(1)),
        };
        self.state = State::Fading { left: frames, total: frames, from };
    }

    fn release(&mut self, instrument: &Instrument) {
        if self.state == State::Held {
            self.state = State::Released;
            if !instrument.one_shot {
                self.source.note_off(&instrument.shared);
                self.amp.gate_off();
                self.movers.iter_mut().for_each(Mover::let_go);
            }
        }
    }

    fn glide_to(&mut self, from: Option<f32>, to: u8, seconds: f32) {
        let to = f32::from(to);
        self.pitch = to;
        self.glide_step = 0.0;
        if let Some(from) = from
            && seconds > 0.0
        {
            self.pitch = from;
            self.glide_step = (to - from) / (seconds * SAMPLE_RATE / FRAMES).max(1.0);
        }
    }

    fn begin(&mut self, start: &Start, instrument: &Instrument, order: u64) {
        let shell = shell_of(instrument, start, None, start.starting());
        self.source.reset(&instrument.shared);
        self.movers.iter_mut().for_each(Mover::restart);
        self.amp.reset();
        self.filter.reset();
        self.note = *start;
        self.outgoing = false;
        self.state = State::Held;
        self.started = order;
        self.bent = 0.0;
        self.vibrato_phase = 0.0;
        let slides_from =
            start.slides_from.filter(|_| !instrument.plays_each_note_from_its_start());
        self.glide_to(slides_from, start.pitch, start.glide(&shell));
        let mut scratch = LockedSource::EMPTY;
        let source = source_of(instrument, start, None, start.starting(), &mut scratch);
        self.source.note_on(&instrument.shared, &self.sounding(false), &source);
        self.amp.gate_on();
        self.gain = self.shell_gain(instrument, &shell);
    }

    fn move_to(&mut self, start: &Start, instrument: &Instrument, retrigger: bool) {
        let shell = shell_of(instrument, start, None, start.starting());
        self.note = *start;
        self.state = State::Held;
        self.glide_to(Some(self.pitch), start.pitch, start.glide(&shell));
        let mut scratch = LockedSource::EMPTY;
        let source = source_of(instrument, start, None, start.starting(), &mut scratch);
        let legato = !(retrigger && instrument.struck_in_place());
        self.source.note_on(&instrument.shared, &self.sounding(legato), &source);
        if retrigger {
            self.amp.gate_on();
            self.movers.iter_mut().for_each(Mover::strike);
        }
    }

    fn sounding(&self, legato: bool) -> NoteOn {
        NoteOn {
            pitch: self.pitch + self.bent,
            velocity: f32::from(self.note.velocity) / 127.0,
            accent: 0.0,
            legato,
            seed: self.note.seed,
        }
    }

    fn shell_gain(&self, instrument: &Instrument, shell: &ShellSettings) -> f32 {
        let velocity = f32::from(self.note.velocity) / 127.0;
        math::lerp(1.0, velocity * velocity, shell.velocity) * shell.level * instrument.gain
    }

    fn pitch_offset(&mut self, span: Span) -> f32 {
        let note = self.note;
        let mut offset = 0.0;
        if let Some((semitones, shape)) = note.moves.bend
            && note.gate_ticks > 0.0
        {
            #[expect(clippy::cast_possible_truncation, reason = "a share of the gate, 0 to 1")]
            let along = ((span.to - note.at) / f64::from(note.gate_ticks)).clamp(0.0, 1.0) as f32;
            let curve = math::exp2(BEND_CURVE_OCTAVES * (shape - 0.5));
            let bent = if along > 0.0 { math::exp2(curve * math::log2(along)) } else { 0.0 };
            offset += semitones * bent;
        }
        if let Some((rate, depth)) = note.moves.vibrato {
            let real = |id: ParamId, value: f32| {
                let param = VIBRATO_COMMAND.params.get(usize::from(id.0));
                param.map_or(0.0, |param| real_value(param, value))
            };
            self.vibrato_phase += real(COMMAND_FIRST, rate) * FRAMES / SAMPLE_RATE;
            self.vibrato_phase -= math::floor(self.vibrato_phase);
            offset += real(COMMAND_SECOND, depth) * math::sin(math::TAU * self.vibrato_phase);
        }
        offset
    }

    fn repitch(&mut self, instrument: &Instrument, params: &ParamBlock, span: Span) {
        let offset = self.pitch_offset(span);
        let gliding = self.glide_step != 0.0;
        if gliding {
            let target = f32::from(self.note.pitch);
            self.pitch += self.glide_step;
            if (target - self.pitch) * self.glide_step <= 0.0 {
                self.pitch = target;
                self.glide_step = 0.0;
            }
        }
        if gliding || offset.to_bits() != self.bent.to_bits() {
            self.bent = offset;
            self.source.note_on(&instrument.shared, &self.sounding(true), params);
        }
    }

    fn modulate(&mut self, instrument: &Instrument, span: Span) {
        let note = self.note;
        let before = self.movers;
        let slots = instrument.slots.iter().zip(&mut self.movers);
        for ((number, salt), (slot, mover)) in (0..).zip(0_u32..).zip(slots) {
            if slot.is_moving() {
                let settings = slot_settings(instrument, number, slot, &note, &before, span);
                mover.advance(&settings, span, chance::mix(note.seed, salt));
            } else {
                mover.rest();
            }
        }
    }

    fn render(&mut self, instrument: &Instrument, ctx: &Block, span: Span) -> Pair {
        self.modulate(instrument, span);
        let (note, movers) = (self.note, self.movers);
        let shell = shell_of(instrument, &note, Some(&movers), span);
        let mut scratch = LockedSource::EMPTY;
        let source = source_of(instrument, &note, Some(&movers), span, &mut scratch);
        self.repitch(instrument, &source, span);
        let mut out = Pair::SILENT;
        let status = self.source.render(
            &instrument.shared,
            ctx,
            &source,
            &mut Stereo { l: &mut out.left, r: &mut out.right },
        );
        self.filter.process(&shell, self.pitch, &mut out);
        let target = self.shell_gain(instrument, &shell);
        let mut gain = self.gain;
        let step = (target - gain) / FRAMES;
        self.gain = target;
        for (left, right) in out.left.iter_mut().zip(out.right.iter_mut()) {
            let envelope =
                if instrument.self_enveloped { 1.0 } else { self.amp.next(&shell.rates) };
            *left *= gain * envelope;
            *right *= gain * envelope;
            gain += step;
        }
        self.apply_fade(&mut out);
        self.level = out.peak();
        let ended = status == Status::Silent && (instrument.self_enveloped || instrument.sampled())
            || !instrument.self_enveloped && self.amp.is_idle();
        if ended {
            self.state = match self.state {
                State::Fading { total, from, .. } => State::Fading { left: 0, total, from },
                State::Free | State::Held | State::Released => State::Free,
            };
        }
        out
    }

    fn apply_fade(&mut self, out: &mut Pair) {
        let State::Fading { left, total, from } = self.state else { return };
        let scale = from / f32::from(total.max(1));
        let mut remaining = left;
        for (l, r) in out.left.iter_mut().zip(out.right.iter_mut()) {
            remaining = remaining.saturating_sub(1);
            let gain = f32::from(remaining) * scale;
            *l *= gain;
            *r *= gain;
        }
        self.state = State::Fading { left: remaining, total, from };
    }
}

impl Rack {
    pub(crate) fn new(limits: &Limits) -> Self {
        let tracks = usize_of(limits.tracks).min(TRACKS);
        Self {
            limits: *limits,
            seats: (0..limits.instruments)
                .map(|_| Seat { current: None, outgoing: None, sounding: false, fading_out: false })
                .collect(),
            voices: (0..limits.voices).map(|_| Voice::new()).collect(),
            tracks: (0..tracks).map(|_| Track::new(limits)).collect(),
            buses: (0..limits.buses)
                .map(|_| Bus { chain: Chain::new(limits.inserts), input: Pair::SILENT })
                .collect(),
            heard: [Pair::SILENT; TRACKS],
            played: [Pair::SILENT; TRACKS],
            master: Chain::new(limits.inserts),
            limiter: Limiter::default(),
            next_start: 0,
            moment: 0,
            starts_at_moment: 0,
            next_lock: 0,
            focus: None,
            metered: None,
            scope: Pair::SILENT,
            stages: Stages::AT_REST,
        }
    }

    pub(crate) fn set_track(&mut self, set: SetTrack) {
        let Some(track) = self.tracks.get_mut(set.track.index()) else { return };
        let instrument = set.instrument;
        if track.kind == set.kind && track.instrument == instrument {
            return;
        }
        track.kind = set.kind;
        track.instrument = instrument;
        for voice in self.voices.iter_mut().filter(|voice| voice.is_on(set.track)) {
            voice.fade(LONG_FADE);
        }
    }

    pub(crate) fn set_track_state(&mut self, track: TrackId, mute: bool, solo: bool) {
        if let Some(track) = self.tracks.get_mut(track.index()) {
            track.mute = mute;
            track.solo = solo;
        }
    }

    pub(crate) fn set_kit_row(&mut self, set: SetKitRow) {
        let row = self
            .tracks
            .get_mut(set.track.index())
            .and_then(|track| track.rows.get_mut(set.row.index()));
        if let Some(row) = row {
            row.instrument = set.instrument;
            row.choke = set.choke;
        }
    }

    pub(crate) fn set_instrument(
        &mut self,
        number: InstrumentId,
        next: Option<Box<Instrument>>,
    ) -> Option<Box<Instrument>> {
        let Some(seat) = self.seats.get_mut(number.index()) else { return next };
        let replaced = core::mem::replace(&mut seat.current, next);
        let already_fading = seat.outgoing.is_some();
        let mut sounding = !already_fading && replaced.as_deref().is_some_and(Instrument::rings);
        for voice in &mut self.voices {
            if voice.state == State::Free || voice.outgoing || voice.note.instrument != number {
                continue;
            }
            if already_fading {
                voice.state = State::Free;
                voice.queued = None;
            } else {
                voice.outgoing = true;
                voice.fade(SHORT_FADE);
                sounding = true;
            }
        }
        if sounding {
            seat.outgoing = replaced;
            return None;
        }
        replaced
    }

    pub(crate) fn chain(&mut self, place: ChainPlace) -> Option<&mut Chain> {
        match place {
            ChainPlace::Track(track) => {
                self.tracks.get_mut(track.index()).map(|track| &mut track.chain)
            }
            ChainPlace::Bus(bus) => self.buses.get_mut(bus.index()).map(|bus| &mut bus.chain),
            ChainPlace::Master => Some(&mut self.master),
        }
    }

    pub(crate) fn slot(&mut self, place: ChainPlace, slot: SlotId) -> Option<&mut Slot> {
        self.chain(place)?.slots.get_mut(slot.index())
    }

    pub(crate) fn set_mod_slot(&mut self, set: SetModSlot) {
        if let Some(instrument) = self.instrument(set.instrument) {
            instrument.set_slot(set.slot.index(), set.kind, set.target);
        }
    }

    pub(crate) fn slot_signals(&self) -> (InstrumentId, [f32; MOD_SLOTS]) {
        let on_focus = |voice: &&Voice| {
            voice.state != State::Free && Some(voice.note.track.index()) == self.focus
        };
        let newest = self.voices.iter().filter(on_focus).max_by_key(|voice| voice.started);
        newest.map_or((InstrumentId::NONE, [0.0; MOD_SLOTS]), |voice| {
            (voice.note.instrument, voice.movers.map(|mover| mover.signal))
        })
    }

    pub(crate) fn playheads(&self) -> (InstrumentId, [u32; PLAYHEADS]) {
        let mut heads = [NO_PLAYHEAD; PLAYHEADS];
        let mut playing = InstrumentId::NONE;
        let on_focus = self.voices.iter().filter(|voice| {
            voice.state != State::Free && Some(voice.note.track.index()) == self.focus
        });
        let positions = on_focus.filter_map(|voice| {
            let seat = self.seats.get(voice.note.instrument.index())?;
            let instrument =
                if voice.outgoing { seat.outgoing.as_deref() } else { seat.current.as_deref() }?;
            Some((voice.note.instrument, voice.source.position(&instrument.shared)?))
        });
        for (head, (instrument, position)) in heads.iter_mut().zip(positions) {
            *head = position;
            playing = instrument;
        }
        (playing, heads)
    }

    pub(crate) fn meter(&self) -> Option<f32> {
        let (place, slot) = self.metered?;
        let chain = match place {
            ChainPlace::Track(track) => &self.tracks.get(track.index())?.chain,
            ChainPlace::Bus(bus) => &self.buses.get(bus.index())?.chain,
            ChainPlace::Master => &self.master,
        };
        chain.slots.get(slot.index())?.meter()
    }

    pub(crate) fn set_param(&mut self, set: SetParam) {
        if let Some(bank) = self.bank(set.place) {
            bank.set(set.param, set.value);
        }
    }

    fn bank(&mut self, place: ParamPlace) -> Option<&mut Bank> {
        match place {
            ParamPlace::InstrumentSource(instrument) => {
                Some(&mut self.instrument(instrument)?.source)
            }
            ParamPlace::InstrumentShell(instrument) => {
                Some(self.instrument(instrument)?.shell_bank())
            }
            ParamPlace::TrackMix(track) => Some(&mut self.tracks.get_mut(track.index())?.mix),
            ParamPlace::KitRowMix(track, row) => {
                let track = self.tracks.get_mut(track.index())?;
                Some(&mut track.rows.get_mut(row.index())?.mix)
            }
            ParamPlace::TrackEq(track) => self.eq(ChainPlace::Track(track)),
            ParamPlace::BusEq(bus) => self.eq(ChainPlace::Bus(bus)),
            ParamPlace::MasterEq => self.eq(ChainPlace::Master),
            ParamPlace::TrackInsert(track, slot) => {
                self.slot(ChainPlace::Track(track), slot)?.bank()
            }
            ParamPlace::BusInsert(bus, slot) => self.slot(ChainPlace::Bus(bus), slot)?.bank(),
            ParamPlace::MasterInsert(slot) => self.slot(ChainPlace::Master, slot)?.bank(),
            ParamPlace::InstrumentSlot(instrument, slot) => {
                self.instrument(instrument)?.slots.get_mut(slot.index())?.bank()
            }
        }
    }

    fn instrument(&mut self, instrument: InstrumentId) -> Option<&mut Instrument> {
        self.seats.get_mut(instrument.index())?.current.as_deref_mut()
    }

    pub(crate) fn swap_shared(
        &mut self,
        number: InstrumentId,
        next: &mut Shared,
        plays_to_the_end: bool,
    ) {
        if let Some(instrument) = self.instrument(number)
            && core::ptr::eq(instrument.shared.descriptor(), next.descriptor())
        {
            core::mem::swap(&mut instrument.shared, next);
            instrument.one_shot = plays_to_the_end;
        }
    }

    pub(crate) fn track_output(&self, track: TrackId) -> Pair {
        self.played.get(track.index()).copied().unwrap_or(Pair::SILENT)
    }

    fn eq(&mut self, place: ChainPlace) -> Option<&mut Bank> {
        Some(&mut self.chain(place)?.eq.bank)
    }

    fn hold_locks(&mut self, track: TrackId, locks: &[FiredLock], tick: u64, at: f64) {
        self.pass_step(track, tick, at);
        for lock in locks {
            let Some(place) = lock.target.held_on(track) else { continue };
            if !self.tracks.get(track.index()).is_some_and(Track::can_hold) {
                return;
            }
            let order = self.next_lock;
            self.next_lock += 1;
            let toward = lock.toward.map(|toward| toward.value);
            let held = HeldLock {
                place,
                param: lock.param,
                ramp: lock.toward.map(|toward| (at, toward.until)),
            };
            let Some(bank) = self.bank(place) else { continue };
            let holding = bank.lock(
                lock.param,
                track,
                Lock { here: lock.here, toward, progress: 0.0, order },
            );
            let Some(state) = self.tracks.get_mut(track.index()) else { continue };
            match holding {
                Holding::Added => state.hold(held),
                Holding::Replaced => state.hold_again(held),
                Holding::Refused => {}
            }
        }
    }

    pub(crate) fn pass_step(&mut self, track: TrackId, tick: u64, at: f64) {
        let Some(state) = self.tracks.get_mut(track.index()) else { return };
        if state.held_tick != tick {
            state.held_tick = tick;
            self.release_locks_before(track, at);
        }
    }

    fn release_locks_before(&mut self, track: TrackId, now: f64) {
        let mut index = 0;
        while let Some(held) = self.tracks.get(track.index()).and_then(|state| state.held(index)) {
            if held.is_ramping_at(now) {
                index += 1;
                continue;
            }
            if let Some(state) = self.tracks.get_mut(track.index()) {
                state.let_go_at(index);
            }
            if let Some(bank) = self.bank(held.place) {
                bank.unlock(held.param, track);
            }
        }
    }

    fn ramp_held_locks(&mut self, now: f64) {
        for track in (0..self.tracks.len()).filter_map(TrackId::from_index) {
            let mut index = 0;
            while let Some(held) =
                self.tracks.get(track.index()).and_then(|state| state.held(index))
            {
                index += 1;
                let Some((from, until)) = held.ramp else { continue };
                #[expect(clippy::cast_possible_truncation, reason = "a share between 0 and 1")]
                let progress =
                    ((now - from) / (until - from).max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
                if let Some(bank) = self.bank(held.place) {
                    bank.move_along(held.param, track, progress);
                }
            }
        }
    }

    pub(crate) fn release_locks(&mut self, track: TrackId) {
        while let Some(held) = self.tracks.get_mut(track.index()).and_then(Track::let_go) {
            if let Some(bank) = self.bank(held.place) {
                bank.unlock(held.param, track);
            }
        }
    }

    pub(crate) fn release_all_locks(&mut self) {
        for track in (0..self.tracks.len()).filter_map(TrackId::from_index) {
            self.release_locks(track);
        }
    }

    pub(crate) fn step(
        &mut self,
        note: NoteAt,
        transpose: i8,
        locks: &[FiredLock],
        tick: u64,
        hold_back: u64,
    ) {
        let track = note.track;
        if !note.continues_its_step {
            self.hold_locks(track, locks, tick, note.step_began);
        }
        if hold_back > 0 && self.take_recent(track, &note, tick, hold_back) {
            return;
        }
        let melodic = self.tracks.get(track.index()).is_some_and(|t| t.kind == TRACK_MELODIC);
        let pitch = if melodic { transposed(note.pitch, transpose) } else { note.pitch };
        self.play(NoteAt { pitch, ..note }, locks);
    }

    fn take_recent(&mut self, track: TrackId, note: &NoteAt, tick: u64, window: u64) -> bool {
        let Some(track) = self.tracks.get_mut(track.index()) else { return false };
        let found = track.recent.iter_mut().find(|recent| {
            recent.is_some_and(|live| {
                live.row == note.row
                    && live.pitch == note.pitch
                    && tick.abs_diff(live.tick) <= window
            })
        });
        found.and_then(Option::take).is_some()
    }

    pub(crate) fn live_on(&mut self, note: NoteAt, tick: u64) {
        if let Some(track) = self.tracks.get_mut(note.track.index()) {
            let next = track.next_recent % RECENT_LIVE;
            if let Some(recent) = track.recent.get_mut(next) {
                *recent = Some(LiveNote { row: note.row, pitch: note.pitch, tick });
            }
            track.next_recent = next + 1;
        }
        self.play(note, &[]);
    }

    pub(crate) fn live_off(&mut self, track: TrackId, row: RowId, pitch: u8) {
        for voice in &mut self.voices {
            if voice.queued.is_some_and(|queued| {
                (queued.track, queued.row, queued.pitch) == (track, row, pitch)
                    && queued.off_tick == u64::MAX
            }) {
                voice.queued = None;
            }
            let note = &voice.note;
            if (note.track, note.row, note.pitch) == (track, row, pitch)
                && note.off_tick == u64::MAX
            {
                release(voice, &self.seats);
            }
        }
    }

    pub(crate) fn release_all(&mut self) {
        for voice in &mut self.voices {
            voice.queued = None;
            release(voice, &self.seats);
        }
        self.release_all_locks();
    }

    pub(crate) fn release_all_at(&mut self, tick: u64) {
        for voice in &mut self.voices {
            voice.note.off_tick = voice.note.off_tick.min(tick);
            if let Some(queued) = &mut voice.queued {
                queued.off_tick = queued.off_tick.min(tick);
            }
        }
        self.release_all_locks();
    }

    pub(crate) fn reset_effects(&mut self) {
        self.tracks.iter_mut().for_each(|track| track.chain.reset());
        self.buses.iter_mut().for_each(|bus| bus.chain.reset());
        self.master.reset();
    }

    fn next_seed(&mut self) -> u32 {
        let seed = self.moment.wrapping_add(self.starts_at_moment.wrapping_mul(SEED_STRIDE));
        self.starts_at_moment = self.starts_at_moment.wrapping_add(1);
        seed
    }

    fn play(&mut self, note: NoteAt, locks: &[FiredLock]) {
        let moment_seed = self.next_seed();
        let seed = note.seed.map_or(moment_seed, |seed| chance::mix(seed, u32::from(note.pitch)));
        let Some(track) = self.tracks.get(note.track.index()) else { return };
        let row = track.rows.get(note.row.index());
        let (number, choke) = match (track.kind, row) {
            (TRACK_MELODIC, _) if note.instrument != InstrumentId::NONE => {
                (note.instrument, ChokeGroup::NONE)
            }
            (TRACK_MELODIC, _) => (track.instrument, ChokeGroup::NONE),
            (TRACK_KIT, Some(row)) => (row.instrument, row.choke),
            _ => return,
        };
        let Some(instrument) =
            self.seats.get(number.index()).and_then(|seat| seat.current.as_deref())
        else {
            return;
        };
        let slides_from = if track.kind == TRACK_MELODIC { track.last_pitch } else { None };
        let start = Start { seed, slides_from, ..start_of(&note, number, instrument, locks) };
        let shell = shell_of(instrument, &start, None, start.starting());
        if track.kind == TRACK_KIT {
            self.choke(&note, choke);
        } else if shell.voice_mode > 0 {
            let retrigger = shell.voice_mode == 1;
            let mono = self.voices.iter_mut().find(|voice| {
                voice.is_on(note.track) && !voice.outgoing && voice.note.instrument == number
            });
            if let Some(voice) = mono {
                let retrigger = retrigger
                    || voice.state == State::Released
                    || instrument.plays_each_note_from_its_start();
                let fades = instrument.self_enveloped && !instrument.struck_in_place();
                if retrigger && (fades || instrument.sampled()) {
                    voice.fade(LONG_FADE);
                } else {
                    voice.move_to(&start, instrument, retrigger);
                    self.remember_pitch(&note);
                    return;
                }
            }
        } else {
            self.make_room(&note);
        }
        self.allocate(&start);
        self.remember_pitch(&note);
    }

    fn remember_pitch(&mut self, note: &NoteAt) {
        if let Some(track) = self.tracks.get_mut(note.track.index()) {
            track.last_pitch = Some(f32::from(note.pitch));
        }
    }

    fn choke(&mut self, note: &NoteAt, group: ChokeGroup) {
        let Some(track) = self.tracks.get(note.track.index()) else { return };
        for voice in self.voices.iter_mut().filter(|voice| voice.is_on(note.track)) {
            let same_group = group != ChokeGroup::NONE
                && track.rows.get(voice.note.row.index()).is_some_and(|row| row.choke == group);
            if voice.note.row == note.row || same_group {
                voice.fade(LONG_FADE);
            }
        }
    }

    fn make_room(&mut self, note: &NoteAt) {
        for voice in self.voices.iter_mut().filter(|voice| voice.is_on(note.track)) {
            if voice.note.pitch == note.pitch {
                voice.fade(LONG_FADE);
            }
        }
        let used = self.voices.iter().filter(|voice| voice.is_on(note.track)).count();
        if used < usize_of(self.limits.voices_per_track) {
            return;
        }
        let victim = self
            .voices
            .iter_mut()
            .filter(|voice| voice.is_on(note.track))
            .min_by_key(|voice| steal_rank(voice, note.track));
        if let Some(voice) = victim {
            voice.fade(LONG_FADE);
        }
    }

    fn allocate(&mut self, start: &Start) {
        let order = self.next_start;
        self.next_start += 1;
        if let Some(voice) = self.voices.iter_mut().find(|voice| voice.state == State::Free) {
            let seat = self.seats.get(start.instrument.index());
            if let Some(instrument) = seat.and_then(|seat| seat.current.as_deref()) {
                voice.begin(start, instrument, order);
            }
            return;
        }
        let victim = self.voices.iter_mut().min_by_key(|voice| steal_rank(voice, start.track));
        if let Some(voice) = victim {
            voice.queued = Some(*start);
            voice.started = order;
            voice.fade(SHORT_FADE);
        }
    }

    pub(crate) fn cull(&mut self, may_take_held: bool) -> Culled {
        let released = self.voices.iter_mut().filter(|voice| voice.state == State::Released);
        if let Some(quietest) = released.min_by_key(|voice| voice.level.to_bits()) {
            quietest.fade(LONG_FADE);
            return Culled::Released;
        }
        let held = self.voices.iter_mut().filter(|voice| voice.state == State::Held);
        match held.min_by_key(|voice| voice.started).filter(|_| may_take_held) {
            Some(oldest) => {
                oldest.fade(LONG_FADE);
                Culled::Held
            }
            None => Culled::Nothing,
        }
    }

    pub(crate) fn active(&self) -> u32 {
        let active = self.voices.iter().filter(|voice| voice.state != State::Free).count();
        u32::try_from(active).unwrap_or(u32::MAX)
    }

    pub(crate) fn is_silent(&self) -> bool {
        self.active() == 0
            && self.tracks.iter().all(|track| track.chain.is_silent())
            && self.buses.iter().all(|bus| bus.chain.is_silent())
            && self.master.is_silent()
            && !self.seats.iter().any(Seat::rings)
    }

    pub(crate) fn take_peaks(&mut self) -> [f32; TRACKS] {
        let mut peaks = [0.0; TRACKS];
        for (peak, track) in peaks.iter_mut().zip(&mut self.tracks) {
            *peak = core::mem::take(&mut track.peak);
        }
        peaks
    }

    pub(crate) fn take_stages(&mut self) -> Stages {
        core::mem::replace(&mut self.stages, Stages::AT_REST)
    }

    pub(crate) fn render(
        &mut self,
        ctx: &Block,
        span: Span,
        out: &mut Pair,
        mut garbage: impl FnMut(Garbage),
    ) {
        self.moment = self.moment.wrapping_add(1);
        self.starts_at_moment = 0;
        self.ramp_held_locks(span.to);
        self.render_voices(ctx, span, &mut garbage);
        self.mix_tracks(ctx, out, &mut garbage);
        for (bus, levels) in self.buses.iter_mut().zip(self.stages.buses.iter_mut().map(Some)) {
            let idle = bus.input.is_silent() && bus.chain.is_silent();
            bus.chain.process(ctx, &mut bus.input, &self.heard, levels, |p| {
                garbage(Garbage::Processor(p));
            });
            if !idle {
                out.add(&bus.input);
            }
            bus.input = Pair::SILENT;
        }
        let levels = Some(&mut self.stages.master);
        self.master.process(ctx, out, &self.heard, levels, |p| garbage(Garbage::Processor(p)));
        self.heard = self.played;
        self.limiter.process(out);
    }

    fn render_voices(&mut self, ctx: &Block, span: Span, garbage: &mut impl FnMut(Garbage)) {
        self.advance_seats(ctx, garbage);
        let soloed = self.tracks.iter().any(|track| track.solo);
        for track in &mut self.tracks {
            track.open_gate(soloed);
            track.mix.advance(!track.fed);
            track.bus = Pair::SILENT;
            track.fed = false;
            let kit = track.kind == TRACK_KIT;
            track.rows.iter_mut().filter(|_| kit).for_each(|row| row.mix.advance(false));
        }
        for voice in &mut self.voices {
            if voice.state == State::Free {
                continue;
            }
            if voice.note.off_tick <= ctx.tick {
                release(voice, &self.seats);
            }
            let seat = self.seats.get_mut(voice.note.instrument.index());
            let Some(instrument) = seat.and_then(|seat| seat.instrument_for_mut(voice)) else {
                voice.state = State::Free;
                continue;
            };
            let rendered = voice.render(instrument, ctx, span);
            if !gather(instrument, voice, &rendered, span)
                && let Some(track) = self.tracks.get_mut(voice.note.track.index())
            {
                feed(track, &mut self.buses, &rendered, voice.note.row);
            }
            if matches!(voice.state, State::Fading { left: 0, .. }) {
                voice.state = State::Free;
                if let Some(start) = voice.queued.take() {
                    let seat = self.seats.get(start.instrument.index());
                    if let Some(instrument) = seat.and_then(|seat| seat.current.as_deref()) {
                        voice.begin(&start, instrument, voice.started);
                    }
                }
            }
        }
        self.run_post_stages(ctx);
    }

    fn run_post_stages(&mut self, ctx: &Block) {
        for seat in &mut self.seats {
            for instrument in [&mut seat.current, &mut seat.outgoing].into_iter().flatten() {
                let Some(((track, row), out)) = instrument.run_post(ctx) else { continue };
                if let Some(track) = self.tracks.get_mut(track.index()) {
                    feed(track, &mut self.buses, &out, row);
                }
            }
        }
    }

    fn advance_seats(&mut self, ctx: &Block, garbage: &mut impl FnMut(Garbage)) {
        for seat in &mut self.seats {
            seat.sounding = seat.current.as_deref().is_some_and(Instrument::rings);
            seat.fading_out = seat.outgoing.as_deref().is_some_and(Instrument::rings);
        }
        for voice in self.voices.iter().filter(|voice| voice.state != State::Free) {
            if let Some(seat) = self.seats.get_mut(voice.note.instrument.index()) {
                seat.sounding |= !voice.outgoing;
                seat.fading_out |= voice.outgoing;
            }
        }
        for seat in &mut self.seats {
            if !seat.fading_out
                && let Some(old) = seat.outgoing.take()
            {
                garbage(Garbage::Instrument(old));
            }
            if let Some(outgoing) = seat.outgoing.as_mut() {
                outgoing.advance(ctx, false);
            }
            if let Some(instrument) = seat.current.as_mut() {
                instrument.advance(ctx, !seat.sounding);
            }
        }
    }

    fn mix_tracks(&mut self, ctx: &Block, out: &mut Pair, garbage: &mut impl FnMut(Garbage)) {
        self.scope = Pair::SILENT;
        for (index, track) in self.tracks.iter_mut().enumerate() {
            let idle = !track.fed && track.chain.is_silent();
            let focused = self.focus == Some(index);
            let levels = focused.then_some(&mut self.stages.track);
            track.chain.process(ctx, &mut track.bus, &self.heard, levels, |p| {
                garbage(Garbage::Processor(p));
            });
            let played = self.played.get_mut(index);
            if idle {
                if let Some(played) = played {
                    *played = Pair::SILENT;
                }
                continue;
            }
            track.fed = true;
            let (left, right) = gains(&track.mix, track.gate);
            let mut post = Pair::SILENT;
            post.add_ramped(&track.bus, left, right);
            track.peak = track.peak.max(peak(&post.left)).max(peak(&post.right));
            out.add(&post);
            if let Some(played) = played {
                *played = post;
            }
            send(&track.mix, &mut self.buses, &post);
            if focused {
                self.scope = post;
                self.stages.fader = self.stages.fader.max(post.peak());
            }
        }
    }
}

fn transposed(pitch: u8, semitones: i8) -> u8 {
    let pitch = i16::from(pitch) + i16::from(semitones);
    let folded = if pitch > MIDI_MAX {
        TOP_OCTAVE + (pitch - TOP_OCTAVE).rem_euclid(OCTAVE)
    } else if pitch < 0 {
        pitch.rem_euclid(OCTAVE)
    } else {
        pitch
    };
    u8::try_from(folded).unwrap_or(0)
}

fn steal_rank(voice: &Voice, track: TrackId) -> (u8, u64) {
    match voice.state {
        State::Free => (0, 0),
        State::Fading { left, .. } if voice.queued.is_none() => (1, u64::from(left)),
        State::Released => (2, u64::from(voice.level.to_bits())),
        State::Held | State::Fading { .. } if voice.note.track == track => (3, voice.started),
        State::Held | State::Fading { .. } => (4, voice.started),
    }
}

fn release(voice: &mut Voice, seats: &[Seat]) {
    let seat = seats.get(voice.note.instrument.index());
    if let Some(instrument) = seat.and_then(|seat| seat.instrument_for(voice)) {
        voice.release(instrument);
    }
}

fn start_of(
    note: &NoteAt,
    number: InstrumentId,
    instrument: &Instrument,
    locks: &[FiredLock],
) -> Start {
    let mut start = Start {
        track: note.track,
        row: note.row,
        instrument: number,
        pitch: note.pitch,
        velocity: note.velocity,
        off_tick: note.off_tick,
        seed: 0,
        slides_from: None,
        at: note.at,
        step_began: note.step_began,
        moves: note.moves,
        gate_ticks: note.gate_ticks,
        locks: [NO_LOCK; STEP_LOCKS],
        lock_count: 0,
    };
    let mut slots = start.locks.iter_mut();
    for lock in locks {
        let found = match lock.target {
            LockTarget::Source => instrument.source.index(lock.param).zip(Some(LockPlace::Source)),
            LockTarget::Shell => instrument.shell_index(lock.param).zip(Some(LockPlace::Shell)),
            LockTarget::ModSlot(slot) => {
                let number = slot.index();
                let index = instrument.slots.get(number).and_then(|slot| slot.index(lock.param));
                index.zip(Some(LockPlace::Slot(slot.0)))
            }
            _ => continue,
        };
        if let Some((index, place)) = found
            && let Ok(index) = u16::try_from(index)
            && let Some(slot) = slots.next()
        {
            #[expect(clippy::cast_possible_truncation, reason = "a ramp lasts a few bars at most")]
            let ramp_ticks =
                lock.toward.map_or(0.0, |toward| (toward.until - note.step_began) as f32);
            let toward = lock.toward.map_or(NOWHERE, |toward| toward.value);
            *slot = VoiceLock { place, index, here: lock.here, toward, ramp_ticks };
            start.lock_count += 1;
        }
    }
    start
}

fn level_gain(value: f32) -> f32 {
    let Some(param) = MIX.params.first() else { return 0.0 };
    if value <= 0.0 { 0.0 } else { math::db_to_gain(param.linear_value(value)) }
}

type Ramp = (f32, f32);

fn gains(mix: &Bank, gate: Ramp) -> (Ramp, Ramp) {
    let (level_from, level_to) = mix.ramp(usize::from(MIX_LEVEL.0));
    let (pan_from, pan_to) = mix.ramp(usize::from(MIX_PAN.0));
    let from = level_gain(level_from) * gate.0;
    let to = if level_from.to_bits() == level_to.to_bits() && gate.0.to_bits() == gate.1.to_bits() {
        from
    } else {
        level_gain(level_to) * gate.1
    };
    let left = |pan: f32| (2.0 * (1.0 - pan)).min(1.0);
    let right = |pan: f32| (2.0 * pan).min(1.0);
    ((from * left(pan_from), to * left(pan_to)), (from * right(pan_from), to * right(pan_to)))
}

fn send(mix: &Bank, buses: &mut [Bus], signal: &Pair) {
    for (index, bus) in buses.iter_mut().enumerate() {
        let amount = mix.ramp(usize::from(MIX_SEND_A.0) + index);
        if amount.0 > 0.0 || amount.1 > 0.0 {
            bus.input.add_ramped(signal, amount, amount);
        }
    }
}

fn gather(instrument: &mut Instrument, voice: &Voice, rendered: &Pair, span: Span) -> bool {
    if !instrument.has_post() {
        return false;
    }
    let mut heard = LockedSource::EMPTY;
    heard.fill(instrument, &voice.note, Some(&voice.movers), span);
    let params = ParamBlock {
        start: heard.start.get(..heard.len).unwrap_or(&[]),
        end: heard.end.get(..heard.len).unwrap_or(&[]),
    };
    let place = (voice.note.track, voice.note.row);
    instrument.gather(place, rendered, voice.started, &params)
}

fn feed(track: &mut Track, buses: &mut [Bus], rendered: &Pair, row: RowId) {
    track.fed = true;
    if track.kind != TRACK_KIT {
        track.bus.add(rendered);
        return;
    }
    let Some(row) = track.rows.get(row.index()) else { return };
    let (left, right) = gains(&row.mix, (1.0, 1.0));
    let mut post = Pair::SILENT;
    post.add_ramped(rendered, left, right);
    track.bus.add(&post);
    let mut gated = Pair::SILENT;
    gated.add_ramped(&post, track.gate, track.gate);
    send(&row.mix, buses, &gated);
}
