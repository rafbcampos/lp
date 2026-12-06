use lp_engine::module;
use lp_engine::params::{
    ARP_COMMAND, BEND_COMMAND, BEND_REACH_SEMITONES, COMMAND_FIRST, COMMAND_SECOND, EQ,
    GLIDE_COMMAND, MIX, RETRIG_COMMAND, SHELL, STEP, STEP_CHANCE, STEP_NUDGE, VIBRATO_COMMAND,
};
use lp_model::{
    ArpMode, Clip, Condition, Fx, InstrumentId, Lock, LockMode, ParamId, ParamTarget, PatternId,
    Project, RowId, Step, StepCommand, StepDiv, Track, limits,
};
use lp_module::Descriptor;
use serde::Deserialize;

use crate::edit::{Cell, Edit, existing_step, has_param, in_range, put_limited, write_lock};
use crate::modulation;
use crate::protocol::{
    Action, CommandKind, CommandView, ConditionOption, HelpText, Limit, LockView, ParamValue,
    Reason,
};

const NTH_LENGTHS: [u8; 4] = [2, 3, 4, 8];
const MOST_LOOPS_COUNTED: u8 = 16;
const ARP_MODES: [ArpMode; 5] =
    [ArpMode::Up, ArpMode::Down, ArpMode::UpDown, ArpMode::AsPlayed, ArpMode::Random];
