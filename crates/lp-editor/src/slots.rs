use std::collections::BTreeMap;
use std::sync::Arc;

use lp_model::{Clip, ClipId, Instrument, InstrumentId, Project, Track, limits};

pub(crate) fn free_clip(project: &Project) -> Option<ClipId> {
    let used = |id: &ClipId| project.patterns.iter().any(|p| p.clips.contains(&Some(*id)));
    (0..limits::CLIPS)
        .filter_map(ClipId::from_index)
        .find(|id| id.index() >= project.clips.len() || !used(id))
}

pub(crate) fn put_clip(project: &mut Project, id: ClipId, clip: Clip) {
    put(&mut project.clips, id.index(), clip);
}

fn instruments_played(project: &Project) -> impl Iterator<Item = InstrumentId> + '_ {
    let lanes = project.tracks.iter().flat_map(Track::instruments);
    let steps = project
        .clips
        .iter()
        .flat_map(|clip| &clip.lanes)
        .flat_map(BTreeMap::values)
        .filter_map(|step| step.instrument);
    lanes.chain(steps)
}

pub(crate) fn instrument_is_played(project: &Project, id: InstrumentId) -> bool {
    instruments_played(project).any(|played| played == id)
}

pub(crate) fn free_instrument(project: &Project) -> Option<InstrumentId> {
    let mut used = [false; limits::INSTRUMENTS];
    for id in instruments_played(project) {
        if let Some(slot) = used.get_mut(id.index()) {
            *slot = true;
        }
    }
    used.iter()
        .enumerate()
        .find(|(index, used)| *index >= project.instruments.len() || !**used)
        .and_then(|(index, _)| InstrumentId::from_index(index))
}

pub(crate) fn put_instrument(project: &mut Project, id: InstrumentId, instrument: Instrument) {
    put(&mut project.instruments, id.index(), instrument);
}

fn put<T>(list: &mut Vec<Arc<T>>, index: usize, value: T) {
    match list.get_mut(index) {
        Some(slot) => *slot = Arc::new(value),
        None => list.push(Arc::new(value)),
    }
}

#[cfg(test)]
mod tests {
    use lp_model::{TrackKind, from_json};

    use super::*;

    #[test]
    fn unused_slots_are_reused_before_the_lists_grow() {
        let fixture = include_bytes!("../../lp-model/tests/fixtures/project-v1.json");
        let mut project = from_json(fixture).expect("the fixture loads");
        assert_eq!(free_clip(&project), Some(ClipId(2)));
        assert_eq!(free_instrument(&project), Some(InstrumentId(2)));
        Arc::make_mut(&mut project.patterns[0]).clips[0] = None;
        assert_eq!(free_clip(&project), Some(ClipId(0)));
        project.tracks[1].kind = TrackKind::Empty;
        assert_eq!(free_instrument(&project), Some(InstrumentId(1)));
        project.tracks[0].kind = TrackKind::Empty;
        assert_eq!(
            free_instrument(&project),
            Some(InstrumentId(1)),
            "a step still plays instrument 0"
        );
    }
}
