use lp_engine::module;
use lp_engine::params::{CUTOFF, ENVELOPE, LFO, SHELL};
use std::sync::Arc;

use lp_model::{
    Instrument, Lock, ModKind, ModSlot, ModTarget, ParamId, ParamTarget, Project, Step, limits,
};
use lp_module::Descriptor;

use crate::diff::Params;
use crate::protocol::{Reason, SlotView, TargetView};

pub(crate) type Slots = [Option<ModSlot>; limits::MOD_SLOTS];

pub(crate) const OPEN_SOCKETS: Slots = [const { None }; limits::MOD_SLOTS];

pub(crate) fn descriptor(kind: ModKind) -> &'static Descriptor {
    match kind {
        ModKind::Lfo => &LFO,
        ModKind::Envelope => &ENVELOPE,
    }
}

fn kind_name(kind: ModKind) -> &'static str {
    descriptor(kind).name
}

fn continuous(descriptor: &'static Descriptor) -> impl Iterator<Item = &'static lp_module::Param> {
    descriptor.params.iter().filter(|param| param.steps.is_none())
}

fn first_knob(source: Option<&'static Descriptor>) -> ModTarget {
    let knob = source.and_then(|source| continuous(source).find(|param| param.main));
    knob.map_or(ModTarget::Shell { param: CUTOFF.into() }, |param| ModTarget::Source {
        param: param.id.into(),
    })
}

fn fresh(kind: ModKind, source: Option<&'static Descriptor>) -> ModSlot {
    let target = match kind {
        ModKind::Envelope => ModTarget::Shell { param: CUTOFF.into() },
        ModKind::Lfo => first_knob(source),
    };
    ModSlot { kind, target, params: Params::new() }
}

pub(crate) fn defaults(source: Option<&'static Descriptor>) -> Slots {
    let mut slots = OPEN_SOCKETS;
    for (slot, kind) in slots.iter_mut().zip([ModKind::Envelope, ModKind::Lfo]) {
        *slot = Some(fresh(kind, source));
    }
    slots
}

fn aimed_at(
    target: ModTarget,
    slots: &Slots,
    source: Option<&'static Descriptor>,
) -> Option<&'static lp_module::Param> {
    let (descriptor, param) = match target {
        ModTarget::Source { param } => (source?, param),
        ModTarget::Shell { param } => (&SHELL, param),
        ModTarget::Slot { slot, param } => {
            (descriptor(slots.get(usize::from(slot))?.as_ref()?.kind), param)
        }
    };
    continuous(descriptor).find(|known| ParamId::from(known.id) == param)
}

fn can_aim(
    index: usize,
    target: ModTarget,
    slots: &Slots,
    source: Option<&'static Descriptor>,
) -> bool {
    let at_itself = matches!(target, ModTarget::Slot { slot, .. } if usize::from(slot) == index);
    !at_itself && aimed_at(target, slots, source).is_some()
}

pub(crate) fn set_kind(
    instrument: &mut Instrument,
    index: usize,
    kind: Option<ModKind>,
) -> Result<(), Reason> {
    let source = module(&instrument.source.module);
    let slot = instrument.slots.get_mut(index).ok_or(Reason::UnknownSlot)?;
    *slot = kind.map(|kind| match slot.take() {
        Some(kept) if kept.kind == kind => kept,
        Some(replaced) => ModSlot { target: replaced.target, ..fresh(kind, source) },
        None => fresh(kind, source),
    });
    settle(instrument);
    Ok(())
}

pub(crate) fn set_target(
    instrument: &mut Instrument,
    index: usize,
    target: ModTarget,
) -> Result<(), Reason> {
    let source = module(&instrument.source.module);
    if !can_aim(index, target, &instrument.slots, source) {
        let filled = instrument.slots.get(index).is_some_and(Option::is_some);
        return Err(if filled { Reason::UnknownParam } else { Reason::UnknownSlot });
    }
    let slot = instrument.slots.get_mut(index).and_then(Option::as_mut);
    slot.ok_or(Reason::UnknownSlot)?.target = target;
    Ok(())
}

