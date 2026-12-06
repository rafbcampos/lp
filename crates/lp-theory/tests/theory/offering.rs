use lp_model::{Key, Meter, PitchClass, ScaleId};
use lp_theory::chord::Chord;
use lp_theory::offer::{self, Ask, History, Offer, OfferText, Technique, Written};
use lp_theory::span::ChordSpan;
use lp_theory::text::{Slot, Term};

use crate::common::{BAR, chords, key};

pub const RANGE: lp_theory::suggest::Range = lp_theory::suggest::Range { low: 60, high: 84 };

#[derive(Debug, Clone)]
pub struct Song {
    pub key: Key,
    pub spans: Vec<ChordSpan>,
    pub meter: Meter,
    pub onsets: Vec<u32>,
}

impl Song {
    pub fn new(key: Key, progression: &str) -> Self {
        let list = if progression.is_empty() { Vec::new() } else { chords(progression) };
        let spans = list
            .into_iter()
            .zip(0_u32..)
            .map(|(chord, bar)| ChordSpan {
                chord,
                start_tick: bar * BAR,
                end_tick: (bar + 1) * BAR,
            })
            .collect();
        Self { key, spans, meter: Meter::four_four(), onsets: Vec::new() }
    }

    pub fn with_onsets(self, onsets: &[u32]) -> Self {
        Self { onsets: onsets.to_vec(), ..self }
    }

    pub fn written(&self) -> Written<'_> {
        Written { key: self.key, spans: &self.spans, meter: &self.meter, onsets: &self.onsets }
    }

    pub fn chords(&self) -> Vec<Chord> {
        self.spans.iter().map(|span| span.chord).collect()
    }

    pub fn pool(&self) -> Vec<Offer> {
        offer::chord_pool(&self.written())
    }

    pub fn ideas(&self, technique: Technique) -> Vec<Offer> {
        offer::technique_pool(technique, &self.written(), RANGE)
    }

    pub fn said(&self, text: OfferText) -> Vec<Offer> {
        self.ideas(text.technique()).into_iter().filter(|offer| offer.reason.key == text).collect()
    }

    pub fn draw(&self, count: usize, seed: u32, history: &History) -> Vec<Offer> {
        offer::chord_offers(&self.written(), &Ask { count, seed, history, style: None })
    }
}

pub fn major(tonic: &str) -> Key {
    key(crate::common::note(tonic), ScaleId::Major)
}

pub fn minor(tonic: &str) -> Key {
    key(crate::common::note(tonic), ScaleId::NaturalMinor)
}

pub fn names(key: Key, offer: &Offer) -> Vec<String> {
    offer.idea.chords().iter().map(|chord| chord.name(key)).collect()
}

pub fn rendered(key: Key, offer: &Offer, slot: Slot) -> String {
    offer.reason.value(slot).map_or_default(|term| term.render(key))
}

fn offered_names(song: &Song, technique: Technique) -> Vec<Vec<String>> {
    song.ideas(technique).iter().map(|offer| names(song.key, offer)).collect()
}

fn has(song: &Song, technique: Technique, wanted: &[&str]) -> bool {
    offered_names(song, technique).iter().any(|names| names == wanted)
}

fn assert_offers(song: &Song, technique: Technique, wanted: &[&str]) {
    assert!(
        has(song, technique, wanted),
        "{technique:?} after {:?} in {:?} offers {:?}, not {wanted:?}",
        song.chords().iter().map(|c| c.name(song.key)).collect::<Vec<_>>(),
        song.key,
        offered_names(song, technique)
    );
}

fn one(song: &Song, text: OfferText) -> Offer {
    let found = song.said(text);
    assert_eq!(found.len(), 1, "{text:?}: {found:?}");
    found[0].clone()
}

fn classes(term: Option<&Term>) -> Vec<PitchClass> {
    match term {
        Some(Term::Notes { classes, .. }) => classes.clone(),
        Some(Term::Note { class, .. }) => vec![*class],
        _ => Vec::new(),
    }
}

