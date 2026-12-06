use std::collections::BTreeMap;
use std::sync::Arc;

use lp_engine::module;
use lp_model::{Fx, Lock, ParamTarget, Project, TrackId, TrackKind, limits};
use lp_module::Flags;

use crate::content::{Content, Preset};
use crate::edit::full;
use crate::protocol::{Action, ChainAddress, InsertAt, Limit, PresetId, Reason};

type Edit = Result<(), Reason>;

pub(crate) fn apply(content: &Content, project: &mut Project, action: &Action) -> Option<Edit> {
    Some(match *action {
        Action::AddInsert { chain, ref module } => add(content, project, chain, module),
        Action::RemoveInsert { chain, slot } => remove(project, chain, slot),
        Action::MoveInsert { chain, from, to } => reorder(project, chain, from, to),
        Action::SetInsertBypass { chain, slot, bypass } => {
            fx_mut(project, chain, slot).map(|fx| fx.bypass = bypass)
        }
        Action::SetInsertWet { chain, slot, wet, .. } => set_wet(project, chain, slot, wet),
        Action::SetInsertSidechain { chain, slot, source } => {
            set_sidechain(project, chain, slot, source)
        }
        Action::ApplyInsertPreset { chain, slot, ref preset } => {
            apply_preset(content, project, chain, slot, preset)
        }
        _ => return None,
    })
}

pub(crate) fn forget_source(project: &mut Project, source: TrackId) {
    let tracks = project.tracks.iter_mut().flat_map(|track| &mut track.inserts);
    let buses = project.buses.iter_mut().flat_map(|bus| &mut bus.inserts);
    for fx in tracks.chain(buses).chain(&mut project.master.inserts) {
        fx.sidechain = fx.sidechain.filter(|track| *track != source);
    }
}

fn used(project: &Project, track: TrackId) -> bool {
    project.track(track).is_some_and(|track| track.kind != TrackKind::Empty)
}

fn inserts_mut(project: &mut Project, chain: ChainAddress) -> Result<&mut Vec<Fx>, Reason> {
    match chain {
        ChainAddress::Track { track } => {
            let found = project.tracks.get_mut(track.index());
            let found = found.filter(|track| track.kind != TrackKind::Empty);
            Ok(&mut found.ok_or(Reason::UnknownTrack)?.inserts)
        }
        ChainAddress::Bus { bus } => {
            let found = project.buses.get_mut(usize::from(bus));
            Ok(&mut found.ok_or(Reason::UnknownBus)?.inserts)
        }
        ChainAddress::Master => Ok(&mut project.master.inserts),
    }
}

pub(crate) fn find(project: &Project, at: InsertAt) -> Result<&Fx, Reason> {
    let inserts = match at.chain {
        ChainAddress::Track { track } => {
            let found = project.track(track).filter(|track| track.kind != TrackKind::Empty);
            &found.ok_or(Reason::UnknownTrack)?.inserts
        }
        ChainAddress::Bus { bus } => {
            &project.buses.get(usize::from(bus)).ok_or(Reason::UnknownBus)?.inserts
        }
        ChainAddress::Master => &project.master.inserts,
    };
    inserts.get(usize::from(at.slot)).ok_or(Reason::UnknownInsert)
}

fn fx_mut(project: &mut Project, chain: ChainAddress, slot: u8) -> Result<&mut Fx, Reason> {
    inserts_mut(project, chain)?.get_mut(usize::from(slot)).ok_or(Reason::UnknownInsert)
}

fn balance(preset: &Preset, chain: ChainAddress) -> f32 {
    match chain {
        ChainAddress::Bus { .. } => 1.0,
        ChainAddress::Track { .. } | ChainAddress::Master => preset.wet,
    }
}

fn add(content: &Content, project: &mut Project, chain: ChainAddress, module: &str) -> Edit {
    let inserts = inserts_mut(project, chain)?;
    let preset = content.effect(module).ok_or(Reason::UnknownModule)?;
    if inserts.len() >= limits::INSERTS {
        return Err(full(Limit::Inserts));
    }
    let slot = inserts.len();
    inserts.push(Fx {
        module: preset.module.clone(),
        bypass: false,
        wet: balance(preset, chain),
        sidechain: None,
    });
    move_locks(project, chain, |locked| (usize::from(locked) != slot).then_some(locked));
    Ok(())
}

