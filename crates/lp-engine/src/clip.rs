use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::command::{
    ArpMode, ClipBegin, ClipId, ClipLock, ClipNote, ClipStep, Condition, StepCommand,
};

pub(crate) const STEP_LOCKS: usize = 8;

const MOST_HITS_OF_A_NOTE: u32 = 64;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ClipEvent {
    pub(crate) note: ClipNote,
    step: usize,
    pub(crate) drawn_from_the_step: bool,
    pub(crate) ticks_into_its_step: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Moves {
    pub(crate) glide: Option<f32>,
    pub(crate) bend: Option<(f32, f32)>,
    pub(crate) vibrato: Option<(f32, f32)>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Repeats {
    retrig: Option<(u8, f32)>,
    arp: Option<(ArpMode, u16)>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Step {
    pub(crate) shape: ClipStep,
    pub(crate) moves: Moves,
    repeats: Repeats,
    first_lock: usize,
    locks: usize,
    first_note: usize,
    notes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Toward {
    pub(crate) value: f32,
    pub(crate) relative: bool,
    pub(crate) tick: i32,
    pub(crate) wraps: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct StepLock {
    pub(crate) lock: ClipLock,
    pub(crate) toward: Option<Toward>,
}

pub(crate) struct ClipData {
    pub(crate) length: u32,
    events: Box<[ClipEvent]>,
    steps: Box<[Step]>,
    locks: Box<[StepLock]>,
    written: Box<[ClipNote]>,
}

impl ClipData {
    pub(crate) fn drawn(&self, step: &Step, draw: u32) -> Option<&ClipNote> {
        let count = u32::try_from(step.notes).ok().filter(|count| *count > 0)?;
        let chosen = usize::try_from(draw % count).ok()?;
        self.written.get(step.first_note + chosen)
    }

    pub(crate) fn between(&self, from: i64, to: i64, loop_ticks: u32) -> &[ClipEvent] {
        let from = from.max(-i64::from(loop_ticks));
        let end = to.min(i64::from(loop_ticks));
        let first = self.events.partition_point(|event| i64::from({ event.note.tick }) < from);
        let last = self.events.partition_point(|event| i64::from({ event.note.tick }) < end);
        self.events.get(first..last).unwrap_or(&[])
    }

    pub(crate) fn plays_within(&self, loop_ticks: u32) -> bool {
        self.events
            .first()
            .is_some_and(|event| i64::from({ event.note.tick }) < i64::from(loop_ticks))
    }

    pub(crate) fn step(&self, event: &ClipEvent) -> Option<&Step> {
        self.steps.get(event.step)
    }

    pub(crate) fn locks(&self, step: &Step) -> &[StepLock] {
        self.locks.get(step.first_lock..step.first_lock + step.locks).unwrap_or(&[])
    }
}

#[derive(Debug, Default)]
pub(crate) struct ClipBuilder {
    begin: Option<ClipBegin>,
    notes: Vec<ClipNote>,
    steps: Vec<Step>,
    locks: Vec<StepLock>,
    in_a_step: bool,
    in_a_step_that_never_plays: bool,
}

impl ClipBuilder {
    pub(crate) fn begin(&mut self, begin: ClipBegin) {
        *self = Self { begin: Some(begin), ..Self::default() };
    }

    fn open(&mut self, shape: ClipStep) {
        self.steps.push(Step {
            shape,
            moves: Moves::default(),
            repeats: Repeats::default(),
            first_lock: self.locks.len(),
            locks: 0,
            first_note: self.notes.len(),
            notes: 0,
        });
    }

    pub(crate) fn step(&mut self, shape: ClipStep) {
        self.in_a_step = true;
        self.in_a_step_that_never_plays = shape.probability == 0;
        if !self.in_a_step_that_never_plays {
            self.open(shape);
        }
    }

    pub(crate) fn note(&mut self, note: ClipNote) {
        if self.in_a_step_that_never_plays {
            return;
        }
        if !self.in_a_step {
            self.open(ClipStep {
                lane: note.lane,
                tick: note.tick,
                length: 0,
                probability: 100,
                condition: Condition::Always,
            });
        }
        if let Some(step) = self.steps.last_mut() {
            step.notes += 1;
            self.notes.push(note);
        }
    }

    pub(crate) fn lock(&mut self, lock: ClipLock) {
        if self.in_a_step_that_never_plays {
            return;
        }
        let Some(step) = self.steps.last_mut() else { return };
        if step.locks < STEP_LOCKS {
            step.locks += 1;
            self.locks.push(StepLock { lock, toward: None });
        }
    }

    pub(crate) fn command(&mut self, command: StepCommand) {
        if self.in_a_step_that_never_plays {
            return;
        }
        let Some(step) = self.steps.last_mut() else { return };
        match command {
            StepCommand::Glide { time } => step.moves.glide = Some(time),
            StepCommand::Bend { semitones, shape } => step.moves.bend = Some((semitones, shape)),
            StepCommand::Vibrato { rate, depth } => step.moves.vibrato = Some((rate, depth)),
            StepCommand::Retrig { count, velocity_ramp } => {
                step.repeats.retrig = Some((count, velocity_ramp));
            }
            StepCommand::Arp { mode, rate } => step.repeats.arp = Some((mode, rate)),
        }
    }

    pub(crate) fn end(&mut self) -> Option<(ClipId, ClipData)> {
        let begin = self.begin.take()?;
        let written = core::mem::take(&mut self.notes);
        let steps = core::mem::take(&mut self.steps);
        let mut locks = core::mem::take(&mut self.locks);
        let mut events = Vec::with_capacity(written.len());
        for (index, step) in steps.iter().enumerate() {
            let notes = written.get(step.first_note..step.first_note + step.notes).unwrap_or(&[]);
            sound(&mut events, index, step, notes);
        }
        events.sort_by_key(|event| event.note.tick);
        aim_ramps(&steps, &mut locks);
        self.in_a_step = false;
        self.in_a_step_that_never_plays = false;
        let data = ClipData {
            length: begin.length,
            events: events.into_boxed_slice(),
            steps: steps.into_boxed_slice(),
            locks: locks.into_boxed_slice(),
            written: written.into_boxed_slice(),
        };
        Some((begin.clip, data))
    }
}

fn sound(events: &mut Vec<ClipEvent>, index: usize, step: &Step, notes: &[ClipNote]) {
    let first = events.len();
    let span = if let Some((mode, rate)) = step.repeats.arp {
        arpeggiate(events, index, notes, mode, rate);
        rate
    } else {
        let plain = |note: &ClipNote| ClipEvent {
            note: *note,
            step: index,
            drawn_from_the_step: false,
            ticks_into_its_step: 0,
        };
        events.extend(notes.iter().map(plain));
        step.shape.length
    };
    if let Some((count, velocity_ramp)) = step.repeats.retrig.filter(|(count, _)| *count > 1) {
        let struck: Vec<ClipEvent> = events.drain(first..).collect();
        for event in struck {
            retrigger(events, event, u32::from(span), count, velocity_ramp);
        }
    }
}

fn retrigger(events: &mut Vec<ClipEvent>, event: ClipEvent, span: u32, count: u8, ramp: f32) {
    let spacing = span / u32::from(count);
    let room = MOST_HITS_OF_A_NOTE / (event.ticks_into_its_step / span.max(1) + 1).max(1);
    if spacing == 0 || u32::from(count) > room.max(1) {
        events.push(event);
        return;
    }
    let last = f32::from(count - 1);
    for hit in 0..count {
        let along = f32::from(hit) / last;
        let scale = if ramp < 0.0 { 1.0 + ramp * along } else { 1.0 - ramp * (1.0 - along) };
        let offset = i32::try_from(spacing * u32::from(hit)).unwrap_or(i32::MAX);
        let note = ClipNote {
            tick: { event.note.tick }.saturating_add(offset),
            gate: { event.note.gate }.min(spacing),
            velocity: scaled_velocity(event.note.velocity, scale),
            ..event.note
        };
        let ticks_into_its_step = event.ticks_into_its_step + spacing * u32::from(hit);
        events.push(ClipEvent { note, ticks_into_its_step, ..event });
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to the velocities a note can have before the cast"
)]
fn scaled_velocity(velocity: u8, scale: f32) -> u8 {
    lp_dsp::math::floor(f32::from(velocity) * scale + 0.5).clamp(1.0, 127.0) as u8
}

fn arpeggiate(
    events: &mut Vec<ClipEvent>,
    index: usize,
    notes: &[ClipNote],
    mode: ArpMode,
    rate: u16,
) {
    let (Some(start), Some(longest)) =
        (notes.iter().map(|note| note.tick).min(), notes.iter().map(|note| note.gate).max())
    else {
        return;
    };
    let mut order: Vec<ClipNote> = notes.to_vec();
    match mode {
        ArpMode::Up | ArpMode::UpDown => order.sort_by_key(|note| note.pitch),
        ArpMode::Down => order.sort_by_key(|note| core::cmp::Reverse(note.pitch)),
        ArpMode::AsPlayed | ArpMode::Random => {}
    }
    if mode == ArpMode::UpDown && order.len() > 2 {
        let back: Vec<ClipNote> =
            order.iter().rev().skip(1).take(order.len() - 2).copied().collect();
        order.extend(back);
    }
    let rate = u32::from(rate.max(1));
    let hits = longest.div_ceil(rate).min(MOST_HITS_OF_A_NOTE);
    for (hit, note) in (0..hits).zip(order.iter().cycle()) {
        let offset = hit * rate;
        let note = ClipNote {
            tick: start.saturating_add(i32::try_from(offset).unwrap_or(i32::MAX)),
            gate: rate.min(longest - offset),
            ..*note
        };
        events.push(ClipEvent {
            note,
            step: index,
            drawn_from_the_step: mode == ArpMode::Random,
            ticks_into_its_step: offset,
        });
    }
}

fn aim_ramps(steps: &[Step], locks: &mut [StepLock]) {
    if !locks.iter().any(|held| held.lock.ramp) {
        return;
    }
    let mut order: Vec<(usize, i32)> = steps
        .iter()
        .flat_map(|step| {
            (step.first_lock..step.first_lock + step.locks).map(|at| (at, step.shape.tick))
        })
        .collect();
    let key = |locks: &[StepLock], at: usize| {
        locks.get(at).map(|held| (held.lock.target, held.lock.param))
    };
    order.sort_by(|one, other| {
        (key(locks, one.0), one.1, one.0)
            .partial_cmp(&(key(locks, other.0), other.1, other.0))
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    let mut first_of_its_knob = 0;
    for (place, (at, tick)) in order.iter().enumerate() {
        let same = |other: &(usize, i32)| key(locks, other.0) == key(locks, *at);
        if !order.get(first_of_its_knob).is_some_and(same) {
            first_of_its_knob = place;
        }
        let later = order.get(place + 1).filter(|next| same(next));
        let first = order.get(first_of_its_knob).filter(|first| first.0 != *at);
        let next = later.map(|next| (next, false)).or(first.map(|first| (first, true)));
        let toward = next.and_then(|((next, next_tick), wraps)| {
            let lock = locks.get(*next)?.lock;
            let wraps = wraps || *next_tick <= *tick;
            Some(Toward { value: lock.value, relative: lock.relative, tick: *next_tick, wraps })
        });
        if let Some(held) = locks.get_mut(*at).filter(|held| held.lock.ramp) {
            held.toward = toward;
        }
    }
}

#[cfg(test)]
mod tests {
    use lp_module::ParamId;

    use super::*;
    use crate::command::{InstrumentId, LockTarget, RowId};

    fn note(tick: i32) -> ClipNote {
        ClipNote {
            lane: RowId(0),
            pitch: 60,
            velocity: 100,
            tick,
            gate: 60,
            instrument: InstrumentId::NONE,
        }
    }

    fn step(tick: i32) -> ClipStep {
        ClipStep {
            lane: RowId(0),
            tick,
            length: 240,
            probability: 100,
            condition: Condition::Always,
        }
    }

    fn lock(param: u16, value: f32, ramp: bool) -> ClipLock {
        let target = LockTarget::Shell;
        ClipLock { target, param: ParamId(param), value, relative: false, ramp, random: 0.0 }
    }

    fn towards(clip: &ClipData) -> Vec<Option<(f32, i32, bool)>> {
        let aimed =
            |held: &StepLock| held.toward.map(|toward| (toward.value, toward.tick, toward.wraps));
        clip.locks.iter().map(aimed).collect()
    }

    fn built(build: impl FnOnce(&mut ClipBuilder)) -> ClipData {
        let mut builder = ClipBuilder::default();
        builder.begin(ClipBegin { clip: ClipId(0), length: 0 });
        build(&mut builder);
        builder.end().map(|(_, clip)| clip).expect("a clip was begun")
    }

    #[test]
    fn a_ramp_aims_at_the_next_lock_of_its_parameter_in_time_and_wraps_at_the_end() {
        let clip = built(|builder| {
            builder.step(step(480));
            builder.note(note(480));
            builder.lock(lock(1, 0.5, true));
            builder.lock(lock(2, 0.9, true));
            builder.step(step(0));
            builder.note(note(0));
            builder.lock(lock(1, 0.1, true));
            builder.step(step(960));
            builder.note(note(960));
            builder.lock(lock(1, 0.7, false));
        });
        assert_eq!(
            towards(&clip),
            [Some((0.7, 960, false)), None, Some((0.5, 480, false)), None],
            "a lock that stands alone has nowhere to go, and one without ramp stays put"
        );
        let wrapped = built(|builder| {
            builder.step(step(0));
            builder.note(note(0));
            builder.lock(lock(1, 0.1, false));
            builder.step(step(960));
            builder.note(note(960));
            builder.lock(lock(1, 0.7, true));
        });
        assert_eq!(towards(&wrapped), [None, Some((0.1, 0, true))]);
    }

    #[test]
    fn notes_after_a_step_share_it_and_a_note_without_one_is_a_step_of_its_own() {
        let clip = built(|builder| {
            builder.note(note(0));
            builder.lock(lock(1, 0.2, false));
            builder.note(note(240));
            builder.step(ClipStep { probability: 40, ..step(480) });
            builder.note(note(480));
            builder.note(note(490));
            builder.lock(lock(1, 0.3, false));
        });
        let seen: Vec<(i32, u8, usize)> = clip
            .events
            .iter()
            .filter_map(|event| {
                let step = clip.step(event)?;
                Some((step.shape.tick, step.shape.probability, clip.locks(step).len()))
            })
            .collect();
        assert_eq!(seen, [(0, 100, 1), (240, 100, 0), (480, 40, 1), (480, 40, 1)]);
    }
}
