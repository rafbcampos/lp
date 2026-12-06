use crate::common::{a_minor, c_major, chord, toggled};
use lp_theory::palette::{self, Colour, Function, Kind};

fn names(key: lp_model::Key, pads: &[palette::Pad]) -> Vec<String> {
    pads.iter().map(|pad| pad.chord.name(key)).collect()
}

#[test]
fn a_major_key_offers_its_seven_chords_then_the_ones_its_minor_twin_lends() {
    use Function::{Away, Home, Tense};
    let key = c_major();
    let pads = palette::pads(key);
    assert_eq!(
        names(key, &pads),
        ["C", "Dm", "Em", "F", "G", "Am", "Bdim", "Fm", "E♭", "A♭", "B♭"]
    );
    let functions: Vec<Function> = pads.iter().map(|pad| pad.function).collect();
    assert_eq!(functions, [Home, Away, Home, Away, Tense, Home, Tense, Away, Home, Away, Away]);
    let borrowed: Vec<bool> = pads.iter().map(|pad| pad.borrowed).collect();
    assert_eq!(borrowed, [false, false, false, false, false, false, false, true, true, true, true]);
}

#[test]
fn a_minor_key_starts_at_home_and_borrows_from_its_major_twin() {
    let key = a_minor();
    let pads = palette::pads(key);
    let shown = names(key, &pads);
    assert_eq!(shown.first().map(String::as_str), Some("Am"));
    assert_eq!(pads[0].function, Function::Home);
    let lent: Vec<&String> =
        pads.iter().zip(&shown).filter(|(pad, _)| pad.borrowed).map(|(_, name)| name).collect();
    assert!(lent.iter().all(|name| ["D", "E", "A"].contains(&name.as_str())), "{lent:?}");
    assert_ne!(lent, Vec::<&String>::new());
}

#[test]
fn a_pad_reaches_its_seventh_ninth_suspensions_and_other_basses() {
    let key = c_major();
    let colours = |name| -> Vec<(Colour, String)> {
        palette::colours(key, chord(name))
            .into_iter()
            .map(|coloured| (coloured.colour, coloured.chord.name(key)))
            .collect()
    };
    let named =
        |pairs: Vec<(Colour, String)>| pairs.into_iter().map(|(_, n)| n).collect::<Vec<_>>();
    assert_eq!(named(colours("C")), ["Cmaj7", "Cmaj9", "Csus2", "Csus4", "C/E", "C/G"]);
    assert_eq!(named(colours("G")), ["G7", "G9", "Gsus2", "Gsus4", "G/B", "G/D"]);
    let diminished = named(colours("Bdim"));
    assert!(diminished.iter().all(|name| !name.contains("sus")), "{diminished:?}");
    assert_eq!(diminished.first().map(String::as_str), Some("Bm7♭5"));
    assert_eq!(named(colours("A♭")).first().map(String::as_str), Some("A♭maj7"));
}

fn kinds_of(key: lp_model::Key, chord: lp_theory::chord::Chord) -> Vec<(Kind, String)> {
    palette::kinds(key, chord)
        .into_iter()
        .map(|kinded| (kinded.kind, kinded.chord.name(key)))
        .collect()
}

fn kinds_named(key: lp_model::Key, chord: lp_theory::chord::Chord) -> Vec<String> {
    kinds_of(key, chord).into_iter().map(|(_, name)| name).collect()
}

#[test]
fn a_chord_can_become_each_kind_and_its_seventh_is_the_one_its_key_gives_it() {
    use Kind::{Major, Minor, Ninth, Seventh, Sus2, Sus4};
    let key = c_major();
    let kinds: Vec<Kind> = kinds_of(key, chord("C")).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, [Major, Minor, Seventh, Ninth, Sus2, Sus4]);
    assert_eq!(kinds_named(key, chord("C")), ["C", "Cm", "Cmaj7", "Cmaj9", "Csus2", "Csus4"]);
    assert_eq!(kinds_named(key, chord("G")), ["G", "Gm", "G7", "G9", "Gsus2", "Gsus4"]);
    assert_eq!(kinds_named(key, chord("Dm")), ["D", "Dm", "Dm7", "Dm9", "Dsus2", "Dsus4"]);
    assert_eq!(kinds_named(key, chord("E")), ["E", "Em", "E7", "E9", "Esus2", "Esus4"]);
    assert_eq!(kinds_named(key, chord("Fm")), ["F", "Fm", "Fm7", "Fm9", "Fsus2", "Fsus4"]);
    assert_eq!(kinds_named(key, chord("Bdim")), ["B", "Bm", "Bm7♭5", "Bsus2", "Bsus4"]);
    assert_eq!(kinds_named(key, chord("Gsus4")), ["G", "Gm", "G7", "G9", "Gsus2", "Gsus4"]);
    assert_eq!(kinds_named(key, chord("F♯sus4"))[2..4], ["F♯7", "F♯9"]);
    assert_eq!(kinds_named(key, chord("Caug")), ["C", "Cm", "Csus2", "Csus4"]);
}

#[test]
fn a_seventh_or_ninth_chord_keeps_its_own_seventh_when_it_changes_kind() {
    let key = c_major();
    assert_eq!(kinds_named(key, chord("C7"))[2..4], ["C7", "C9"]);
    assert_eq!(kinds_named(key, chord("C9"))[2..4], ["C7", "C9"]);
    assert_eq!(kinds_named(key, chord("Gmaj9"))[2..4], ["Gmaj7", "Gmaj9"]);
    assert_eq!(kinds_named(key, chord("Am9"))[2..4], ["Am7", "Am9"]);
    assert_eq!(kinds_named(key, chord("Cdim7")), ["C", "Cm", "Cdim7", "Csus2", "Csus4"]);
}

#[test]
fn the_kind_a_chord_is_now_is_the_one_that_would_leave_it_as_it_is() {
    let key = c_major();
    let current = |chord: lp_theory::chord::Chord| -> Vec<Kind> {
        palette::kinds(key, chord)
            .into_iter()
            .filter(|kinded| kinded.chord == chord)
            .map(|kinded| kinded.kind)
            .collect()
    };
    assert_eq!(current(chord("C")), [Kind::Major]);
    assert_eq!(current(toggled("C", "A")), [Kind::Major]);
    assert_eq!(current(chord("Am/C")), [Kind::Minor]);
    assert_eq!(current(chord("G7")), [Kind::Seventh]);
    assert_eq!(current(toggled("C", "D B♭")), [Kind::Ninth]);
    assert_eq!(current(toggled("Csus4", "B♭")), [Kind::Sus4]);
    assert_eq!(current(chord("Caug")), []);
}