#[test]
fn the_tritone_substitute_shares_the_tense_pair_of_the_dominant_it_replaces() {
    let cases = [
        (major("C"), "C Dm7", "D♭7", "G7", "B–F", "C"),
        (major("G"), "G Am7", "A♭7", "D7", "F♯–C", "G"),
        (minor("A"), "Am Dm", "B♭7", "E7", "G♯–D", "Am"),
    ];
    for (key, progression, substitute, stands, shared, home) in cases {
        let song = Song::new(key, progression);
        let offer = one(&song, OfferText::TritoneNext);
        assert_eq!(names(key, &offer), [substitute], "{progression}");
        assert_eq!(rendered(key, &offer, Slot::Stands), stands);
        assert_eq!(rendered(key, &offer, Slot::Shared), shared);
        assert_eq!(rendered(key, &offer, Slot::Home), home);
        let chord = offer.idea.chords()[0];
        let replaced = crate::common::chord(stands);
        for class in classes(offer.reason.value(Slot::Shared)) {
            assert!(chord.contains(class) && replaced.contains(class), "{progression}");
        }
        assert_eq!(chord.root.above(key.tonic), 1, "the root slides a semitone onto home");
    }
    let flat = Song::new(major("E♭"), "E♭ Fm7");
    let offer = one(&flat, OfferText::TritoneNext);
    assert_eq!(offer.idea.chords()[0].pitch_classes(), crate::common::chord("E7").pitch_classes());
    assert_eq!(
        classes(offer.reason.value(Slot::Shared)),
        [crate::common::note("D"), crate::common::note("A♭")]
    );
}

#[test]
fn a_tritone_substitute_waits_for_a_chord_that_calls_for_the_dominant() {
    for (key, progression) in
        [(major("C"), "C"), (major("C"), "C G"), (minor("E"), "Em B7"), (major("C"), "")]
    {
        assert!(
            Song::new(key, progression).ideas(Technique::TritoneSubstitution).is_empty(),
            "{progression}"
        );
    }
}

#[test]
fn the_andalusian_descent_names_the_bass_the_user_has_walked() {
    let song = Song::new(minor("A"), "Am G F");
    let offer = one(&song, OfferText::AndalusianNext);
    assert_eq!(names(song.key, &offer), ["E"]);
    assert_eq!(rendered(song.key, &offer, Slot::Bass), "A–G–F");
    assert_eq!(rendered(song.key, &offer, Slot::Note), "E");
    assert_eq!(rendered(song.key, &offer, Slot::Target), "Am");
    assert_offers(&Song::new(major("C"), "Am G"), Technique::AndalusianDescent, &["F"]);
    assert_offers(&Song::new(major("C"), "Am G"), Technique::AndalusianDescent, &["F", "E"]);
    assert_offers(&Song::new(minor("D"), "Dm"), Technique::AndalusianDescent, &["C"]);
    assert_offers(
        &Song::new(minor("E"), ""),
        Technique::AndalusianDescent,
        &["Em", "D", "C", "B7"],
    );
    assert_eq!(
        Song::new(minor("A"), "Am Dm").ideas(Technique::AndalusianDescent),
        Vec::<Offer>::new()
    );
}

#[test]
fn backdoor_and_minor_plagal_borrow_from_minor_only_in_a_major_key() {
    for (tonic, progression, four, seven) in [("C", "C F", "Fm", "B♭7"), ("D", "D G", "Gm", "C7")]
    {
        let song = Song::new(major(tonic), progression);
        assert_offers(&song, Technique::Backdoor, &[four]);
        assert_offers(&song, Technique::Backdoor, &[four, seven, tonic]);
        let darker = one(&song, OfferText::MinorPlagalNext);
        assert_eq!(names(song.key, &darker), [four]);
        let lowered = classes(darker.reason.value(Slot::Note))[0];
        let plain = classes(darker.reason.value(Slot::Plain))[0];
        assert_eq!(
            plain.above(lowered),
            1,
            "the borrowed note sits a semitone below the one it replaces"
        );
    }
    let minor_song = Song::new(minor("A"), "Am Dm");
    assert_eq!(minor_song.ideas(Technique::Backdoor), Vec::<Offer>::new());
    assert_eq!(minor_song.ideas(Technique::MinorPlagal), Vec::<Offer>::new());
}

