use lp_model::{Key, PitchClass, ScaleId};
use lp_theory::chord::{Chord, Member};
use lp_theory::melody::{self, LineNote, NoteRole};
use lp_theory::offer::{self, Ask, History, Idea, Offer, OfferText, Spice, Technique};
use lp_theory::span;
use lp_theory::suggest::{BassNote, MelodyNote, Range};
use lp_theory::text::{Slot, Term};
use lp_theory::{diatonic, key};

use crate::common::BAR;
use crate::offering::{Song, major, minor, rendered};

const BASS: Range = Range { low: 28, high: 52 };
const MELODY: Range = Range { low: 60, high: 84 };
const BEAT: u32 = 960;

fn bass(song: &Song, technique: Technique) -> Vec<(Offer, Vec<BassNote>)> {
    offer::technique_pool(technique, &song.written(), BASS)
        .into_iter()
        .map(|offer| match &offer.idea {
            Idea::Bass(notes) => {
                let notes = notes.clone();
                (offer, notes)
            }
            other => panic!("{other:?} is not a bass line"),
        })
        .collect()
}

fn tune(song: &Song, technique: Technique) -> Vec<(Offer, Vec<MelodyNote>)> {
    offer::technique_pool(technique, &song.written(), MELODY)
        .into_iter()
        .map(|offer| match &offer.idea {
            Idea::Melody(notes) => {
                let notes = notes.clone();
                (offer, notes)
            }
            other => panic!("{other:?} is not a melody"),
        })
        .collect()
}

fn chord_at(song: &Song, tick: u32) -> Chord {
    song.spans.iter().find(|s| s.contains(tick)).map(|s| s.chord).unwrap()
}

fn songs() -> Vec<Song> {
    vec![
        Song::new(major("C"), "C Am F G"),
        Song::new(minor("A"), "Am Dm E7 Am"),
        Song::new(major("E♭"), "E♭ Cm A♭ B♭7"),
        Song::new(major("G"), "G C"),
    ]
}

fn step(from: u8, to: u8) -> bool {
    matches!(from.abs_diff(to), 1 | 2)
}

fn line(notes: &[(u32, u8, u32)]) -> Vec<LineNote> {
    notes
        .iter()
        .map(|(tick, pitch, gate)| LineNote { tick: *tick, pitch: *pitch, gate: *gate })
        .collect()
}

#[test]
fn a_walking_bass_has_a_note_on_every_beat_and_steps_into_each_change() {
    for song in songs() {
        let lines = bass(&song, Technique::WalkingBass);
        assert_ne!(lines.len(), 0);
        let length = span::length(&song.spans);
        for (offer, notes) in lines {
            let ticks: Vec<u32> = notes.iter().map(|n| n.tick).collect();
            assert_eq!(ticks, (0..length / BEAT).map(|n| n * BEAT).collect::<Vec<_>>());
            for pair in notes.windows(2) {
                let changes = chord_at(&song, pair[0].tick) != chord_at(&song, pair[1].tick);
                if changes {
                    assert!(step(pair[0].pitch, pair[1].pitch), "{:?}", song.chords());
                }
                assert!(pair[0].pitch.abs_diff(pair[1].pitch) <= 12);
            }
            let analysed = melody::roles(
                song.key,
                &line(&notes.iter().map(|n| (n.tick, n.pitch, n.gate)).collect::<Vec<_>>()),
                &song.spans,
            );
            for (note, role) in notes.iter().zip(analysed) {
                if note.tick % BAR == 0 {
                    assert_eq!(PitchClass::of(note.pitch), chord_at(&song, note.tick).lowest());
                    assert!(matches!(
                        role.map(|r| r.role),
                        Some(NoteRole::ChordTone | NoteRole::Resolution)
                    ));
                }
            }
            let Some(Term::Note { class, .. }) = offer.reason.value(Slot::Note) else {
                panic!("no note")
            };
            let Some(Term::Chord(target)) = offer.reason.value(Slot::Chord) else {
                panic!("no chord")
            };
            let into = notes
                .windows(2)
                .find(|pair| chord_at(&song, pair[1].tick) != chord_at(&song, pair[0].tick))
                .unwrap();
            assert_eq!(
                (*class, *target),
                (PitchClass::of(into[0].pitch), chord_at(&song, into[1].tick))
            );
            assert_eq!(offer.reason.value(Slot::First), Some(&Term::Chord(song.chords()[0])));
        }
    }
}

