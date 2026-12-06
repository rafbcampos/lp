use std::collections::BTreeMap;
use std::sync::Arc;

use lp_editor::protocol::{Action, Reason};
use lp_engine::command::{self as cmd, Command};
use lp_model::{
    ChordPart, ChordQuality, ChordRhythm, ChordSpread, Meter, PitchClass, Project, TrackId,
    TrackKind, TrackRole, limits,
};

use crate::support::Rig;

const BAR: u32 = 3_840;
const FIRST_VOICED_CLIP: u16 = 1_024;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Sounded {
    tick: i32,
    gate: u32,
    pitches: Vec<u8>,
}

fn voiced_parts(commands: &[Command]) -> BTreeMap<u16, Vec<Sounded>> {
    let mut parts: BTreeMap<u16, Vec<Sounded>> = BTreeMap::new();
    let mut open: Option<u16> = None;
    for command in commands {
        match command {
            Command::ClipBegin(begin) if begin.clip.0 >= FIRST_VOICED_CLIP => {
                open = Some(begin.clip.0);
                parts.insert(begin.clip.0, Vec::new());
            }
            Command::ClipEnd => open = None,
            Command::ClipNote(note) => {
                let Some(chords) = open.and_then(|clip| parts.get_mut(&clip)) else { continue };
                match chords.last_mut() {
                    Some(last) if last.tick == note.tick => last.pitches.push(note.pitch),
                    _ => chords.push(Sounded {
                        tick: note.tick,
                        gate: note.gate,
                        pitches: vec![note.pitch],
                    }),
                }
            }
            _ => {}
        }
    }
    parts
}

fn only_part(commands: &[Command]) -> Vec<Sounded> {
    let parts = voiced_parts(commands);
    assert_eq!(parts.len(), 1, "one voiced part was sent: {parts:?}");
    parts.into_values().next().unwrap_or_default()
}

fn classes(pitches: &[u8]) -> Vec<PitchClass> {
    let mut classes: Vec<PitchClass> = pitches.iter().map(|pitch| PitchClass::of(*pitch)).collect();
    classes.sort_unstable();
    classes.dedup();
    classes
}

fn chord(step: u16, root: PitchClass, quality: ChordQuality) -> Action {
    Action::PutChord { step, root, quality, bass: None }
}

fn doc(rig: &Rig) -> Arc<Project> {
    Arc::clone(rig.editor.project().expect("a song is open"))
}

fn chords_track(project: &Project) -> Option<TrackId> {
    let index =
        project.tracks.iter().position(|track| matches!(track.kind, TrackKind::Chords { .. }))?;
    TrackId::from_index(index)
}

fn blank() -> Rig {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig.act(Action::NewSong);
    rig
}

fn played() -> Rig {
    let mut rig = blank();
    rig.act(Action::AddTrack { role: TrackRole::Chords });
    rig
}

fn patterns_sent(commands: &[Command]) -> Vec<cmd::SetPattern> {
    commands
        .iter()
        .filter_map(|command| match command {
            Command::SetPattern(set) => Some(*set),
            _ => None,
        })
        .collect()
}

fn four_chords(rig: &mut Rig) -> Vec<Command> {
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    rig.act(chord(16, PitchClass::A, ChordQuality::Minor));
    rig.act(chord(32, PitchClass::F, ChordQuality::Major));
    rig.commands(chord(48, PitchClass::G, ChordQuality::Major))
}

#[test]
fn a_kept_chord_is_a_guide_that_plays_nothing_until_a_chords_track_is_added() {
    let mut rig = blank();
    let before = doc(&rig);
    let commands = rig.commands(chord(0, PitchClass::C, ChordQuality::Major));
    assert_eq!(chords_track(&doc(&rig)), None, "placing a chord adds no track");
    assert!(voiced_parts(&commands).is_empty(), "and nothing plays it");
    let commands = rig.commands(Action::AddTrack { role: TrackRole::Chords });
    let track = chords_track(&doc(&rig)).expect("the Chords track the person added");
    let part = only_part(&commands);
    assert_eq!(part.len(), 1);
    assert_eq!(part[0].tick, 0);
    assert_eq!(part[0].gate, BAR, "the only chord lasts the whole bar");
    assert_eq!(classes(&part[0].pitches), [PitchClass::C, PitchClass::E, PitchClass::G]);
    let sent = patterns_sent(&commands);
    assert!(
        sent.iter().any(|set| { set.clips }[track.index()].0 >= FIRST_VOICED_CLIP),
        "the pattern plays the voiced part on the chords track"
    );
    rig.act(Action::Undo);
    rig.act(Action::Undo);
    assert_eq!(*doc(&rig), *before, "the track and the chord are two edits");
}