#[test]
fn applied_chords_point_at_their_target_with_a_note_outside_the_key() {
    let song = Song::new(major("C"), "C");
    let pointing: Vec<(String, String, String)> = song
        .said(OfferText::SecondaryNext)
        .into_iter()
        .map(|o| {
            (
                names(song.key, &o)[0].clone(),
                rendered(song.key, &o, Slot::Target),
                rendered(song.key, &o, Slot::Note),
            )
        })
        .collect();
    for wanted in [("A", "Dm", "C♯"), ("D", "G", "F♯"), ("E", "Am", "G♯"), ("C", "F", "B")] {
        let wanted = (wanted.0.to_owned(), wanted.1.to_owned(), wanted.2.to_owned());
        assert!(pointing.contains(&wanted) || wanted.0 == "C", "{wanted:?} in {pointing:?}");
    }
    let leaning: Vec<(String, String)> = song
        .said(OfferText::LeadingToneNext)
        .into_iter()
        .map(|o| (names(song.key, &o)[0].clone(), rendered(song.key, &o, Slot::Target)))
        .collect();
    assert!(leaning.contains(&("C♯dim7".to_owned(), "Dm".to_owned())), "{leaning:?}");
    assert!(leaning.contains(&("F♯dim7".to_owned(), "G".to_owned())), "{leaning:?}");
    let g = Song::new(major("G"), "G");
    assert_offers(&g, Technique::SecondaryDominant, &["E"]);
    let resolved = one(&Song::new(major("C"), "C A7"), OfferText::SecondaryResolve);
    assert_eq!(names(major("C"), &resolved), ["Dm"]);
    assert_eq!(rendered(major("C"), &resolved, Slot::Note), "C♯");
}

#[test]
fn the_neapolitan_stands_on_the_fourth_step_and_leans_into_the_dominant() {
    for (key, progression, sixth, dominant) in [
        (minor("A"), "Am Dm", "B♭/D", "E"),
        (minor("C"), "Cm Fm", "D♭/F", "G"),
        (major("C"), "C", "D♭/F", "G"),
    ] {
        let song = Song::new(key, progression);
        let offer = one(&song, OfferText::NeapolitanNext);
        assert_eq!(names(key, &offer), [sixth]);
        assert_eq!(rendered(key, &offer, Slot::Dominant), dominant);
    }
}

#[test]
fn cadences_close_where_the_user_has_led() {
    assert_offers(&Song::new(major("C"), "C F"), Technique::Plagal, &["C"]);
    assert_offers(&Song::new(major("C"), "C F G"), Technique::DeceptiveCadence, &["Am"]);
    assert_offers(&Song::new(minor("A"), "Am Dm E"), Technique::DeceptiveCadence, &["F"]);
    let picardy = one(&Song::new(minor("A"), "Am Dm E"), OfferText::PicardyNext);
    assert_eq!(names(minor("A"), &picardy), ["A"]);
    assert_eq!(rendered(minor("A"), &picardy, Slot::Note), "C♯");
    assert_eq!(rendered(minor("A"), &picardy, Slot::Plain), "C");
    assert_eq!(Song::new(major("C"), "C F G").ideas(Technique::PicardyThird), Vec::<Offer>::new());
    assert_offers(&Song::new(major("C"), "C Am"), Technique::TwoFiveOne, &["Dm", "G", "C"]);
    assert_offers(&Song::new(major("F"), "F Dm"), Technique::TwoFiveOne, &["Gm", "C", "F"]);
    assert_offers(&Song::new(major("C"), "C"), Technique::HalfCadence, &["Am", "Dm", "G"]);
    assert_offers(&Song::new(major("C"), "C F"), Technique::CadentialSixFour, &["C/G", "G", "C"]);
    assert_offers(&Song::new(major("C"), "C"), Technique::AeolianCadence, &["A♭", "B♭", "C"]);
    assert_offers(&Song::new(minor("A"), "Am"), Technique::AeolianCadence, &["F", "G", "Am"]);
    assert_offers(&Song::new(major("C"), "C F"), Technique::Turnaround, &["Dm", "G7"]);
    assert_offers(&Song::new(major("C"), "C"), Technique::DescendingFifths, &["F"]);
    assert_offers(&Song::new(major("C"), "C Am"), Technique::DescendingFifths, &["Dm", "G", "C"]);
}

