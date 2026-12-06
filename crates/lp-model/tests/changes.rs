#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use lp_model::{
    Bus, Clip, ClipId, Instrument, InstrumentId, Key, KitRow, Master, Meta, Meter, ModelError,
    ModuleRef, Note, ParamId, Pattern, PatternId, PitchClass, Project, Samples, ScaleId, SongRow,
    Step, StepDiv, Swing, Track, TrackId, TrackKind, validate, validate_change,
};
use proptest::prelude::*;

const INSTRUMENTS: usize = 4;
const CLIPS: usize = 6;
const PATTERNS: usize = 3;
const TRACKS: usize = 3;

fn note(pitch: u8) -> Note {
    Note { pitch, velocity: 100, gate_ticks: 240, offset_ticks: 0 }
}

fn instrument() -> Arc<Instrument> {
    Arc::new(Instrument {
        name: "Sound".to_owned(),
        source: ModuleRef { module: "lp.va".to_owned(), version: 1, params: BTreeMap::new() },
        shell: BTreeMap::new(),
        slots: [const { None }; 4],
        sample: None,
    })
}

fn kit_row() -> KitRow {
    KitRow {
        name: "Row".to_owned(),
        instrument: InstrumentId(0),
        level: 0.9,
        pan: 0.5,
        sends: [0.0, 0.0],
        choke_group: None,
    }
}

fn clip(lanes: usize) -> Arc<Clip> {
    let lane = BTreeMap::from([(0, Step::new(vec![note(36)])), (4, Step::new(vec![note(38)]))]);
    Arc::new(Clip { step: StepDiv::Sixteenth, length: None, lanes: vec![lane; lanes] })
}

fn song() -> Project {
    let mut tracks = std::array::from_fn(|_| Track::empty(0.9));
    tracks[0].kind = TrackKind::Kit { rows: vec![kit_row(), kit_row()] };
    tracks[1].kind = TrackKind::Melodic { instrument: InstrumentId(1), line: None };
    tracks[2].kind = TrackKind::Melodic { instrument: InstrumentId(2), line: None };
    let pattern = |kit: u16, bass: u16, lead: u16| {
        let mut clips = [None; 16];
        clips[0] = Some(ClipId(kit));
        clips[1] = Some(ClipId(bass));
        clips[2] = Some(ClipId(lead));
        Arc::new(Pattern {
            name: "Pattern".to_owned(),
            meter: Meter::four_four(),
            bars: 1,
            swing: Swing::straight(),
            key: None,
            chords: Vec::new(),
            clips,
        })
    };
    Project {
        meta: Meta { name: "Song".to_owned() },
        tempo_cbpm: 12_000,
        key: Key { tonic: PitchClass::C, scale: ScaleId::Major },
        seed: 1,
        tracks,
        instruments: vec![instrument(); INSTRUMENTS],
        clips: vec![clip(2), clip(1), clip(1), clip(2), clip(1), clip(1)],
        patterns: vec![pattern(0, 1, 2), pattern(3, 4, 5), pattern(0, 4, 2)],
        song: vec![SongRow {
            pattern: PatternId(0),
            repeats: 1,
            muted_tracks: 0,
            transpose: 0,
            fill: false,
        }],
        buses: [Bus::default(), Bus::default()],
        master: Master::default(),
        samples: Samples::default(),
    }
}

#[derive(Debug, Clone)]
enum Change {
    Tempo(u32),
    DropInstrument,
    AddInstrument,
    InstrumentParam { instrument: usize, value: f32 },
    StepInstrument { clip: usize, instrument: Option<u16> },
    StepAt { clip: usize, lane: usize, position: u16, notes: usize },
    ClipGrid { clip: usize, step: StepDiv, length: Option<u16> },
    ClipLanes { clip: usize, lanes: usize },
    SwapClips { one: usize, other: usize },
    ShareClip { from: usize, to: usize },
    DropClip,
    TrackKit { track: usize, rows: usize },
    TrackMelodic { track: usize, instrument: u16 },
    TrackEmpty { track: usize },
    TrackLevel { track: usize, level: f32 },
    PatternClip { pattern: usize, track: usize, clip: Option<u16> },
    PatternBars { pattern: usize, bars: u8 },
    PatternMeter { pattern: usize, numerator: u8 },
    DropPattern,
    SongRow { pattern: u16, repeats: u8 },
}

fn step_div() -> impl Strategy<Value = StepDiv> {
    prop_oneof![
        Just(StepDiv::Sixteenth),
        Just(StepDiv::Eighth),
        Just(StepDiv::EighthTriplet),
        Just(StepDiv::ThirtySecond),
    ]
}

