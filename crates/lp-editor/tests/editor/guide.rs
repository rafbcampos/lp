use std::sync::Arc;

use lp_editor::protocol::{
    Action, ChordNotes, Event, GuideLevel, Harmony, OfferPlace, OfferView, OfferWrites, Reason,
};
use lp_engine::command::Command;
use lp_model::{ChordQuality, Meter, PitchClass, Project, TrackId, TrackKind, TrackRole};

use crate::support::Rig;

const BAR: u32 = 3_840;
const FIRST_VOICED_CLIP: u16 = 1_024;

fn blank() -> Rig {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig.act(Action::NewSong);
    rig
}

fn doc(rig: &Rig) -> Arc<Project> {
    Arc::clone(rig.editor.project().expect("a song is open"))
}

fn chord(step: u16, root: PitchClass, quality: ChordQuality) -> Action {
    Action::PutChord { step, root, quality, bass: None }
}

fn four_chords(rig: &mut Rig) -> Vec<Command> {
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    rig.act(chord(16, PitchClass::A, ChordQuality::Minor));
    rig.act(chord(32, PitchClass::F, ChordQuality::Major));
    rig.commands(chord(48, PitchClass::G, ChordQuality::Major))
}

fn harmony(rig: &Rig) -> Harmony {
    rig.editor
        .state()
        .into_iter()
        .find_map(|event| match event {
            Event::Harmony(harmony) => Some(harmony),
            _ => None,
        })
        .expect("the open song's harmony")
}

fn chord_ideas(rig: &Rig) -> Vec<OfferView> {
    rig.editor
        .state()
        .into_iter()
        .find_map(|event| match event {
            Event::Offers(offers) => {
                offers.lanes.into_iter().find(|lane| lane.place == OfferPlace::Chords)
            }
            _ => None,
        })
        .map_or_else(Vec::new, |lane| lane.offers)
}

fn guide_of(rig: &Rig, step: u16) -> Vec<GuideLevel> {
    let shown = harmony(rig).chords.into_iter().find(|chord| chord.step == step);
    shown.expect("a chord there").guide.into_iter().map(|row| row.level).collect()
}

fn level(guide: &[GuideLevel], class: PitchClass) -> GuideLevel {
    guide[usize::from(class.semitones())]
}

fn voiced_chords(commands: &[Command]) -> Vec<Vec<u8>> {
    let mut chords: Vec<(i32, Vec<u8>)> = Vec::new();
    let mut open = false;
    for command in commands {
        match command {
            Command::ClipBegin(begin) => open = begin.clip.0 >= FIRST_VOICED_CLIP,
            Command::ClipEnd => open = false,
            Command::ClipNote(note) if open => match chords.last_mut() {
                Some((tick, pitches)) if *tick == note.tick => pitches.push(note.pitch),
                _ => chords.push((note.tick, vec![note.pitch])),
            },
            _ => {}
        }
    }
    chords
        .into_iter()
        .map(|(_, mut pitches)| {
            pitches.sort_unstable();
            pitches
        })
        .collect()
}

#[test]
fn each_chord_says_what_every_row_is_to_it_where_it_sounds() {
    use GuideLevel::{Outside, Root, Scale, Tone};
    let mut rig = blank();
    rig.act(chord(0, PitchClass::C, ChordQuality::Major));
    rig.act(chord(8, PitchClass::A, ChordQuality::Minor));
    rig.act(Action::PutChord {
        step: 16,
        root: PitchClass::C,
        quality: ChordQuality::Major,
        bass: Some(PitchClass::E),
    });
    rig.act(chord(32, PitchClass::F, ChordQuality::Minor));
    let shown = harmony(&rig).chords;
    let spans: Vec<(u16, u32, u32)> =
        shown.iter().map(|chord| (chord.step, chord.start_tick, chord.end_tick)).collect();
    assert_eq!(spans, [(0, 0, 1_920), (8, 1_920, 3_840), (16, 3_840, 7_680), (32, 7_680, 11_520)]);
    let c = guide_of(&rig, 0);
    let classes = [PitchClass::C, PitchClass::E, PitchClass::G, PitchClass::D, PitchClass::Cs];
    assert_eq!(classes.map(|class| level(&c, class)), [Root, Tone, Tone, Scale, Outside]);
    let a = guide_of(&rig, 8);
    let classes = [PitchClass::A, PitchClass::C, PitchClass::G];
    assert_eq!(
        classes.map(|class| level(&a, class)),
        [Root, Tone, Scale],
        "the guide changes mid-bar"
    );
    let slash = guide_of(&rig, 16);
    assert_eq!([PitchClass::C, PitchClass::E].map(|class| level(&slash, class)), [Root, Tone]);
    let borrowed = guide_of(&rig, 32);
    assert_eq!(
        [PitchClass::F, PitchClass::Gs, PitchClass::A].map(|class| level(&borrowed, class)),
        [Root, Tone, Scale],
        "a borrowed chord's tone outside the key is still a chord tone"
    );
    let words = &harmony(&rig).chords[0].guide;
    assert_eq!(words[usize::from(PitchClass::E.semitones())].words, "E is the third of C");
    assert_eq!(words[usize::from(PitchClass::C.semitones())].words, "C is the root of C");
    assert_eq!(words[usize::from(PitchClass::Cs.semitones())].words, "");
}

