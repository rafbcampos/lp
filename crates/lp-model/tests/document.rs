#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use lp_model::{
    Arp, ArpMode, Bus, ChordEvent, ChordPart, ChordQuality, ChordRhythm, ChordSpread, Clip, ClipId,
    Condition, Entity, Eq, Fx, Instrument, InstrumentId, Key, KitRow, Line, LoadError, Lock,
    LockMode, Master, Meta, Meter, ModKind, ModSlot, ModTarget, ModelError, ModuleRef, Note,
    OnsetMark, ParamId, ParamTarget, Pattern, PatternId, PitchClass, Project, RowId, SampleId,
    SampleMeta, SampleMode, SampleUse, Samples, ScaleId, SliceBy, SongRow, Step, StepCommand,
    StepDiv, StepError, Swing, Tones, Track, TrackId, TrackKind, TrackRole, from_json, to_json,
    validate,
};

type Change<T> = fn(&mut T);

const V1: &[u8] = include_bytes!("fixtures/project-v1.json");
const V2: &[u8] = include_bytes!("fixtures/project-v2.json");
const V3: &[u8] = include_bytes!("fixtures/project-v3.json");
const V4: &[u8] = include_bytes!("fixtures/project-v4.json");
const V5: &[u8] = include_bytes!("fixtures/project-v5.json");
const V6: &[u8] = include_bytes!("fixtures/project-v6.json");
const V7: &[u8] = include_bytes!("fixtures/project-v7.json");
const V8: &[u8] = include_bytes!("fixtures/project-v8.json");
const V9: &[u8] = include_bytes!("fixtures/project-v9.json");

fn note(pitch: u8) -> Note {
    Note { pitch, velocity: 100, gate_ticks: 240, offset_ticks: 0 }
}

fn instrument(module: &str) -> Arc<Instrument> {
    Arc::new(Instrument {
        name: module.to_owned(),
        source: ModuleRef {
            module: module.to_owned(),
            version: 1,
            params: BTreeMap::from([(ParamId(0), 0.3), (ParamId(12), 1.0)]),
        },
        shell: BTreeMap::from([(ParamId(1), 0.7)]),
        slots: [const { None }; 4],
        sample: None,
    })
}

fn kit_clip() -> Clip {
    Clip {
        step: StepDiv::Sixteenth,
        length: None,
        lanes: vec![
            BTreeMap::from([(0, Step::new(vec![note(36)])), (8, Step::new(vec![note(36)]))]),
            BTreeMap::from([(4, Step::new(vec![note(36)]))]),
        ],
    }
}

fn bass_clip() -> Clip {
    let full_step = Step {
        notes: vec![note(33), Note { offset_ticks: -100, ..note(45) }],
        instrument: Some(InstrumentId(0)),
        probability: 75,
        condition: Condition::Nth { play: 1, of: 4 },
        locks: vec![
            Lock {
                target: ParamTarget::Shell,
                param: ParamId(1),
                value: 0.4,
                mode: LockMode::Absolute,
                ramp: true,
                random: 0.1,
            },
            Lock {
                target: ParamTarget::BusInsert { bus: 1, slot: 0 },
                param: ParamId(2),
                value: -0.2,
                mode: LockMode::Relative,
                ramp: false,
                random: 0.0,
            },
        ],
        commands: vec![
            StepCommand::Glide { time: 0.5 },
            StepCommand::Retrig { count: 3, velocity_ramp: -0.5 },
            StepCommand::Arp { mode: ArpMode::Up, rate: StepDiv::SixteenthTriplet },
        ],
    };
    Clip {
        step: StepDiv::EighthTriplet,
        length: Some(5),
        lanes: vec![BTreeMap::from([(3, full_step)])],
    }
}