#[test]
fn the_voiced_notes_are_never_written_into_the_song() {
    let mut rig = played();
    four_chords(&mut rig);
    let project = doc(&rig);
    let track = chords_track(&project).expect("a chords track");
    assert!(project.patterns.iter().all(|pattern| pattern.clips[track.index()].is_none()));
    assert!(project.clips.is_empty(), "no step was written anywhere");
    let state = rig.editor.state();
    let clips = state.iter().filter(|event| matches!(event, lp_editor::protocol::Event::Clip(_)));
    assert_eq!(clips.count(), 0, "no clip is shown as the person's steps");
}

#[test]
fn each_chord_sounds_at_its_bar_and_moves_little_to_the_next() {
    use PitchClass::{A, B, C, D, E, F, G};
    let mut rig = played();
    let commands = four_chords(&mut rig);
    assert_eq!(doc(&rig).patterns[0].bars, 4, "the pattern grew to hold bar four");
    let part = only_part(&commands);
    let ticks: Vec<(i32, u32)> = part.iter().map(|chord| (chord.tick, chord.gate)).collect();
    let bar = i32::try_from(BAR).expect("short");
    assert_eq!(ticks, [(0, BAR), (bar, BAR), (2 * bar, BAR), (3 * bar, BAR)]);
    let heard: Vec<Vec<PitchClass>> = part.iter().map(|chord| classes(&chord.pitches)).collect();
    assert_eq!(heard, [vec![C, E, G], vec![C, E, A], vec![C, F, A], vec![D, G, B]]);
    for (one, next) in part.iter().zip(part.iter().cycle().skip(1)) {
        let moved: u32 =
            one.pitches.iter().zip(&next.pitches).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
        assert!(moved <= 8, "{:?} to {:?} moved {moved} semitones", one.pitches, next.pitches);
    }
    let part_range =
        ChordPart { rhythm: ChordRhythm::Held, spread: ChordSpread::Close, low: 53, high: 77 };
    let track = chords_track(&doc(&rig)).expect("a chords track");
    assert!(
        matches!(doc(&rig).tracks[track.index()].kind, TrackKind::Chords { part, .. } if part == part_range)
    );
    assert!(part.iter().flat_map(|chord| &chord.pitches).all(|pitch| (53..=77).contains(pitch)));
}

#[test]
fn the_same_song_is_voiced_the_same_way_every_time() {
    let mut one = played();
    let mut other = played();
    assert_eq!(only_part(&four_chords(&mut one)), only_part(&four_chords(&mut other)));
}

#[test]
fn a_chord_held_over_bars_rings_until_the_next_and_the_last_until_the_loop() {
    let mut rig = played();
    rig.act(chord(48, PitchClass::G, ChordQuality::Dominant7));
    let commands = rig.commands(chord(0, PitchClass::C, ChordQuality::Major));
    let part = only_part(&commands);
    let held: Vec<(i32, u32)> = part.iter().map(|chord| (chord.tick, chord.gate)).collect();
    let bar = i32::try_from(BAR).expect("short");
    assert_eq!(held, [(0, 3 * BAR), (3 * bar, BAR)]);
    assert_eq!(part[1].pitches.len(), 4, "a seventh chord keeps its four voices");
}

