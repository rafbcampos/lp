use std::sync::Arc;

use lp_editor::protocol::{Action, Event, LoopGroup, Reason, TemplateId};
use lp_engine::command::Command;
use lp_model::{Clip, Meter, PatternId, Project, RowId, StepDiv, TrackId, TrackKind, validate};

use crate::support::Rig;

const KIT: TrackId = TrackId(0);
const A: PatternId = PatternId(0);

fn new_song() -> Rig {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig.act(Action::NewSong);
    rig
}

fn doc(rig: &Rig) -> Arc<Project> {
    Arc::clone(rig.editor.project().expect("a song is open"))
}

fn kit_clip(project: &Project) -> Option<Arc<Clip>> {
    project.clip(project.patterns[A.index()].clips[KIT.index()]?).cloned()
}

fn drum_loops(rig: &mut Rig) -> Vec<LoopGroup> {
    rig.events(Action::Start)
        .into_iter()
        .find_map(|event| match event {
            Event::Catalog(catalog) => Some(catalog.drum_loops),
            _ => None,
        })
        .expect("the catalog is sent")
}

fn apply(template: &str) -> Action {
    Action::ApplyPatternTemplate { template: TemplateId(template.to_owned()), track: KIT }
}

#[test]
fn every_loop_in_the_menu_carries_the_hits_taking_it_writes() {
    let mut rig = new_song();
    let groups = drum_loops(&mut rig);
    let shown = groups
        .iter()
        .flat_map(|group| &group.loops)
        .find(|view| view.template == TemplateId("house/four-and-open".to_owned()))
        .expect("the loop is offered")
        .clone();
    assert_eq!(shown.steps, 32);
    let kicks: Vec<u16> = shown.lanes[0].iter().map(|hit| hit.step).collect();
    assert_eq!(kicks, [0, 4, 8, 12, 16, 20, 24, 28]);
    rig.act(Action::ApplyPatternTemplate { template: shown.template.clone(), track: KIT });
    let written = kit_clip(&doc(&rig)).expect("the loop was taken");
    let total: usize = shown.lanes.iter().map(Vec::len).sum();
    let hits: usize = written.lanes.iter().map(std::collections::BTreeMap::len).sum();
    assert_eq!(total, hits);
}

#[test]
fn every_loop_is_offered_by_genre_with_what_makes_it_work() {
    let mut rig = Rig::new();
    let groups = drum_loops(&mut rig);
    let genres: Vec<&str> = groups.iter().map(|group| group.genre.as_str()).collect();
    let every_genre_of_the_design = [
        "Acid",
        "Afrobeat",
        "Amapiano",
        "Bossa nova",
        "Breakbeat",
        "Disco",
        "Drum and bass",
        "Dub",
        "Electro",
        "Funk",
        "Hip-hop",
        "House",
        "Jungle",
        "Lo-fi",
        "Reggae",
        "Reggaeton",
        "Samba",
        "Synthwave",
        "Techno",
        "Trap",
        "UK garage",
    ];
    assert_eq!(genres, every_genre_of_the_design);
    for group in &groups {
        assert!(group.loops.len() >= 3, "{} has {} loops", group.genre, group.loops.len());
    }
    let loops: Vec<_> = groups.iter().flat_map(|group| &group.loops).collect();
    assert_eq!(loops.len(), 76);
    for known in loops {
        assert!(!known.name.is_empty() && !known.kind.is_empty(), "{known:?}");
        assert!(!known.why.trim().is_empty(), "{known:?}");
    }
}

#[test]
fn every_loop_writes_the_kit_of_a_new_song_and_of_a_saved_one() {
    let mut asking = Rig::new();
    let templates: Vec<TemplateId> = drum_loops(&mut asking)
        .into_iter()
        .flat_map(|group| group.loops)
        .map(|known| known.template)
        .collect();
    for template in templates {
        for start in [new_song, Rig::house] {
            let mut rig = start();
            let before = doc(&rig);
            let action = Action::ApplyPatternTemplate { template: template.clone(), track: KIT };
            assert_eq!(rig.rejection(action), None, "{template:?}");
            let after = doc(&rig);
            assert_eq!(validate(&after), Ok(()));
            let beat = kit_clip(&after).expect("a beat");
            assert!(beat.lanes.iter().filter(|lane| !lane.is_empty()).count() >= 2, "{template:?}");
            assert_eq!(after.tracks, before.tracks, "the loop fills the kit it is given");
            rig.act(Action::Undo);
            assert_eq!(doc(&rig), before, "one loop is one undo");
        }
    }
}

