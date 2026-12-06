use alloc::boxed::Box;

use rtrb::{Consumer, Producer};

use lp_module::{Block, Limits, Swing};

use crate::bank::LockValue;
use crate::chance;
use crate::clip::ClipData;
use crate::clip::{Moves, STEP_LOCKS, StepLock, Toward};
use crate::command::{
    ClipId, ClipStep, Command, Condition, InstrumentId, LiveNoteOff, LiveNoteOn, PatternId,
    PlaySong, RecordSource, RowId, SetParam, SetPattern, SetSongRow, ShiftSongRows, TRACKS,
    TrackId,
};
use crate::control::Message;
use crate::frames::{Pair, SILENT, peak};
use crate::modulation::Span;
use crate::rack::{Culled, FiredLock, Garbage, NoteAt, Rack, RampTo};
use crate::reply::{
    CHAIN_STAGES, Lost, NO_SONG_ROW, NoteStamp, ParamStamp, RECORD_CHUNK_FRAMES, RecordChunk,
    RecordStopped, Reply, SCOPE_CHUNK, SCOPE_FRAMES, STAGE_BUSES, Scope, SongEnded,
    TELEMETRY_INTERVAL, Telemetry,
};
use crate::schedule::{Laps, Window, due, has_picked_up};
use crate::song::Song;
use crate::timing::Clock;
use crate::tone::Tone;
use crate::voices::Voices;
use crate::{REPLIES_KEPT_FOR_NOTES, SUB_BLOCK};

const MESSAGES_PER_CALL: usize = 256;
const GARBAGE_PER_MESSAGE: usize = 2;
const DEFAULT_TEMPO_CBPM: u32 = 12_000;
pub const HIGH_LOAD: f32 = 0.8;
const FULL_LOAD: f32 = 1.0;
const REPORTS_BETWEEN_HELD_VOICES: u32 = 8;

#[derive(Debug, Clone, Copy)]
struct Pattern {
    length: u32,
    bar: u32,
    swing: Swing,
    clips: [ClipId; TRACKS],
}

#[derive(Debug, Clone, Copy)]
struct Passage {
    pattern: Pattern,
    start: u64,
    muted: u16,
    transpose: i8,
    fill: bool,
}

impl Passage {
    fn looping(pattern: Pattern, start: u64, fill: bool) -> Self {
        Self { pattern, start, muted: 0, transpose: 0, fill }
    }

    fn of_row(pattern: Pattern, row: SetSongRow, start: u64) -> Self {
        let fill = row.fill == 1;
        Self { pattern, start, muted: row.muted_tracks, transpose: row.transpose, fill }
    }

    fn plays(&self, step: &ClipStep, written: i64) -> bool {
        let times_played = written.div_euclid(i64::from(self.pattern.length.max(1))).max(0);
        match step.condition {
            Condition::Always => true,
            Condition::Nth { play, of } => {
                times_played.rem_euclid(i64::from(of.max(1))) + 1 == i64::from(play)
            }
            Condition::First => times_played == 0,
            Condition::NotFirst => times_played > 0,
            Condition::Fill => self.fill,
            Condition::NotFill => !self.fill,
        }
    }
}

struct Trigger {
    draw: u32,
    locks: [FiredLock; STEP_LOCKS],
    lock_count: usize,
}

impl Trigger {
    fn locks(&self) -> &[FiredLock] {
        self.locks.get(..self.lock_count).unwrap_or(&[])
    }
}

#[derive(Debug, Clone, Copy)]
enum Then {
    Loop(PatternId),
    Row(SetSongRow, u32),
    End(u32),
}

#[derive(Debug, Clone, Copy)]
struct Boundary {
    at: u64,
    then: Then,
}

#[derive(Debug, Clone, Copy)]
struct SongRow {
    row: SetSongRow,
    run: u32,
    bar: u32,
}

#[derive(Debug, Clone, Copy)]
struct Transport {
    playing: bool,
    pattern: PatternId,
    queued: PatternId,
    row_start: u64,
    record_window: u64,
    song: Option<SongRow>,
    origin: Clock,
    seed: u32,
    fill: bool,
}