fn remove(project: &mut Project, chain: ChainAddress, slot: u8) -> Edit {
    fx_mut(project, chain, slot)?;
    inserts_mut(project, chain)?.remove(usize::from(slot));
    move_locks(project, chain, |locked| match locked.cmp(&slot) {
        std::cmp::Ordering::Less => Some(locked),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(locked - 1),
    });
    Ok(())
}

fn reorder(project: &mut Project, chain: ChainAddress, from: u8, to: u8) -> Edit {
    fx_mut(project, chain, from)?;
    fx_mut(project, chain, to)?;
    let inserts = inserts_mut(project, chain)?;
    let moved = inserts.remove(usize::from(from));
    inserts.insert(usize::from(to), moved);
    move_locks(project, chain, |locked| {
        Some(if locked == from {
            to
        } else if from < locked && locked <= to {
            locked - 1
        } else if to <= locked && locked < from {
            locked + 1
        } else {
            locked
        })
    });
    Ok(())
}

pub(crate) fn check_wet(
    project: &Project,
    chain: ChainAddress,
    slot: u8,
    wet: f32,
) -> Result<bool, Reason> {
    let mut trial = Project::clone(project);
    set_wet(&mut trial, chain, slot, wet)?;
    fx_mut(&mut trial, chain, slot).map(|fx| fx.bypass)
}

fn set_wet(project: &mut Project, chain: ChainAddress, slot: u8, wet: f32) -> Edit {
    if !(0.0..=1.0).contains(&wet) {
        return Err(Reason::OutOfRange);
    }
    fx_mut(project, chain, slot)?.wet = wet;
    Ok(())
}

fn set_sidechain(
    project: &mut Project,
    chain: ChainAddress,
    slot: u8,
    source: Option<TrackId>,
) -> Edit {
    if source.is_some_and(|track| !used(project, track)) {
        return Err(Reason::UnknownTrack);
    }
    let fx = fx_mut(project, chain, slot)?;
    let listens = module(&fx.module.module)
        .is_some_and(|descriptor| descriptor.flags.contains(Flags::SIDECHAIN));
    if !listens {
        return Err(Reason::NoSidechain);
    }
    fx.sidechain = source;
    Ok(())
}

fn apply_preset(
    content: &Content,
    project: &mut Project,
    chain: ChainAddress,
    slot: u8,
    preset: &PresetId,
) -> Edit {
    let preset = content.preset(preset).ok_or(Reason::UnknownPreset)?;
    let wet = balance(preset, chain);
    let fx = fx_mut(project, chain, slot)?;
    if fx.module.module != preset.module.module {
        return Err(Reason::UnknownPreset);
    }
    fx.module = preset.module.clone();
    fx.wet = wet;
    Ok(())
}

fn move_locks(project: &mut Project, chain: ChainAddress, place: impl Fn(u8) -> Option<u8>) {
    let moved = |target: ParamTarget| match (target, chain) {
        (ParamTarget::Insert { slot }, ChainAddress::Track { .. }) => {
            Some(place(slot).map(|slot| ParamTarget::Insert { slot }))
        }
        (ParamTarget::BusInsert { bus, slot }, ChainAddress::Bus { bus: edited })
            if bus == edited =>
        {
            Some(place(slot).map(|slot| ParamTarget::BusInsert { bus, slot }))
        }
        (ParamTarget::MasterInsert { slot }, ChainAddress::Master) => {
            Some(place(slot).map(|slot| ParamTarget::MasterInsert { slot }))
        }
        _ => None,
    };
    let Project { patterns, clips, .. } = project;
    for (index, clip) in clips.iter_mut().enumerate() {
        let concerned = match chain {
            ChainAddress::Track { track } => patterns.iter().any(|pattern| {
                let played = pattern.clips.get(track.index()).copied().flatten();
                played.is_some_and(|played| played.index() == index)
            }),
            ChainAddress::Bus { .. } | ChainAddress::Master => true,
        };
        let touched = |lock: &Lock| moved(lock.target).is_some();
        let mut steps = clip.lanes.iter().flat_map(BTreeMap::values);
        if !concerned || !steps.any(|step| step.locks.iter().any(touched)) {
            continue;
        }
        let lanes = &mut Arc::make_mut(clip).lanes;
        for step in lanes.iter_mut().flat_map(BTreeMap::values_mut) {
            step.locks.retain_mut(|lock| match moved(lock.target) {
                None => true,
                Some(None) => false,
                Some(Some(target)) => {
                    lock.target = target;
                    true
                }
            });
        }
    }
}