fn project() -> Project {
    let mut tracks = std::array::from_fn(|_| Track::empty(0.9));
    tracks[0].name = String::from("Drums");
    tracks[0].kind = TrackKind::Kit {
        rows: vec![
            KitRow {
                name: "Kick".to_owned(),
                instrument: InstrumentId(0),
                level: 0.9,
                pan: 0.5,
                sends: [0.0, 0.1],
                choke_group: None,
            },
            KitRow {
                name: "Hat".to_owned(),
                instrument: InstrumentId(0),
                level: 0.8,
                pan: 0.55,
                sends: [0.2, 0.0],
                choke_group: Some(1),
            },
        ],
    };
    tracks[1].name = String::from("Bass");
    tracks[1].kind = TrackKind::Melodic { instrument: InstrumentId(1), line: None };
    tracks[1].arp = Some(Arp { mode: ArpMode::UpDown, rate: StepDiv::Sixteenth });
    tracks[1].inserts = vec![Fx {
        module: ModuleRef {
            module: "future.effect".to_owned(),
            version: 9,
            params: BTreeMap::from([(ParamId(40), 0.25)]),
        },
        bypass: true,
        wet: 0.35,
        sidechain: None,
    }];
    let mut clips = [None; 16];
    clips[0] = Some(ClipId(0));
    clips[1] = Some(ClipId(1));
    let eq = Eq { params: BTreeMap::from([(ParamId(1), 0.6)]) };
    Project {
        meta: Meta { name: "Fixture".to_owned() },
        tempo_cbpm: 12_400,
        key: Key { tonic: PitchClass::A, scale: ScaleId::NaturalMinor },
        seed: 7,
        tracks,
        instruments: vec![instrument("lp.drum"), instrument("future.synth")],
        clips: vec![Arc::new(kit_clip()), Arc::new(bass_clip())],
        patterns: vec![Arc::new(Pattern {
            name: "A".to_owned(),
            meter: Meter::four_four(),
            bars: 2,
            swing: Swing { interval: StepDiv::Sixteenth, delay_ticks: 30 },
            key: Some(Key { tonic: PitchClass::Fs, scale: ScaleId::Dorian }),
            chords: vec![ChordEvent {
                bass: Some(PitchClass::E),
                ..ChordEvent::plain(0, PitchClass::A, ChordQuality::Minor9)
            }],
            clips,
        })],
        song: vec![SongRow {
            pattern: PatternId(0),
            repeats: 4,
            muted_tracks: 2,
            transpose: -2,
            fill: true,
        }],
        buses: [Bus { inserts: vec![], eq: eq.clone() }, Bus::default()],
        master: Master { inserts: vec![], eq },
        samples: Samples::default(),
    }
}

fn with_bass_step(change: impl FnOnce(&mut Step)) -> Project {
    let mut project = project();
    let mut clip = (*project.clips[1]).clone();
    if let Some(step) = clip.lanes[0].get_mut(&3) {
        change(step);
    }
    project.clips[1] = Arc::new(clip);
    project
}

fn with_pattern(change: impl FnOnce(&mut Pattern)) -> Project {
    let mut project = project();
    let mut pattern = (*project.patterns[0]).clone();
    change(&mut pattern);
    project.patterns[0] = Arc::new(pattern);
    project
}

fn ducking_project() -> Project {
    let mut project = project();
    project.tracks[1].inserts[0].sidechain = Some(TrackId(0));
    project
}

#[test]
fn the_v1_fixture_loads_with_every_effect_listening_to_its_own_input() {
    assert_eq!(from_json(V1), Ok(project()));
    let file = String::from_utf8_lossy(V1);
    let with_chains = file
        .replace(
            "\"buses\": [\n      {\n        \"inserts\": []",
            "\"buses\": [\n      {\n        \"inserts\": [FX]",
        )
        .replace("\"master\": {\n      \"inserts\": []", "\"master\": {\n      \"inserts\": [FX]")
        .replace(
            "FX",
            r#"{"module":{"module":"x","version":1,"params":{}},"bypass":false,"wet":1.0}"#,
        );
    let loaded = from_json(with_chains.as_bytes()).expect("loads");
    assert_eq!(loaded.buses[0].inserts[0].sidechain, None);
    assert_eq!(loaded.master.inserts[0].sidechain, None);
}

fn modulated_project() -> Project {
    let mut project = ducking_project();
    let slots = &mut Arc::make_mut(&mut project.instruments[0]).slots;
    slots[0] = Some(ModSlot {
        kind: ModKind::Envelope,
        target: ModTarget::Shell { param: ParamId(1) },
        params: BTreeMap::from([(ParamId(1), 0.4), (ParamId(4), 0.9)]),
    });
    slots[2] = Some(ModSlot {
        kind: ModKind::Lfo,
        target: ModTarget::Slot { slot: 0, param: ParamId(4) },
        params: BTreeMap::new(),
    });
    project
}