pub(crate) fn settle(instrument: &mut Instrument) {
    let source = module(&instrument.source.module);
    for index in 0..instrument.slots.len() {
        let Some(slot) = instrument.slots.get(index).and_then(Option::as_ref) else { continue };
        if can_aim(index, slot.target, &instrument.slots, source) {
            continue;
        }
        let kind = slot.kind;
        if let Some(place) = instrument.slots.get_mut(index) {
            *place = Some(fresh(kind, source));
        }
    }
}

fn slot_name(index: usize, slot: &ModSlot) -> String {
    format!("{} {}", kind_name(slot.kind), index + 1)
}

fn target_view(
    target: ModTarget,
    slots: &Slots,
    source: Option<&'static Descriptor>,
) -> Option<TargetView> {
    let param = aimed_at(target, slots, source)?;
    let owner = match target {
        ModTarget::Source { .. } => source?.name.to_owned(),
        ModTarget::Shell { .. } => SHELL.name.to_owned(),
        ModTarget::Slot { slot, .. } => {
            let index = usize::from(slot);
            slot_name(index, slots.get(index)?.as_ref()?)
        }
    };
    Some(TargetView { target, name: param.name.to_owned(), owner })
}

fn targets(index: usize, slots: &Slots, source: Option<&'static Descriptor>) -> Vec<TargetView> {
    let of_source = source
        .into_iter()
        .flat_map(continuous)
        .map(|param| ModTarget::Source { param: param.id.into() });
    let of_shell = continuous(&SHELL).map(|param| ModTarget::Shell { param: param.id.into() });
    let others = slots.iter().zip(0_u8..).filter(move |(_, slot)| usize::from(*slot) != index);
    let of_slots = others.filter_map(|(other, slot)| Some((other.as_ref()?, slot))).flat_map(
        |(other, slot)| {
            continuous(descriptor(other.kind))
                .map(move |param| ModTarget::Slot { slot, param: param.id.into() })
        },
    );
    of_source
        .chain(of_shell)
        .chain(of_slots)
        .filter_map(|target| target_view(target, slots, source))
        .collect()
}

pub(crate) fn views(instrument: &Instrument) -> Vec<Option<SlotView>> {
    let source = module(&instrument.source.module);
    let slots = &instrument.slots;
    let view = |(index, slot): (usize, &ModSlot)| SlotView {
        kind: slot.kind,
        name: slot_name(index, slot),
        target: target_view(slot.target, slots, source),
        params: crate::view::param_values(descriptor(slot.kind), &slot.params),
        targets: targets(index, slots, source),
    };
    slots
        .iter()
        .enumerate()
        .map(|(index, slot)| slot.as_ref().map(|slot| view((index, slot))))
        .collect()
}

fn lock_fits(instrument: Option<&Instrument>, lock: &Lock) -> bool {
    let ParamTarget::ModSlot { slot } = lock.target else { return true };
    let filled =
        instrument.and_then(|instrument| instrument.slots.get(usize::from(slot))?.as_ref());
    filled.is_some_and(|slot| {
        descriptor(slot.kind).params.iter().any(|known| ParamId::from(known.id) == lock.param)
    })
}

pub(crate) fn repair(project: &mut Project) {
    for instrument in &mut project.instruments {
        let mut settled = Instrument::clone(instrument);
        settle(&mut settled);
        if settled != **instrument {
            *instrument = Arc::new(settled);
        }
    }
    let Project { patterns, tracks, clips, instruments, .. } = project;
    for pattern in patterns.iter() {
        for (clip, track) in pattern.clips.iter().zip(tracks.iter()) {
            let Some(clip) = clip.and_then(|clip| clips.get_mut(clip.index())) else { continue };
            let playing = |lane: usize, step: &Step| {
                let id = step.instrument.or_else(|| track.instrument(lane))?;
                instruments.get(id.index()).map(AsRef::as_ref)
            };
            let fits = |lane: usize, step: &Step| {
                step.locks.iter().all(|lock| lock_fits(playing(lane, step), lock))
            };
            let lanes = clip.lanes.iter().enumerate();
            if lanes.clone().all(|(lane, steps)| steps.values().all(|step| fits(lane, step))) {
                continue;
            }
            for (lane, steps) in Arc::make_mut(clip).lanes.iter_mut().enumerate() {
                for step in steps.values_mut() {
                    let instrument = playing(lane, step);
                    step.locks.retain(|lock| lock_fits(instrument, lock));
                }
            }
        }
    }
}
