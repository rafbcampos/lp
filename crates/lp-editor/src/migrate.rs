use std::sync::Arc;

use lp_model::{
    Clip, Fx, InstrumentId, Line, Lock, LockMode, ModuleRef, ParamId, ParamTarget, Project, Step,
    Track, TrackKind,
};

use crate::content::Content;
use lp_module::{Descriptor, NewerVersion, StoredValues};

use crate::diff::Params;

type Versions<'a> = dyn Fn(&ModuleRef) -> Option<(&'static Descriptor, u16)> + 'a;

struct Stored<'a>(&'a mut Params);

impl StoredValues for Stored<'_> {
    fn get(&self, id: lp_module::ParamId) -> Option<f32> {
        self.0.get(&id.into()).copied()
    }

    fn set(&mut self, id: lp_module::ParamId, value: f32) {
        self.0.insert(id.into(), value);
    }

    fn remove(&mut self, id: lp_module::ParamId) {
        self.0.remove(&ParamId::from(id));
    }
}

pub(crate) fn lines(content: &Content, doc: Arc<Project>) -> Arc<Project> {
    let named = |track: &Track| match track.kind {
        TrackKind::Melodic { instrument, line: None } => {
            doc.instrument(instrument).and_then(|instrument| content.line_of(instrument))
        }
        TrackKind::Empty
        | TrackKind::Melodic { line: Some(_), .. }
        | TrackKind::Kit { .. }
        | TrackKind::Chords { .. } => None,
    };
    let found: Vec<(usize, Line)> = doc
        .tracks
        .iter()
        .enumerate()
        .filter_map(|(index, track)| named(track).map(|line| (index, line)))
        .collect();
    if found.is_empty() {
        return doc;
    }
    let mut project = Project::clone(&doc);
    for (index, named) in found {
        if let Some(TrackKind::Melodic { line, .. }) =
            project.tracks.get_mut(index).map(|track| &mut track.kind)
        {
            *line = Some(named);
        }
    }
    Arc::new(project)
}

pub(crate) fn modules(
    project: &mut Project,
    lookup: impl Fn(&str) -> Option<&'static Descriptor>,
) -> Result<(), String> {
    let outdated = |module: &ModuleRef| {
        let descriptor = lookup(&module.module)?;
        (module.version != descriptor.version).then_some((descriptor, module.version))
    };
    locks(project, &outdated)?;
    for instrument in &mut project.instruments {
        if outdated(&instrument.source).is_some() {
            module(&mut Arc::make_mut(instrument).source, &outdated)?;
        }
    }
    let tracks = project.tracks.iter_mut().flat_map(|track| &mut track.inserts);
    let buses = project.buses.iter_mut().flat_map(|bus| &mut bus.inserts);
    for fx in tracks.chain(buses).chain(&mut project.master.inserts) {
        module(&mut fx.module, &outdated)?;
    }
    Ok(())
}

fn module(module: &mut ModuleRef, outdated: &Versions) -> Result<(), String> {
    let Some((descriptor, from)) = outdated(module) else { return Ok(()) };
    descriptor
        .migrate(from, &mut Stored(&mut module.params))
        .map_err(|NewerVersion| module.module.clone())?;
    module.version = descriptor.version;
    Ok(())
}

fn locks(project: &mut Project, outdated: &Versions) -> Result<(), String> {
    for index in 0..project.clips.len() {
        let Some(clip) = project.clips.get(index).cloned() else { break };
        let Some(track) = track_playing(project, index) else { continue };
        let migrated = clip_locks(project, track, &clip, outdated)?;
        if let Some(slot) = project.clips.get_mut(index)
            && migrated != *clip
        {
            *slot = Arc::new(migrated);
        }
    }
    Ok(())
}

fn track_playing(project: &Project, clip: usize) -> Option<&Track> {
    project
        .patterns
        .iter()
        .flat_map(|pattern| pattern.clips.iter().zip(&project.tracks))
        .find(|(used, _)| used.is_some_and(|used| used.index() == clip))
        .map(|(_, track)| track)
}

fn clip_locks(
    project: &Project,
    track: &Track,
    clip: &Clip,
    outdated: &Versions,
) -> Result<Clip, String> {
    let mut clip = clip.clone();
    for (lane, steps) in clip.lanes.iter_mut().enumerate() {
        for step in steps.values_mut() {
            let instrument = step.instrument.or_else(|| track.instrument(lane));
            step_locks(project, track, instrument, step, outdated)?;
        }
    }
    Ok(clip)
}

