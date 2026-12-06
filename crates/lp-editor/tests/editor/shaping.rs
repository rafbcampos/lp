use std::sync::Arc;

use lp_editor::protocol::{Action, ChordNotes, ChordView, Event, GuideLevel, Reason};
use lp_engine::command::Command;
use lp_model::{
    ChordEvent, ChordQuality, PitchClass, Project, RowId, Tones, TrackId, TrackKind, TrackRole,
};

use crate::support::Rig;

const FIRST_VOICED_CLIP: u16 = 1_024;

fn blank() -> Rig {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig.act(Action::NewSong);
    rig
}

fn with_c_major() -> Rig {
    let mut rig = blank();
    rig.act(Action::PutChord {
        step: 0,
        root: PitchClass::C,
        quality: ChordQuality::Major,
        bass: None,
    });
    rig
}

fn doc(rig: &Rig) -> Arc<Project> {
    Arc::clone(rig.editor.project().expect("a song is open"))
}

fn stored(rig: &Rig) -> ChordEvent {
    doc(rig).patterns[0].chords[0]
}

fn shown(rig: &Rig) -> ChordView {
    let harmony = rig.editor.state().into_iter().find_map(|event| match event {
        Event::Harmony(harmony) => Some(harmony),
        _ => None,
    });
    harmony.expect("the open song's harmony").chords.into_iter().next().expect("a chord")
}

fn toggle(pitch: PitchClass) -> Action {
    Action::ToggleChordTone { step: 0, pitch }
}

fn over(bass: Option<PitchClass>) -> Action {
    Action::SetChordBass { step: 0, bass }
}

fn kind(quality: ChordQuality) -> Action {
    Action::SetChordQuality { step: 0, quality }
}

fn classes(pitches: &[u8]) -> Vec<PitchClass> {
    let mut classes: Vec<PitchClass> = pitches.iter().map(|pitch| PitchClass::of(*pitch)).collect();
    classes.sort_unstable();
    classes.dedup();
    classes
}

fn voiced(commands: &[Command]) -> Vec<u8> {
    let mut open = false;
    let mut pitches = Vec::new();
    for command in commands {
        match command {
            Command::ClipBegin(begin) => open = begin.clip.0 >= FIRST_VOICED_CLIP,
            Command::ClipEnd => open = false,
            Command::ClipNote(note) if open => pitches.push(note.pitch),
            _ => {}
        }
    }
    pitches.sort_unstable();
    pitches
}

#[test]
fn a_tone_that_completes_a_named_chord_renames_it_and_one_undo_takes_it_back() {
    let mut rig = with_c_major();
    let before = doc(&rig);
    assert_eq!(rig.rejection(toggle(PitchClass::As)), None);
    let seventh = shown(&rig);
    assert_eq!((seventh.name.as_str(), seventh.quality), ("C7", ChordQuality::Dominant7));
    assert_eq!(seventh.tones, [PitchClass::C, PitchClass::E, PitchClass::G, PitchClass::As]);
    assert_eq!(stored(&rig), ChordEvent::plain(0, PitchClass::C, ChordQuality::Dominant7));
    rig.act(Action::Undo);
    assert_eq!(*doc(&rig), *before);
    rig.act(toggle(PitchClass::E));
    rig.act(toggle(PitchClass::F));
    assert_eq!(stored(&rig), ChordEvent::plain(0, PitchClass::C, ChordQuality::Sus4));
}

#[test]
fn a_shape_with_no_name_of_its_own_keeps_its_base_and_says_what_changed() {
    let mut rig = with_c_major();
    rig.act(toggle(PitchClass::D));
    assert_eq!(shown(&rig).name, "Cadd9");
    let added = ChordEvent {
        added: Tones::of([2]),
        ..ChordEvent::plain(0, PitchClass::C, ChordQuality::Major)
    };
    assert_eq!(stored(&rig), added);
    rig.act(toggle(PitchClass::D));
    rig.act(toggle(PitchClass::As));
    rig.act(toggle(PitchClass::G));
    assert_eq!(shown(&rig).name, "C7(no5)");
    assert_eq!(
        (stored(&rig).quality, stored(&rig).omitted),
        (ChordQuality::Dominant7, Tones::of([7]))
    );
    rig.act(Action::MoveChord { step: 0, to: 8 });
    assert_eq!(shown(&rig).name, "C7(no5)", "a moved chord keeps its shape");
}