#[test]
fn a_loop_lands_on_the_rows_that_play_its_parts_and_brings_its_swing() {
    let mut rig = new_song();
    assert_eq!(rig.rejection(apply("house/deep-shuffle")), None);
    let project = doc(&rig);
    assert_eq!(project.patterns[0].swing.delay_ticks, 50);
    assert_eq!(project.patterns[0].bars, 2, "the pattern grows to hold the loop");
    let beat = kit_clip(&project).expect("a beat");
    let steps = |row: usize| beat.lanes[row].keys().copied().collect::<Vec<u16>>();
    assert_eq!(steps(0), [0, 3, 4, 8, 11, 12, 16, 19, 20, 24, 27, 28, 31]);
    assert!(steps(1).is_empty() && steps(2).is_empty(), "this loop has no snare or clap");
    assert!(!steps(5).is_empty() && !steps(6).is_empty(), "both percussion parts are heard");
}

#[test]
fn a_loop_into_a_silent_song_brings_the_tempo_it_is_played_at() {
    let mut rig = new_song();
    assert_eq!(doc(&rig).tempo_cbpm, 12_000);
    rig.act(apply("hip-hop/head-nod"));
    let slow = doc(&rig).tempo_cbpm;
    assert!(slow < 10_000, "{slow}");
    rig.act(apply("house/four-and-open"));
    assert_eq!(doc(&rig).tempo_cbpm, slow, "a song with steps keeps its tempo");
}

#[test]
fn a_taken_loop_is_ordinary_steps_that_edit_and_undo_one_by_one() {
    let mut rig = new_song();
    rig.act(apply("house/bare-bones"));
    let kick = |rig: &Rig| kit_clip(&doc(rig)).map(|clip| clip.lanes[0].len());
    assert_eq!(kick(&rig), Some(4));
    rig.act(Action::ClearStep { track: KIT, row: RowId(0), step: 4, gesture_id: None });
    assert_eq!(kick(&rig), Some(3));
    rig.act(Action::Undo);
    assert_eq!(kick(&rig), Some(4), "the undo takes back the step, not the loop");
    rig.act(Action::Undo);
    assert_eq!(kick(&rig), None, "the loop was one edit");
}

fn twelve_eight() -> Meter {
    Meter { numerator: 12, denominator: 8, grouping: vec![3, 3, 3, 3] }
}

fn current_pattern(rig: &mut Rig) -> PatternId {
    rig.events(Action::Start)
        .into_iter()
        .find_map(|event| match event {
            Event::ProjectMeta(meta) => Some(meta.current_pattern),
            _ => None,
        })
        .expect("the song is described")
}

fn holds_steps(project: &Project, clip: Option<lp_model::ClipId>) -> bool {
    clip.and_then(|id| project.clip(id))
        .is_some_and(|clip| clip.lanes.iter().any(|lane| !lane.is_empty()))
}

#[test]
fn a_loop_in_another_meter_sets_the_meter_and_grid_of_a_pattern_that_holds_nothing_else() {
    let mut rig = new_song();
    let before = doc(&rig);
    assert_eq!(before.patterns[A.index()].meter, Meter::four_four());
    assert_eq!(rig.rejection(apply("afrobeat/lagos")), None);
    let after = doc(&rig);
    assert_eq!(after.patterns.len(), before.patterns.len(), "the pattern is the one it was");
    let pattern = &after.patterns[A.index()];
    assert_eq!(pattern.meter, twelve_eight());
    assert_eq!(pattern.bars, 2);
    let beat = kit_clip(&after).expect("a beat");
    assert_eq!((beat.step, beat.length), (StepDiv::Sixteenth, None));
    assert_eq!(beat.steps_in(pattern), 48);
    assert_eq!(current_pattern(&mut rig), A);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before, "meter, grid, swing, length and steps come back as one undo");
}

#[test]
fn a_pattern_with_only_its_beat_takes_a_loop_of_any_meter_and_grid() {
    let mut rig = new_song();
    let waltz = Meter { numerator: 3, denominator: 4, grouping: vec![1, 1, 1] };
    rig.act(Action::NewPattern { meter: waltz, bars: 1 });
    let waltz_pattern = current_pattern(&mut rig);
    assert_eq!(rig.rejection(apply("house/bare-bones")), None);
    let after = doc(&rig);
    assert_eq!(after.patterns[waltz_pattern.index()].meter, Meter::four_four());
    assert_eq!(current_pattern(&mut rig), waltz_pattern);
    assert_eq!(rig.rejection(apply("samba/batucada")), None);
    let after = doc(&rig);
    let two = Meter { numerator: 2, denominator: 4, grouping: vec![1, 1] };
    assert_eq!(
        after.patterns[waltz_pattern.index()].meter,
        two,
        "the loop it replaced held nothing"
    );
}