#[test]
fn a_chord_changes_in_the_middle_of_a_bar_and_in_another_meter() {
    let mut rig = played();
    let three_four = Meter { numerator: 3, denominator: 4, grouping: vec![1, 1, 1] };
    rig.act(Action::NewPattern { meter: three_four, bars: 2 });
    rig.act(chord(0, PitchClass::D, ChordQuality::Minor));
    let commands = rig.commands(chord(6, PitchClass::G, ChordQuality::Major));
    let part = only_part(&commands);
    let held: Vec<(i32, u32)> = part.iter().map(|chord| (chord.tick, chord.gate)).collect();
    assert_eq!(held, [(0, 1_440), (1_440, 5_760 - 1_440)]);
    let played = patterns_sent(&commands);
    let new_pattern = played.iter().find(|set| set.pattern.0 == 1).expect("pattern B is sent");
    assert_eq!({ new_pattern.length }, 5_760);
}

#[test]
fn a_lane_with_no_chords_plays_nothing() {
    let mut rig = played();
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    let track = chords_track(&doc(&rig)).expect("a chords track");
    let commands = rig.commands(Action::RemoveChord { step: 0 });
    assert!(voiced_parts(&commands).is_empty());
    assert!(commands.iter().any(|command| matches!(command, Command::ClipRemove(removed) if removed.clip.0 >= FIRST_VOICED_CLIP)));
    let played = patterns_sent(&commands);
    assert!(played.iter().all(|set| { set.clips }[track.index()] == cmd::ClipId::NONE));
}

#[test]
fn moving_a_chord_sets_where_the_one_before_it_ends() {
    let mut rig = played();
    four_chords(&mut rig);
    let commands = rig.commands(Action::MoveChord { step: 32, to: 40 });
    let part = only_part(&commands);
    let held: Vec<(i32, u32)> = part.iter().map(|chord| (chord.tick, chord.gate)).collect();
    let bar = i32::try_from(BAR).expect("short");
    assert_eq!(
        held,
        [(0, BAR), (bar, BAR + BAR / 2), (2 * bar + bar / 2, BAR / 2), (3 * bar, BAR)]
    );
    assert_eq!(rig.rejection(Action::MoveChord { step: 40, to: 48 }), Some(Reason::OutOfRange));
    assert_eq!(rig.rejection(Action::MoveChord { step: 8, to: 12 }), Some(Reason::UnknownChord));
    assert_eq!(rig.rejection(Action::MoveChord { step: 40, to: 64 }), Some(Reason::OutOfRange));
    rig.act(Action::Undo);
    let steps: Vec<u16> = doc(&rig).patterns[0].chords.iter().map(|chord| chord.step).collect();
    assert_eq!(steps, [0, 16, 32, 48]);
}

#[test]
fn a_chords_track_changes_its_range_and_spread_and_is_voiced_again() {
    let mut rig = played();
    four_chords(&mut rig);
    let track = chords_track(&doc(&rig)).expect("a chords track");
    let low = ChordPart { rhythm: ChordRhythm::Held, spread: ChordSpread::Open, low: 40, high: 64 };
    let commands = rig.commands(Action::SetChordPart { track, part: low });
    let part = only_part(&commands);
    assert!(part.iter().flat_map(|chord| &chord.pitches).all(|pitch| (40..=64).contains(pitch)));
    let narrow = ChordPart { low: 60, high: 66, ..low };
    assert_eq!(
        rig.rejection(Action::SetChordPart { track, part: narrow }),
        Some(Reason::OutOfRange)
    );
    assert_eq!(
        rig.rejection(Action::SetChordPart { track: TrackId(0), part: low }),
        Some(Reason::WrongTrackKind)
    );
}

#[test]
fn a_chord_is_heard_on_trial_without_touching_the_song() {
    let mut rig = blank();
    rig.act(Action::Play);
    let before = doc(&rig);
    let trial = Action::Audition { action: Box::new(chord(0, PitchClass::A, ChordQuality::Minor)) };
    let commands = rig.commands(trial);
    let part = only_part(&commands);
    assert_eq!(classes(&part[0].pitches), [PitchClass::C, PitchClass::E, PitchClass::A]);
    assert_eq!(*doc(&rig), *before, "the song is untouched");
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
}