const ARP_RATES: [StepDiv; 5] = [
    StepDiv::Eighth,
    StepDiv::EighthTriplet,
    StepDiv::Sixteenth,
    StepDiv::SixteenthTriplet,
    StepDiv::ThirtySecond,
];
pub(crate) const COMMAND_KINDS: [CommandKind; 5] = [
    CommandKind::Glide,
    CommandKind::Bend,
    CommandKind::Vibrato,
    CommandKind::Retrig,
    CommandKind::Arp,
];

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConditionText {
    always: String,
    every: String,
    nth: String,
    first: String,
    not_first: String,
    fill: String,
    not_fill: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StepHelpText {
    pub(crate) condition: HelpText,
    pub(crate) gate: HelpText,
    pub(crate) instrument: HelpText,
    pub(crate) ramp: HelpText,
    pub(crate) random: HelpText,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StepText {
    condition: ConditionText,
    pub(crate) help: StepHelpText,
}

impl StepText {
    pub(crate) fn condition(&self, condition: Condition) -> String {
        let text = &self.condition;
        match condition {
            Condition::Always => text.always.clone(),
            Condition::Nth { play: 1, of } => text.every.replace("{of}", &of.to_string()),
            Condition::Nth { play, of } => {
                text.nth.replace("{play}", &play.to_string()).replace("{of}", &of.to_string())
            }
            Condition::First => text.first.clone(),
            Condition::NotFirst => text.not_first.clone(),
            Condition::Fill => text.fill.clone(),
            Condition::NotFill => text.not_fill.clone(),
        }
    }

    pub(crate) fn conditions(&self) -> Vec<ConditionOption> {
        let counted = NTH_LENGTHS
            .into_iter()
            .flat_map(|of| (1..=of).map(move |play| Condition::Nth { play, of }));
        let plain = [Condition::Always, Condition::First, Condition::NotFirst];
        let fills = [Condition::Fill, Condition::NotFill];
        plain
            .into_iter()
            .chain(counted)
            .chain(fills)
            .map(|condition| ConditionOption { condition, text: self.condition(condition) })
            .collect()
    }

    pub(crate) fn is_complete(&self) -> bool {
        let text = &self.condition;
        let lines = [
            &text.always,
            &text.every,
            &text.nth,
            &text.first,
            &text.not_first,
            &text.fill,
            &text.not_fill,
        ];
        let help =
            [&self.help.condition, &self.help.instrument, &self.help.ramp, &self.help.random];
        lines.iter().all(|line| !line.is_empty())
            && help.iter().all(|help| {
                [&help.what, &help.listen, &help.when].iter().all(|line| !line.is_empty())
            })
    }
}

pub(crate) fn apply(project: &mut Project, pattern: PatternId, action: &Action) -> Option<Edit> {
    let cell = |track, row, step| Cell { pattern, track, row, step };
    let run = |track, row, step, to| Run { first: cell(track, row, step), to };
    Some(match *action {
        Action::SetStepParam { track, row, step, to, param, value, .. } => {
            set_param(project, run(track, row, step, to), param, value)
        }
        Action::SetStepCondition { track, row, step, to, condition } => {
            set_condition(project, run(track, row, step, to), condition)
        }
        Action::SetStepInstrument { track, step, to, instrument } => {
            set_instrument(project, run(track, RowId(0), step, to), instrument)
        }
        Action::SetStepCommand { track, row, step, to, kind, param, value, .. } => {
            set_command(project, run(track, row, step, to), kind, param, value)
        }
        Action::ClearStepCommand { track, row, step, to, kind } => {
            clear_command(project, run(track, row, step, to), kind)
        }
        Action::WriteLocks {
            track,
            row,
            step,
            to,
            target,
            param,
            from_value,
            to_value,
            mode,
            ..
        } => {
            let lock = LockRun { target, param, from_value, to_value, mode };
            write_locks(project, run(track, row, step, Some(to)), &lock)
        }
        Action::ClearLocks { track, row, step, to, target, param } => {
            clear_locks(project, run(track, row, step, Some(to)), target, param)
        }
        Action::ShapeLock { track, row, step, target, param, ramp, random, .. } => {
            shape_lock(project, cell(track, row, step), (target, param), ramp, random)
        }
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Run {
    pub(crate) first: Cell,
    pub(crate) to: Option<u16>,
}

fn cells(project: &Project, run: Run) -> Result<Vec<Cell>, Reason> {
    let first = run.first;
    let (from, to) = (
        first.step.min(run.to.unwrap_or(first.step)),
        first.step.max(run.to.unwrap_or(first.step)),
    );
    let clip = clip_of(project, first)?;
    let lane = clip.lanes.get(first.row.index()).ok_or(Reason::UnknownRow)?;
    let found: Vec<Cell> =
        lane.range(from..=to).map(|(step, _)| Cell { step: *step, ..first }).collect();
    if found.is_empty() { Err(Reason::UnknownStep) } else { Ok(found) }
}

fn clip_of(project: &Project, cell: Cell) -> Result<&Clip, Reason> {
    let id = crate::edit::clip_at(project, cell)?.ok_or(Reason::UnknownStep)?;
    project.clip(id).map(AsRef::as_ref).ok_or(Reason::UnknownStep)
}

fn each(project: &mut Project, run: Run, change: impl Fn(&mut Step) -> Edit) -> Edit {
    for cell in cells(project, run)? {
        change(existing_step(project, cell)?)?;
    }
    Ok(())
}

fn half_a_step(clip: &Clip) -> f32 {
    f32::from(clip.step.ticks() / 2)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded and inside the range of the target before each cast"
)]
pub(crate) fn set_param(project: &mut Project, run: Run, param: ParamId, value: f32) -> Edit {
    in_range((0.0..=1.0).contains(&value))?;
    has_param(&STEP, param)?;
    let half = half_a_step(clip_of(project, run.first)?);
    each(project, run, |step| {
        if param == ParamId::from(STEP_CHANCE) {
            step.probability = 1 + (value * 99.0).round() as u8;
        } else if param == ParamId::from(STEP_NUDGE) {
            let wanted = ((2.0 * value - 1.0) * half).round() as i16;
            let moved = wanted - step.notes.first().map_or(0, |note| note.offset_ticks);
            let reach = half as i16;
            for note in &mut step.notes {
                note.offset_ticks = (note.offset_ticks + moved).clamp(-reach, reach);
            }
        }
        Ok(())
    })
}

pub(crate) fn set_condition(project: &mut Project, run: Run, condition: Condition) -> Edit {
    if let Condition::Nth { play, of } = condition {
        in_range((1..=of).contains(&play) && of <= MOST_LOOPS_COUNTED)?;
    }
    each(project, run, |step| {
        step.condition = condition;
        Ok(())
    })
}

pub(crate) fn set_instrument(
    project: &mut Project,
    run: Run,
    instrument: Option<InstrumentId>,
) -> Edit {
    crate::edit::require_kit(project, run.first.track, false)?;
    if instrument.is_some_and(|id| project.instrument(id).is_none()) {
        return Err(Reason::UnknownInstrument);
    }
    each(project, run, |step| {
        if step.instrument != instrument {
            let of_the_sound = |lock: &Lock| {
                matches!(lock.target, ParamTarget::Source | ParamTarget::ModSlot { .. })
            };
            step.locks.retain(|lock| !of_the_sound(lock));
            step.instrument = instrument;
        }
        Ok(())
    })
}

pub(crate) fn descriptor(kind: CommandKind) -> &'static Descriptor {
    match kind {
        CommandKind::Glide => &GLIDE_COMMAND,
        CommandKind::Bend => &BEND_COMMAND,
        CommandKind::Vibrato => &VIBRATO_COMMAND,
        CommandKind::Retrig => &RETRIG_COMMAND,
        CommandKind::Arp => &ARP_COMMAND,
    }
}

fn kind_of(command: &StepCommand) -> CommandKind {
    match command {
        StepCommand::Glide { .. } => CommandKind::Glide,
        StepCommand::Bend { .. } => CommandKind::Bend,
        StepCommand::Vibrato { .. } => CommandKind::Vibrato,
        StepCommand::Retrig { .. } => CommandKind::Retrig,
        StepCommand::Arp { .. } => CommandKind::Arp,
    }
}

fn place_of<T: PartialEq>(choices: &[T], item: &T) -> f32 {
    let places = choices.iter().zip(0_u8..);
    let place = places.clone().find(|(known, _)| *known == item).map_or(0, |(_, place)| place);
    let last = places.last().map_or(1, |(_, place)| place.max(1));
    f32::from(place) / f32::from(last)
}

fn values(command: &StepCommand) -> [f32; 2] {
    match *command {
        StepCommand::Glide { time } => [time, 0.0],
        StepCommand::Bend { semitones, shape } => {
            let reach = BEND_REACH_SEMITONES;
            [((semitones + reach) / (2.0 * reach)).clamp(0.0, 1.0), shape]
        }
        StepCommand::Vibrato { rate, depth } => [rate, depth],
        StepCommand::Retrig { count, velocity_ramp } => {
            let most = f32::from(limits::RETRIG_HITS - 1);
            [f32::from(count.saturating_sub(1)) / most, f32::midpoint(velocity_ramp, 1.0)]
        }
        StepCommand::Arp { mode, rate } => {
            [place_of(&ARP_MODES, &mode), place_of(&ARP_RATES, &rate)]
        }
    }
}

fn command(kind: CommandKind, [first, second]: [f32; 2]) -> StepCommand {
    let position = |param: lp_module::ParamId, value: f32| {
        let known = descriptor(kind).params.get(usize::from(param.0));
        known.map_or(0, |param| param.position(value))
    };
    let chosen = |param: lp_module::ParamId, value: f32| usize::from(position(param, value));
    match kind {
        CommandKind::Glide => StepCommand::Glide { time: first },
        CommandKind::Bend => StepCommand::Bend {
            semitones: f32::from(position(COMMAND_FIRST, first)) - BEND_REACH_SEMITONES,
            shape: second,
        },
        CommandKind::Vibrato => StepCommand::Vibrato { rate: first, depth: second },
        CommandKind::Retrig => StepCommand::Retrig {
            count: u8::try_from(position(COMMAND_FIRST, first) + 1).unwrap_or(limits::RETRIG_HITS),
            velocity_ramp: 2.0 * second - 1.0,
        },
        CommandKind::Arp => StepCommand::Arp {
            mode: ARP_MODES.get(chosen(COMMAND_FIRST, first)).copied().unwrap_or(ArpMode::Up),
            rate: ARP_RATES
                .get(chosen(COMMAND_SECOND, second))
                .copied()
                .unwrap_or(StepDiv::Sixteenth),
        },
    }
}

fn fresh(kind: CommandKind) -> StepCommand {
    let default =
        |index: usize| descriptor(kind).params.get(index).map_or(0.0, |param| param.default);
    command(kind, [default(0), default(1)])
}

fn with_the_other_control_kept(
    turned: StepCommand,
    known: Option<&StepCommand>,
    first: bool,
) -> StepCommand {
    match (turned, known) {
        (
            StepCommand::Bend { semitones, shape },
            Some(StepCommand::Bend { semitones: far, shape: curve }),
        ) => {
            if first {
                StepCommand::Bend { semitones, shape: *curve }
            } else {
                StepCommand::Bend { semitones: *far, shape }
            }
        }
        (
            StepCommand::Vibrato { rate, depth },
            Some(StepCommand::Vibrato { rate: fast, depth: deep }),
        ) => {
            if first {
                StepCommand::Vibrato { rate, depth: *deep }
            } else {
                StepCommand::Vibrato { rate: *fast, depth }
            }
        }
        (
            StepCommand::Retrig { count, velocity_ramp },
            Some(StepCommand::Retrig { count: hits, velocity_ramp: ramp }),
        ) => {
            if first {
                StepCommand::Retrig { count, velocity_ramp: *ramp }
            } else {
                StepCommand::Retrig { count: *hits, velocity_ramp }
            }
        }
        (StepCommand::Arp { mode, rate }, Some(StepCommand::Arp { mode: order, rate: every })) => {
            if first {
                StepCommand::Arp { mode, rate: *every }
            } else {
                StepCommand::Arp { mode: *order, rate }
            }
        }
        (turned, _) => turned,
    }
}

pub(crate) fn set_command(
    project: &mut Project,
    run: Run,
    kind: CommandKind,
    param: ParamId,
    value: f32,
) -> Edit {
    in_range((0.0..=1.0).contains(&value))?;
    has_param(descriptor(kind), param)?;
    each(project, run, |step| {
        let known = step.commands.iter().find(|known| kind_of(known) == kind);
        let mut turned = values(known.unwrap_or(&fresh(kind)));
        if let Some(place) = turned.get_mut(usize::from(param.0)) {
            *place = value;
        }
        let limit = (limits::COMMANDS, Limit::Commands);
        let first = param == ParamId::from(COMMAND_FIRST);
        let changed = with_the_other_control_kept(command(kind, turned), known, first);
        put_limited(&mut step.commands, limit, changed, |known| kind_of(known) == kind)
    })
}

pub(crate) fn clear_command(project: &mut Project, run: Run, kind: CommandKind) -> Edit {
    let carried = |project: &Project| -> Result<usize, Reason> {
        let steps = cells(project, run)?;
        let clip = clip_of(project, run.first)?;
        let lane = clip.lanes.get(run.first.row.index()).ok_or(Reason::UnknownRow)?;
        let has = |cell: &&Cell| {
            lane.get(&cell.step)
                .is_some_and(|step| step.commands.iter().any(|c| kind_of(c) == kind))
        };
        Ok(steps.iter().filter(has).count())
    };
    if carried(project)? == 0 {
        return Err(Reason::UnknownCommand);
    }
    each(project, run, |step| {
        step.commands.retain(|known| kind_of(known) != kind);
        Ok(())
    })
}

pub(crate) struct LockRun {
    pub(crate) target: ParamTarget,
    pub(crate) param: ParamId,
    pub(crate) from_value: Option<f32>,
    pub(crate) to_value: f32,
    pub(crate) mode: LockMode,
}

fn standing(
    project: &Project,
    cell: Cell,
    target: ParamTarget,
    param: ParamId,
) -> Option<(f32, f32)> {
    let track = project.track(cell.track)?;
    let lane = cell.row.index();
    let step = clip_of(project, cell).ok()?.lanes.get(lane)?.get(&cell.step)?;
    let base = base_value(project, track, lane, step, target, param)?;
    let held = step.locks.iter().find(|lock| lock.target == target && lock.param == param);
    Some((base, held.map_or(base, |lock| shown(lock, base))))
}

fn shown(lock: &Lock, base: f32) -> f32 {
    match lock.mode {
        LockMode::Absolute => lock.value,
        LockMode::Relative => (base + lock.value).clamp(0.0, 1.0),
    }
}

pub(crate) fn write_locks(project: &mut Project, run: Run, lock: &LockRun) -> Edit {
    in_range((0.0..=1.0).contains(&lock.to_value))?;
    in_range(lock.from_value.is_none_or(|from| (0.0..=1.0).contains(&from)))?;
    let steps = cells(project, run)?;
    let (Some(first), Some(last)) = (steps.first(), steps.last()) else {
        return Err(Reason::UnknownStep);
    };
    let backwards = run.to.is_some_and(|to| to < run.first.step);
    let named_first = if backwards { *last } else { *first };
    let (base, stands) =
        standing(project, named_first, lock.target, lock.param).ok_or(Reason::UnknownParam)?;
    let (from, to) = match lock.mode {
        LockMode::Absolute => (lock.from_value.unwrap_or(stands), lock.to_value),
        LockMode::Relative => (lock.to_value - base, lock.to_value - base),
    };
    let length = f32::from(last.step - first.step);
    let glides = from.to_bits() != to.to_bits();
    let (lowest, highest) = if backwards { (to, from) } else { (from, to) };
    for cell in &steps {
        let along = if length > 0.0 { f32::from(cell.step - first.step) / length } else { 0.0 };
        let value = lowest + (highest - lowest) * along;
        let written = Lock {
            target: lock.target,
            param: lock.param,
            value,
            mode: lock.mode,
            ramp: glides && cell.step != last.step,
            random: 0.0,
        };
        write_lock(project, *cell, written)?;
    }
    Ok(())
}

pub(crate) fn clear_locks(
    project: &mut Project,
    run: Run,
    target: ParamTarget,
    param: ParamId,
) -> Edit {
    let held = |lock: &Lock| lock.target == target && lock.param == param;
    let mut cleared = false;
    for cell in cells(project, run)? {
        let locks = &mut existing_step(project, cell)?.locks;
        cleared |= locks.iter().any(held);
        locks.retain(|lock| !held(lock));
    }
    if cleared { Ok(()) } else { Err(Reason::UnknownLock) }
}

pub(crate) fn shape_lock(
    project: &mut Project,
    cell: Cell,
    (target, param): (ParamTarget, ParamId),
    ramp: bool,
    random: f32,
) -> Edit {
    in_range((0.0..=1.0).contains(&random))?;
    let locks = &mut existing_step(project, cell)?.locks;
    let lock = locks.iter_mut().find(|lock| lock.target == target && lock.param == param);
    let lock = lock.ok_or(Reason::UnknownLock)?;
    lock.ramp = ramp;
    lock.random = random;
    Ok(())
}

pub(crate) fn params(step: &Step, clip: &Clip) -> Vec<ParamValue> {
    let offset = step.notes.first().map_or(0, |note| note.offset_ticks);
    let nudge = 0.5 + f32::from(offset) / (2.0 * half_a_step(clip)).max(1.0);
    vec![
        ParamValue { param: STEP_CHANCE.into(), value: f32::from(step.probability - 1) / 99.0 },
        ParamValue { param: STEP_NUDGE.into(), value: nudge.clamp(0.0, 1.0) },
    ]
}

pub(crate) fn strikes(step: &Step) -> u8 {
    step.commands
        .iter()
        .find_map(|command| match command {
            StepCommand::Retrig { count, .. } => Some((*count).max(1)),
            _ => None,
        })
        .unwrap_or(1)
}

pub(crate) fn command_views(step: &Step) -> Vec<CommandView> {
    step.commands
        .iter()
        .map(|known| {
            let kind = kind_of(known);
            let params = descriptor(kind).params.iter().zip(values(known));
            let params =
                params.map(|(param, value)| ParamValue { param: param.id.into(), value }).collect();
            CommandView { kind, params }
        })
        .collect()
}

struct Owner {
    descriptor: &'static Descriptor,
    slot: Option<usize>,
}

fn locked(
    doc: &Project,
    track: &Track,
    lane: usize,
    step: &Step,
    target: ParamTarget,
) -> Option<Owner> {
    let instrument = || doc.instrument(step.instrument.or_else(|| track.instrument(lane))?);
    let effect = |inserts: &[Fx], slot: u8| module(&inserts.get(usize::from(slot))?.module.module);
    let plain = |descriptor: &'static Descriptor| Some(Owner { descriptor, slot: None });
    match target {
        ParamTarget::Source => plain(module(&instrument()?.source.module)?),
        ParamTarget::Shell => plain(&SHELL),
        ParamTarget::ModSlot { slot } => {
            let index = usize::from(slot);
            let kind = instrument()?.slots.get(index)?.as_ref()?.kind;
            Some(Owner { descriptor: modulation::descriptor(kind), slot: Some(index) })
        }
        ParamTarget::Insert { slot } => plain(effect(&track.inserts, slot)?),
        ParamTarget::TrackMix => plain(&MIX),
        ParamTarget::TrackEq => plain(&EQ),
        ParamTarget::BusInsert { bus, slot } => {
            plain(effect(&doc.buses.get(usize::from(bus))?.inserts, slot)?)
        }
        ParamTarget::MasterInsert { slot } => plain(effect(&doc.master.inserts, slot)?),
    }
}

fn base_value(
    doc: &Project,
    track: &Track,
    lane: usize,
    step: &Step,
    target: ParamTarget,
    param: ParamId,
) -> Option<f32> {
    let owner = locked(doc, track, lane, step, target)?;
    let default =
        owner.descriptor.params.iter().find(|known| ParamId::from(known.id) == param)?.default;
    let instrument = || doc.instrument(step.instrument.or_else(|| track.instrument(lane))?);
    let effect = |inserts: &[Fx], slot: u8| {
        inserts.get(usize::from(slot)).and_then(|fx| fx.module.params.get(&param).copied())
    };
    let stored = match target {
        ParamTarget::Source => instrument()?.source.params.get(&param).copied(),
        ParamTarget::Shell => instrument()?.shell.get(&param).copied(),
        ParamTarget::ModSlot { slot } => {
            instrument()?.slots.get(usize::from(slot))?.as_ref()?.params.get(&param).copied()
        }
        ParamTarget::Insert { slot } => effect(&track.inserts, slot),
        ParamTarget::TrackMix => crate::diff::track_mix(track).get(&param).copied(),
        ParamTarget::TrackEq => track.eq.params.get(&param).copied(),
        ParamTarget::BusInsert { bus, slot } => {
            effect(&doc.buses.get(usize::from(bus))?.inserts, slot)
        }
        ParamTarget::MasterInsert { slot } => effect(&doc.master.inserts, slot),
    };
    Some(stored.unwrap_or(default))
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct LockReading {
    shown: f32,
    name: &'static str,
    owner: &'static str,
    slot: Option<usize>,
    module: &'static str,
}

pub(crate) fn lock_readings<'a>(
    doc: &'a Project,
    track: Option<&'a Track>,
    lane: usize,
    step: &'a Step,
) -> impl Iterator<Item = LockReading> + 'a {
    step.locks.iter().map(move |lock| {
        let found = track.and_then(|track| locked(doc, track, lane, step, lock.target));
        let descriptor = found.as_ref().map(|owner| owner.descriptor);
        let param = descriptor.and_then(|descriptor| {
            descriptor.params.iter().find(|known| ParamId::from(known.id) == lock.param)
        });
        let base =
            track.and_then(|track| base_value(doc, track, lane, step, lock.target, lock.param));
        LockReading {
            shown: shown(lock, base.unwrap_or(0.0)),
            name: param.map_or("", |param| param.name),
            owner: descriptor.map_or("", |descriptor| descriptor.name),
            slot: found.and_then(|owner| owner.slot),
            module: descriptor.map_or("", |descriptor| descriptor.id),
        }
    })
}

pub(crate) fn lock_views(
    doc: &Project,
    track: Option<&Track>,
    lane: usize,
    step: &Step,
) -> Vec<LockView> {
    step.locks
        .iter()
        .zip(lock_readings(doc, track, lane, step))
        .map(|(lock, reading)| LockView {
            lock: *lock,
            shown: reading.shown,
            name: reading.name.to_owned(),
            owner: reading.slot.map_or_else(
                || reading.owner.to_owned(),
                |slot| format!("{} {}", reading.owner, slot + 1),
            ),
            module: reading.module.to_owned(),
        })
        .collect()
}