#[test]
fn the_root_stays_and_a_chord_that_is_not_there_cannot_be_shaped() {
    let mut rig = with_c_major();
    let before = doc(&rig);
    let named = |root: &str| Some(Reason::ChordKeepsItsRoot { root: root.to_owned() });
    assert_eq!(rig.rejection(toggle(PitchClass::C)), named("C"));
    rig.act(Action::PutChord {
        step: 8,
        root: PitchClass::As,
        quality: ChordQuality::Major,
        bass: None,
    });
    let flat = Action::ToggleChordTone { step: 8, pitch: PitchClass::As };
    assert_eq!(rig.rejection(flat), named("B♭"), "the root is spelled as the chord spells it");
    rig.act(Action::Undo);
    let missing = Action::ToggleChordTone { step: 4, pitch: PitchClass::D };
    assert_eq!(rig.rejection(missing), Some(Reason::UnknownChord));
    let missing = Action::SetChordBass { step: 4, bass: Some(PitchClass::E) };
    assert_eq!(rig.rejection(missing), Some(Reason::UnknownChord));
    assert_eq!(*doc(&rig), *before);
}

#[test]
fn any_note_can_be_the_lowest_and_the_chords_track_plays_it_at_the_bottom() {
    let mut rig = with_c_major();
    rig.act(Action::AddTrack { role: TrackRole::Chords });
    let lowest =
        |commands: &[Command]| voiced(commands).first().map(|pitch| PitchClass::of(*pitch));
    let commands = rig.commands(over(Some(PitchClass::E)));
    assert_eq!((shown(&rig).name.as_str(), lowest(&commands)), ("C/E", Some(PitchClass::E)));
    let commands = rig.commands(over(Some(PitchClass::Fs)));
    assert_eq!((shown(&rig).name.as_str(), lowest(&commands)), ("C/F♯", Some(PitchClass::Fs)));
    assert!(classes(&voiced(&commands)).contains(&PitchClass::Fs));
    rig.act(Action::Undo);
    assert_eq!(shown(&rig).name, "C/E", "a change of bass is one undo");
    rig.act(over(Some(PitchClass::C)));
    assert_eq!(stored(&rig).bass, None, "the root below is no slash chord");
    rig.act(over(Some(PitchClass::G)));
    rig.act(over(None));
    assert_eq!(shown(&rig).name, "C");
    rig.act(over(Some(PitchClass::E)));
    rig.act(toggle(PitchClass::E));
    assert_eq!(shown(&rig).name, "C5", "a note taken out no longer holds the bass");
}

#[test]
fn everything_that_sounds_or_guides_uses_the_tones_the_chord_really_has() {
    use PitchClass::{C, D, E, G};
    let mut rig = with_c_major();
    rig.act(Action::AddTrack { role: TrackRole::Chords });
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    rig.act(toggle(D));
    let commands = rig.commands(toggle(G));
    assert_eq!(classes(&voiced(&commands)), [C, D, E], "the Chords track plays the shape");
    let chord = shown(&rig);
    assert_eq!(chord.name, "C(add9,no5)");
    assert_eq!(chord.tones, [C, E, D]);
    assert_eq!(classes(&chord.pitches), [C, D, E]);
    assert_eq!(chord.pitches, voiced(&commands), "the chord is heard as its track plays it");
    let level = |class: PitchClass| chord.guide[usize::from(class.semitones())].level;
    assert_eq!(
        [C, D, E, G].map(level),
        [GuideLevel::Root, GuideLevel::Tone, GuideLevel::Tone, GuideLevel::Scale]
    );
    assert_eq!(chord.guide[usize::from(D.semitones())].words, "D is the ninth of C(add9,no5)");
    let project = doc(&rig);
    let lead = project.tracks.iter().position(|track| {
        matches!(track.kind, TrackKind::Melodic { .. }) && track.role() == Some(TrackRole::Lead)
    });
    let lead = lead.and_then(TrackId::from_index).expect("a lead track");
    rig.act(Action::WriteChordNotes { track: lead, chords: ChordNotes::All });
    let project = doc(&rig);
    let clip = project.patterns[0].clips[lead.index()].and_then(|clip| project.clip(clip));
    let written: Vec<u8> = clip.expect("a written clip").lanes[RowId(0).index()][&0]
        .notes
        .iter()
        .map(|note| note.pitch)
        .collect();
    assert_eq!(classes(&written), [C, D, E], "the written notes are the shape");
}

