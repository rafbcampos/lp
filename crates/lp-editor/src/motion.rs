use lp_engine::command::ParamPlace;
use lp_model::{Clip, ParamTarget, Project, TrackId, TrackKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Aim {
    pub(crate) track: TrackId,
    pub(crate) lane: Option<usize>,
    pub(crate) target: ParamTarget,
}

fn playing(doc: &Project, focus: Option<TrackId>, instrument: u16) -> Option<(TrackId, usize)> {
    let lane_of = |track: TrackId| {
        let lanes = match &doc.track(track)?.kind {
            TrackKind::Empty => 0,
            TrackKind::Melodic { .. } | TrackKind::Chords { .. } => 1,
            TrackKind::Kit { rows } => rows.len(),
        };
        let uses = |lane: &usize| {
            doc.track(track)
                .and_then(|track| track.instrument(*lane))
                .is_some_and(|id| id.0 == instrument)
        };
        (0..lanes).find(uses).map(|lane| (track, lane))
    };
    let others = (0..doc.tracks.len()).filter_map(TrackId::from_index);
    focus.into_iter().chain(others).find_map(lane_of)
}

pub(crate) fn aim(doc: &Project, focus: Option<TrackId>, place: ParamPlace) -> Option<Aim> {
    let on_sound = |instrument: u16, target: ParamTarget| {
        let (track, lane) = playing(doc, focus, instrument)?;
        Some(Aim { track, lane: Some(lane), target })
    };
    let on_track = |track: u8, target: ParamTarget| {
        let track = TrackId(track);
        doc.track(track).filter(|track| track.kind != TrackKind::Empty).map(|_| Aim {
            track,
            lane: None,
            target,
        })
    };
    match place {
        ParamPlace::InstrumentSource(instrument) => on_sound(instrument.0, ParamTarget::Source),
        ParamPlace::InstrumentShell(instrument) => on_sound(instrument.0, ParamTarget::Shell),
        ParamPlace::InstrumentSlot(instrument, slot) => {
            on_sound(instrument.0, ParamTarget::ModSlot { slot: slot.0 })
        }
        ParamPlace::TrackMix(track) => on_track(track.0, ParamTarget::TrackMix),
        ParamPlace::TrackEq(track) => on_track(track.0, ParamTarget::TrackEq),
        ParamPlace::TrackInsert(track, slot) => {
            on_track(track.0, ParamTarget::Insert { slot: slot.0 })
        }
        ParamPlace::BusInsert(bus, slot) => {
            on_track(focus?.0, ParamTarget::BusInsert { bus: bus.0, slot: slot.0 })
        }
        ParamPlace::MasterInsert(slot) => {
            on_track(focus?.0, ParamTarget::MasterInsert { slot: slot.0 })
        }
        ParamPlace::KitRowMix(..) | ParamPlace::BusEq(_) | ParamPlace::MasterEq => None,
    }
}

pub(crate) fn step_in_force(clip: &Clip, lane: Option<usize>, ticks: u32) -> Option<(usize, u16)> {
    let step_ticks = u32::from(clip.step.ticks());
    let lanes =
        clip.lanes.iter().enumerate().filter(|(index, _)| lane.is_none_or(|lane| lane == *index));
    let steps = lanes.flat_map(|(lane, steps)| steps.keys().map(move |step| (lane, *step)));
    let reached = |(_, step): &(usize, u16)| u32::from(*step) * step_ticks <= ticks;
    let latest =
        |steps: &mut dyn Iterator<Item = (usize, u16)>| steps.max_by_key(|(_, step)| *step);
    latest(&mut steps.clone().filter(reached)).or_else(|| latest(&mut steps.clone()))
}