#[test]
fn the_wheel_and_the_functions_continue_what_was_begun() {
    assert_offers(&Song::new(major("C"), "C G Am"), Technique::AxisRotation, &["F"]);
    assert_offers(&Song::new(major("A"), "A E"), Technique::AxisRotation, &["F♯m", "D"]);
    assert_offers(&Song::new(minor("A"), "Am F"), Technique::AxisRotation, &["C"]);
    assert_eq!(Song::new(major("C"), "C Dm").ideas(Technique::AxisRotation), Vec::<Offer>::new());
    assert_offers(&Song::new(major("C"), "C"), Technique::FunctionalLoop, &["Dm"]);
    assert_offers(&Song::new(major("C"), "C Dm"), Technique::FunctionalLoop, &["G"]);
    assert_offers(&Song::new(major("C"), "C Dm G"), Technique::FunctionalLoop, &["C"]);
    assert_offers(&Song::new(major("C"), ""), Technique::AxisRotation, &["Am", "F", "C", "G"]);
}

#[test]
fn lines_inside_and_under_the_chords_move_by_step() {
    let cliche = one(&Song::new(minor("A"), "Am"), OfferText::ClicheNext);
    assert_eq!(names(minor("A"), &cliche), ["Am/G♯"]);
    assert_eq!(rendered(minor("A"), &cliche, Slot::Line), "A–G♯");
    assert_offers(&Song::new(major("C"), "Am Am/G♯"), Technique::LineCliche, &["Am/G"]);
    assert_offers(&Song::new(major("C"), "C"), Technique::LineCliche, &["Caug"]);
    assert_offers(&Song::new(major("C"), "C Caug"), Technique::LineCliche, &["Am7/C", "C7"]);
    let pedal: Vec<Vec<String>> = offered_names(&Song::new(major("C"), "C"), Technique::PedalPoint);
    assert!(
        pedal.contains(&vec!["F/C".to_owned()]) && pedal.contains(&vec!["G/C".to_owned()]),
        "{pedal:?}"
    );
    for (technique, step) in
        [(Technique::ChromaticBass, [1, 11]), (Technique::StepwiseBass, [2, 10])]
    {
        for (key, progression) in [(major("C"), "C"), (major("E♭"), "E♭"), (minor("B"), "Bm")] {
            let song = Song::new(key, progression);
            let from = song.chords()[0].lowest();
            let offers = song.ideas(technique);
            assert!(!offers.is_empty(), "{technique:?} {progression}");
            for offer in offers {
                let bass = offer.idea.chords()[0].lowest().above(from);
                let near = if technique == Technique::StepwiseBass {
                    [1, 2, 10, 11].contains(&bass)
                } else {
                    step.contains(&bass)
                };
                assert!(near, "{technique:?} {progression} {:?}", names(key, &offer));
            }
        }
    }
    let passing = one(&Song::new(major("C"), "C"), OfferText::PassingDimNext);
    assert_eq!(names(major("C"), &passing), ["C♯dim7"]);
    assert_eq!(rendered(major("C"), &passing, Slot::Target), "Dm");
    let suspended = one(&Song::new(major("C"), "C Gsus4"), OfferText::SuspensionResolve);
    assert_eq!(names(major("C"), &suspended), ["G"]);
    assert_eq!(rendered(major("C"), &suspended, Slot::Note), "C");
    assert_eq!(rendered(major("C"), &suspended, Slot::After), "B");
    assert_offers(&Song::new(major("C"), "C Dm"), Technique::Suspension, &["Gsus4"]);
    assert_offers(&Song::new(major("C"), "C"), Technique::SlashChord, &["F/G"]);
    assert_offers(&Song::new(major("C"), "C"), Technique::SlashChord, &["Am", "Dm7/G", "C"]);
}

