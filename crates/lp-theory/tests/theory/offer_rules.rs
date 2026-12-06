use std::collections::{BTreeMap, BTreeSet};

use lp_model::{ChordQuality, Key, PitchClass, ScaleId};
use lp_theory::chord::{Chord, Depth, recognise};
use lp_theory::diatonic::{self, Degree};
use lp_theory::offer::{
    self, Ask, Family, History, Idea, Offer, OfferId, OfferText, Spice, StyleHint, Technique,
    Weight,
};
use lp_theory::span::ChordSpan;
use lp_theory::text::{Slot, Term};
use lp_theory::{key, voicing};
use proptest::prelude::*;
use serde::Deserialize;

use crate::common::{BAR, key as key_of};
use crate::offering::{Song, major, minor};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    plain: String,
    reasons: BTreeMap<OfferText, String>,
}

fn family_file(family: Family) -> BTreeMap<Technique, Entry> {
    let text = match family {
        Family::Harmony => include_str!("../../../../content/techniques/harmony.toml"),
        Family::Bass => include_str!("../../../../content/techniques/bass.toml"),
        Family::Melody => include_str!("../../../../content/techniques/melody.toml"),
        Family::Scale => include_str!("../../../../content/techniques/scales.toml"),
    };
    toml::from_str(text).unwrap()
}

fn texts() -> BTreeMap<OfferText, String> {
    [Family::Harmony, Family::Bass, Family::Melody, Family::Scale]
        .into_iter()
        .flat_map(family_file)
        .flat_map(|(_, entry)| entry.reasons)
        .collect()
}

fn placeholders(text: &str) -> Vec<String> {
    text.split('{').skip(1).map(|rest| rest.split_once('}').unwrap().0.to_owned()).collect()
}

#[test]
fn the_catalogue_holds_every_technique_the_design_names() {
    let harmony = Technique::ALL.iter().filter(|t| t.family() == Family::Harmony).count();
    assert!(harmony >= 30, "only {harmony} harmony techniques");
    for family in [Family::Bass, Family::Melody, Family::Scale] {
        assert!(Technique::ALL.iter().any(|t| t.family() == family), "{family:?}");
    }
    let spices: BTreeSet<Spice> = Technique::ALL.iter().map(|t| t.spice()).collect();
    assert_eq!(spices.len(), Spice::ALL.len());
}

#[test]
fn every_technique_has_a_name_a_plain_meaning_and_text_for_each_of_its_reasons() {
    for family in [Family::Harmony, Family::Bass, Family::Melody, Family::Scale] {
        let file = family_file(family);
        let members: Vec<Technique> =
            Technique::ALL.into_iter().filter(|t| t.family() == family).collect();
        assert_eq!(file.keys().copied().collect::<Vec<_>>(), members, "{family:?}");
        for (technique, entry) in file {
            assert!(
                !entry.name.trim().is_empty() && !entry.plain.trim().is_empty(),
                "{technique:?}"
            );
            let own: Vec<OfferText> =
                OfferText::ALL.into_iter().filter(|text| text.technique() == technique).collect();
            assert_eq!(entry.reasons.keys().copied().collect::<Vec<_>>(), own, "{technique:?}");
            for (key, text) in entry.reasons {
                let slots: Vec<String> = key.slots().iter().map(Slot::to_string).collect();
                for used in placeholders(&text) {
                    assert!(slots.contains(&used), "{key:?} has no {used}");
                }
                for slot in &slots {
                    assert!(text.contains(&format!("{{{slot}}}")), "{key:?} never says {slot}");
                }
                assert!(text.chars().count() <= 220, "{key:?} is long");
            }
        }
    }
}