#[test]
fn root_and_fifth_octaves_and_off_beats_do_what_they_are_called() {
    for song in songs() {
        for (offer, notes) in bass(&song, Technique::RootAndFifth) {
            for span in &song.spans {
                let fifth = span.chord.tone(Member::Fifth).unwrap();
                let heard: Vec<&BassNote> =
                    notes.iter().filter(|n| span.contains(n.tick)).collect();
                assert_eq!(
                    PitchClass::of(heard[0].pitch),
                    span.chord.lowest(),
                    "the root comes first"
                );
                assert!(
                    heard
                        .iter()
                        .all(|n| [span.chord.lowest(), fifth].contains(&PitchClass::of(n.pitch)))
                );
                assert!(
                    heard.iter().any(|n| PitchClass::of(n.pitch) == fifth),
                    "{:?}",
                    song.chords()
                );
            }
            let fifth = song.chords()[0].tone(Member::Fifth).unwrap();
            assert_eq!(classes(offer.reason.value(Slot::Note)), [fifth]);
        }
        for (_, notes) in bass(&song, Technique::Octaves) {
            for span in &song.spans {
                let mut heard: Vec<u8> =
                    notes.iter().filter(|n| span.contains(n.tick)).map(|n| n.pitch).collect();
                heard.sort_unstable();
                heard.dedup();
                assert!(heard.iter().all(|p| PitchClass::of(*p) == span.chord.lowest()));
                assert!(matches!(heard.as_slice(), [low, high] if high - low == 12), "{heard:?}");
            }
        }
        for (_, notes) in bass(&song, Technique::OffBeatBass) {
            assert!(notes.iter().all(|n| n.tick % BEAT == BEAT / 2));
        }
    }
}

#[test]
fn a_line_locked_to_the_users_rhythm_plays_only_where_it_hits() {
    let onsets = [0, 720, 1440, 2880, BAR + 480, BAR + 1920];
    let song = Song::new(major("C"), "C Am").with_onsets(&onsets);
    let lines = bass(&song, Technique::KickLock);
    assert_ne!(lines.len(), 0);
    for (_, notes) in lines {
        assert!(notes.iter().all(|n| onsets.contains(&n.tick)));
    }
    assert_eq!(bass(&Song::new(major("C"), "C Am"), Technique::KickLock).len(), 0);
    let echoed = tune(&song, Technique::RhythmEcho);
    assert_ne!(echoed.len(), 0);
    for (_, notes) in echoed {
        assert_eq!(notes.iter().map(|n| n.tick).collect::<Vec<_>>(), onsets);
    }
}

#[test]
fn approach_notes_lean_into_the_chord_they_name() {
    for song in songs() {
        for (offer, notes) in bass(&song, Technique::ApproachNotes) {
            for pair in notes.windows(2) {
                if chord_at(&song, pair[0].tick) != chord_at(&song, pair[1].tick) {
                    assert!(step(pair[0].pitch, pair[1].pitch));
                }
            }
            let named = classes(offer.reason.value(Slot::Note))[0];
            assert!(notes.iter().any(|n| PitchClass::of(n.pitch) == named));
        }
    }
    assert_eq!(bass(&Song::new(major("C"), "C"), Technique::ApproachNotes).len(), 0);
}

fn classes(term: Option<&Term>) -> Vec<PitchClass> {
    match term {
        Some(Term::Notes { classes, .. }) => classes.clone(),
        Some(Term::Note { class, .. }) => vec![*class],
        _ => Vec::new(),
    }
}

fn strong_beats_hold_chord_tones(song: &Song, notes: &[MelodyNote]) {
    for note in notes.iter().filter(|n| n.strong) {
        assert!(
            chord_at(song, note.tick).contains(PitchClass::of(note.pitch)),
            "{:?}",
            song.chords()
        );
        assert!(matches!(note.role, NoteRole::ChordTone | NoteRole::Resolution), "{:?}", note.role);
    }
}

fn weak_beats_pass_or_turn(notes: &[MelodyNote]) {
    for note in notes.iter().filter(|n| !n.strong) {
        assert!(
            matches!(
                note.role,
                NoteRole::ChordTone
                    | NoteRole::Passing
                    | NoteRole::Neighbour
                    | NoteRole::Resolution
            ),
            "{:?}",
            note.role
        );
    }
}

fn bars(notes: &[MelodyNote]) -> Vec<Vec<MelodyNote>> {
    let count = notes.iter().map(|n| n.tick / BAR).max().map_or(0, |last| last + 1);
    (0..count).map(|bar| notes.iter().copied().filter(|n| n.tick / BAR == bar).collect()).collect()
}