#[test]
fn the_v2_fixture_loads_with_every_modulation_socket_open() {
    assert_eq!(from_json(V2), Ok(ducking_project()));
}

#[test]
fn the_v3_fixture_loads_as_it_was() {
    assert_eq!(from_json(V3), Ok(modulated_project()));
}

#[test]
fn a_v3_filter_type_keeps_its_meaning_now_that_the_shell_has_four() {
    let file = String::from_utf8_lossy(V3)
        .replacen("\"shell\": {\n          \"1\": 0.7", "\"shell\": {\"0\": 0.5, \"1\": 0.7", 1)
        .replacen(
            "\"param\": 1,\n                  \"value\": 0.4",
            "\"param\": 0, \"value\": 1.0",
            1,
        );
    let loaded = from_json(file.as_bytes()).expect("loads");
    let filter_type = loaded.instruments[0].shell[&ParamId(0)];
    assert!((filter_type - 1.0 / 3.0).abs() < 1.0e-6, "high-pass was 0.5 of three types");
    let locked: Vec<f32> = loaded
        .clips
        .iter()
        .flat_map(|clip| clip.lanes.iter())
        .flat_map(|lane| lane.values())
        .flat_map(|step| step.locks.iter())
        .filter(|lock| lock.target == ParamTarget::Shell && lock.param == ParamId(0))
        .map(|lock| lock.value)
        .collect();
    assert_eq!(locked.len(), 1);
    assert!((locked[0] - 2.0 / 3.0).abs() < 1.0e-6, "band-pass was the last of three types");
    assert_eq!(loaded.instruments[1].shell.get(&ParamId(0)), None);
}

#[test]
fn the_v4_fixture_loads_as_it_was() {
    assert_eq!(from_json(V4), Ok(modulated_project()));
}

fn sampled_project() -> Project {
    let mut project = modulated_project();
    project.samples.insert(SampleMeta {
        name: "Break".to_owned(),
        hash: "0f".repeat(32),
        frames: 48_000,
        channels: 2,
        peaks: vec![-3, 4, -100, 90],
        onsets: vec![OnsetMark { frame: 12_000, strength: 0.5 }],
        crossings: Vec::new(),
    });
    let mut sampler = Instrument::clone(&instrument("lp.sampler"));
    sampler.sample = Some(SampleUse {
        sample: SampleId(0),
        mode: SampleMode::Sliced,
        slices: vec![0, 12_000, 30_000],
        cut: None,
        reversed: Vec::new(),
    });
    project.instruments.push(Arc::new(sampler));
    project
}

fn first(project: &mut Project) -> &mut SampleMeta {
    project.samples.get_mut(SampleId(0)).expect("the song holds a sample")
}

fn sample_use(project: &mut Project) -> &mut SampleUse {
    let instrument = Arc::make_mut(&mut project.instruments[2]);
    instrument.sample.as_mut().expect("the sampler plays a sample")
}

#[test]
fn the_v5_fixture_loads_as_it_was() {
    assert_eq!(from_json(V5), Ok(sampled_project()));
}

fn moved_sample_project() -> Project {
    let mut expected = sampled_project();
    let moved = SampleMeta { hash: "1e".repeat(32), ..first(&mut expected).clone() };
    expected.samples.insert(moved);
    expected.samples.remove(SampleId(0));
    sample_use(&mut expected).sample = SampleId(1);
    expected
}

#[test]
fn the_v6_fixture_loads_as_it_was_with_no_line_named() {
    assert_eq!(from_json(V6), Ok(moved_sample_project()));
}

const CHORDS: ChordPart =
    ChordPart { rhythm: ChordRhythm::Held, spread: ChordSpread::Close, low: 53, high: 77 };

fn project_with_parts() -> Project {
    let mut project = moved_sample_project();
    project.tracks[1].kind =
        TrackKind::Melodic { instrument: InstrumentId(1), line: Some(Line::Bass) };
    "Chords".clone_into(&mut project.tracks[2].name);
    project.tracks[2].kind = TrackKind::Chords { instrument: InstrumentId(1), part: CHORDS };
    project
}

#[test]
fn the_v7_fixture_loads_as_it_was_with_its_sample_uncut() {
    assert_eq!(from_json(V7), Ok(project_with_parts()));
}