#[test]
fn the_shape_lists_twelve_notes_from_the_root_and_what_each_would_make() {
    let mut rig = blank();
    rig.act(Action::PutChord {
        step: 0,
        root: PitchClass::G,
        quality: ChordQuality::Major,
        bass: None,
    });
    rig.act(toggle(PitchClass::A));
    let chord = shown(&rig);
    assert_eq!(chord.name, "Gadd9");
    let names: Vec<&str> = chord.shape.iter().map(|tone| tone.name.as_str()).collect();
    assert_eq!(names, ["G", "A♭", "A", "A♯", "B", "C", "C♯", "D", "E♭", "E", "F", "F♯"]);
    assert_eq!(chord.shape[0].pitch, PitchClass::G);
    let sounding: Vec<(&str, Option<&str>, bool)> = chord
        .shape
        .iter()
        .filter(|tone| tone.sounds)
        .map(|tone| (tone.name.as_str(), tone.role.as_deref(), tone.added))
        .collect();
    assert_eq!(
        sounding,
        [
            ("G", Some("root"), false),
            ("A", Some("ninth"), true),
            ("B", Some("third"), false),
            ("D", Some("fifth"), false)
        ]
    );
    let silent = chord.shape.iter().filter(|tone| !tone.sounds);
    assert!(silent.clone().all(|tone| tone.role.is_none() && !tone.added));
    let outside: Vec<&str> =
        chord.shape.iter().filter(|tone| !tone.in_key).map(|tone| tone.name.as_str()).collect();
    assert_eq!(outside, ["A♭", "A♯", "C♯", "E♭", "F♯"]);
    let makes = |name: &str| {
        let tone = chord.shape.iter().find(|tone| tone.name == name).expect("a note");
        tone.makes.clone()
    };
    assert_eq!(makes("G"), None, "the root cannot be taken out");
    assert_eq!(makes("A").as_deref(), Some("G"));
    assert_eq!(makes("F").as_deref(), Some("G9"));
    assert_eq!(makes("F♯").as_deref(), Some("Gmaj9"));
    assert_eq!(makes("B").as_deref(), Some("Gsus2"));
    assert_eq!(makes("E").as_deref(), Some("G6/9"));
    rig.act(toggle(PitchClass::F));
    assert_eq!(shown(&rig).name, "G9", "the chord becomes what the shape said it would");
}

#[test]
fn each_sounding_note_can_be_put_below_and_one_of_them_is() {
    let mut rig = with_c_major();
    rig.act(toggle(PitchClass::As));
    let listed = |rig: &Rig| -> Vec<(String, String, bool)> {
        shown(rig)
            .inversions
            .into_iter()
            .map(|below| (below.name, below.word, below.current))
            .collect()
    };
    let entry = |name: &str, word: &str, current| (name.to_owned(), word.to_owned(), current);
    assert_eq!(
        listed(&rig),
        [
            entry("C7", "root below", true),
            entry("C7/E", "third below", false),
            entry("C7/G", "fifth below", false),
            entry("C7/B♭", "seventh below", false),
        ]
    );
    rig.act(over(Some(PitchClass::G)));
    let current: Vec<bool> = listed(&rig).into_iter().map(|(.., current)| current).collect();
    assert_eq!(current, [false, false, true, false]);
    rig.act(over(Some(PitchClass::D)));
    assert_eq!(listed(&rig).last(), Some(&entry("C7/D", "D below", true)));
    assert_eq!(shown(&rig).inversions.last().map(|below| below.bass), Some(PitchClass::D));
}