fn change() -> impl Strategy<Value = Change> {
    let clip = 0..CLIPS + 1;
    let pattern = 0..PATTERNS + 1;
    let track = 0..TRACKS + 1;
    let sound = 0..INSTRUMENTS + 2;
    let sound_id = || 0_u16..6;
    prop_oneof![
        prop_oneof![Just(3_999_u32), Just(9_000), Just(24_001)].prop_map(Change::Tempo),
        Just(Change::DropInstrument),
        Just(Change::AddInstrument),
        (sound, prop_oneof![Just(0.5_f32), Just(1.5)])
            .prop_map(|(instrument, value)| Change::InstrumentParam { instrument, value }),
        (clip.clone(), prop::option::of(sound_id()))
            .prop_map(|(clip, instrument)| Change::StepInstrument { clip, instrument }),
        (clip.clone(), 0_usize..3, prop_oneof![0_u16..20, 120_u16..130], 0_usize..8).prop_map(
            |(clip, lane, position, notes)| Change::StepAt { clip, lane, position, notes }
        ),
        (clip.clone(), step_div(), prop::option::of(0_u16..130))
            .prop_map(|(clip, step, length)| Change::ClipGrid { clip, step, length }),
        (clip.clone(), 0_usize..4).prop_map(|(clip, lanes)| Change::ClipLanes { clip, lanes }),
        (clip.clone(), clip.clone()).prop_map(|(one, other)| Change::SwapClips { one, other }),
        (clip.clone(), clip).prop_map(|(from, to)| Change::ShareClip { from, to }),
        Just(Change::DropClip),
        (track.clone(), 0_usize..4).prop_map(|(track, rows)| Change::TrackKit { track, rows }),
        (track.clone(), sound_id())
            .prop_map(|(track, instrument)| Change::TrackMelodic { track, instrument }),
        track.clone().prop_map(|track| Change::TrackEmpty { track }),
        (track.clone(), prop_oneof![Just(0.3_f32), Just(1.2)])
            .prop_map(|(track, level)| Change::TrackLevel { track, level }),
        (pattern.clone(), track, prop::option::of(0_u16..8))
            .prop_map(|(pattern, track, clip)| Change::PatternClip { pattern, track, clip }),
        (pattern.clone(), 0_u8..10)
            .prop_map(|(pattern, bars)| Change::PatternBars { pattern, bars }),
        (pattern, 1_u8..9)
            .prop_map(|(pattern, numerator)| Change::PatternMeter { pattern, numerator }),
        Just(Change::DropPattern),
        (0_u16..5, 0_u8..3).prop_map(|(pattern, repeats)| Change::SongRow { pattern, repeats }),
    ]
}

fn with_clip(project: &mut Project, clip: usize, change: impl FnOnce(&mut Clip)) {
    if let Some(clip) = project.clips.get_mut(clip) {
        change(Arc::make_mut(clip));
    }
}

fn with_track(project: &mut Project, track: usize, change: impl FnOnce(&mut Track)) {
    if let Some(track) = project.tracks.get_mut(track) {
        change(track);
    }
}

fn with_pattern(project: &mut Project, pattern: usize, change: impl FnOnce(&mut Pattern)) {
    if let Some(pattern) = project.patterns.get_mut(pattern) {
        change(Arc::make_mut(pattern));
    }
}