fn step_locks(
    project: &Project,
    track: &Track,
    instrument: Option<InstrumentId>,
    step: &mut Step,
    outdated: &Versions,
) -> Result<(), String> {
    let mut kept = Vec::with_capacity(step.locks.len());
    for lock in &step.locks {
        let locked = locked_module(project, track, instrument, lock.target);
        let Some((module, (descriptor, from))) =
            locked.and_then(|module| Some((module, outdated(module)?)))
        else {
            kept.push(*lock);
            continue;
        };
        let migrate = |mut values: Params| {
            descriptor
                .migrate(from, &mut Stored(&mut values))
                .map(|()| values)
                .map_err(|NewerVersion| module.module.clone())
        };
        let alone = migrate(Params::from([(lock.param, lock.value)]))?;
        let mut held = module.params.clone();
        let absolute = step.locks.iter().filter(|other| other.mode == LockMode::Absolute);
        held.extend(
            absolute
                .filter(|other| other.target == lock.target)
                .map(|other| (other.param, other.value)),
        );
        kept.extend(migrated_lock(*lock, &alone, &migrate(held)?));
    }
    step.locks = kept;
    Ok(())
}

fn migrated_lock(lock: Lock, alone: &Params, in_place: &Params) -> Option<Lock> {
    let same = alone.get_key_value(&lock.param);
    let (param, value) = same.or_else(|| alone.first_key_value())?;
    let value = match lock.mode {
        LockMode::Absolute => in_place.get(param).unwrap_or(value),
        LockMode::Relative => &lock.value,
    };
    Some(Lock { param: *param, value: *value, ..lock })
}

fn locked_module<'a>(
    project: &'a Project,
    track: &'a Track,
    instrument: Option<InstrumentId>,
    target: ParamTarget,
) -> Option<&'a ModuleRef> {
    let effect = |inserts: &'a [Fx], slot: u8| inserts.get(usize::from(slot)).map(|fx| &fx.module);
    match target {
        ParamTarget::Source => {
            instrument.and_then(|id| project.instrument(id)).map(|known| &known.source)
        }
        ParamTarget::Insert { slot } => effect(&track.inserts, slot),
        ParamTarget::BusInsert { bus, slot } => {
            project.buses.get(usize::from(bus)).and_then(|bus| effect(&bus.inserts, slot))
        }
        ParamTarget::MasterInsert { slot } => effect(&project.master.inserts, slot),
        ParamTarget::Shell
        | ParamTarget::ModSlot { .. }
        | ParamTarget::TrackMix
        | ParamTarget::TrackEq => None,
    }
}

#[cfg(test)]
mod tests {
    use lp_model::from_json;
    use lp_module::{Flags, Kind, Migration};
    use std::collections::BTreeMap;

    use super::*;

    const OLD: lp_module::ParamId = lp_module::ParamId(0);
    const NEW: lp_module::ParamId = lp_module::ParamId(7);

    fn halve(values: &mut dyn StoredValues) {
        if let Some(value) = values.get(OLD) {
            values.set(OLD, value / 2.0);
        }
    }

    fn rename(values: &mut dyn StoredValues) {
        if let Some(value) = values.get(OLD) {
            values.set(NEW, value);
            values.remove(OLD);
        }
    }

    const fn descriptor(id: &'static str, kind: Kind) -> Descriptor {
        Descriptor {
            id,
            name: id,
            kind,
            version: 3,
            teaches: "",
            flags: Flags::NONE,
            gain: 1.0,
            cost: lp_module::Cost::Light,
            pages: &[],
            params: &[],
            migrations: &[
                Migration { from: 1, apply: halve },
                Migration { from: 2, apply: rename },
            ],
        }
    }

    static SOURCE: Descriptor = descriptor("lp.drum", Kind::Source);
    static EFFECT: Descriptor = descriptor("future.effect", Kind::Effect);

