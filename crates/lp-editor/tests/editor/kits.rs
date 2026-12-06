use std::collections::BTreeMap;
use std::sync::Arc;

use lp_editor::host::HostRequest;
use lp_editor::protocol::{
    Action, Event, KitView, PresetId, Reason, RoomPlace, TemplateId, TrackKindView, TrackMix,
    Transport,
};
use lp_engine::command::{self, Command};
use lp_model::{
    Clip, KitRow, LockMode, ParamId, ParamTarget, PatternId, Project, RowId, Step, TrackId,
    TrackKind, validate,
};

use crate::support::{Rig, rejection};

const KIT: TrackId = TrackId(0);
const BASS: TrackId = TrackId(1);
const A: PatternId = PatternId(0);
const KICK: RowId = RowId(0);
const SYNTHESISED: &str = "synthesised";
const ACOUSTIC: &str = "acoustic";
const PERCUSSION: &str = "percussion";
const SAMPLER: &str = "lp.sampler";
const DRUM: &str = "lp.drum";

fn with_a_house_beat() -> Rig {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig.act(Action::NewSong);
    let template = TemplateId("house/four-and-open".to_owned());
    assert_eq!(rig.rejection(Action::ApplyPatternTemplate { template, track: KIT }), None);
    rig
}

fn doc(rig: &Rig) -> Arc<Project> {
    Arc::clone(rig.editor.project().expect("a song is open"))
}

fn use_kit(kit: &str) -> Action {
    Action::UseKit { track: KIT, kit: kit.to_owned() }
}

fn hear(kit: &str) -> Action {
    Action::Audition { action: Box::new(use_kit(kit)) }
}

fn act(rig: &mut Rig, action: Action) -> (Vec<Event>, Vec<Command>) {
    rig.disk.commands_after_answers.clear();
    let (events, mut commands) = rig.act(action);
    commands.extend(command::decode(&rig.disk.commands_after_answers));
    (events, commands)
}

fn rows(project: &Project, track: TrackId) -> Vec<KitRow> {
    match &project.tracks[track.index()].kind {
        TrackKind::Kit { rows } => rows.clone(),
        other => panic!("a kit track, not {other:?}"),
    }
}

fn names(project: &Project, track: TrackId) -> Vec<String> {
    rows(project, track).into_iter().map(|row| row.name).collect()
}

fn modules(project: &Project, track: TrackId) -> Vec<String> {
    rows(project, track)
        .iter()
        .map(|row| project.instruments[row.instrument.index()].source.module.clone())
        .collect()
}

fn sample_played(project: &Project, row: &KitRow) -> Option<String> {
    let used = project.instruments[row.instrument.index()].sample.as_ref()?;
    project.samples.get(used.sample).map(|meta| meta.name.clone())
}

fn beat(project: &Project, track: TrackId) -> Arc<Clip> {
    let clip = project.patterns[A.index()].clips[track.index()].expect("the track has a clip");
    Arc::clone(project.clip(clip).expect("the clip exists"))
}

fn lanes_holding_steps(clip: &Clip) -> Vec<&BTreeMap<u16, Step>> {
    clip.lanes.iter().filter(|lane| !lane.is_empty()).collect()
}

fn blob_keys(rig: &Rig) -> Vec<&String> {
    rig.disk.files.keys().filter(|key| key.starts_with("blobs/")).collect()
}

fn kits(rig: &Rig) -> Vec<KitView> {
    rig.editor
        .state()
        .into_iter()
        .find_map(|event| match event {
            Event::Catalog(catalog) => Some(catalog.kits),
            _ => None,
        })
        .expect("the catalog lists the kits")
}

fn kits_said_in_use(events: &[Event], track: TrackId) -> Option<Vec<String>> {
    events.iter().rev().find_map(|event| match event {
        Event::TrackMix(TrackMix {
            track: said, kind: TrackKindView::Kit { kits, .. }, ..
        }) if *said == track => Some(kits.clone()),
        _ => None,
    })
}

