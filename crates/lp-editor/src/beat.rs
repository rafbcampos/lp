use std::collections::BTreeMap;

use lp_model::{
    Clip, Note, Pattern, Project, Step, StepCommand, StepDiv, TrackId, TrackKind, limits,
};

use crate::content::{Content, KIT_PITCH};
use crate::edit::{Edit, Selection, push_pattern};
use crate::library::{Hit, Lane, PatternTemplate};
use crate::patterns;
use crate::protocol::{Reason, TemplateId};
use crate::roles::rows_playing;

type Steps = BTreeMap<u16, Step>;

fn hit(one: &Hit, grid: StepDiv) -> Step {
    let mut step = Step::new(vec![Note {
        pitch: KIT_PITCH,
        velocity: one.velocity,
        gate_ticks: u32::from(grid.ticks()),
        offset_ticks: one.offset_ticks,
    }]);
    step.commands.extend(
        one.retrig.map(|roll| StepCommand::Retrig { count: roll.count, velocity_ramp: roll.ramp }),
    );
    step
}

fn row_for(
    content: &Content,
    project: &Project,
    track: TrackId,
    template: &PatternTemplate,
    index: usize,
) -> Option<usize> {
    let lane: &Lane = template.lanes.get(index)?;
    let rows = rows_playing(content, project, track);
    let earlier = template.lanes.iter().take(index).filter(|other| other.role == lane.role).count();
    let nth = |role| rows.iter().enumerate().filter(|(_, row)| **row == role).nth(earlier);
    let wanted = nth(lane.role).or_else(|| lane.role.stand_in().and_then(nth));
    wanted.map(|(row, _)| row)
}