#[derive(Debug, Clone, Copy)]
struct Recording {
    source: RecordSource,
    frames: u32,
}

pub struct Audio {
    messages: Consumer<Message>,
    replies: Producer<Reply>,
    garbage: Producer<Garbage>,
    tones: Voices<Tone>,
    rack: Rack,
    clips: Box<[Option<Box<ClipData>>]>,
    patterns: Box<[Option<Pattern>]>,
    song: Song,
    unreported_end: Option<u32>,
    lost: Lost,
    lost_told: Lost,
    recording: Option<Recording>,
    unreported_stop: Option<RecordStopped>,
    transport: Transport,
    clock: Clock,
    out: Pair,
    read: usize,
    frame: u64,
    peak_left: f32,
    peak_right: f32,
    frames_until_telemetry: u32,
    scope: [f32; SCOPE_FRAMES],
    scope_at: usize,
    load: f32,
    reports_since_a_held_voice_went: u32,
}

impl core::fmt::Debug for Audio {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Audio").field("frame", &self.frame).finish_non_exhaustive()
    }
}

impl Audio {
    pub(crate) fn new(
        limits: Limits,
        messages: Consumer<Message>,
        replies: Producer<Reply>,
        garbage: Producer<Garbage>,
    ) -> Self {
        Self {
            messages,
            replies,
            garbage,
            tones: Voices::new(limits),
            rack: Rack::new(&limits),
            clips: (0..limits.clips).map(|_| None).collect(),
            patterns: (0..limits.patterns).map(|_| None).collect(),
            song: Song::new(limits.song_rows),
            unreported_end: None,
            lost: Lost::default(),
            lost_told: Lost::default(),
            recording: None,
            unreported_stop: None,
            transport: Transport {
                playing: false,
                pattern: PatternId::NONE,
                queued: PatternId::NONE,
                row_start: 0,
                record_window: 0,
                song: None,
                origin: Clock::new(DEFAULT_TEMPO_CBPM),
                seed: 0,
                fill: false,
            },
            clock: Clock::new(DEFAULT_TEMPO_CBPM),
            out: Pair::SILENT,
            read: SUB_BLOCK,
            frame: 0,
            peak_left: 0.0,
            peak_right: 0.0,
            frames_until_telemetry: TELEMETRY_INTERVAL,
            scope: [0.0; SCOPE_FRAMES],
            scope_at: 0,
            load: 0.0,
            reports_since_a_held_voice_went: REPORTS_BETWEEN_HELD_VOICES,
        }
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.apply_messages();
        let frames = left.len().min(right.len());
        let (Some(mut left), Some(mut right)) = (left.get_mut(..frames), right.get_mut(..frames))
        else {
            return;
        };
        while !left.is_empty() {
            if self.read == SUB_BLOCK {
                self.render_sub_block();
            }
            let count = (SUB_BLOCK - self.read).min(left.len());
            let (Some((head_left, rest_left)), Some((head_right, rest_right))) =
                (left.split_at_mut_checked(count), right.split_at_mut_checked(count))
            else {
                return;
            };
            copy(head_left, self.out.left.iter().skip(self.read));
            copy(head_right, self.out.right.iter().skip(self.read));
            self.read += count;
            left = rest_left;
            right = rest_right;
        }
    }

    pub fn set_load(&mut self, share_of_real_time: f32) {
        if !(share_of_real_time.is_finite() && share_of_real_time >= 0.0) {
            return;
        }
        self.load = share_of_real_time;
        self.reports_since_a_held_voice_went =
            self.reports_since_a_held_voice_went.saturating_add(1);
        if self.load < HIGH_LOAD {
            return;
        }
        let may_take_held = self.load >= FULL_LOAD
            && self.reports_since_a_held_voice_went >= REPORTS_BETWEEN_HELD_VOICES;
        if self.rack.cull(may_take_held) == Culled::Held {
            self.reports_since_a_held_voice_went = 0;
        }
    }

    #[must_use]
    pub fn is_silent(&self) -> bool {
        self.tones.active() == 0 && self.rack.is_silent()
    }