fn kits_in_use(rig: &Rig) -> Vec<String> {
    kits_said_in_use(&rig.editor.state(), KIT).expect("the kit track is shown")
}

fn transport(events: &[Event]) -> Option<&Transport> {
    events.iter().rev().find_map(|event| match event {
        Event::Transport(transport) => Some(transport),
        _ => None,
    })
}

fn samplers_begun(commands: &[Command]) -> usize {
    commands.iter().filter(|command| matches!(command, Command::SamplerBegin(_))).count()
}

fn samples_freed(commands: &[Command]) -> usize {
    commands.iter().filter(|command| matches!(command, Command::SampleFree(_))).count()
}

#[test]
fn the_synthesised_kit_is_listed_with_the_recorded_ones_and_names_its_sounds() {
    let rig = with_a_house_beat();
    let kits = kits(&rig);
    let ids: Vec<&str> = kits.iter().map(|kit| kit.kit.as_str()).collect();
    assert_eq!(ids, [SYNTHESISED, ACOUSTIC, PERCUSSION]);
    let synthesised = &kits[0];
    assert!(!synthesised.name.is_empty() && !synthesised.about.is_empty());
    let sounds: Vec<&str> = synthesised.rows.iter().map(|row| row.name.as_str()).collect();
    let on_a_new_song = names(&doc(&rig), KIT);
    assert_eq!(sounds, on_a_new_song.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn a_recorded_kit_takes_the_place_of_the_sounds_and_every_step_stays_where_it_was() {
    let mut rig = with_a_house_beat();
    let before = doc(&rig);
    let written = beat(&before, KIT);
    let (events, commands) = act(&mut rig, use_kit(ACOUSTIC));
    assert_eq!(rejection(&events), None);
    let after = doc(&rig);
    assert_eq!(validate(&after), Ok(()));
    let now = beat(&after, KIT);
    let held = written.lanes.len();
    assert_eq!(now.lanes[..held], written.lanes[..], "every step holds");
    assert!(now.lanes[held..].iter().all(BTreeMap::is_empty), "new rows arrive empty");
    assert_eq!((now.step, now.length), (written.step, written.length));
    assert_eq!(after.patterns, before.patterns);
    let (old_rows, new_rows) = (rows(&before, KIT), rows(&after, KIT));
    for (old, new) in old_rows.iter().zip(&new_rows) {
        assert_eq!(new.instrument, old.instrument, "{}: the row keeps its place", old.name);
        let mix = |row: &KitRow| (row.level, row.pan, row.sends, row.choke_group);
        assert_eq!(mix(new), mix(old), "{}: the row keeps its mix and choke", old.name);
    }
    assert_eq!(
        names(&after, KIT)[..5],
        ["Kick", "Snare", "Clap", "Closed hat", "Open hat"],
        "each drum lands on the row that played it"
    );
    for row in &new_rows {
        assert_eq!(sample_played(&after, row), Some(row.name.clone()), "{}", row.name);
    }
    assert!(modules(&after, KIT).iter().all(|module| module == SAMPLER));
    assert_eq!(samplers_begun(&commands), new_rows.len(), "the engine is given every new sound");
    assert_eq!(rig.disk.uploads.len(), new_rows.len());
    assert_eq!(after.tracks.len(), before.tracks.len());
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before, "changing the kit is one edit");
    rig.act(Action::Redo);
    assert_eq!(doc(&rig), after);
}

#[test]
fn sounds_the_track_had_no_row_for_arrive_as_empty_rows_until_the_kit_is_full() {
    let mut rig = with_a_house_beat();
    let before = names(&doc(&rig), KIT);
    assert_eq!(rig.rejection(use_kit(ACOUSTIC)), None);
    let acoustic = names(&doc(&rig), KIT);
    assert_eq!(before.len(), 8);
    assert_eq!(acoustic.len(), 12, "the acoustic kit has twelve sounds");
    assert_eq!(rig.rejection(use_kit(PERCUSSION)), None);
    let after = doc(&rig);
    assert_eq!(validate(&after), Ok(()));
    assert_eq!(names(&after, KIT).len(), lp_model::limits::KIT_ROWS);
}

#[test]
fn a_row_the_new_kit_has_no_sound_for_keeps_the_sound_it_had() {
    let mut rig = with_a_house_beat();
    let before = doc(&rig);
    assert_eq!(rig.rejection(use_kit(PERCUSSION)), None);
    let after = doc(&rig);
    let (old_rows, new_rows) = (rows(&before, KIT), rows(&after, KIT));
    for (old, new) in old_rows.iter().zip(&new_rows).take(5) {
        assert_eq!(new, old, "the percussion kit has no {}", old.name);
        let sound = |project: &Project, row: &KitRow| {
            Arc::clone(&project.instruments[row.instrument.index()])
        };
        assert_eq!(sound(&after, new), sound(&before, old));
    }
    assert_eq!(names(&before, KIT)[5..], ["Tom", "Rim", "Shaker"]);
    assert_eq!(
        names(&after, KIT)[5..8],
        ["Low tom (mallet)", "Conga low", "Shaker"],
        "a sound of the same name is taken first, the rest in the kit's order"
    );
    assert_eq!(beat(&after, KIT).lanes[..8], beat(&before, KIT).lanes[..]);
}

#[test]
fn sounds_are_matched_by_the_drum_they_are_and_not_by_where_the_row_sits() {
    let mut rig = with_a_house_beat();
    let start = rows(&doc(&rig), KIT);
    let (kick_row, hat_row) = (&start[0], &start[3]);
    let preset = |instrument, preset: &str| Action::ApplyPreset {
        instrument,
        preset: PresetId(preset.to_owned()),
    };
    assert_eq!(rig.rejection(preset(kick_row.instrument, "drum/closed-hat")), None);
    assert_eq!(rig.rejection(preset(hat_row.instrument, "drum/punchy-kick")), None);
    assert_eq!(rig.rejection(use_kit(ACOUSTIC)), None);
    let after = doc(&rig);
    let now = rows(&after, KIT);
    assert_eq!(sample_played(&after, &now[0]).as_deref(), Some("Closed hat"));
    assert_eq!(sample_played(&after, &now[3]).as_deref(), Some("Kick"));
}

#[test]
fn a_loop_taken_on_a_recorded_kit_puts_each_drum_on_its_own_sound() {
    let mut rig = with_a_house_beat();
    assert_eq!(rig.rejection(Action::AddKit { kit: ACOUSTIC.to_owned() }), None);
    let added = doc(&rig)
        .tracks
        .iter()
        .position(|track| track.name == "Acoustic")
        .and_then(TrackId::from_index)
        .expect("the kit arrived as a track");
    let template = TemplateId("house/four-and-open".to_owned());
    assert_eq!(rig.rejection(Action::ApplyPatternTemplate { template, track: added }), None);
    let after = doc(&rig);
    let (on_synth, on_samples) = (beat(&after, KIT), beat(&after, added));
    let kick = names(&after, added).iter().position(|name| name == "Kick").expect("a kick");
    assert_eq!(on_samples.lanes[kick], on_synth.lanes[KICK.index()]);
    let hat = names(&after, added).iter().position(|name| name == "Open hat").expect("a hat");
    assert_eq!(on_samples.lanes[hat], on_synth.lanes[4]);
    assert_eq!(lanes_holding_steps(&on_samples).len(), lanes_holding_steps(&on_synth).len());
}

#[test]
fn going_back_to_the_synthesised_kit_restores_its_sounds_and_lets_the_recordings_go() {
    let mut rig = with_a_house_beat();
    let synthesised = doc(&rig);
    assert_eq!(rig.rejection(use_kit(ACOUSTIC)), None);
    let acoustic = doc(&rig);
    assert_eq!(acoustic.samples.count(), 12);
    let stored = blob_keys(&rig).len();
    assert_eq!(stored, 12);
    let (events, commands) = act(&mut rig, use_kit(SYNTHESISED));
    assert_eq!(rejection(&events), None);
    let back = doc(&rig);
    assert_eq!(validate(&back), Ok(()));
    let (first, now) = (rows(&synthesised, KIT), rows(&back, KIT));
    for (old, new) in first.iter().zip(&now) {
        assert_eq!(new.name, old.name);
        assert_eq!(
            back.instruments[new.instrument.index()],
            synthesised.instruments[old.instrument.index()],
            "{} is the factory sound again",
            old.name
        );
    }
    assert_eq!(modules(&back, KIT)[..8], [DRUM; 8]);
    assert_eq!(names(&back, KIT)[8..], ["High tom", "Ride", "Crash", "Cowbell"]);
    assert_eq!(back.samples.count(), 4, "only the rows that still play a recording hold one");
    assert_eq!(samples_freed(&commands), 8, "the engine drops what no row plays");
    assert_eq!(beat(&back, KIT).lanes[..8], beat(&synthesised, KIT).lanes[..]);
    assert_eq!(blob_keys(&rig).len(), stored, "undo can still reach the audio, so it is kept");
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), acoustic);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), synthesised);
}