fn songs() -> Vec<Song> {
    let mut list: Vec<Song> = [
        (major("C"), ""),
        (minor("A"), ""),
        (major("C"), "C"),
        (major("C"), "C G Am"),
        (major("C"), "C Am F"),
        (major("C"), "C F G"),
        (major("C"), "C Dm7 G7"),
        (major("C"), "C F"),
        (major("C"), "C Gsus4"),
        (major("C"), "C Caug"),
        (major("G"), "G Em C D"),
        (minor("A"), "Am G F"),
        (minor("A"), "Am7 Dm7"),
        (minor("E"), "Em C D B7"),
        (key_of(PitchClass::D, ScaleId::Dorian), "Dm7"),
        (key_of(PitchClass::G, ScaleId::Mixolydian), "G F"),
    ]
    .into_iter()
    .map(|(key, progression)| Song::new(key, progression))
    .collect();
    list.push(Song::new(major("C"), "C Am F G").with_onsets(&[0, 1440, 1920, 2880]));
    list
}

fn home(key: Key) -> Chord {
    diatonic::chord(key::harmony(key), Degree::First, Depth::Triad)
}

fn spellable(key: Key, chord: Chord) {
    let name = chord.name(key);
    assert!(!name.contains("♯♯") && !name.contains("♭♭"), "{name}");
    let heard =
        recognise(&voicing::close(chord, 48)).unwrap_or_else(|| panic!("{name} is not recognised"));
    let set = |c: Chord| c.pitch_classes().into_iter().chain(c.bass).collect::<BTreeSet<_>>();
    assert_eq!(set(heard), set(chord), "{name}");
    assert_eq!(heard.lowest(), chord.lowest(), "{name}");
}

fn chord_of(term: &Term) -> Option<Chord> {
    match term {
        Term::Chord(chord) => Some(*chord),
        Term::Note { over, .. } => *over,
        Term::Notes { over, .. } => Some(*over),
        Term::Numeral(_) => None,
    }
}

fn classes_of(term: &Term) -> Vec<PitchClass> {
    match term {
        Term::Note { class, .. } => vec![*class],
        Term::Notes { classes, .. } => classes.clone(),
        Term::Chord(_) | Term::Numeral(_) => Vec::new(),
    }
}

fn facts_are_true(key: Key, written: &[Chord], offer: &Offer) {
    let offered = offer.idea.chords();
    let all: Vec<Chord> = written.iter().chain(offered).copied().collect();
    let label = format!(
        "{:?} {:?}",
        offer.reason.key,
        offered.iter().map(|c| c.name(key)).collect::<Vec<_>>()
    );
    for value in &offer.reason.values {
        let term = &value.term;
        match value.slot {
            Slot::From => assert_eq!(chord_of(term), written.last().copied(), "{label}"),
            Slot::Home => assert_eq!(chord_of(term), Some(home(key)), "{label}"),
            Slot::Chord => assert!(chord_of(term).is_some_and(|c| offered.contains(&c)), "{label}"),
            Slot::Last => assert_eq!(chord_of(term), offered.last().copied(), "{label}"),
            Slot::First => assert!(
                chord_of(term)
                    .is_some_and(|c| Some(c) == offered.first().copied()
                        || Some(c) == written.first().copied()),
                "{label}"
            ),
            Slot::Shared => {
                let over = chord_of(term).unwrap();
                let shared = classes_of(term);
                assert!(!shared.is_empty(), "{label}");
                for class in shared {
                    assert!(over.contains(class), "{label}");
                    assert!(offered.iter().any(|c| c.contains(class)), "{label}");
                }
            }
            Slot::Bass => {
                let lowest: Vec<PitchClass> = all.iter().map(|c| c.lowest()).collect();
                assert!(classes_of(term).iter().all(|class| lowest.contains(class)), "{label}");
            }
            Slot::Pedal => {
                let held = classes_of(term)[0];
                assert!(offered.iter().all(|c| c.lowest() == held), "{label}");
            }
            Slot::Line => assert!(
                classes_of(term)
                    .iter()
                    .all(|class| all.iter().any(|c| c.contains(*class) || c.lowest() == *class)),
                "{label}"
            ),
            Slot::Dominant => {
                let dominant = chord_of(term).unwrap();
                assert!(lp_theory::chord::has_major_third(dominant.quality), "{label}");
            }
            _ => {}
        }
    }
}