fn cut_project() -> Project {
    let mut project = project_with_parts();
    if let Some(held) = project.samples.get_mut(SampleId(1)) {
        held.crossings = vec![12, 255];
    }
    sample_use(&mut project).reversed = vec![1];
    sample_use(&mut project).cut = Some(SliceBy::Onsets { sensitivity: 0.75 });
    project
}

#[test]
fn the_v8_fixture_loads_as_it_was_with_no_tone_added_to_its_chord_or_left_out() {
    assert_eq!(from_json(V8), Ok(cut_project()));
}

fn shaped_project() -> Project {
    let mut project = cut_project();
    let chord = &mut Arc::make_mut(&mut project.patterns[0]).chords[0];
    chord.added = Tones::of([5]);
    chord.omitted = Tones::of([7, 2]);
    project
}

#[test]
fn the_v9_fixture_loads_and_saves_back_value_for_value() {
    let loaded = from_json(V9).expect("fixture loads");
    assert_eq!(loaded, shaped_project());
    let saved = to_json(&loaded).expect("project saves");
    let values = |bytes: &[u8]| serde_json::from_slice::<serde_json::Value>(bytes).ok();
    assert!(values(V9).is_some());
    assert_eq!(values(&saved), values(V9));
}

#[test]
fn a_song_is_stored_without_layout_and_reads_back_with_or_without_it() {
    let project = shaped_project();
    let stored = to_json(&project).expect("project saves");
    let value: serde_json::Value = serde_json::from_slice(&stored).expect("json");
    let laid_out = serde_json::to_vec_pretty(&value).expect("json");
    let line = stored.strip_suffix(b"\n").expect("ends in a newline");
    assert!(!line.contains(&b'\n'), "one line");
    assert!(laid_out.len() > 2 * stored.len(), "the layout was most of the file");
    assert_eq!(from_json(&stored), Ok(project.clone()));
    assert_eq!(from_json(&laid_out), Ok(project));
}

#[test]
fn a_set_of_tones_holds_semitones_above_a_root_inside_one_octave() {
    let tones = Tones::of([0, 4, 7]).with(14).without(4);
    assert_eq!(tones.semitones().collect::<Vec<u8>>(), [0, 2, 7]);
    assert!(tones.contains(2) && tones.contains(14) && !tones.contains(4));
    assert_eq!(tones.joined(Tones::of([4])).except(Tones::of([0])), Tones::of([2, 4, 7]));
    assert_eq!(tones.shared(Tones::of([7, 9])), Tones::of([7]));
    assert_eq!((Tones::NONE.is_empty(), tones.len()), (true, 3));
}

#[test]
fn a_chord_keeps_its_root_and_never_both_adds_and_leaves_out_a_tone() {
    let shaped = |added: Tones, omitted: Tones| {
        validate(&with_pattern(|p| {
            p.chords = vec![ChordEvent {
                added,
                omitted,
                ..ChordEvent::plain(4, PitchClass::D, ChordQuality::Minor7)
            }];
        }))
    };
    let refused = Err(ModelError::ChordTones(PatternId(0), 4));
    assert_eq!(shaped(Tones::of([5]), Tones::of([7])), Ok(()));
    assert_eq!(shaped(Tones::NONE, Tones::ROOT), refused);
    assert_eq!(shaped(Tones::of([5]), Tones::of([5])), refused);
    let beyond_the_octave: Tones = serde_json::from_str("4096").expect("a number");
    assert_eq!(shaped(beyond_the_octave, Tones::NONE), refused);
}

#[test]
fn a_sampler_cuts_with_a_sensitivity_or_count_it_can_make_and_reverses_slices_it_has() {
    let cut = |by: SliceBy| {
        let mut project = sampled_project();
        sample_use(&mut project).cut = Some(by);
        validate(&project)
    };
    assert_eq!(cut(SliceBy::Onsets { sensitivity: 1.0 }), Ok(()));
    assert_eq!(cut(SliceBy::Equal { parts: 64 }), Ok(()));
    assert_eq!(cut(SliceBy::Grid { step: StepDiv::Eighth }), Ok(()));
    for wrong in [
        SliceBy::Onsets { sensitivity: 1.5 },
        SliceBy::Onsets { sensitivity: f32::NAN },
        SliceBy::Equal { parts: 0 },
        SliceBy::Equal { parts: 65 },
    ] {
        assert_eq!(cut(wrong), Err(ModelError::SampleUse(2)), "{wrong:?}");
    }
    let turned = |reversed: Vec<u8>| {
        let mut project = sampled_project();
        sample_use(&mut project).reversed = reversed;
        validate(&project)
    };
    assert_eq!(turned(vec![0, 2]), Ok(()));
    assert_eq!(turned(vec![3]), Err(ModelError::SampleUse(2)), "the sampler has three slices");
    assert_eq!(turned(vec![2, 1]), Err(ModelError::SampleUse(2)), "in order");
    assert_eq!(turned(vec![1, 1]), Err(ModelError::SampleUse(2)), "once each");
}