#[test]
fn a_lock_on_a_knob_the_new_sound_lacks_goes_and_the_rest_of_the_step_holds() {
    let mut rig = with_a_house_beat();
    let step = *beat(&doc(&rig), KIT).lanes[KICK.index()].keys().next().expect("a kick");
    let lock = |target| Action::WriteLock {
        track: KIT,
        row: KICK,
        step,
        target,
        param: ParamId(0),
        value: 0.25,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(lock(ParamTarget::Source)), None);
    assert_eq!(rig.rejection(lock(ParamTarget::Shell)), None);
    let chance = Action::SetStepParam {
        track: KIT,
        row: KICK,
        step,
        to: None,
        param: ParamId::from(lp_engine::params::STEP_CHANCE),
        value: 0.5,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(chance), None);
    let before = beat(&doc(&rig), KIT).lanes[KICK.index()][&step].clone();
    assert_eq!(before.locks.len(), 2);
    assert_eq!(rig.rejection(use_kit(ACOUSTIC)), None);
    let after = doc(&rig);
    assert_eq!(validate(&after), Ok(()));
    let held = beat(&after, KIT).lanes[KICK.index()][&step].clone();
    let targets: Vec<ParamTarget> = held.locks.iter().map(|lock| lock.target).collect();
    assert_eq!(targets, [ParamTarget::Shell], "the drum synth's own knob is not the sampler's");
    assert_eq!(Step { locks: before.locks.clone(), ..held }, before, "the rest of the step holds");
}