#[test]
fn a_loop_in_another_meter_goes_into_a_new_pattern_beside_what_the_person_wrote() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    let written = &before.patterns[A.index()];
    let others = written.clips.iter().enumerate().filter(|(track, _)| *track != KIT.index());
    assert!(
        others.clone().any(|(_, clip)| holds_steps(&before, *clip)) || !written.chords.is_empty()
    );
    assert_eq!(rig.rejection(apply("afrobeat/lagos")), None);
    let after = doc(&rig);
    assert_eq!(after.patterns.len(), before.patterns.len() + 1);
    assert_eq!(
        after.patterns[..before.patterns.len()],
        before.patterns[..],
        "nothing written moves"
    );
    let new = PatternId::from_index(before.patterns.len()).expect("a pattern id");
    let pattern = &after.patterns[new.index()];
    assert_eq!(pattern.meter, twelve_eight());
    assert_eq!(pattern.chords, []);
    let clips: Vec<usize> =
        pattern.clips.iter().enumerate().filter(|(_, c)| c.is_some()).map(|(t, _)| t).collect();
    assert_eq!(clips, [KIT.index()], "the new pattern holds the loop alone");
    assert_eq!(current_pattern(&mut rig), new);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    assert_eq!(current_pattern(&mut rig), A);
}

#[test]
fn a_loop_on_another_grid_replaces_the_beat_and_leaves_the_rest_of_the_pattern() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    assert_eq!(rig.rejection(apply("trap/triplet-feel")), None);
    let after = doc(&rig);
    assert_eq!(after.patterns.len(), before.patterns.len());
    let beat = kit_clip(&after).expect("a beat");
    assert_eq!(beat.step, StepDiv::SixteenthTriplet);
    for (track, (was, now)) in
        before.patterns[A.index()].clips.iter().zip(&after.patterns[A.index()].clips).enumerate()
    {
        if track != KIT.index() {
            assert_eq!(
                was.and_then(|id| before.clip(id)),
                now.and_then(|id| after.clip(id)),
                "track {track}"
            );
        }
    }
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
}

#[test]
fn a_loop_is_heard_in_its_own_meter_and_grid_before_it_is_taken() {
    let mut rig = new_song();
    let before = doc(&rig);
    let heard = rig.commands(Action::Audition { action: Box::new(apply("afrobeat/lagos")) });
    let bar = twelve_eight().bar_ticks();
    assert!(heard.iter().any(|c| matches!(c, Command::SetPattern(set) if { set.bar } == bar)));
    assert!(heard.iter().any(|c| matches!(c, Command::ClipNote(_))));
    assert_eq!(doc(&rig), before);
}

#[test]
fn a_loop_bound_for_a_new_pattern_is_heard_there_without_touching_the_song() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    let heard = rig.commands(Action::Audition { action: Box::new(apply("afrobeat/lagos")) });
    let new =
        lp_engine::ids::PatternId(u16::try_from(before.patterns.len()).expect("a pattern id"));
    let bar = twelve_eight().bar_ticks();
    let set_up = heard.iter().any(
        |c| matches!(c, Command::SetPattern(set) if { set.pattern } == new && { set.bar } == bar),
    );
    assert!(set_up, "{heard:?}");
    let runs = heard.iter().any(|c| match c {
        Command::Play(play) => ({ play.pattern }) == new,
        Command::QueuePattern(queued) => ({ queued.pattern }) == new,
        _ => false,
    });
    assert!(runs, "{heard:?}");
    assert_eq!(doc(&rig), before);
    assert_eq!(current_pattern(&mut rig), A);
}

#[test]
fn a_loop_needs_a_kit_and_a_name_it_knows() {
    let mut rig = Rig::house();
    let to_bass = Action::ApplyPatternTemplate {
        template: TemplateId("house/bare-bones".to_owned()),
        track: TrackId(1),
    };
    assert_eq!(rig.rejection(to_bass), Some(Reason::WrongTrackKind));
    let nowhere = Action::ApplyPatternTemplate {
        template: TemplateId("house/bare-bones".to_owned()),
        track: TrackId(16),
    };
    assert_eq!(rig.rejection(nowhere), Some(Reason::UnknownTrack));
    assert_eq!(rig.rejection(apply("house/nothing")), Some(Reason::UnknownTemplate));
    rig.act(Action::RemoveTrack { track: KIT });
    assert_eq!(rig.rejection(apply("house/bare-bones")), Some(Reason::WrongTrackKind));
    assert!(doc(&rig).tracks.iter().all(|track| !matches!(track.kind, TrackKind::Kit { .. })));
}