    fn apply_messages(&mut self) {
        for _ in 0..MESSAGES_PER_CALL {
            if self.garbage.slots() < GARBAGE_PER_MESSAGE {
                return;
            }
            let Ok(message) = self.messages.pop() else { return };
            match message {
                Message::Command(command) => self.apply(command),
                Message::Instrument(number, next) => {
                    if let Some(old) = self.rack.set_instrument(number, next) {
                        self.discard(Garbage::Instrument(old));
                    }
                }
                Message::Shared { instrument, mut shared, plays_to_the_end } => {
                    self.rack.swap_shared(instrument, &mut shared, plays_to_the_end);
                    self.discard(Garbage::Shared(shared));
                }
                Message::Insert { chain, slot, next } => {
                    let old = match self.rack.slot(chain, slot) {
                        Some(place) => place.insert(next),
                        None => next,
                    };
                    if let Some(old) = old {
                        self.discard(Garbage::Processor(old));
                    }
                }
                Message::Clip(number, next) => {
                    let old = match self.clips.get_mut(number.index()) {
                        Some(place) => core::mem::replace(place, next),
                        None => next,
                    };
                    if let Some(old) = old {
                        self.discard(Garbage::Clip(old));
                    }
                }
            }
        }
    }

    fn discard(&mut self, garbage: Garbage) {
        if let Err(rtrb::PushError::Full(garbage)) = self.garbage.push(garbage) {
            core::mem::forget(garbage);
        }
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::NoteOn(note) => self.tones.note_on(note.pitch, note.velocity),
            Command::NoteOff(note) => self.tones.note_off(note.pitch),
            Command::LiveNoteOn(note) => self.live_on(note),
            Command::LiveNoteOff(note) => self.live_off(note),
            Command::SetTempo(set) => self.clock.set_tempo(set.cbpm),
            Command::Play(play) => self.play(play.pattern, play.seed),
            Command::Stop => self.stop(),
            Command::QueuePattern(queue) => {
                let already_looping =
                    self.transport.song.is_none() && { queue.pattern } == self.transport.pattern;
                if self.transport.playing && self.pattern(queue.pattern).is_some() {
                    self.transport.queued =
                        if already_looping { PatternId::NONE } else { queue.pattern };
                }
            }
            Command::SetRecord(set) => {
                self.transport.record_window =
                    if set.armed == 1 { u64::from({ set.window }) } else { 0 };
            }
            Command::SetFocus(set) => {
                let track = set.track.index();
                self.rack.focus = (track < TRACKS).then_some(track);
                self.rack.metered = set.insert;
            }
            Command::SetTrack(set) => self.rack.set_track(set),
            Command::SetTrackState(set) => {
                self.rack.set_track_state(set.track, set.mute == 1, set.solo == 1);
            }
            Command::SetKitRow(set) => self.rack.set_kit_row(set),
            Command::SetInsertMix(set) => {
                if let Some(slot) = self.rack.slot(set.chain, set.slot) {
                    slot.set_mix(set.bypass, set.wet);
                }
            }
            Command::SetInsertSidechain(set) => {
                if let Some(slot) = self.rack.slot(set.chain, set.slot) {
                    slot.listen_to(set.source);
                }
            }
            Command::SetParam(set) => {
                self.rack.set_param(set);
                self.stamp_param(set);
            }
            Command::SetModSlot(set) => self.rack.set_mod_slot(set),
            Command::SetFill(set) => self.transport.fill = set.held == 1,
            Command::SetPattern(set) => self.set_pattern(&set),
            Command::SetSongRow(set) => self.song.set_row(set),
            Command::SetSongLength(set) => self.song.set_length(set.rows),
            Command::PlaySong(play) => self.play_song(play),
            Command::ShiftSongRows(shift) => self.shift_song_rows(shift),
            Command::RecordStart(start) => {
                if self.recording.is_none() && self.unreported_stop.is_none() {
                    self.recording = Some(Recording { source: start.source, frames: 0 });
                }
            }
            Command::RecordStop => {
                if let Some(recording) = self.recording.take() {
                    self.report_stop(RecordStopped { frames: recording.frames, overrun: 0 });
                }
            }
            Command::SampleBegin(_)
            | Command::SampleReady(_)
            | Command::SampleFree(_)
            | Command::SamplerBegin(_)
            | Command::SamplerSlice(_)
            | Command::SamplerReverse(_)
            | Command::SamplerEnd
            | Command::SetInstrument(_)
            | Command::SetInsert(_)
            | Command::ClipBegin(_)
            | Command::ClipStep(_)
            | Command::ClipCommand(_)
            | Command::ClipNote(_)
            | Command::ClipLock(_)
            | Command::ClipEnd
            | Command::ClipRemove(_) => {}
        }
    }

    fn pattern(&self, number: PatternId) -> Option<Pattern> {
        self.patterns.get(number.index()).copied().flatten()
    }

    fn set_pattern(&mut self, set: &SetPattern) {
        let pattern = Pattern {
            length: set.length,
            bar: set.bar,
            swing: Swing { interval: set.swing_interval, delay: set.swing_delay },
            clips: set.clips,
        };
        if let Some(place) = self.patterns.get_mut({ set.pattern }.index()) {
            *place = (pattern.length > 0).then_some(pattern);
        }
    }

    fn play(&mut self, pattern: PatternId, seed: u32) {
        if self.pattern(pattern).is_none() {
            return;
        }
        self.start_transport(seed);
        self.enter_loop(pattern, self.clock.tick());
    }

    fn play_song(&mut self, play: PlaySong) {
        let Some(row) = self.song.row(play.row) else { return };
        if self.pattern(row.pattern).is_none() {
            return;
        }
        self.start_transport(play.seed);
        self.transport.queued = PatternId::NONE;
        self.enter_row(row, play.run, self.clock.tick());
    }

    fn shift_song_rows(&mut self, shift: ShiftSongRows) {
        if let Some(playing) = &mut self.transport.song {
            let number = playing.row.row;
            let row = self.song.row(number);
            let replaced = row.is_some_and(|row| { row.pattern } != self.transport.pattern);
            let moves = number > shift.from || (number == shift.from && !replaced);
            if row.is_some() && moves {
                playing.row.row = number.saturating_add_signed(shift.by);
            }
        }
        self.song.shift(shift.from, shift.by);
    }

    fn start_transport(&mut self, seed: u32) {
        self.transport.seed = seed;
        if self.transport.playing {
            self.rack.release_all();
        } else {
            self.rack.reset_effects();
        }
        self.transport.playing = true;
        self.clock.start_on_the_tick();
        self.transport.origin = self.clock;
    }

    fn stop(&mut self) {
        self.rack.release_all();
        self.halt();
    }

    fn end_song(&mut self, run: u32, at: u64) {
        self.rack.release_all_at(at);
        self.halt();
        self.unreported_end = Some(run);
    }

    fn halt(&mut self) {
        self.transport.playing = false;
        self.transport.song = None;
        self.transport.pattern = PatternId::NONE;
        self.transport.queued = PatternId::NONE;
    }

    fn live_on(&mut self, note: LiveNoteOn) {
        let tick = self.clock.tick();
        self.rack.live_on(
            NoteAt {
                track: note.track,
                row: note.row,
                pitch: note.pitch,
                velocity: note.velocity,
                instrument: InstrumentId::NONE,
                off_tick: u64::MAX,
                seed: None,
                at: self.transport.origin.ticks_to(tick),
                step_began: self.transport.origin.ticks_to(tick),
                continues_its_step: false,
                moves: Moves::default(),
                gate_ticks: 0.0,
            },
            tick,
        );
        self.stamp(note.track, note.row, note.pitch, note.velocity);
    }

    fn live_off(&mut self, note: LiveNoteOff) {
        self.rack.live_off(note.track, note.row, note.pitch);
        self.stamp(note.track, note.row, note.pitch, 0);
    }

    fn stamp_param(&mut self, set: SetParam) {
        if self.transport.playing && self.transport.record_window > 0 {
            let (row_start, pattern) = (self.transport.row_start, self.transport.pattern);
            let stamp = ParamStamp::new(set, self.clock.tick(), row_start, pattern);
            let kept = self.replies.push(Reply::ParamStamp(stamp)).is_ok();
            self.count_stamp(kept);
        }
    }

    fn stamp(&mut self, track: TrackId, row: RowId, pitch: u8, velocity: u8) {
        let stamp = NoteStamp {
            track,
            row,
            pitch,
            velocity,
            tick: self.clock.tick(),
            row_start: self.transport.row_start,
            pattern: self.transport.pattern,
            playing: u8::from(self.transport.playing),
        };
        let kept = self.replies.push(Reply::NoteStamp(stamp)).is_ok();
        self.count_stamp(kept);
    }

    fn count_stamp(&mut self, kept: bool) {
        if !kept {
            self.lost.stamps = self.lost.stamps.saturating_add(1);
        }
    }

    pub fn refuse_batch(&mut self) {
        self.lost.command_batches = self.lost.command_batches.saturating_add(1);
    }

    fn report_loss(&mut self) {
        if self.lost != self.lost_told && self.replies.push(Reply::Lost(self.lost)).is_ok() {
            self.lost_told = self.lost;
        }
    }

    fn render_sub_block(&mut self) {
        let rendered = u32::try_from(SUB_BLOCK).unwrap_or(u32::MAX);
        let from = self.clock.tick();
        let ctx = Block {
            frames: SUB_BLOCK,
            tempo_cbpm: self.clock.tempo_cbpm(),
            tick: from,
            playing: self.transport.playing,
        };
        let before = self.clock;
        self.clock.advance(rendered);
        let origin = self.transport.origin;
        let span = Span { from: before.ticks_since(&origin), to: self.clock.ticks_since(&origin) };
        if self.transport.playing {
            self.sequence(from, self.clock.tick());
        }
        self.report_song_end();
        self.report_loss();
        self.out = Pair { left: SILENT, right: SILENT };
        self.tones.render(&ctx, &mut self.out.left, &mut self.out.right);
        let garbage = &mut self.garbage;
        self.rack.render(&ctx, span, &mut self.out, |old| {
            if let Err(rtrb::PushError::Full(old)) = garbage.push(old) {
                core::mem::forget(old);
            }
        });
        self.read = 0;
        self.record();

        for (left, right) in self.rack.scope.left.iter().zip(&self.rack.scope.right) {
            if let Some(slot) = self.scope.get_mut(self.scope_at) {
                *slot = 0.5 * (left + right);
            }
            self.scope_at = (self.scope_at + 1) % SCOPE_FRAMES;
        }
        self.peak_left = self.peak_left.max(peak(&self.out.left));
        self.peak_right = self.peak_right.max(peak(&self.out.right));
        self.frame += u64::from(rendered);
        self.frames_until_telemetry = self.frames_until_telemetry.saturating_sub(rendered);
        if self.frames_until_telemetry == 0 {
            self.frames_until_telemetry = TELEMETRY_INTERVAL;
            self.report();
        }
    }

    fn sequence(&mut self, mut from: u64, end: u64) {
        while from < end {
            self.follow_song_row();
            let boundary = self.boundary(from);
            let now = self.sounding();
            if now.is_none() && boundary.is_none() {
                self.rack.release_all_locks();
                return;
            }
            let to = boundary.map_or(end, |boundary| boundary.at.min(end));
            self.fire(now, from, to, boundary);
            if let Some(Boundary { at, then }) = boundary.filter(|boundary| boundary.at <= end) {
                match then {
                    Then::Loop(pattern) => self.enter_loop(pattern, at),
                    Then::Row(row, run) => self.enter_row(row, run, at),
                    Then::End(run) => return self.end_song(run, at),
                }
            }
            from = to;
        }
    }

    fn enter_loop(&mut self, pattern: PatternId, at: u64) {
        self.transport.song = None;
        self.transport.pattern = pattern;
        self.transport.queued = PatternId::NONE;
        self.transport.row_start = at;
    }

    fn enter_row(&mut self, row: SetSongRow, run: u32, at: u64) {
        let Some(pattern) = self.pattern(row.pattern) else { return };
        self.transport.song = Some(SongRow { row, run, bar: pattern.bar });
        self.transport.pattern = row.pattern;
        self.transport.row_start = at;
    }

    fn follow_song_row(&mut self) {
        let pattern = self.pattern(self.transport.pattern);
        let Some(playing) = &mut self.transport.song else { return };
        if let Some(pattern) = pattern {
            playing.bar = pattern.bar;
        }
        if let Some(row) = self.song.row(playing.row.row)
            && { row.pattern } == self.transport.pattern
        {
            playing.row = row;
        }
    }

    fn sounding(&self) -> Option<Passage> {
        let pattern = self.pattern(self.transport.pattern)?;
        let start = self.transport.row_start;
        Some(match self.transport.song {
            Some(SongRow { row, .. }) => Passage::of_row(pattern, row, start),
            None => Passage::looping(pattern, start, self.transport.fill),
        })
    }

    fn coming(&self, boundary: Boundary) -> Option<Passage> {
        match boundary.then {
            Then::Loop(next) => {
                Some(Passage::looping(self.pattern(next)?, boundary.at, self.transport.fill))
            }
            Then::Row(row, _) => {
                Some(Passage::of_row(self.pattern(row.pattern)?, row, boundary.at))
            }
            Then::End(_) => None,
        }
    }

    fn boundary(&self, from: u64) -> Option<Boundary> {
        let queued = self.transport.queued;
        let queued = self.pattern(queued).map(|_| Then::Loop(queued));
        let Some(playing) = self.transport.song else {
            let pattern = self.pattern(self.transport.pattern)?;
            return Some(Boundary { at: self.next_bar_line(pattern.bar, from), then: queued? });
        };
        let bar_line = self.next_bar_line(playing.bar, from);
        let row_end = self.song_row_end(playing, from, bar_line);
        Some(match queued {
            Some(then) => Boundary { at: bar_line.min(row_end.at), then },
            None => row_end,
        })
    }

    fn song_row_end(
        &self,
        SongRow { row: sounding, run, .. }: SongRow,
        from: u64,
        bar_line: u64,
    ) -> Boundary {
        let after = || {
            let next =
                self.song.after(sounding.row).find(|row| self.pattern(row.pattern).is_some());
            next.map_or(Then::End(run), |row| Then::Row(row, run))
        };
        let row = self.song.row(sounding.row);
        let Some((row, pattern)) = row.and_then(|row| Some((row, self.pattern(row.pattern)?)))
        else {
            return Boundary { at: bar_line, then: after() };
        };
        if { row.pattern } != self.transport.pattern {
            return Boundary { at: bar_line, then: Then::Row(row, run) };
        }
        let lasts = u64::from(pattern.length) * u64::from(row.repeats);
        let end = self.transport.row_start.saturating_add(lasts);
        Boundary { at: if end < from { bar_line } else { end }, then: after() }
    }

    fn next_bar_line(&self, bar: u32, from: u64) -> u64 {
        let bar = u64::from(bar);
        let start = self.transport.row_start;
        let bars = from.saturating_sub(start).div_ceil(bar).max(1);
        start.saturating_add(bars.saturating_mul(bar))
    }

    fn fire(&mut self, now: Option<Passage>, from: u64, to: u64, boundary: Option<Boundary>) {
        let next = boundary.and_then(|boundary| self.coming(boundary));
        for track in (0..TRACKS).filter_map(TrackId::from_index) {
            let picked_up = next.is_some_and(|next| {
                part(&self.clips, &next, track).is_some_and(|(clip, length)| {
                    has_picked_up(clip, length, next.pattern.swing, since(from, next.start))
                })
            });
            let now = now.filter(|now| part(&self.clips, now, track).is_some());
            if let Some(now) = now {
                let laps = boundary.map_or(Laps::Before(i64::MAX), |boundary| {
                    Laps::Before(now.pattern.swing.unwarp(since(boundary.at, now.start)))
                });
                self.fire_part(&now, track, (from, to), laps);
            } else if !picked_up {
                self.rack.release_locks(track);
            }
            if let Some(next) = next {
                self.fire_part(&next, track, (from, to), Laps::Pickup);
            }
        }
    }

    fn fire_part(&mut self, passage: &Passage, track: TrackId, (from, to): (u64, u64), laps: Laps) {
        let Some((clip, length)) = part(&self.clips, passage, track) else { return };
        let start = passage.start;
        let window = Window { from: since(from, start), to: since(to, start) };
        let hold_back = self.transport.record_window;
        let (origin, seed) = (self.transport.origin, self.transport.seed);
        let swing = passage.pattern.swing;
        let since_origin = since(start, origin.tick());
        let rack = &mut self.rack;
        due(clip, length, swing, window, laps, |due| {
            let Some(step) = clip.step(due.event) else { return };
            let shape = step.shape;
            let written = due.lap.saturating_add(i64::from(shape.tick));
            let place = since_origin.saturating_add(written);
            let draw = chance::of_step(seed, track.0, shape.lane.0, place);
            let passes = chance::unit(chance::mix(draw, chance::PLAYS)) * 100.0;
            let tick = start.saturating_add_signed(due.on);
            let at = origin.ticks_to(tick);
            if !passage.plays(&shape, written) || passes >= f32::from(shape.probability) {
                rack.pass_step(track, tick, at);
                return;
            }
            let sounding =
                |written: i64| origin.ticks_to(start.saturating_add_signed(swing.warp(written)));
            let mut trigger = Trigger { draw, locks: [FiredLock::NONE; STEP_LOCKS], lock_count: 0 };
            for ((held, fired), salt) in clip.locks(step).iter().zip(&mut trigger.locks).zip(0..) {
                let until = |toward: Toward| {
                    let ahead = i64::from(toward.tick) - i64::from(shape.tick);
                    sounding(written + ahead + if toward.wraps { i64::from(length) } else { 0 })
                };
                *fired = fired_lock(held, chance::mix(draw, chance::LOCK + salt), until);
                trigger.lock_count += 1;
            }
            let written = due.event.note;
            let hit = chance::mix(draw, chance::ARP.wrapping_add_signed(written.tick));
            let sounded = if due.event.drawn_from_the_step {
                clip.drawn(step, hit).copied().unwrap_or(written)
            } else {
                written
            };
            let into_its_step = i64::from(due.event.ticks_into_its_step);
            let step_began = sounding(
                due.lap.saturating_add(i64::from(written.tick)).saturating_sub(into_its_step),
            );
            let ends = origin.ticks_to(start.saturating_add_signed(due.off));
            #[expect(clippy::cast_possible_truncation, reason = "a gate is a few bars at most")]
            let gate_ticks = (ends - at) as f32;
            let note = NoteAt {
                track,
                row: written.lane,
                pitch: sounded.pitch,
                velocity: sounded.velocity,
                instrument: written.instrument,
                off_tick: start.saturating_add_signed(due.off),
                seed: Some(chance::mix(trigger.draw, chance::NOTE)),
                at,
                step_began,
                continues_its_step: into_its_step > 0,
                moves: step.moves,
                gate_ticks,
            };
            rack.step(note, passage.transpose, trigger.locks(), tick, hold_back);
        });
    }

    fn report_song_end(&mut self) {
        if let Some(run) = self.unreported_end
            && self.replies.push(Reply::SongEnded(SongEnded { run })).is_ok()
        {
            self.unreported_end = None;
        }
    }

    fn report_stop(&mut self, stopped: RecordStopped) {
        if self.replies.push(Reply::RecordStopped(stopped)).is_err() {
            self.unreported_stop = Some(stopped);
        }
    }

    fn record(&mut self) {
        if let Some(stopped) = self.unreported_stop.take() {
            self.report_stop(stopped);
        }
        let Some(recording) = self.recording else { return };
        let heard = match recording.source {
            RecordSource::Master => self.out,
            RecordSource::Track(track) => self.rack.track_output(track),
        };
        let mut frames = [0.0; RECORD_CHUNK_FRAMES * 2];
        let sides = heard.left.iter().zip(&heard.right);
        for (frame, (left, right)) in frames.as_chunks_mut::<2>().0.iter_mut().zip(sides) {
            *frame = [*left, *right];
        }
        let chunk = RecordChunk { first_frame: recording.frames, frames };
        let has_room = self.replies.slots() > REPLIES_KEPT_FOR_NOTES;
        if has_room && self.replies.push(Reply::RecordChunk(chunk)).is_ok() {
            let recorded = u32::try_from(RECORD_CHUNK_FRAMES).unwrap_or(u32::MAX);
            let frames = recording.frames.saturating_add(recorded);
            self.recording = Some(Recording { frames, ..recording });
        } else {
            self.recording = None;
            self.report_stop(RecordStopped { frames: recording.frames, overrun: 1 });
        }
    }

    fn report(&mut self) {
        let free = self.replies.slots().saturating_sub(REPLIES_KEPT_FOR_NOTES);
        if free == 0 {
            return;
        }
        let (mod_instrument, mod_slots) = self.rack.slot_signals();
        let (playhead_instrument, playheads) = self.rack.playheads();
        let meter = self.rack.meter();
        let stages = self.rack.take_stages();
        let mut stages_buses = [0.0; STAGE_BUSES * CHAIN_STAGES];
        for (reported, level) in stages_buses.iter_mut().zip(stages.buses.iter().flatten()) {
            *reported = *level;
        }
        let telemetry = Telemetry {
            frame: self.frame,
            peak_left: self.peak_left,
            peak_right: self.peak_right,
            active_voices: self.tones.active() + self.rack.active(),
            tempo_cbpm: self.clock.tempo_cbpm(),
            tick: self.clock.tick(),
            row_start: self.transport.row_start,
            pattern: self.transport.pattern,
            queued: self.transport.queued,
            playing: u8::from(self.transport.playing),
            track_peaks: self.rack.take_peaks(),
            mod_slots,
            mod_instrument,
            load: self.load,
            song_row: self.transport.song.map_or(NO_SONG_ROW, |song| song.row.row),
            meter: meter.unwrap_or(0.0),
            metered: u8::from(meter.is_some()),
            playheads,
            playhead_instrument,
            stages_track: stages.track,
            stage_fader: stages.fader,
            stages_buses,
            stages_master: stages.master,
        };
        if self.replies.push(Reply::Telemetry(telemetry)).is_ok() {
            self.peak_left = 0.0;
            self.peak_right = 0.0;
        }
        if self.rack.focus.is_some() && free > SCOPE_FRAMES / SCOPE_CHUNK {
            self.report_scope();
        }
    }

    fn report_scope(&mut self) {
        self.scope.rotate_left(self.scope_at);
        self.scope_at = 0;
        let chunks = self.scope.as_chunks::<SCOPE_CHUNK>().0;
        for (first, frames) in (0_u16..).step_by(SCOPE_CHUNK).zip(chunks) {
            let _ = self.replies.push(Reply::Scope(Scope { first, frames: *frames }));
        }
    }
}