#[test]
fn a_kit_is_heard_on_the_beat_before_it_is_taken_and_the_song_is_not_touched() {
    let mut rig = with_a_house_beat();
    rig.act(Action::Play);
    let before = doc(&rig);
    let (events, commands) = act(&mut rig, hear(ACOUSTIC));
    assert_eq!(rejection(&events), None);
    assert!(Arc::ptr_eq(&doc(&rig), &before), "the song is as it was");
    assert_eq!(rig.editor.history_depth(), Some((1, 0)), "nothing new to undo");
    assert_eq!(blob_keys(&rig), Vec::<&String>::new(), "a kit that is only heard is not stored");
    assert_eq!(rig.disk.uploads.len(), 12, "the engine is given the kit's recordings");
    assert_eq!(samplers_begun(&commands), 12);
    let heard = transport(&events).and_then(|transport| transport.audition.clone());
    assert_eq!(heard.as_deref(), Some(&use_kit(ACOUSTIC)));
    let (events, commands) = act(&mut rig, Action::StopAudition);
    assert_eq!(samples_freed(&commands), 12, "the engine lets the recordings go");
    assert!(transport(&events).is_some_and(|transport| transport.audition.is_none()));
    assert!(transport(&events).is_some_and(|transport| transport.playing), "the beat plays on");
    assert!(Arc::ptr_eq(&doc(&rig), &before));
}