fn lanes(
    content: &Content,
    project: &Project,
    track: TrackId,
    template: &PatternTemplate,
) -> Vec<Steps> {
    let count = rows_playing(content, project, track).len();
    let mut lanes = vec![BTreeMap::new(); count];
    for (index, lane) in template.lanes.iter().enumerate() {
        let row = row_for(content, project, track, template, index);
        if let Some(place) = row.and_then(|row| lanes.get_mut(row)) {
            place.extend(lane.hits.iter().map(|one| (one.step, hit(one, template.grid))));
        }
    }
    lanes
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placement {
    InPlace,
    InPlaceInItsMeter,
    NewPattern,
}

fn holds_steps(project: &Project, clip: Option<lp_model::ClipId>) -> bool {
    clip.and_then(|id| project.clip(id))
        .is_some_and(|clip| clip.lanes.iter().any(|lane| !lane.is_empty()))
}

pub(crate) fn meter_open(project: &Project, pattern: &Pattern, track: TrackId) -> bool {
    let others = pattern.clips.iter().enumerate().filter(|(at, _)| *at != track.index());
    pattern.chords.is_empty() && !others.into_iter().any(|(_, clip)| holds_steps(project, *clip))
}

fn loop_bars(template: &PatternTemplate) -> Option<u8> {
    let ticks = u32::from(template.steps) * u32::from(template.grid.ticks());
    u8::try_from(ticks / template.meter.bar_ticks().max(1)).ok()
}

fn placement(
    project: &Project,
    pattern: &Pattern,
    track: TrackId,
    template: &PatternTemplate,
) -> Placement {
    let bars = loop_bars(template).unwrap_or(u8::MAX);
    let replacing = Some((track, template.grid));
    if pattern.meter == template.meter {
        if patterns::fits_with(project, pattern, pattern.bars.max(bars), replacing) {
            return Placement::InPlace;
        }
    } else if meter_open(project, pattern, track) {
        let changed = Pattern { meter: template.meter.clone(), ..Pattern::clone(pattern) };
        if patterns::fits_with(project, &changed, bars, replacing) {
            return Placement::InPlaceInItsMeter;
        }
    }
    Placement::NewPattern
}

fn chord_steps(template: &PatternTemplate) -> Result<u16, Reason> {
    let ticks = u32::from(template.steps) * u32::from(template.grid.ticks());
    let steps = ticks / u32::from(lp_model::ChordEvent::STEP.ticks());
    u16::try_from(steps).map_err(|_| Reason::OutOfRange)
}

pub(crate) fn apply(
    content: &Content,
    project: &mut Project,
    selection: &mut Selection,
    template: &TemplateId,
    track: TrackId,
) -> Edit {
    let template = content.template(template).ok_or(Reason::UnknownTemplate)?;
    let kind = &project.track(track).ok_or(Reason::UnknownTrack)?.kind;
    if !matches!(kind, TrackKind::Kit { .. }) {
        return Err(Reason::WrongTrackKind);
    }
    let pattern = project.pattern(selection.pattern).ok_or(Reason::UnknownPattern)?;
    let bars = loop_bars(template).ok_or(Reason::OutOfRange)?;
    match placement(project, pattern, track, template) {
        Placement::InPlace => {}
        Placement::InPlaceInItsMeter => {
            let own = patterns::pattern_mut(project, selection.pattern)?;
            own.meter = template.meter.clone();
            own.bars = bars;
        }
        Placement::NewPattern => {
            let fresh = Pattern {
                name: String::new(),
                meter: template.meter.clone(),
                bars,
                swing: template.swing,
                key: None,
                chords: Vec::new(),
                clips: [None; limits::TRACKS],
            };
            push_pattern(project, selection, fresh)?;
        }
    }
    let id = selection.pattern;
    let silent = project.clips.iter().all(|clip| clip.lanes.iter().all(BTreeMap::is_empty));
    if silent {
        let [slowest, fastest] = template.tempo_range_cbpm;
        project.tempo_cbpm = project.tempo_cbpm.clamp(slowest, fastest);
    }
    let steps = chord_steps(template)?;
    patterns::lengthen_with(project, id, steps, Some((track, template.grid)))?;
    let lanes = lanes(content, project, track, template);
    let pattern = project.pattern(id).ok_or(Reason::UnknownPattern)?;
    let whole = pattern.chord_steps() == u32::from(steps);
    let length = (!whole).then_some(template.steps);
    let clip = Clip { step: template.grid, length, lanes };
    patterns::put_part(project, id, track, clip)?;
    patterns::pattern_mut(project, id)?.swing = template.swing;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_loop_fits_the_kit_of_a_new_song_with_each_part_on_a_row_of_its_own() {
        let content = Content::load();
        let song = content.new_song();
        let kit = TrackId(0);
        let rows = rows_playing(&content, &song, kit);
        for template in content.templates() {
            let mut taken = Vec::new();
            for (index, lane) in template.lanes.iter().enumerate() {
                let row = row_for(&content, &song, kit, template, index);
                let Some(row) = row else {
                    panic!("{:?} has no row for {:?}", template.id, lane.role)
                };
                let played = rows.get(row).copied();
                let fitting = played == Some(lane.role) || played == lane.role.stand_in();
                assert!(fitting, "{:?}: {:?} lands on {played:?}", template.id, lane.role);
                assert!(!taken.contains(&row), "{:?}: two parts share row {row}", template.id);
                taken.push(row);
            }
            let written = lanes(&content, &song, kit, template);
            let count: usize = written.iter().map(BTreeMap::len).sum();
            let authored: usize = template.lanes.iter().map(|lane| lane.hits.len()).sum();
            assert_eq!(count, authored, "{:?} loses hits", template.id);
            for (lane, row) in template.lanes.iter().zip(&taken) {
                for one in &lane.hits {
                    let step = written.get(*row).and_then(|steps| steps.get(&one.step));
                    let note = step.and_then(|step| step.notes.first());
                    let shape = note.map(|note| (note.velocity, note.offset_ticks));
                    assert_eq!(shape, Some((one.velocity, one.offset_ticks)), "{:?}", template.id);
                    let rolls = one.retrig.map(|roll| StepCommand::Retrig {
                        count: roll.count,
                        velocity_ramp: roll.ramp,
                    });
                    let commands = step.map_or_else(Vec::new, |step| step.commands.clone());
                    assert_eq!(commands, Vec::from_iter(rolls), "{:?}", template.id);
                }
            }
        }
    }

    #[test]
    fn the_bank_holds_loops_the_sixteenth_grid_in_four_could_not_say() {
        let content = Content::load();
        let templates = content.templates();
        let four = lp_model::Meter::four_four();
        let hits =
            || templates.iter().flat_map(|template| &template.lanes).flat_map(|lane| &lane.hits);
        assert!(templates.iter().any(|template| template.meter.numerator == 12));
        assert!(templates.iter().any(|template| template.meter.numerator == 2));
        assert!(templates.iter().filter(|template| template.meter != four).count() >= 8);
        assert!(templates.iter().any(|template| template.grid == StepDiv::SixteenthTriplet));
        assert!(templates.iter().any(|template| template.grid == StepDiv::EighthTriplet));
        assert!(hits().any(|hit| hit.offset_ticks < 0) && hits().any(|hit| hit.offset_ticks > 0));
        let rolls: Vec<u8> = hits().filter_map(|hit| hit.retrig).map(|roll| roll.count).collect();
        assert!([2, 3, 4, 6].iter().all(|count| rolls.contains(count)), "{rolls:?}");
    }
}