#[test]
fn the_engine_already_holds_a_chords_sound_before_the_song_has_one() {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    let commands = rig.commands(Action::NewSong);
    assert_eq!(chords_track(&doc(&rig)), None);
    let melodic: Vec<cmd::SetTrack> = commands
        .iter()
        .filter_map(|command| match command {
            Command::SetTrack(set) if set.kind == cmd::TRACK_MELODIC => Some(*set),
            _ => None,
        })
        .collect();
    assert_eq!(melodic.len(), 1, "one track stands ready to sound a pad");
    let ready = melodic[0];
    let commands = rig.commands(chord(0, PitchClass::C, ChordQuality::Major));
    assert!(voiced_parts(&commands).is_empty(), "the ready sound plays no kept chord");
    let commands = rig.commands(Action::AddTrack { role: TrackRole::Chords });
    let track = chords_track(&doc(&rig)).expect("a chords track");
    assert_eq!(usize::from(ready.track.0), track.index(), "the Chords track lands on that track");
    assert!(
        !commands
            .iter()
            .any(|command| matches!(command, Command::SetTrack(_) | Command::SetInstrument(_))),
        "the sound that was ready is the one the chords play"
    );
}

#[test]
fn a_chords_track_mutes_and_solos_like_any_track() {
    let mut rig = played();
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    let track = chords_track(&doc(&rig)).expect("a chords track");
    let commands = rig.commands(Action::SetTrackMute { track, mute: true });
    assert!(commands.iter().any(|command| matches!(command,
        Command::SetTrackState(state) if usize::from(state.track.0) == track.index() && state.mute == 1)));
}

#[test]
fn every_role_adds_its_own_kind_of_track() {
    let mut rig = blank();
    for role in [TrackRole::Bass, TrackRole::Chords, TrackRole::Lead, TrackRole::Drums] {
        rig.act(Action::AddTrack { role });
    }
    let roles: Vec<Option<TrackRole>> =
        doc(&rig).tracks.iter().take(5).map(lp_model::Track::role).collect();
    assert_eq!(
        roles,
        [
            Some(TrackRole::Drums),
            Some(TrackRole::Bass),
            Some(TrackRole::Chords),
            Some(TrackRole::Lead),
            Some(TrackRole::Drums)
        ]
    );
    let free = doc(&rig).tracks.iter().filter(|track| track.kind == TrackKind::Empty).count();
    assert_eq!(free, limits::TRACKS - 5);
}

fn harmony(rig: &Rig) -> lp_editor::protocol::Harmony {
    rig.editor
        .state()
        .into_iter()
        .find_map(|event| match event {
            lp_editor::protocol::Event::Harmony(harmony) => Some(harmony),
            _ => None,
        })
        .expect("the open song's harmony is part of the state")
}

fn mixes(rig: &Rig) -> Vec<lp_editor::protocol::TrackMix> {
    let events = rig.editor.state().into_iter();
    events
        .filter_map(|event| match event {
            lp_editor::protocol::Event::TrackMix(mix) => Some(mix),
            _ => None,
        })
        .collect()
}