#[test]
fn the_synthesised_kit_is_heard_at_once_over_a_recorded_one() {
    let mut rig = with_a_house_beat();
    assert_eq!(rig.rejection(use_kit(ACOUSTIC)), None);
    let before = doc(&rig);
    let (events, commands) = act(&mut rig, hear(SYNTHESISED));
    assert_eq!(rejection(&events), None);
    assert!(Arc::ptr_eq(&doc(&rig), &before));
    assert_eq!(samples_freed(&commands), 8);
    assert!(transport(&events).is_some_and(|transport| transport.playing), "hearing starts it");
    let (events, commands) = act(&mut rig, Action::StopAudition);
    assert_eq!(samplers_begun(&commands), 8, "the recorded sounds are the engine's again");
    assert!(transport(&events).is_some_and(|transport| !transport.playing));
}

#[test]
fn taking_the_kit_that_is_being_heard_sends_no_recording_to_the_engine_twice() {
    let mut rig = with_a_house_beat();
    rig.act(Action::Play);
    assert_eq!(rig.rejection(hear(ACOUSTIC)), None);
    let loaded = rig.disk.uploads.clone();
    let (events, commands) = act(&mut rig, use_kit(ACOUSTIC));
    assert_eq!(rejection(&events), None);
    assert_eq!(rig.disk.uploads, loaded);
    assert_eq!(samples_freed(&commands), 0);
    assert!(transport(&events).is_some_and(|transport| transport.audition.is_none()));
    assert_eq!(blob_keys(&rig).len(), 12, "taken, the recordings are stored");
    assert_eq!(doc(&rig).samples.count(), 12);
}

#[test]
fn a_kit_the_browser_has_no_room_for_is_refused_and_the_song_is_untouched() {
    let mut rig = with_a_house_beat();
    rig.act(Action::Save);
    let before = doc(&rig);
    let stored: u64 = rig.disk.files.values().map(|bytes| bytes.len() as u64).sum();
    rig.disk.quota = Some(stored + 1_000);
    let events = rig.events(use_kit(ACOUSTIC));
    let refused = matches!(
        rejection(&events),
        Some(Reason::SampleNoRoom { place: RoomPlace::Storage, most_bytes: 1_000, .. })
    );
    assert!(refused, "{:?}", rejection(&events));
    assert!(Arc::ptr_eq(&doc(&rig), &before));
    assert_eq!(blob_keys(&rig), Vec::<&String>::new());
    assert_eq!(rig.disk.uploads, []);
}

#[test]
fn only_a_kit_track_can_be_given_a_kit_and_only_a_kit_the_catalog_lists() {
    let mut rig = with_a_house_beat();
    assert_eq!(rig.rejection(Action::AddTrack { role: lp_model::TrackRole::Bass }), None);
    let before = doc(&rig);
    let on_bass = Action::UseKit { track: BASS, kit: ACOUSTIC.to_owned() };
    assert_eq!(rig.rejection(on_bass.clone()), Some(Reason::WrongTrackKind));
    assert_eq!(
        rig.rejection(Action::Audition { action: Box::new(on_bass) }),
        Some(Reason::WrongTrackKind)
    );
    let nowhere = Action::UseKit { track: TrackId(7), kit: SYNTHESISED.to_owned() };
    assert_eq!(rig.rejection(nowhere), Some(Reason::UnknownTrack));
    assert_eq!(rig.rejection(use_kit("none")), Some(Reason::UnknownKit));
    assert_eq!(rig.rejection(hear("none")), Some(Reason::UnknownKit));
    assert!(Arc::ptr_eq(&doc(&rig), &before));
}

#[test]
fn the_synthesised_kit_can_be_added_as_a_track_like_any_other_kit() {
    let mut rig = with_a_house_beat();
    let before = doc(&rig);
    assert_eq!(rig.rejection(Action::AddKit { kit: SYNTHESISED.to_owned() }), None);
    let after = doc(&rig);
    let kits = after.tracks.iter().filter(|track| matches!(track.kind, TrackKind::Kit { .. }));
    assert_eq!(kits.count(), 2);
    assert_eq!(names(&after, BASS), names(&before, KIT));
    assert_eq!(after.samples.count(), 0);
}