#[test]
fn a_chord_says_in_a_sentence_or_two_what_its_colour_does() {
    let mut rig = with_c_major();
    let plain = shown(&rig).said;
    rig.act(toggle(PitchClass::As));
    let seventh = shown(&rig).said;
    rig.act(toggle(PitchClass::Cs));
    let rubbed = shown(&rig).said;
    rig.act(toggle(PitchClass::G));
    let thinned = shown(&rig).said;
    rig.act(over(Some(PitchClass::E)));
    let turned = shown(&rig).said;
    assert_eq!(shown(&rig).name, "C7(♭9,no5)/E");
    let all = [&plain, &seventh, &rubbed, &thinned, &turned];
    for said in all {
        let sentences = said.matches(". ").count() + 1;
        assert!((1..=2).contains(&sentences), "{said}");
        assert!(!said.contains('{') && said.ends_with('.'), "{said}");
    }
    assert_ne!(plain, seventh, "a named chord has words of its own");
    assert!(rubbed.starts_with(&seventh), "the chord it was is still described: {rubbed}");
    assert!(rubbed.contains("D♭ sits"), "the added note is named: {rubbed}");
    assert!(thinned.contains("D♭ grinding"), "the added note is still named: {thinned}");
    assert!(thinned.contains("G left out"), "the note left out is named: {thinned}");
    assert!(turned.contains("D♭ grinding") && turned.contains("G left out"), "{turned}");
    assert!(turned.contains("E, its third, is the lowest note"), "the bass is named: {turned}");
}

#[test]
fn what_a_chord_says_covers_every_note_that_was_added_or_left_out() {
    let mut rig = with_c_major();
    rig.act(toggle(PitchClass::A));
    let sixth = shown(&rig).said;
    assert!(sixth.contains("bright and settled") && sixth.contains("A is the sixth"), "{sixth}");
    rig.act(toggle(PitchClass::D));
    assert_eq!(
        shown(&rig).said,
        "A bright major chord with A sweetening it and D adding air on top."
    );
    let mut rig = with_c_major();
    for changed in [PitchClass::As, PitchClass::Cs, PitchClass::E] {
        rig.act(toggle(changed));
    }
    let bare = shown(&rig).said;
    assert!(bare.starts_with("A bare chord with D♭ ") && bare.contains("E left out"), "{bare}");
    let mut rig = with_c_major();
    for added in [PitchClass::As, PitchClass::Cs, PitchClass::Ds, PitchClass::Fs, PitchClass::Gs] {
        rig.act(toggle(added));
    }
    rig.act(over(Some(PitchClass::Fs)));
    let crowded = shown(&rig);
    assert_eq!(crowded.name, "C7(♭9,♯9,♯11,♭13)/F♯");
    for note in ["D♭", "D♯", "F♯", "A♭"] {
        assert!(crowded.said.contains(note), "{note} is missing from: {}", crowded.said);
    }
    assert!(crowded.said.starts_with("A leaning dominant seventh chord with "), "{}", crowded.said);
    assert_eq!(crowded.said.matches(". ").count(), 1, "{}", crowded.said);
    assert!(crowded.said.ends_with('.') && !crowded.said.contains('{'), "{}", crowded.said);
}

#[test]
fn a_change_of_shape_is_heard_on_trial_without_touching_the_song() {
    let mut rig = with_c_major();
    rig.act(Action::Play);
    let before = doc(&rig);
    let commands = rig.commands(Action::Audition { action: Box::new(toggle(PitchClass::As)) });
    assert!(classes(&voiced(&commands)).contains(&PitchClass::As));
    let commands = rig.commands(Action::Audition { action: Box::new(over(Some(PitchClass::G))) });
    assert_eq!(voiced(&commands).first().map(|pitch| PitchClass::of(*pitch)), Some(PitchClass::G));
    assert_eq!(*doc(&rig), *before, "the song is untouched");
}