#[test]
fn each_track_says_its_role_from_what_it_plays() {
    let project = project_with_parts();
    let roles: Vec<Option<TrackRole>> = project.tracks.iter().take(4).map(Track::role).collect();
    assert_eq!(
        roles,
        [Some(TrackRole::Drums), Some(TrackRole::Bass), Some(TrackRole::Chords), None]
    );
    let mut lead = project;
    lead.tracks[1].kind =
        TrackKind::Melodic { instrument: InstrumentId(1), line: Some(Line::Lead) };
    assert_eq!(lead.tracks[1].role(), Some(TrackRole::Lead));
}

#[test]
fn a_chords_track_plays_no_clip_and_voices_inside_an_octave_or_more() {
    let mut clipped = project_with_parts();
    let mut pattern = (*clipped.patterns[0]).clone();
    pattern.clips[2] = Some(ClipId(1));
    clipped.patterns[0] = Arc::new(pattern);
    assert_eq!(validate(&clipped), Err(ModelError::WrongClip(PatternId(0), TrackId(2))));

    let with_part = |part: ChordPart| {
        let mut project = project_with_parts();
        project.tracks[2].kind = TrackKind::Chords { instrument: InstrumentId(1), part };
        validate(&project)
    };
    assert_eq!(with_part(ChordPart { low: 60, high: 72, ..CHORDS }), Ok(()));
    assert_eq!(
        with_part(ChordPart { low: 60, high: 71, ..CHORDS }),
        Err(ModelError::ChordPart(TrackId(2)))
    );
    assert_eq!(
        with_part(ChordPart { low: 120, high: 128, ..CHORDS }),
        Err(ModelError::ChordPart(TrackId(2)))
    );

    let mut unknown = project_with_parts();
    unknown.tracks[2].kind = TrackKind::Chords { instrument: InstrumentId(9), part: CHORDS };
    assert_eq!(validate(&unknown), Err(ModelError::UnknownInstrument(InstrumentId(9))));
}

#[test]
fn a_v4_song_plays_no_sample_and_keeps_no_placeholder_for_one() {
    assert!(String::from_utf8_lossy(V4).contains("\"hash\": \"00ff\""));
    let loaded = from_json(V4).expect("loads");
    assert!(loaded.samples.is_empty());
    assert!(loaded.instruments.iter().all(|instrument| instrument.sample.is_none()));
}

#[test]
fn samples_and_how_instruments_play_them_are_checked() {
    let cases: [(&str, Change<Project>, ModelError); 8] = [
        ("a hash that names no file", |p| first(p).hash = "x/y".to_owned(), ModelError::Sample(0)),
        ("no frames", |p| first(p).frames = 0, ModelError::Sample(0)),
        ("longer than a minute", |p| first(p).frames = 60 * 48_000 + 1, ModelError::Sample(0)),
        ("three channels", |p| first(p).channels = 3, ModelError::Sample(0)),
        ("an onset past the end", |p| first(p).onsets[0].frame = 48_000, ModelError::Sample(0)),
        (
            "a sample the song lacks",
            |p| sample_use(p).sample = SampleId(1),
            ModelError::SampleUse(2),
        ),
        (
            "slices out of order",
            |p| sample_use(p).slices = vec![0, 30_000, 12_000],
            ModelError::SampleUse(2),
        ),
        (
            "more audio than the pool takes",
            |p| {
                let one = first(p).clone();
                p.samples = (0_u8..20)
                    .map(|n| SampleMeta {
                        hash: format!("{n:02x}").repeat(32),
                        frames: 60 * 48_000,
                        ..one.clone()
                    })
                    .collect();
            },
            ModelError::SamplePool,
        ),
    ];
    assert_eq!(validate(&sampled_project()), Ok(()));
    for (name, change, expected) in cases {
        let mut project = sampled_project();
        change(&mut project);
        assert_eq!(validate(&project), Err(expected), "{name}");
    }
}