#[test]
fn a_kit_that_arrives_after_the_person_stopped_listening_is_not_played() {
    let mut rig = with_a_house_beat();
    rig.act(Action::Play);
    let before = doc(&rig);
    let asked = rig.editor.dispatch(hear(ACOUSTIC));
    rig.act(Action::StopAudition);
    let events = rig.disk.serve(&mut rig.editor, asked);
    assert_eq!(rejection(&events), None);
    assert!(events.iter().all(|event| !matches!(event, Event::Transport(_))), "nothing is heard");
    assert_eq!(rig.disk.uploads, []);
    assert!(Arc::ptr_eq(&doc(&rig), &before));
}

#[test]
fn a_kit_track_says_which_kit_its_rows_play_and_follows_every_change_of_kit() {
    let mut rig = with_a_house_beat();
    assert_eq!(kits_in_use(&rig), [SYNTHESISED]);
    let events = rig.events(use_kit(ACOUSTIC));
    assert_eq!(kits_said_in_use(&events, KIT).as_deref(), Some(&[ACOUSTIC.to_owned()][..]));
    let events = rig.events(use_kit(SYNTHESISED));
    assert_eq!(
        kits_said_in_use(&events, KIT).as_deref(),
        Some(&[SYNTHESISED.to_owned()][..]),
        "the rows the synthesised kit has no sound for keep their recordings, and it is still in use"
    );
    let events = rig.events(Action::Undo);
    assert_eq!(kits_said_in_use(&events, KIT).as_deref(), Some(&[ACOUSTIC.to_owned()][..]));
    rig.act(Action::Undo);
    assert_eq!(kits_in_use(&rig), [SYNTHESISED]);
    assert_eq!(rig.rejection(use_kit(PERCUSSION)), None);
    assert_eq!(
        kits_in_use(&rig),
        [PERCUSSION],
        "its toms and shaker replaced the synthesised ones"
    );
}

#[test]
fn a_track_whose_rows_were_given_other_sounds_plays_no_kit_from_the_catalog() {
    let mut rig = with_a_house_beat();
    let kick = rows(&doc(&rig), KIT)[0].instrument;
    let preset =
        |name: &str| Action::ApplyPreset { instrument: kick, preset: PresetId(name.to_owned()) };
    assert_eq!(rig.rejection(preset("drum/electro-kick")), None);
    assert_eq!(kits_in_use(&rig), [SYNTHESISED], "another kick of the drum synth is still its kit");
    let events = rig.events(preset("drum/closed-hat"));
    assert_eq!(kits_said_in_use(&events, KIT), Some(Vec::new()), "the kit has lost its kick");
    rig.act(Action::Undo);
    assert_eq!(kits_in_use(&rig), [SYNTHESISED]);
    let events = rig.events(preset("sampler/one-shot"));
    assert_eq!(rejection(&events), None);
    assert_eq!(kits_said_in_use(&events, KIT), Some(Vec::new()), "a row left the synthesised kit");
    assert_eq!(rig.rejection(Action::AddKit { kit: ACOUSTIC.to_owned() }), None);
    assert_eq!(kits_in_use(&rig), Vec::<String>::new(), "a kit on another track is not this one's");
}

fn remove_row(row: u8) -> Action {
    Action::RemoveKitRow { track: KIT, row: RowId(row) }
}

