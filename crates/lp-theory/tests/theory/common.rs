use lp_model::{ChordQuality, Key, PitchClass, ScaleId};
use lp_theory::chord::{Chord, QUALITIES, suffix};
use lp_theory::span::ChordSpan;

pub const BAR: u32 = 3840;

pub fn key(tonic: PitchClass, scale: ScaleId) -> Key {
    Key { tonic, scale }
}

pub fn c_major() -> Key {
    key(PitchClass::C, ScaleId::Major)
}

pub fn a_minor() -> Key {
    key(PitchClass::A, ScaleId::NaturalMinor)
}

pub fn note(name: &str) -> PitchClass {
    let mut letters = name.chars();
    let natural: i16 = match letters.next().unwrap() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        other => panic!("no note {other}"),
    };
    let shift: i16 = letters
        .map(|mark| match mark {
            '♯' => 1,
            '♭' => -1,
            other => panic!("no accidental {other}"),
        })
        .sum();
    PitchClass::of(u8::try_from((natural + shift).rem_euclid(12)).unwrap())
}

pub fn chord(text: &str) -> Chord {
    let (body, bass) = match text.split_once('/') {
        Some((body, bass)) => (body, Some(note(bass))),
        None => (text, None),
    };
    let after_letter = &body[1..];
    let marks: String = after_letter.chars().take_while(|c| matches!(c, '♯' | '♭')).collect();
    let root = note(&format!("{}{marks}", &body[..1]));
    let rest = &after_letter[marks.len()..];
    let quality: ChordQuality = QUALITIES.into_iter().find(|q| suffix(*q) == rest).unwrap();
    Chord { bass, ..Chord::new(root, quality) }
}

pub fn toggled(name: &str, notes: &str) -> Chord {
    notes.split(' ').fold(chord(name), |chord, class| chord.toggled(note(class)).unwrap())
}

pub fn chords(text: &str) -> Vec<Chord> {
    text.split(' ').map(chord).collect()
}

pub fn spans(text: &str) -> Vec<ChordSpan> {
    chords(text)
        .into_iter()
        .zip(0_u32..)
        .map(|(chord, bar)| ChordSpan { chord, start_tick: bar * BAR, end_tick: (bar + 1) * BAR })
        .collect()
}

pub fn every_key() -> Vec<Key> {
    PitchClass::ALL
        .into_iter()
        .flat_map(|tonic| ScaleId::ALL.into_iter().map(move |scale| Key { tonic, scale }))
        .collect()
}

pub fn every_chord() -> Vec<Chord> {
    PitchClass::ALL
        .into_iter()
        .flat_map(|root| QUALITIES.into_iter().map(move |quality| Chord::new(root, quality)))
        .collect()
}