#[test]
fn a_modulation_slot_aims_at_another_slot_that_is_in_use() {
    let aimed_at = |slot: u8| {
        let mut project = modulated_project();
        let slots = &mut Arc::make_mut(&mut project.instruments[0]).slots;
        if let Some(lfo) = &mut slots[2] {
            lfo.target = ModTarget::Slot { slot, param: ParamId(4) };
        }
        validate(&project)
    };
    assert_eq!(aimed_at(0), Ok(()));
    for nowhere in [1, 2, 4] {
        assert_eq!(aimed_at(nowhere), Err(ModelError::SlotTarget(2)), "slot {nowhere}");
    }
    let mut project = modulated_project();
    if let Some(slot) = &mut Arc::make_mut(&mut project.instruments[0]).slots[0] {
        slot.params.insert(ParamId(4), 1.5);
    }
    assert_eq!(validate(&project), Err(ModelError::ParamValue(ParamId(4))));
}

#[test]
fn an_effect_listens_to_one_of_the_sixteen_tracks() {
    let mut project = ducking_project();
    project.tracks[1].inserts[0].sidechain = Some(TrackId(15));
    assert_eq!(validate(&project), Ok(()));
    project.tracks[1].inserts[0].sidechain = Some(TrackId(16));
    assert_eq!(validate(&project), Err(ModelError::Sidechain(TrackId(16))));
}

#[test]
fn modules_this_build_does_not_have_survive_a_save() {
    let saved = to_json(&from_json(V1).expect("loads")).expect("saves");
    let again = from_json(&saved).expect("loads again");
    assert_eq!(again.instruments[1].source.module, "future.synth");
    assert_eq!(again.tracks[1].inserts[0].module.params[&ParamId(40)], 0.25);
}

#[test]
fn an_invalid_project_does_not_load() {
    let broken = Project { tempo_cbpm: 1, ..project() };
    let bytes = to_json(&broken).expect("saves");
    assert_eq!(from_json(&bytes), Err(LoadError::Invalid(ModelError::Tempo)));
}

#[test]
fn a_valid_project_passes() {
    assert_eq!(validate(&project()), Ok(()));
}

#[test]
fn step_rules_are_enforced() {
    let cases: [(StepError, Change<Step>); 13] = [
        (StepError::NoteCount, |s| s.notes.clear()),
        (StepError::NoteCount, |s| s.notes = vec![note(60); 7]),
        (StepError::Note, |s| s.notes[0].pitch = 128),
        (StepError::Note, |s| s.notes[0].velocity = 0),
        (StepError::Note, |s| s.notes[0].gate_ticks = 0),
        (StepError::Note, |s| s.notes[0].offset_ticks = 161),
        (StepError::Note, |s| s.notes[0].offset_ticks = i16::MIN),
        (StepError::Instrument, |s| s.instrument = Some(InstrumentId(9))),
        (StepError::Probability, |s| s.probability = 0),
        (StepError::Condition, |s| s.condition = Condition::Nth { play: 5, of: 4 }),
        (StepError::Lock, |s| s.locks[0].value = f32::NAN),
        (StepError::Lock, |s| s.locks[1].target = ParamTarget::Insert { slot: 4 }),
        (StepError::CommandCount, |s| s.commands = vec![StepCommand::Glide { time: 0.0 }; 4]),
    ];
    for (error, change) in cases {
        assert_eq!(validate(&with_bass_step(change)), Err(ModelError::Step(ClipId(1), 3, error)));
    }
}

#[test]
fn pattern_rules_are_enforced() {
    let id = PatternId(0);
    let cases: [(ModelError, Change<Pattern>); 7] = [
        (ModelError::Meter(id), |p| p.meter.grouping = vec![3]),
        (ModelError::NoBars(id), |p| p.bars = 0),
        (ModelError::Swing(id), |p| p.swing.delay_ticks = 121),
        (ModelError::WrongClip(id, TrackId(2)), |p| p.clips[2] = Some(ClipId(0))),
        (ModelError::WrongClip(id, TrackId(1)), |p| p.clips[1] = Some(ClipId(0))),
        (ModelError::UnknownClip(ClipId(7)), |p| p.clips[0] = Some(ClipId(7))),
        (ModelError::ClipDoesNotFit(id, TrackId(0)), |p| p.bars = 9),
    ];
    for (error, change) in cases {
        assert_eq!(validate(&with_pattern(change)), Err(error));
    }
    let seven_eight = with_pattern(|p| {
        p.meter = Meter { numerator: 7, denominator: 8, grouping: vec![2, 2, 3] };
    });
    assert_eq!(validate(&seven_eight), Err(ModelError::ClipDoesNotFit(id, TrackId(1))));
}