#[test]
fn the_catalog_brings_every_word_the_shaper_shows() {
    let rig = blank();
    let catalog = rig.editor.state().into_iter().find_map(|event| match event {
        Event::Catalog(catalog) => Some(catalog),
        _ => None,
    });
    let words = catalog.expect("a catalog").chord_words.shaper;
    assert_eq!((words.notes.word.as_str(), words.lowest.word.as_str()), ("Notes", "Lowest note"));
    for template in [&words.adding, &words.removing] {
        assert!(template.contains("{note}") && template.contains("{chord}"), "{template}");
    }
    assert!(words.becoming.contains("{kind}") && words.becoming.contains("{chord}"));
    let labels = [
        &words.kind.word,
        &words.kind.about,
        &words.root_stays,
        &words.added,
        &words.outside_key,
        &words.hear,
        &words.back.word,
        &words.back.about,
        &words.instead.word,
        &words.instead.about,
    ];
    assert!(labels.into_iter().all(|label| !label.is_empty()));
}

#[test]
fn a_change_of_kind_keeps_the_added_notes_and_the_lowest_note_and_is_one_undo() {
    let mut rig = with_c_major();
    rig.act(toggle(PitchClass::A));
    rig.act(over(Some(PitchClass::E)));
    assert_eq!(shown(&rig).name, "C6/E");
    let before = doc(&rig);
    assert_eq!(rig.rejection(kind(ChordQuality::Minor)), None);
    assert_eq!(shown(&rig).name, "Cm6/E");
    let kept = ChordEvent {
        bass: Some(PitchClass::E),
        added: Tones::of([9]),
        ..ChordEvent::plain(0, PitchClass::C, ChordQuality::Minor)
    };
    assert_eq!(stored(&rig), kept);
    rig.act(Action::Undo);
    assert_eq!(*doc(&rig), *before);
    rig.act(toggle(PitchClass::G));
    rig.act(kind(ChordQuality::Sus4));
    assert_eq!(shown(&rig).name, "Csus4(add6,no5)/E", "a note taken out stays out");
    rig.act(kind(ChordQuality::Major9));
    assert_eq!(shown(&rig).name, "Cmaj13(no5)/E", "a note the new kind brings is no longer added");
    let missing = Action::SetChordQuality { step: 4, quality: ChordQuality::Minor };
    assert_eq!(rig.rejection(missing), Some(Reason::UnknownChord));
}

#[test]
fn a_chord_lists_the_kinds_it_can_become_and_each_makes_the_chord_it_names() {
    let mut rig = with_c_major();
    rig.act(toggle(PitchClass::A));
    let kinds = shown(&rig).kinds;
    let listed: Vec<(&str, &str, bool)> =
        kinds.iter().map(|kind| (kind.word.as_str(), kind.name.as_str(), kind.current)).collect();
    assert_eq!(
        listed,
        [
            ("major", "C6", true),
            ("minor", "Cm6", false),
            ("seventh", "Cmaj7(add13)", false),
            ("ninth", "Cmaj13", false),
            ("sus2", "Csus2(add6)", false),
            ("sus4", "Csus4(add6)", false),
        ]
    );
    assert!(kinds.iter().all(|kind| kind.about.ends_with('.')));
    for offered in kinds {
        let mut rig = with_c_major();
        rig.act(toggle(PitchClass::A));
        rig.act(kind(offered.quality));
        assert_eq!(shown(&rig).name, offered.name);
        let current: Vec<String> = shown(&rig)
            .kinds
            .into_iter()
            .filter(|kind| kind.current)
            .map(|kind| kind.word)
            .collect();
        assert_eq!(current, [offered.word]);
    }
}

#[test]
fn a_change_of_kind_is_heard_on_trial_without_touching_the_song() {
    let mut rig = with_c_major();
    rig.act(Action::Play);
    let before = doc(&rig);
    let trial = Action::Audition { action: Box::new(kind(ChordQuality::Minor)) };
    let commands = rig.commands(trial);
    assert!(classes(&voiced(&commands)).contains(&PitchClass::Ds));
    assert_eq!(*doc(&rig), *before, "the song is untouched");
}