#[test]
fn the_guide_follows_a_moved_chord_and_another_meter() {
    let mut rig = blank();
    four_chords(&mut rig);
    rig.act(Action::MoveChord { step: 32, to: 40 });
    let spans: Vec<(u32, u32)> =
        harmony(&rig).chords.iter().map(|chord| (chord.start_tick, chord.end_tick)).collect();
    assert_eq!(spans[1], (BAR, BAR + BAR + BAR / 2), "Am's rows are coloured until F begins");
    let mut other = blank();
    let six_eight = Meter { numerator: 6, denominator: 8, grouping: vec![3, 3] };
    other.act(Action::NewPattern { meter: six_eight, bars: 1 });
    other.act(chord(0, PitchClass::D, ChordQuality::Minor));
    other.act(chord(6, PitchClass::G, ChordQuality::Major));
    let spans: Vec<(u32, u32)> =
        harmony(&other).chords.iter().map(|chord| (chord.start_tick, chord.end_tick)).collect();
    assert_eq!(spans, [(0, 1_440), (1_440, 2_880)]);
    assert_eq!(level(&guide_of(&other, 6), PitchClass::B), GuideLevel::Tone);
}

#[test]
fn every_chord_of_an_idea_carries_its_own_guide_before_it_is_kept() {
    let rig = blank();
    let idea = chord_ideas(&rig).into_iter().next().expect("an idea");
    let OfferWrites::Chords { chords, .. } = idea.writes else { panic!("a chord idea") };
    assert_ne!(chords.len(), 0);
    for chord in chords {
        assert_eq!(chord.guide.len(), 12);
        let roots = chord.guide.iter().filter(|row| row.level == GuideLevel::Root).count();
        assert_eq!(roots, 1, "{}", chord.name);
    }
}

fn lead_with_four_chords() -> (Rig, TrackId) {
    let mut rig = blank();
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    four_chords(&mut rig);
    (rig, TrackId(1))
}

fn written(rig: &Rig, track: TrackId) -> Vec<(u16, Vec<u8>, u32)> {
    let project = doc(rig);
    let clip = project.patterns[0].clips[track.index()].and_then(|id| project.clip(id).cloned());
    let Some(clip) = clip else { return Vec::new() };
    clip.lanes[0]
        .iter()
        .map(|(step, at)| {
            let mut pitches: Vec<u8> = at.notes.iter().map(|note| note.pitch).collect();
            pitches.sort_unstable();
            (*step, pitches, at.notes.first().map_or(0, |note| note.gate_ticks))
        })
        .collect()
}

fn has_chords_track(project: &Project) -> bool {
    project.tracks.iter().any(|track| matches!(track.kind, TrackKind::Chords { .. }))
}

#[test]
fn write_the_notes_puts_the_chords_track_voicing_on_a_melodic_track_as_one_undo() {
    let (mut rig, lead) = lead_with_four_chords();
    let before = doc(&rig);
    let all = Action::WriteChordNotes { track: lead, chords: ChordNotes::All };
    assert_eq!(rig.rejection(all), None);
    let steps = written(&rig, lead);
    let placed: Vec<(u16, u32)> = steps.iter().map(|(step, _, gate)| (*step, *gate)).collect();
    assert_eq!(placed, [(0, BAR), (16, BAR), (32, BAR), (48, BAR)]);
    let mut heard = blank();
    heard.act(Action::AddTrack { role: TrackRole::Chords });
    let voiced = voiced_chords(&four_chords(&mut heard));
    let pitches: Vec<Vec<u8>> = steps.into_iter().map(|(_, pitches, _)| pitches).collect();
    assert_eq!(pitches, voiced, "the notes are the voicing a Chords track plays");
    rig.act(Action::Undo);
    assert_eq!(*doc(&rig), *before, "one undo takes every written note back");
    assert!(!has_chords_track(&doc(&rig)), "writing the notes adds no Chords track");

    rig.act(Action::WriteChordNotes { track: lead, chords: ChordNotes::One { step: 16 } });
    let steps: Vec<u16> = written(&rig, lead).into_iter().map(|(step, ..)| step).collect();
    assert_eq!(steps, [16]);
}

#[test]
fn write_the_notes_is_refused_where_the_person_has_written_and_on_a_track_without_notes() {
    let (mut rig, lead) = lead_with_four_chords();
    rig.act(Action::PutNote { track: lead, step: 32, pitch: 72, velocity: None, gesture_id: None });
    let mine = doc(&rig);
    let all = Action::WriteChordNotes { track: lead, chords: ChordNotes::All };
    assert_eq!(rig.rejection(all), Some(Reason::StepsInTheWay));
    assert_eq!(*doc(&rig), *mine, "nothing the person wrote is touched");
    let free = Action::WriteChordNotes { track: lead, chords: ChordNotes::One { step: 16 } };
    assert_eq!(rig.rejection(free), None, "a chord whose steps are free is written");
    let drums = Action::WriteChordNotes { track: TrackId(0), chords: ChordNotes::All };
    assert_eq!(rig.rejection(drums), Some(Reason::WrongTrackKind));
    let nowhere = Action::WriteChordNotes { track: lead, chords: ChordNotes::One { step: 3 } };
    assert_eq!(rig.rejection(nowhere), Some(Reason::UnknownChord));
}

#[test]
fn write_the_notes_of_an_idea_keeps_its_chords_and_writes_them_as_one_undo() {
    let mut rig = blank();
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    let before = doc(&rig);
    let idea = chord_ideas(&rig).into_iter().next().expect("an idea");
    let chords = ChordNotes::Offer { offer: idea.offer };
    assert_eq!(rig.rejection(Action::WriteChordNotes { track: TrackId(1), chords }), None);
    let kept = doc(&rig).patterns[0].chords.len();
    assert!(kept > 0, "the idea's chords are kept");
    assert_eq!(written(&rig, TrackId(1)).len(), kept, "one written step per chord");
    rig.act(Action::Undo);
    assert_eq!(*doc(&rig), *before);
}