#[test]
fn chords_stand_in_order_inside_their_pattern() {
    let chord = |step| ChordEvent::plain(step, PitchClass::D, ChordQuality::Minor7);
    let checked = |steps: &[u16]| {
        validate(&with_pattern(|p| p.chords = steps.iter().copied().map(chord).collect()))
    };
    assert_eq!(checked(&[]), Ok(()));
    assert_eq!(checked(&[0, 16, 31]), Ok(()));
    assert_eq!(checked(&[0, 32]), Err(ModelError::Chord(PatternId(0), 32)));
    assert_eq!(checked(&[8, 8]), Err(ModelError::Chord(PatternId(0), 8)));
    assert_eq!(checked(&[16, 4]), Err(ModelError::Chord(PatternId(0), 4)));
}

#[test]
fn a_kit_step_holds_exactly_one_note() {
    let mut project = project();
    let mut clip = (*project.clips[0]).clone();
    clip.lanes[1].insert(0, Step::new(vec![note(36), note(38)]));
    project.clips[0] = Arc::new(clip);
    assert_eq!(validate(&project), Err(ModelError::WrongClip(PatternId(0), TrackId(0))));
}

#[test]
fn references_and_counts_are_checked() {
    let mut unknown = project();
    unknown.tracks[1].kind = TrackKind::Melodic { instrument: InstrumentId(2), line: None };
    assert_eq!(validate(&unknown), Err(ModelError::UnknownInstrument(InstrumentId(2))));

    let mut many = project();
    many.instruments = vec![instrument("lp.va"); 65];
    assert_eq!(validate(&many), Err(ModelError::TooMany(Entity::Instruments)));

    let mut none = project();
    none.patterns.clear();
    assert_eq!(validate(&none), Err(ModelError::NoPattern));

    let mut row = project();
    row.song[0].pattern = PatternId(1);
    assert_eq!(validate(&row), Err(ModelError::UnknownPattern(PatternId(1))));

    let mut loud = project();
    loud.tracks[3].level = 1.5;
    assert_eq!(validate(&loud), Err(ModelError::TrackMix(TrackId(3))));

    let mut wet = project();
    wet.master.inserts = vec![Fx { wet: f32::NAN, ..wet.tracks[1].inserts[0].clone() }];
    assert_eq!(validate(&wet), Err(ModelError::Wet));
}

#[test]
fn song_length_counts_every_repeat() {
    assert_eq!(project().length_ticks(), 4 * 2 * 3840);
}

#[test]
fn a_choke_group_is_one_of_sixteen() {
    let mut project = project();
    if let TrackKind::Kit { rows } = &mut project.tracks[0].kind {
        rows[1].choke_group = Some(15);
    }
    assert_eq!(validate(&project), Ok(()));
    if let TrackKind::Kit { rows } = &mut project.tracks[0].kind {
        rows[1].choke_group = Some(16);
    }
    assert_eq!(validate(&project), Err(ModelError::ChokeGroup(TrackId(0), RowId(1))));
}

#[test]
fn a_step_past_the_end_of_its_clip_is_refused() {
    let with_step = |clip: usize, position: u16| {
        let mut project = project();
        let mut changed = (*project.clips[clip]).clone();
        changed.lanes[0].insert(position, Step::new(vec![note(36)]));
        project.clips[clip] = Arc::new(changed);
        validate(&project)
    };
    assert_eq!(with_step(1, 4), Ok(()));
    let own_length = ModelError::Step(ClipId(1), 5, StepError::Position);
    assert_eq!(with_step(1, 5), Err(own_length));
    assert_eq!(with_step(0, 31), Ok(()));
    let pattern_length = ModelError::Step(ClipId(0), 32, StepError::Position);
    assert_eq!(with_step(0, 32), Err(pattern_length));
}