#[test]
fn a_removed_row_takes_its_sound_and_its_steps_in_every_pattern_and_the_other_rows_keep_theirs() {
    let mut rig = with_a_house_beat();
    rig.act(Action::DuplicatePattern { pattern: A });
    let shared = PatternId(1);
    rig.act(Action::DuplicatePattern { pattern: A });
    let own = PatternId(2);
    assert_eq!(rig.rejection(Action::MakeUnique { pattern: own, track: KIT }), None);
    let before = doc(&rig);
    let lanes = |project: &Project, pattern: PatternId| {
        let clip = project.patterns[pattern.index()].clips[KIT.index()].expect("a clip");
        project.clip(clip).expect("the clip exists").lanes.clone()
    };
    let hit: Vec<usize> = (1..8).filter(|row| !lanes(&before, A)[*row].is_empty()).collect();
    let gone = *hit.first().expect("a row below the kick has hits");
    assert!(hit.len() > 1, "and so does a row below it");
    let row = u8::try_from(gone).expect("a row number");
    let (events, commands) = act(&mut rig, remove_row(row));
    assert_eq!(rejection(&events), None);
    let after = doc(&rig);
    assert_eq!(validate(&after), Ok(()));
    let mut kept = rows(&before, KIT);
    kept.remove(gone);
    assert_eq!(rows(&after, KIT), kept, "the other rows keep their sound, mix and choke");
    for pattern in [A, shared, own] {
        let mut held = lanes(&before, pattern);
        held.remove(gone);
        assert_eq!(
            lanes(&after, pattern),
            held,
            "pattern {pattern:?}: the other rows keep their steps"
        );
    }
    assert!(
        commands.iter().any(|command| matches!(command, Command::ClipBegin(_))),
        "the engine hears it"
    );
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before, "removing a row is one edit");
    rig.act(Action::Redo);
    assert_eq!(doc(&rig), after);
}

#[test]
fn a_removed_row_lets_go_of_a_recording_no_other_sound_plays() {
    let mut rig = with_a_house_beat();
    assert_eq!(rig.rejection(use_kit(ACOUSTIC)), None);
    let acoustic = doc(&rig);
    let (kick, snare) = (rows(&acoustic, KIT)[0].instrument, rows(&acoustic, KIT)[1].instrument);
    let kick_sample = acoustic.instruments[kick.index()].sample.as_ref().expect("a sample").sample;
    let shared = Action::UseSample { instrument: snare, sample: kick_sample };
    assert_eq!(rig.rejection(shared), None);
    let stored = blob_keys(&rig).len();
    let before = doc(&rig);
    let held = before.samples.count();
    let (events, commands) = act(&mut rig, remove_row(0));
    assert_eq!(rejection(&events), None);
    assert_eq!(doc(&rig).samples.count(), held, "the snare row still plays the kick's recording");
    assert_eq!(samples_freed(&commands), 0);
    let (events, commands) = act(&mut rig, remove_row(0));
    assert_eq!(rejection(&events), None);
    let after = doc(&rig);
    assert_eq!(validate(&after), Ok(()));
    assert_eq!(after.samples.count(), held - 1, "nothing plays that recording any more");
    assert_eq!(samples_freed(&commands), 1, "the engine drops it");
    assert_eq!(blob_keys(&rig).len(), stored, "undo can still reach the audio, so it is kept");
    rig.act(Action::Undo);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
}

#[test]
fn a_kit_keeps_its_last_row_and_only_a_row_that_is_there_can_go() {
    let mut rig = with_a_house_beat();
    assert_eq!(rig.rejection(Action::AddTrack { role: lp_model::TrackRole::Bass }), None);
    assert_eq!(rig.rejection(remove_row(8)), Some(Reason::UnknownRow));
    let on_bass = Action::RemoveKitRow { track: BASS, row: RowId(0) };
    assert_eq!(rig.rejection(on_bass), Some(Reason::WrongTrackKind));
    let nowhere = Action::RemoveKitRow { track: TrackId(7), row: RowId(0) };
    assert_eq!(rig.rejection(nowhere), Some(Reason::UnknownTrack));
    for _ in 0..7 {
        assert_eq!(rig.rejection(remove_row(0)), None);
    }
    let last = doc(&rig);
    assert_eq!(names(&last, KIT), ["Shaker"]);
    assert_eq!(rig.rejection(remove_row(0)), Some(Reason::KitKeepsARow));
    assert!(Arc::ptr_eq(&doc(&rig), &last));
}