fn part<'a>(
    clips: &'a [Option<Box<ClipData>>],
    passage: &Passage,
    track: TrackId,
) -> Option<(&'a ClipData, u32)> {
    let Passage { pattern, muted, .. } = passage;
    if muted.checked_shr(u32::from(track.0)).is_some_and(|muted| muted & 1 == 1) {
        return None;
    }
    let number = pattern.clips.get(track.index())?;
    let clip = clips.get(number.index())?.as_deref()?;
    let length = if clip.length > 0 { clip.length } else { pattern.length };
    clip.plays_within(length).then_some((clip, length))
}

fn since(tick: u64, start: u64) -> i64 {
    let distance = i64::try_from(tick.abs_diff(start)).unwrap_or(i64::MAX);
    if tick < start { -distance } else { distance }
}

fn copy<'a>(out: &mut [f32], samples: impl Iterator<Item = &'a f32>) {
    for (out, sample) in out.iter_mut().zip(samples) {
        *out = *sample;
    }
}

fn fired_lock(held: &StepLock, draw: u32, until: impl Fn(Toward) -> f64) -> FiredLock {
    let lock = held.lock;
    let lowest = if lock.relative { -1.0 } else { 0.0 };
    let value = (lock.value + lock.random * chance::bipolar(draw)).clamp(lowest, 1.0);
    FiredLock {
        target: lock.target,
        param: lock.param,
        here: LockValue { value, relative: lock.relative },
        toward: held.toward.map(|toward| RampTo {
            value: LockValue { value: toward.value, relative: toward.relative },
            until: until(toward),
        }),
    }
}