#[test]
fn the_palette_holds_the_keys_chords_voiced_for_the_track_that_sounds_them() {
    use lp_editor::protocol::{ChordColour, ChordFunction};
    let mut rig = blank();
    let palette = harmony(&rig).palette;
    let names: Vec<&str> = palette.pads.iter().map(|pad| pad.chord.name.as_str()).collect();
    assert_eq!(names, ["C", "Dm", "Em", "F", "G", "Am", "Bdim", "Fm", "E♭", "A♭", "B♭"]);
    assert_eq!(palette.track, Some(TrackId(1)), "the pads sound on the track that stands ready");
    let first = &palette.pads[0];
    assert_eq!((first.function, first.borrowed), (ChordFunction::Home, false));
    assert_eq!(first.chord.numeral, "I");
    assert_eq!(classes(&first.chord.pitches), [PitchClass::C, PitchClass::E, PitchClass::G]);
    assert!(palette.pads.iter().all(|pad| pad.chord.pitches.iter().all(|p| (53..=77).contains(p))));
    let colours: Vec<ChordColour> = first.colours.iter().map(|colour| colour.colour).collect();
    assert_eq!(
        colours,
        [
            ChordColour::Seventh,
            ChordColour::Ninth,
            ChordColour::Sus2,
            ChordColour::Sus4,
            ChordColour::ThirdInBass,
            ChordColour::FifthInBass
        ]
    );
    let slash = &first.colours[4];
    let placed =
        Action::PutChord { step: 0, root: slash.root, quality: slash.quality, bass: slash.bass };
    rig.act(placed);
    assert_eq!(harmony(&rig).palette.track, Some(TrackId(1)), "a kept chord keeps the ready sound");
    let commands = rig.commands(Action::AddTrack { role: TrackRole::Chords });
    assert_eq!(only_part(&commands)[0].pitches[0] % 12, PitchClass::E.semitones());
    let track = chords_track(&doc(&rig));
    assert_eq!(harmony(&rig).palette.track, track);
}

#[test]
fn a_track_added_for_a_role_brings_a_sound_and_a_range_made_for_it() {
    let mut rig = blank();
    rig.act(Action::AddTrack { role: TrackRole::Bass });
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    let shown = mixes(&rig);
    let bass = shown.iter().find(|mix| mix.track == TrackId(1)).expect("the bass track");
    assert_eq!(bass.name, "Bass");
    assert_eq!(bass.role, Some(TrackRole::Bass));
    assert_eq!(bass.range.map(|range| (range.low, range.high)), Some((28, 52)));
    let lead = shown.iter().find(|mix| mix.track == TrackId(2)).expect("the lead track");
    assert_eq!(lead.range.map(|range| (range.low, range.high)), Some((60, 84)));
    let project = doc(&rig);
    let sound = |track: usize| {
        let id = project.tracks[track].instrument(0).expect("a sound");
        project.instrument(id).expect("kept").name.clone()
    };
    assert_eq!(
        (sound(1), sound(2)),
        ("Round Analog Bass".to_owned(), "Soft Square Lead".to_owned())
    );
    rig.act(Action::FocusTrack { track: TrackId(1) });
    let keys = rig.editor.state().into_iter().find_map(|event| match event {
        lp_editor::protocol::Event::PlaySurface(surface) => Some(surface),
        _ => None,
    });
    let lowest = keys.and_then(|surface| surface.pads.first().map(|pad| pad.pitch));
    assert_eq!(lowest, Some(24), "the bass keys start at the C below its range");
}

#[test]
fn an_older_melodic_track_on_a_bass_or_lead_sound_takes_that_role_when_opened() {
    let mut rig = blank();
    rig.act(Action::AddTrack { role: TrackRole::Bass });
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    let mut older = Project::clone(&doc(&rig));
    for track in &mut older.tracks {
        if let TrackKind::Melodic { line, .. } = &mut track.kind {
            *line = None;
        }
    }
    let mut disk = crate::support::Disk::default();
    disk.files.insert("song-1.json".to_owned(), lp_model::to_json(&older).expect("saves"));
    let mut reopened = Rig::on(disk);
    reopened.act(Action::OpenSong { song: lp_editor::protocol::SongId(1) });
    let roles: Vec<Option<TrackRole>> =
        doc(&reopened).tracks.iter().take(3).map(lp_model::Track::role).collect();
    assert_eq!(roles, [Some(TrackRole::Drums), Some(TrackRole::Bass), Some(TrackRole::Lead)]);
}