fn changed(valid: &Project, change: &Change) -> Project {
    let mut project = valid.clone();
    match *change {
        Change::Tempo(cbpm) => project.tempo_cbpm = cbpm,
        Change::DropInstrument => {
            project.instruments.pop();
        }
        Change::AddInstrument => project.instruments.push(instrument()),
        Change::InstrumentParam { instrument, value } => {
            if let Some(instrument) = project.instruments.get_mut(instrument) {
                Arc::make_mut(instrument).shell.insert(ParamId(0), value);
            }
        }
        Change::StepInstrument { clip, instrument } => with_clip(&mut project, clip, |clip| {
            for step in clip.lanes.iter_mut().flat_map(BTreeMap::values_mut) {
                step.instrument = instrument.map(InstrumentId);
            }
        }),
        Change::StepAt { clip, lane, position, notes } => with_clip(&mut project, clip, |clip| {
            if let Some(lane) = clip.lanes.get_mut(lane) {
                lane.insert(position, Step::new(vec![note(60); notes]));
            }
        }),
        Change::ClipGrid { clip, step, length } => with_clip(&mut project, clip, |clip| {
            clip.step = step;
            clip.length = length;
        }),
        Change::ClipLanes { clip, lanes } => with_clip(&mut project, clip, |clip| {
            clip.lanes.resize(lanes, BTreeMap::new());
        }),
        Change::SwapClips { one, other } => {
            if one < project.clips.len() && other < project.clips.len() {
                project.clips.swap(one, other);
            }
        }
        Change::ShareClip { from, to } => {
            if let Some(shared) = project.clips.get(from).cloned()
                && let Some(place) = project.clips.get_mut(to)
            {
                *place = shared;
            }
        }
        Change::DropClip => {
            project.clips.pop();
        }
        Change::TrackKit { track, rows } => with_track(&mut project, track, |track| {
            track.kind = TrackKind::Kit { rows: vec![kit_row(); rows] };
        }),
        Change::TrackMelodic { track, instrument } => with_track(&mut project, track, |track| {
            track.kind = TrackKind::Melodic { instrument: InstrumentId(instrument), line: None };
        }),
        Change::TrackEmpty { track } => with_track(&mut project, track, |track| {
            track.kind = TrackKind::Empty;
        }),
        Change::TrackLevel { track, level } => {
            with_track(&mut project, track, |track| track.level = level);
        }
        Change::PatternClip { pattern, track, clip } => {
            with_pattern(&mut project, pattern, |pattern| {
                if let Some(place) = pattern.clips.get_mut(track) {
                    *place = clip.map(ClipId);
                }
            });
        }
        Change::PatternBars { pattern, bars } => {
            with_pattern(&mut project, pattern, |pattern| pattern.bars = bars);
        }
        Change::PatternMeter { pattern, numerator } => {
            with_pattern(&mut project, pattern, |pattern| {
                pattern.meter =
                    Meter { numerator, denominator: 8, grouping: vec![1; usize::from(numerator)] };
            });
        }
        Change::DropPattern => {
            project.patterns.pop();
        }
        Change::SongRow { pattern, repeats } => {
            if let Some(row) = project.song.first_mut() {
                row.pattern = PatternId(pattern);
                row.repeats = repeats;
            }
        }
    }
    project
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    #[test]
    fn checking_only_what_changed_judges_every_change_as_checking_everything_does(
        changes in prop::collection::vec(change(), 1..30),
    ) {
        let mut valid = song();
        prop_assert_eq!(validate(&valid), Ok(()));
        for change in &changes {
            let next = changed(&valid, change);
            let judged = validate_change(&valid, &next);
            prop_assert_eq!(judged, validate(&next), "{:?}", change);
            if judged.is_ok() {
                valid = next;
            }
        }
    }
}

#[test]
fn a_step_naming_a_sound_that_was_removed_is_refused_though_its_clip_is_untouched() {
    let mut valid = song();
    valid.instruments.push(instrument());
    let named = InstrumentId(4);
    let step = Arc::make_mut(&mut valid.clips[1]).lanes[0].get_mut(&0).expect("a step");
    step.instrument = Some(named);
    assert_eq!(validate(&valid), Ok(()));
    let mut next = valid.clone();
    next.instruments.pop();
    assert_eq!(validate_change(&valid, &next), validate(&next));
    assert!(validate_change(&valid, &next).is_err());
}

#[test]
fn a_track_that_becomes_a_kit_refuses_the_untouched_chord_its_pattern_holds() {
    let mut valid = song();
    let lane = &mut Arc::make_mut(&mut valid.clips[4]).lanes[0];
    lane.insert(0, Step::new(vec![note(36), note(40)]));
    assert_eq!(validate(&valid), Ok(()));
    let mut next = valid.clone();
    next.tracks[1].kind = TrackKind::Kit { rows: vec![kit_row()] };
    let wrong = ModelError::WrongClip(PatternId(1), TrackId(1));
    assert_eq!(validate(&next), Err(wrong));
    assert_eq!(validate_change(&valid, &next), Err(wrong));
}

#[test]
fn a_song_equals_one_sharing_its_parts_and_differs_from_one_with_a_part_changed() {
    let song = song();
    let shared = song.clone();
    assert_eq!(song, shared);
    let mut rebuilt = song.clone();
    rebuilt.clips = song.clips.iter().map(|clip| Arc::new(Clip::clone(clip))).collect();
    assert_eq!(song, rebuilt, "equal parts need not be the same allocation");
    let mut changed = song.clone();
    Arc::make_mut(&mut changed.clips[5]).length = Some(8);
    assert_ne!(song, changed);
    let mut renamed = song.clone();
    Arc::make_mut(&mut renamed.patterns[2]).name = "Other".to_owned();
    assert_ne!(song, renamed);
    let mut retuned = song.clone();
    Arc::make_mut(&mut retuned.instruments[3]).shell.insert(ParamId(0), 0.5);
    assert_ne!(song, retuned);
}