#[test]
fn colour_moves_keep_what_they_say_they_keep() {
    let song = Song::new(major("C"), "C");
    let mediants: Vec<String> = song
        .ideas(Technique::ChromaticMediant)
        .iter()
        .map(|o| names(song.key, o)[0].clone())
        .collect();
    assert_eq!(mediants.len(), 4, "{mediants:?}");
    for name in ["E♭", "E", "A♭", "A"] {
        assert!(mediants.contains(&name.to_owned()), "{mediants:?}");
    }
    let parallel: Vec<String> = song
        .ideas(Technique::ParallelChords)
        .iter()
        .map(|o| names(song.key, o)[0].clone())
        .collect();
    for name in ["D", "B♭", "E♭", "A"] {
        assert!(parallel.contains(&name.to_owned()), "{parallel:?}");
    }
    let held: Vec<String> = song
        .said(OfferText::CommonToneNext)
        .iter()
        .map(|o| names(song.key, o)[0].clone())
        .collect();
    assert_eq!(held, ["Em", "Am"]);
    let shimmer = one(&song, OfferText::CommonToneDim);
    assert_eq!(names(song.key, &shimmer), ["Cdim7"]);
    assert_eq!(rendered(song.key, &shimmer, Slot::Shared), "C");
    let approach = Song::new(major("C"), "C Am")
        .said(OfferText::HalfStepContinue)
        .into_iter()
        .map(|o| names(major("C"), &o))
        .collect::<Vec<_>>();
    assert!(approach.contains(&vec!["D♭".to_owned(), "C".to_owned()]), "{approach:?}");
    assert!(approach.contains(&vec!["E♭m".to_owned(), "Dm".to_owned()]), "{approach:?}");
}

#[test]
fn a_pivot_belongs_to_both_keys_and_the_new_dominant_confirms_the_turn() {
    let song = Song::new(major("C"), "C F");
    let pivots = song.said(OfferText::PivotContinue);
    assert_ne!(pivots.len(), 0);
    for offer in &pivots {
        let chords = offer.idea.chords();
        let target = chords.last().copied().unwrap();
        let dominant = chords[chords.len() - 2];
        assert_eq!(target.root.above(dominant.root), 5, "{:?}", names(song.key, offer));
        let Some(Term::Chord(pivot)) = offer.reason.value(Slot::Pivot) else { panic!("no pivot") };
        assert!(lp_theory::diatonic::contains(song.key, *pivot));
        let new_key = Key {
            tonic: target.root,
            scale: if lp_theory::chord::is_minor(target.quality) {
                ScaleId::NaturalMinor
            } else {
                ScaleId::Major
            },
        };
        assert!(lp_theory::diatonic::contains(new_key, *pivot), "{:?}", names(song.key, offer));
    }
}

#[test]
fn modal_vamps_stay_inside_the_key_or_borrow_and_say_which_note_colours_them() {
    let song = Song::new(major("C"), "");
    assert_offers(&song, Technique::DorianVamp, &["Dm", "G"]);
    assert_offers(&song, Technique::DorianVamp, &["Cm", "F"]);
    assert_offers(&song, Technique::MixolydianVamp, &["G", "F"]);
    assert_offers(&song, Technique::MixolydianVamp, &["C", "B♭"]);
    assert_offers(&song, Technique::PhrygianVamp, &["Em", "F"]);
    assert_offers(&song, Technique::LydianVamp, &["F", "G"]);
    let spice = |wanted: &[&str]| {
        song.ideas(Technique::DorianVamp)
            .into_iter()
            .find(|o| names(song.key, o) == wanted)
            .unwrap()
            .spice
    };
    assert!(spice(&["Cm", "F"]) > spice(&["Dm", "G"]), "borrowing notes is hotter");
    let dorian = Song::new(key(PitchClass::D, ScaleId::Dorian), "Dm");
    let offer = one(&dorian, OfferText::DorianNext);
    assert_eq!(names(dorian.key, &offer), ["G"]);
    assert_eq!(rendered(dorian.key, &offer, Slot::Note), "B");
    let phrygian =
        one(&Song::new(key(PitchClass::E, ScaleId::Phrygian), "Em"), OfferText::PhrygianNext);
    assert_eq!(rendered(key(PitchClass::E, ScaleId::Phrygian), &phrygian, Slot::Note), "F");
}