#[test]
fn a_chord_an_idea_would_place_names_the_pad_that_plays_it() {
    use lp_editor::protocol::{Event, OfferPlace, OfferWrites};
    let rig = blank();
    let pads: Vec<String> =
        harmony(&rig).palette.pads.into_iter().map(|pad| pad.chord.name).collect();
    let state = rig.editor.state();
    let lanes = state.iter().find_map(|event| match event {
        Event::Offers(offers) => Some(offers.lanes.clone()),
        _ => None,
    });
    let chords_lane = lanes
        .into_iter()
        .flatten()
        .find(|lane| lane.place == OfferPlace::Chords)
        .expect("chord ideas for a blank song");
    let mut named = 0;
    for offer in chords_lane.offers {
        let OfferWrites::Chords { chords, .. } = offer.writes else { continue };
        for chord in chords {
            let on_a_pad = pads.iter().position(|name| *name == chord.name);
            assert_eq!(chord.pad.map(usize::from), on_a_pad, "{}", chord.name);
            named += usize::from(on_a_pad.is_some());
        }
    }
    assert!(named > 0, "some idea uses a chord of the palette");
}

const RATE: f64 = 48_000.0;
const WINDOW: usize = 16_384;
const BAR_FRAMES: usize = 96_000;
const FULL_SCALE: f64 = 8_388_607.0;

fn hertz(pitch: u8) -> f64 {
    440.0 * 2_f64.powf((f64::from(pitch) - 69.0) / 12.0)
}

fn power(window: &[f64], pitch: u8) -> f64 {
    let step = std::f64::consts::TAU * hertz(pitch) / RATE;
    let size = f64::from(u32::try_from(window.len()).expect("short"));
    let (mut re, mut im) = (0.0, 0.0);
    for (sample, at) in window.iter().zip((0_u32..).map(f64::from)) {
        let hann = 0.5 - 0.5 * (std::f64::consts::TAU * at / size).cos();
        re += sample * hann * (step * at).cos();
        im -= sample * hann * (step * at).sin();
    }
    re * re + im * im
}

fn rendered(project: &Project) -> Vec<f64> {
    let mut disk = crate::support::Disk::default();
    disk.files.insert("song-1.json".to_owned(), lp_model::to_json(project).expect("saves"));
    let mut rig = Rig::on(disk);
    rig.act(Action::EngineReady);
    rig.act(Action::OpenSong { song: lp_editor::protocol::SongId(1) });
    let samples = crate::export::Exported::whole(&mut rig).samples();
    samples.iter().step_by(2).map(|sample| f64::from(*sample) / FULL_SCALE).collect()
}

fn heard_in_bar(left: &[f64], bar: usize, chord: &[u8]) {
    let start = bar * BAR_FRAMES + BAR_FRAMES / 4;
    let window = &left[start..start + WINDOW];
    let held = classes(chord);
    let neighbours: Vec<u8> = chord
        .iter()
        .flat_map(|pitch| [pitch - 1, pitch + 1])
        .filter(|pitch| !held.contains(&PitchClass::of(*pitch)))
        .collect();
    let mean = |pitches: &[u8]| {
        let count = f64::from(u32::try_from(pitches.len()).expect("short"));
        pitches.iter().map(|pitch| power(window, *pitch)).sum::<f64>() / count
    };
    let (sounding, beside) = (mean(chord), mean(&neighbours));
    assert!(
        sounding > 30.0 * beside,
        "bar {bar}: {chord:?} at {sounding:e} against its neighbours at {beside:e}"
    );
}

#[test]
fn a_rendered_song_sounds_each_chord_in_its_bar_and_a_transposed_row_moves_them() {
    let mut rig = played();
    rig.act(Action::SetTrackMute { track: TrackId(0), mute: true });
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    let commands = rig.commands(chord(16, PitchClass::G, ChordQuality::Major));
    let part = only_part(&commands);
    let project = doc(&rig);
    assert_eq!(project.song.len(), 1, "the new song plays its one pattern once");
    let left = rendered(&project);
    assert!(left.len() >= 2 * BAR_FRAMES, "two bars were rendered");
    heard_in_bar(&left, 0, &part[0].pitches);
    heard_in_bar(&left, 1, &part[1].pitches);

    let mut transposed = Project::clone(&project);
    transposed.song[0].transpose = 2;
    let left = rendered(&transposed);
    let up = |pitches: &[u8]| pitches.iter().map(|pitch| pitch + 2).collect::<Vec<u8>>();
    heard_in_bar(&left, 0, &up(&part[0].pitches));
    heard_in_bar(&left, 1, &up(&part[1].pitches));
}