fn names_the_song(key: Key, written: &[Chord], offer: &Offer) -> bool {
    let wanted: Vec<Chord> = if written.is_empty() { vec![home(key)] } else { written.to_vec() };
    offer
        .reason
        .values
        .iter()
        .any(|value| chord_of(&value.term).is_some_and(|c| wanted.contains(&c)))
}

fn check_pool(song: &Song) {
    let written = song.chords();
    let pool = song.pool();
    assert_ne!(pool.len(), 0);
    let ids: BTreeSet<OfferId> = pool.iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), pool.len(), "every offer in a pool is a different idea");
    for offer in &pool {
        assert!(offer::applies(offer.technique, &song.written()), "{:?}", offer.technique);
        assert_eq!(offer.technique, offer.reason.key.technique());
        let supplied: Vec<Slot> = offer.reason.values.iter().map(|v| v.slot).collect();
        assert_eq!(supplied, offer.reason.key.slots(), "{:?}", offer.reason.key);
        let chords = offer.idea.chords();
        assert_ne!(chords.len(), 0);
        assert_eq!(
            matches!(offer.idea, Idea::Progression(_)),
            written.is_empty(),
            "{:?}",
            offer.reason.key
        );
        let joined: Vec<Chord> = written.last().into_iter().chain(chords).copied().collect();
        for pair in joined.windows(2) {
            assert!(
                pair[0] != pair[1],
                "{:?} repeats {}",
                offer.reason.key,
                pair[0].name(song.key)
            );
        }
        for chord in chords {
            spellable(song.key, *chord);
        }
        facts_are_true(song.key, &written, offer);
        assert!(names_the_song(song.key, &written, offer), "{:?}", offer.reason.key);
    }
    for technique in Technique::ALL.into_iter().filter(|t| t.family() == Family::Harmony) {
        if !offer::applies(technique, &song.written()) {
            assert!(pool.iter().all(|o| o.technique != technique), "{technique:?}");
            assert!(song.ideas(technique).is_empty(), "{technique:?}");
        }
    }
}

#[test]
fn every_offer_in_a_pool_is_spelled_true_and_explained_in_the_users_terms() {
    let texts = texts();
    for song in songs() {
        check_pool(&song);
        for offer in song.pool() {
            let filled = offer.reason.fill(&texts[&offer.reason.key], song.key);
            assert!(!filled.contains(['{', '}']), "{filled}");
        }
    }
}

const SCALES: [ScaleId; 5] = [
    ScaleId::Major,
    ScaleId::NaturalMinor,
    ScaleId::Dorian,
    ScaleId::Mixolydian,
    ScaleId::HarmonicMinor,
];

fn written_chord(key: Key, degree: usize, variant: u8) -> Chord {
    let degree = Degree::ALL[degree % 7];
    let plain = diatonic::chord(key, degree, Depth::Triad);
    match variant {
        0 => plain,
        1 => diatonic::chord(key, degree, Depth::Seventh),
        2 => Chord::new(PitchClass::of(plain.root.semitones() + 7), ChordQuality::Dominant7),
        3 => Chord { bass: plain.pitch_classes().get(1).copied(), ..plain },
        _ => Chord::new(plain.root, ChordQuality::Sus4),
    }
}