fn scale_position(key: Key, pitch: u8) -> Option<i32> {
    let scale = key::pitch_classes(key::harmony(key));
    let index = scale.iter().position(|c| *c == PitchClass::of(pitch))?;
    let tonic_pitch = i32::from(pitch) - i32::from(PitchClass::of(pitch).above(key.tonic));
    Some(
        tonic_pitch.div_euclid(12) * i32::try_from(scale.len()).ok()?
            + i32::try_from(index).ok()?,
    )
}

#[test]
fn every_melody_idea_puts_chord_tones_on_strong_beats() {
    for song in songs() {
        for technique in [
            Technique::ChordToneLine,
            Technique::MotifRepeated,
            Technique::MotifSequenced,
            Technique::MotifAnswered,
            Technique::Arpeggio,
        ] {
            for (_, notes) in tune(&song, technique) {
                assert_ne!(notes.len(), 0);
                strong_beats_hold_chord_tones(&song, &notes);
                if technique != Technique::ChordToneLine {
                    weak_beats_pass_or_turn(&notes);
                }
                assert!(notes.iter().all(|n| (MELODY.low..=MELODY.high).contains(&n.pitch)));
            }
        }
    }
}

#[test]
fn a_repeated_motif_keeps_its_rhythm_and_every_note_that_still_fits() {
    for song in songs() {
        let ideas = tune(&song, Technique::MotifRepeated);
        assert_ne!(ideas.len(), 0);
        for (offer, notes) in ideas {
            let laps = bars(&notes);
            let figure = &laps[0];
            for lap in &laps {
                let rhythm = |bar: &[MelodyNote]| {
                    bar.iter().map(|n| (n.tick % BAR, n.strong)).collect::<Vec<_>>()
                };
                assert_eq!(rhythm(lap), rhythm(figure));
                for (note, stated) in lap.iter().zip(figure) {
                    if note.strong
                        && chord_at(&song, note.tick).contains(PitchClass::of(stated.pitch))
                    {
                        assert_eq!(note.pitch, stated.pitch);
                    }
                }
            }
            let mut said: Vec<PitchClass> =
                figure.iter().map(|n| PitchClass::of(n.pitch)).collect();
            said.dedup();
            assert_eq!(classes(offer.reason.value(Slot::Line)), said);
        }
    }
}

#[test]
fn a_sequenced_motif_keeps_its_shape_along_the_scale() {
    for song in
        songs().into_iter().filter(|s| s.chords().iter().all(|c| diatonic::contains(s.key, *c)))
    {
        let ideas = tune(&song, Technique::MotifSequenced);
        assert_ne!(ideas.len(), 0, "{:?}", song.chords());
        for (offer, notes) in ideas {
            let laps = bars(&notes);
            let shape = |bar: &[MelodyNote]| -> Vec<i32> {
                bar.windows(2)
                    .map(|p| {
                        scale_position(song.key, p[1].pitch).unwrap()
                            - scale_position(song.key, p[0].pitch).unwrap()
                    })
                    .collect()
            };
            for lap in &laps {
                assert_eq!(shape(lap), shape(&laps[0]), "{:?}", song.chords());
            }
            assert_eq!(classes(offer.reason.value(Slot::Note)), [PitchClass::of(laps[1][0].pitch)]);
        }
    }
    assert_eq!(tune(&Song::new(minor("A"), "Am Dm E7 Am"), Technique::MotifSequenced).len(), 0);
}

#[test]
fn an_answer_keeps_the_rhythm_turns_the_other_way_and_comes_to_rest() {
    let answered: usize =
        songs().iter().map(|song| tune(song, Technique::MotifAnswered).len()).sum();
    assert_ne!(answered, 0);
    for song in songs() {
        for (offer, notes) in tune(&song, Technique::MotifAnswered) {
            let laps = bars(&notes);
            let (call, answer) = (&laps[0], &laps[1]);
            let rhythm = |bar: &[MelodyNote]| bar.iter().map(|n| n.tick % BAR).collect::<Vec<_>>();
            assert_eq!(rhythm(call), rhythm(answer));
            let turn = |bar: &[MelodyNote]| {
                bar.iter()
                    .map(|n| i32::from(n.pitch) - i32::from(bar[0].pitch))
                    .find(|d| *d != 0)
                    .map(i32::signum)
            };
            assert_eq!(turn(answer), turn(call).map(|t| -t));
            let rest = answer.last().unwrap();
            assert!(chord_at(&song, rest.tick).contains(PitchClass::of(rest.pitch)));
            assert_eq!(classes(offer.reason.value(Slot::Final)), [PitchClass::of(rest.pitch)]);
        }
    }
}