#[test]
fn the_rows_a_kit_left_behind_can_be_removed_and_the_kit_is_still_the_one_in_use() {
    let mut rig = with_a_house_beat();
    let synthesised = doc(&rig);
    assert_eq!(rig.rejection(use_kit(ACOUSTIC)), None);
    assert_eq!(rig.rejection(use_kit(SYNTHESISED)), None);
    for _ in 0..4 {
        assert_eq!(rig.rejection(remove_row(8)), None);
    }
    let back = doc(&rig);
    assert_eq!(names(&back, KIT), names(&synthesised, KIT));
    assert_eq!(back.samples.count(), 0, "the recordings left with their rows");
    assert_eq!(beat(&back, KIT).lanes, beat(&synthesised, KIT).lanes);
    assert_eq!(kits_in_use(&rig), [SYNTHESISED]);
    assert_eq!(rig.rejection(remove_row(0)), None);
    assert_eq!(kits_in_use(&rig), Vec::<String>::new(), "a kit without its kick is not that kit");
}

fn fetches(requests: &[HostRequest]) -> usize {
    requests.iter().filter(|request| matches!(request, HostRequest::FetchKit { .. })).count()
}

#[test]
fn taking_the_kit_that_is_being_heard_fetches_and_analyses_nothing_again() {
    let mut rig = with_a_house_beat();
    rig.act(Action::Play);
    let asked = rig.editor.dispatch(hear(ACOUSTIC));
    assert_eq!(fetches(&asked.host_requests), 1, "hearing it fetches it once");
    assert_eq!(rejection(&rig.disk.serve(&mut rig.editor, asked)), None);
    let asked = rig.editor.dispatch(use_kit(ACOUSTIC));
    assert_eq!(fetches(&asked.host_requests), 0, "what was heard is what is taken");
    let events = rig.disk.serve(&mut rig.editor, asked);
    assert_eq!(rejection(&events), None);
    let taken = doc(&rig);
    assert_eq!(names(&taken, KIT).len(), 12);
    assert_eq!(taken.samples.count(), 12);
    assert_eq!(blob_keys(&rig).len(), 12, "taken, the recordings are stored");
    assert!(transport(&events).is_some_and(|transport| transport.audition.is_none()));
    rig.act(Action::Undo);
    assert_eq!(names(&doc(&rig), KIT).len(), 8, "it is still one edit");
}

#[test]
fn a_heard_kit_is_fetched_again_when_it_is_no_longer_the_one_heard_or_its_audio_is_gone() {
    let mut rig = with_a_house_beat();
    rig.act(Action::Play);
    assert_eq!(rig.rejection(hear(ACOUSTIC)), None);
    let asked = rig.editor.dispatch(use_kit(PERCUSSION));
    assert_eq!(fetches(&asked.host_requests), 1, "another kit than the one heard is fetched");
    assert_eq!(rejection(&rig.disk.serve(&mut rig.editor, asked)), None);
    rig.act(Action::Undo);

    assert_eq!(rig.rejection(hear(ACOUSTIC)), None);
    rig.act(Action::StopAudition);
    let asked = rig.editor.dispatch(use_kit(ACOUSTIC));
    assert_eq!(fetches(&asked.host_requests), 1, "a kit no longer heard is fetched");
    assert_eq!(rejection(&rig.disk.serve(&mut rig.editor, asked)), None);

    let mut rig = with_a_house_beat();
    rig.act(Action::Play);
    assert_eq!(rig.rejection(hear(ACOUSTIC)), None);
    rig.disk.analysed.clear();
    let asked = rig.editor.dispatch(use_kit(ACOUSTIC));
    assert_eq!(fetches(&asked.host_requests), 0);
    let events = rig.disk.serve(&mut rig.editor, asked);
    assert_eq!(rejection(&events), None, "the host no longer held the audio, so it was fetched");
    assert_eq!(doc(&rig).samples.count(), 12);
    assert_eq!(blob_keys(&rig).len(), 12);
}