    fn lookup(id: &str) -> Option<&'static Descriptor> {
        [&SOURCE, &EFFECT].into_iter().find(|descriptor| descriptor.id == id)
    }

    fn lock(target: ParamTarget, param: u16, mode: LockMode) -> Lock {
        Lock { target, param: ParamId(param), value: 0.8, mode, ramp: true, random: 0.0 }
    }

    fn project() -> Project {
        let fixture = include_bytes!("../../lp-model/tests/fixtures/project-v1.json");
        let mut project = from_json(fixture).expect("the fixture loads");
        project.tracks[1].inserts.clear();
        Arc::make_mut(&mut project.instruments[0]).source.params =
            BTreeMap::from([(ParamId(0), 0.5), (ParamId(2), 0.25)]);
        project
    }

    fn effect(version: u16) -> Fx {
        let params = BTreeMap::from([(ParamId(0), 0.6)]);
        Fx {
            module: ModuleRef { module: "future.effect".to_owned(), version, params },
            bypass: false,
            wet: 1.0,
            sidechain: None,
        }
    }

    #[test]
    fn older_values_go_through_every_later_step_wherever_the_module_is_used() {
        let mut project = project();
        project.tracks[1].inserts = vec![effect(1)];
        project.buses[1].inserts = vec![effect(2)];
        project.master.inserts = vec![effect(3)];
        assert_eq!(modules(&mut project, lookup), Ok(()));
        let source = &project.instruments[0].source;
        assert_eq!(source.version, 3);
        assert_eq!(source.params, BTreeMap::from([(ParamId(2), 0.25), (ParamId(7), 0.25)]));
        let params = |fx: &Fx| (fx.module.version, fx.module.params.clone());
        let at = |id, value| (3, BTreeMap::from([(ParamId(id), value)]));
        assert_eq!(params(&project.tracks[1].inserts[0]), at(7, 0.3));
        assert_eq!(params(&project.buses[1].inserts[0]), at(7, 0.6));
        assert_eq!(params(&project.master.inserts[0]), at(0, 0.6));
    }

    #[test]
    fn locks_follow_the_parameters_they_lock() {
        let mut project = project();
        project.buses[1].inserts = vec![effect(1)];
        let clip = Arc::make_mut(&mut project.clips[0]);
        let step = clip.lanes[0].get_mut(&0).expect("a step");
        step.locks = vec![
            lock(ParamTarget::Source, 0, LockMode::Absolute),
            lock(ParamTarget::Shell, 0, LockMode::Absolute),
            lock(ParamTarget::BusInsert { bus: 1, slot: 0 }, 0, LockMode::Absolute),
        ];
        assert_eq!(modules(&mut project, lookup), Ok(()));
        let locks: Vec<(ParamTarget, u16, f32)> = project.clips[0].lanes[0][&0]
            .locks
            .iter()
            .map(|lock| (lock.target, lock.param.0, lock.value))
            .collect();
        assert_eq!(
            locks,
            [
                (ParamTarget::Source, 7, 0.4),
                (ParamTarget::Shell, 0, 0.8),
                (ParamTarget::BusInsert { bus: 1, slot: 0 }, 7, 0.4),
            ]
        );
    }

    #[test]
    fn a_step_playing_its_own_instrument_is_migrated_for_that_instrument() {
        let mut project = project();
        let clip = Arc::make_mut(&mut project.clips[1]);
        let mut step = Step::new(clip.lanes[0][&3].notes.clone());
        step.instrument = Some(InstrumentId(0));
        step.locks = vec![lock(ParamTarget::Source, 0, LockMode::Absolute)];
        clip.lanes[0].insert(0, step);
        assert_eq!(modules(&mut project, lookup), Ok(()));
        let migrated = &project.clips[1].lanes[0][&0].locks[0];
        assert_eq!((migrated.param, migrated.value), (ParamId(7), 0.4));
    }

    const MODEL: lp_module::ParamId = lp_module::ParamId(1);
    const ROUGHNESS: lp_module::ParamId = lp_module::ParamId(3);

    fn silence_roughness_where_the_model_had_none(values: &mut dyn StoredValues) {
        if values.get(MODEL).is_some_and(|model| model > 0.5) && values.get(ROUGHNESS).is_some() {
            values.set(ROUGHNESS, 0.0);
        }
    }

    static MODELLED: Descriptor = Descriptor {
        version: 2,
        migrations: &[Migration { from: 1, apply: silence_roughness_where_the_model_had_none }],
        ..descriptor("lp.modelled", Kind::Source)
    };

    #[test]
    fn a_lock_is_migrated_knowing_the_values_its_instrument_and_its_step_hold() {
        let mut project = project();
        let source = &mut Arc::make_mut(&mut project.instruments[0]).source;
        source.module = "lp.modelled".to_owned();
        source.version = 1;
        source.params = BTreeMap::from([(ParamId(1), 0.9), (ParamId(3), 0.4)]);
        let clip = Arc::make_mut(&mut project.clips[0]);
        let first = clip.lanes[0].get_mut(&0).expect("a step");
        first.locks = vec![lock(ParamTarget::Source, 3, LockMode::Absolute)];
        let mut second = first.clone();
        second.locks.push(Lock { param: ParamId(1), value: 0.1, ..second.locks[0] });
        clip.lanes[0].insert(1, second);
        let lookup = |id: &str| [&MODELLED].into_iter().find(|known| known.id == id);
        assert_eq!(modules(&mut project, lookup), Ok(()));
        let value = |step: u16| project.clips[0].lanes[0][&step].locks[0].value;
        assert!(value(0).abs() < 1.0e-6, "the instrument's model had no roughness");
        assert!((value(1) - 0.8).abs() < 1.0e-6, "the step's own model had it");
    }

    #[test]
    fn a_newer_module_is_refused_by_name_and_an_unknown_one_kept_as_it_is() {
        let mut unknown = project();
        let before = unknown.instruments[1].clone();
        assert_eq!(modules(&mut unknown, lookup), Ok(()));
        assert_eq!(unknown.instruments[1], before);
        let mut newer = project();
        newer.master.inserts = vec![effect(4)];
        assert_eq!(modules(&mut newer, lookup), Err("future.effect".to_owned()));
    }
}