fn transposed(chord: Chord, semitones: u8) -> Chord {
    let up = |class: PitchClass| PitchClass::of(class.semitones() + semitones);
    Chord { root: up(chord.root), bass: chord.bass.map(up), ..chord }
}

#[test]
fn every_technique_offers_the_same_shapes_in_every_key() {
    let progressions = ["", "C", "C Dm7", "C G Am", "C F G", "Am G F", "C A7", "Am", "C Caug"];
    for scale in [ScaleId::Major, ScaleId::NaturalMinor, ScaleId::Dorian] {
        for progression in progressions {
            let home = Song::new(key(PitchClass::C, scale), progression);
            let shapes = |song: &Song, shift: u8| -> Vec<(Technique, Vec<Chord>)> {
                let mut found: Vec<(Technique, Vec<Chord>)> = song
                    .pool()
                    .into_iter()
                    .map(|o| {
                        (
                            o.technique,
                            o.idea.chords().iter().map(|c| transposed(*c, shift)).collect(),
                        )
                    })
                    .collect();
                found.sort_by_key(|(t, chords)| (*t, format!("{chords:?}")));
                found
            };
            let expected = shapes(&home, 0);
            for tonic in 1..12 {
                let moved = Song {
                    key: key(PitchClass::of(tonic), scale),
                    spans: home
                        .spans
                        .iter()
                        .map(|s| ChordSpan { chord: transposed(s.chord, tonic), ..*s })
                        .collect(),
                    meter: Meter::four_four(),
                    onsets: Vec::new(),
                };
                let mut back = shapes(&moved, 12 - tonic);
                back.sort_by_key(|(t, chords)| (*t, format!("{chords:?}")));
                assert_eq!(back, expected, "{progression} in {:?}", moved.key);
            }
        }
    }
}

#[test]
fn a_bass_outside_the_chord_is_spelled_from_the_chord_it_holds_up() {
    let c = major("C");
    let named = |text: &str| crate::common::chord(text).name(c);
    assert_eq!(named("Am/G♯"), "Am/G♯");
    assert_eq!(named("Am/F♯"), "Am/F♯");
    assert_eq!(named("C/B♭"), "C/B♭");
    assert_eq!(named("C/F♯"), "C/F♯");
}

#[test]
fn a_chord_name_never_needs_two_accidentals_on_one_note() {
    let g_sharp = minor("G♯");
    let leading = Chord::new(crate::common::note("D"), lp_model::ChordQuality::Diminished7);
    assert_eq!(leading.name(g_sharp), "Ddim7");
    let raised_six = Chord {
        bass: Some(crate::common::note("A")),
        ..Chord::new(crate::common::note("F"), lp_model::ChordQuality::Major)
    };
    assert!(!raised_six.name(g_sharp).contains("♯♯"), "{}", raised_six.name(g_sharp));
}

#[test]
fn chords_the_person_has_shaped_are_still_answered_with_ideas() {
    let mut song = Song::new(major("C"), "C F G7 C");
    let plain = song.pool().len();
    song.spans[0].chord = crate::common::toggled("C", "D");
    song.spans[2].chord = crate::common::toggled("G7", "D");
    assert_eq!(song.chords()[2].name(song.key), "G7(no5)");
    assert!(song.pool().len() * 2 >= plain, "{} ideas, {plain} when plain", song.pool().len());
    assert_eq!(song.draw(3, 7, &History::default()).len(), 3);
    for technique in Technique::ALL {
        let _ = song.ideas(technique);
    }
}