#[test]
fn broken_chords_play_only_the_chord() {
    for song in songs() {
        for (_, notes) in tune(&song, Technique::Arpeggio) {
            assert!(
                notes.iter().all(|n| chord_at(&song, n.tick).contains(PitchClass::of(n.pitch)))
            );
            assert!(
                notes
                    .iter()
                    .all(|n| n.role == NoteRole::ChordTone || n.role == NoteRole::Resolution)
            );
        }
    }
}

#[test]
fn bass_and_melody_offers_are_drawn_like_chords() {
    let song = Song::new(major("C"), "C Am F G").with_onsets(&[0, 1440, 1920, 2880]);
    let history = History::default();
    let ask = Ask { count: 3, seed: 5, history: &history, style: None };
    let lines = offer::bass_offers(&song.written(), BASS, &ask);
    let tunes = offer::melody_offers(&song.written(), MELODY, &ask);
    assert_eq!((lines.len(), tunes.len()), (3, 3));
    for offers in [&lines, &tunes] {
        let techniques: std::collections::BTreeSet<Technique> =
            offers.iter().map(|o| o.technique).collect();
        assert_eq!(techniques.len(), 3);
        for offer in offers {
            let supplied: Vec<Slot> = offer.reason.values.iter().map(|v| v.slot).collect();
            assert_eq!(supplied, offer.reason.key.slots());
            assert_eq!(offer.reason.value(Slot::First), Some(&Term::Chord(song.chords()[0])));
        }
    }
    assert_eq!(offer::bass_pool(&Song::new(major("C"), "").written(), BASS).len(), 0);
}

fn scales(song: &Song) -> Vec<Offer> {
    offer::scale_pool(&song.written())
}

fn scale_offer(song: &Song, scale: ScaleId) -> Option<Offer> {
    scales(song).into_iter().find(|o| o.idea == Idea::Scale(Key { tonic: song.key.tonic, scale }))
}

#[test]
fn a_scale_offer_names_the_notes_it_changes_and_its_mood() {
    let song = Song::new(major("C"), "");
    let dorian = scale_offer(&song, ScaleId::Dorian).unwrap();
    assert_eq!(dorian.reason.key, OfferText::MoodDorian);
    assert_eq!(rendered(song.key, &dorian, Slot::Note), "E♭–B♭");
    assert_eq!(rendered(song.key, &dorian, Slot::Plain), "E–B");
    let lydian = scale_offer(&song, ScaleId::Lydian).unwrap();
    assert_eq!(
        (rendered(song.key, &lydian, Slot::Note), rendered(song.key, &lydian, Slot::Plain)),
        ("F♯".to_owned(), "F".to_owned())
    );
    let fewer = scale_offer(&song, ScaleId::MajorPentatonic).unwrap();
    assert_eq!(rendered(song.key, &fewer, Slot::Plain), "F–B");
    assert_eq!(scale_offer(&song, ScaleId::MinorPentatonic), None);
    let a = Song::new(minor("A"), "");
    assert_eq!(
        rendered(a.key, &scale_offer(&a, ScaleId::MinorPentatonic).unwrap(), Slot::Plain),
        "B–F"
    );
    let related: Vec<String> = scales(&song)
        .into_iter()
        .filter(|o| o.technique == Technique::RelatedKey)
        .map(|o| rendered(song.key, &o, Slot::Target))
        .collect();
    for target in ["Am", "G", "F"] {
        assert!(related.contains(&target.to_owned()), "{related:?}");
    }
}

#[test]
fn a_scale_that_clashes_with_more_of_the_users_chords_is_spicier() {
    let song = Song::new(major("C"), "Am Dm");
    let spice = |scale| scale_offer(&song, scale).unwrap().spice;
    assert_eq!(spice(ScaleId::Mixolydian), Spice::Safe);
    assert_eq!(spice(ScaleId::Lydian), Spice::Warm);
    assert!(spice(ScaleId::Phrygian) > spice(ScaleId::Lydian));
    let offers = offer::scale_offers(
        &song.written(),
        &Ask { count: 3, seed: 1, history: &History::default(), style: None },
    );
    let spices: std::collections::BTreeSet<Spice> = offers.iter().map(|o| o.spice).collect();
    assert_eq!(spices.len(), 3);
}