fn any_song() -> impl Strategy<Value = Song> {
    (0_u8..12, 0..SCALES.len(), prop::collection::vec((0_usize..7, 0_u8..5), 0..6)).prop_map(
        |(tonic, scale, picks)| {
            let key = Key { tonic: PitchClass::of(tonic), scale: SCALES[scale] };
            let mut song = Song::new(key, "");
            song.spans = picks
                .into_iter()
                .map(|(degree, variant)| written_chord(key, degree, variant))
                .zip(0_u32..)
                .map(|(chord, bar)| ChordSpan {
                    chord,
                    start_tick: bar * BAR,
                    end_tick: (bar + 1) * BAR,
                })
                .collect();
            song
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    #[test]
    fn offers_for_any_progression_are_spellable_true_and_gated(song in any_song()) {
        check_pool(&song);
    }
}

fn session(song: &Song, seed: u32, presses: usize) -> Vec<OfferId> {
    let mut history = History::default();
    let mut shown = Vec::new();
    for _ in 0..presses {
        let offers = song.draw(4, seed, &history);
        history.show(&offers);
        shown.extend(offers.iter().map(|o| o.id));
    }
    shown
}

fn gate_songs() -> Vec<Song> {
    vec![
        Song::new(major("C"), ""),
        Song::new(major("C"), "C G Am"),
        Song::new(major("C"), "C Am F"),
        Song::new(minor("A"), "Am7 Dm7"),
        Song::new(minor("A"), "Am G F"),
        Song::new(major("E♭"), "E♭ Cm7 A♭maj7"),
    ]
}

#[test]
fn twenty_sessions_never_offer_the_same_run() {
    for song in gate_songs() {
        let runs: Vec<Vec<OfferId>> = (0..20).map(|seed| session(&song, seed, 3)).collect();
        for (one, run) in runs.iter().enumerate() {
            for (other, earlier) in runs.iter().enumerate().take(one) {
                assert_ne!(
                    run,
                    earlier,
                    "seeds {other} and {one} gave the same run after {:?}",
                    song.chords()
                );
            }
            let first: BTreeSet<OfferId> = run.iter().take(4).copied().collect();
            assert_eq!(first.len(), 4);
        }
    }
}

#[test]
fn pressing_more_shows_nothing_twice_until_the_pool_runs_out() {
    for song in gate_songs() {
        let pool = song.pool();
        let mut history = History::default();
        let mut seen: BTreeSet<OfferId> = BTreeSet::new();
        while seen.len() < pool.len() {
            let offers = song.draw(4, 11, &history);
            assert_ne!(offers.len(), 0);
            for offer in &offers {
                assert!(
                    seen.len() >= pool.len() || seen.insert(offer.id),
                    "{:?} came back early",
                    offer.reason.key
                );
            }
            history.show(&offers);
        }
        assert_eq!(seen.len(), pool.len());
        let again = song.draw(4, 11, &history);
        let last_shown = |id: OfferId| history.shown.iter().rposition(|shown| shown.offer == id);
        let mut by_age: Vec<OfferId> = seen.iter().copied().collect();
        by_age.sort_by_key(|id| last_shown(*id));
        let oldest: Vec<OfferId> = by_age.into_iter().take(4).collect();
        assert_eq!(
            again.iter().map(|o| o.id).collect::<Vec<_>>(),
            oldest,
            "the longest unseen come back first"
        );
    }
}

#[test]
fn a_draw_mixes_techniques_and_spice() {
    for song in gate_songs() {
        for seed in 0..20 {
            let offers = song.draw(4, seed, &History::default());
            let techniques: BTreeSet<Technique> = offers.iter().map(|o| o.technique).collect();
            let spices: BTreeSet<Spice> = offers.iter().map(|o| o.spice).collect();
            assert_eq!(techniques.len(), 4, "{:?}", song.chords());
            assert!(spices.len() >= 3, "{spices:?} after {:?}", song.chords());
        }
    }
}

#[test]
fn the_same_seed_and_history_give_the_same_offers() {
    for song in gate_songs() {
        let mut history = History::default();
        history.show(&song.draw(4, 3, &History::default()));
        history.take(history.shown[1].offer);
        assert_eq!(song.draw(4, 9, &history), song.draw(4, 9, &history));
        assert_ne!(song.draw(4, 9, &history), song.draw(4, 9, &History::default()));
    }
}

#[test]
fn the_pool_is_large_enough_that_sessions_differ() {
    let sizes: Vec<(String, usize)> = [
        ("a blank song in C major", Song::new(major("C"), "")),
        ("C major after I–V–vi", Song::new(major("C"), "C G Am")),
        ("A minor vamp i–iv", Song::new(minor("A"), "Am7 Dm7")),
    ]
    .into_iter()
    .map(|(label, song)| (label.to_owned(), song.pool().len()))
    .collect();
    eprintln!("pool sizes: {sizes:?}");
    let floors = [100, 50, 50];
    for ((label, size), floor) in sizes.into_iter().zip(floors) {
        assert!(size >= floor, "{label}: {size}");
    }
    let lines = Song::new(major("C"), "C G Am F");
    let bass =
        offer::bass_pool(&lines.written(), lp_theory::suggest::Range { low: 28, high: 52 }).len();
    let melody =
        offer::melody_pool(&lines.written(), lp_theory::suggest::Range { low: 60, high: 84 }).len();
    let scales = offer::scale_pool(&lines.written()).len();
    eprintln!("over C G Am F: {bass} bass lines, {melody} melodies, {scales} scales and keys");
    assert!(bass >= 10 && melody >= 10 && scales >= 10, "{bass} {melody} {scales}");
}

fn share(song: &Song, technique: Technique, style: Option<&StyleHint>) -> usize {
    (0..60)
        .flat_map(|seed| {
            offer::chord_offers(
                &song.written(),
                &Ask { count: 4, seed, history: &History::default(), style },
            )
        })
        .filter(|o| o.technique == technique)
        .count()
}

#[test]
fn a_style_hint_leans_the_draw_and_its_absence_is_neutral() {
    let song = Song::new(major("C"), "C F");
    let neutral = StyleHint::default();
    assert_eq!(
        share(&song, Technique::Backdoor, None),
        share(&song, Technique::Backdoor, Some(&neutral))
    );
    let leaning = StyleHint { weights: BTreeMap::from([(Technique::Backdoor, Weight(400))]) };
    let avoiding = StyleHint { weights: BTreeMap::from([(Technique::Backdoor, Weight(0))]) };
    let plain = share(&song, Technique::Backdoor, None);
    assert!(share(&song, Technique::Backdoor, Some(&leaning)) > plain);
    assert!(share(&song, Technique::Backdoor, Some(&avoiding)) < plain);
}

#[test]
fn what_was_taken_lately_is_offered_less() {
    let song = Song::new(major("C"), "C Am");
    let count = |history: &History| {
        (0..60)
            .flat_map(|seed| song.draw(4, seed, history))
            .filter(|o| o.technique == Technique::SecondaryDominant)
            .count()
    };
    let mut taken = History::default();
    let secondary =
        song.pool().into_iter().find(|o| o.technique == Technique::SecondaryDominant).unwrap();
    taken.show(std::slice::from_ref(&secondary));
    taken.take(secondary.id);
    let mut shown = History::default();
    shown.show(std::slice::from_ref(&secondary));
    assert!(count(&taken) < count(&shown), "taking counts more than seeing");
}

#[test]
fn a_continuation_never_stops_short_of_the_end_of_the_phrase_begun() {
    let songs = [
        Song::new(major("C"), "C"),
        Song::new(major("C"), "C F"),
        Song::new(major("C"), "C G Am"),
        Song::new(major("C"), "C G Am F"),
        Song::new(major("C"), "C Am F G C"),
        Song::new(major("G"), "G Em C D G Em"),
        Song::new(minor("A"), "Am F C"),
        Song::new(minor("A"), "Am Dm E Am"),
        Song::new(minor("A"), "Am G F E Am G F"),
        Song::new(major("E♭"), "E♭ Cm A♭ B♭"),
    ];
    for song in &songs {
        let written = song.chords().len();
        let phrase_end = (written / 4 + 1) * 4;
        let mut seen = 0;
        for offer in song.pool() {
            let Idea::Continuation(chords) = &offer.idea else { continue };
            seen += 1;
            assert!(
                written + chords.len() >= phrase_end,
                "{:?} after {written} chords offers {:?}",
                offer.technique,
                names_of(song.key, chords),
            );
        }
        assert_ne!(seen, 0, "a continuation is offered after {written} chords");
    }
}

fn names_of(key: Key, chords: &[Chord]) -> Vec<String> {
    chords.iter().map(|chord| chord.name(key)).collect()
}
