use crate::common::{BAR, a_minor, c_major, chord, chords, key, spans};
use lp_model::{ChordQuality, Key, PitchClass, ScaleId};
use lp_theory::chord::{Chord, Depth};
use lp_theory::melody::NoteRole;
use lp_theory::span::ChordSpan;
use lp_theory::suggest::{
    self, ApproachKind, BassHit, BassPattern, BassSound, BassTone, CompPattern, Motif, MotifHit,
    Range,
};
use lp_theory::text::{Slot, Term, TextKey};
use lp_theory::voicing::{Lowest, Spread, VoicingSpec};
use proptest::prelude::*;

const MELODY: Range = Range { low: 60, high: 84 };
const BASS: Range = Range { low: 28, high: 52 };

fn motif(length_ticks: u32, hits: &[(u32, u32, bool)]) -> Motif {
    let hits = hits
        .iter()
        .map(|&(tick, gate, strong)| MotifHit { tick, gate, velocity: 100, strong })
        .collect();
    Motif { length_ticks, hits }
}

fn motifs() -> Vec<Motif> {
    vec![
        motif(BAR, &[(0, 480, true), (720, 240, false), (960, 480, true), (1920, 960, true)]),
        motif(
            2 * BAR,
            &[
                (0, 480, true),
                (480, 480, false),
                (960, 960, true),
                (2400, 240, false),
                (2880, 720, true),
                (BAR, 480, true),
                (BAR + 720, 240, false),
                (BAR + 1440, 960, true),
            ],
        ),
        motif(BAR, &[(480, 240, false), (960, 480, true), (1680, 240, false), (1920, 720, true)]),
        motif(
            BAR,
            &[
                (0, 240, true),
                (240, 240, false),
                (480, 240, false),
                (960, 240, true),
                (1200, 240, false),
                (1440, 480, true),
                (2400, 240, false),
                (2880, 480, true),
            ],
        ),
    ]
}

fn progressions() -> Vec<(Key, &'static str)> {
    vec![
        (a_minor(), "Am7 Dm7 Fmaj7 E7"),
        (a_minor(), "Am F C G"),
        (c_major(), "Dm7 G7 Cmaj7 Cmaj7"),
        (c_major(), "C Fm C G"),
        (key(PitchClass::A, ScaleId::HarmonicMinor), "Am Dm E7 Am"),
        (key(PitchClass::D, ScaleId::Dorian), "Dm9 G9"),
        (key(PitchClass::A, ScaleId::MinorPentatonic), "Am C Dm G"),
        (key(PitchClass::E, ScaleId::Phrygian), "Em F Em Dm"),
        (c_major(), "C Am F G Em A7 Dm G7"),
    ]
}

fn step(from: u8, to: u8) -> i16 {
    i16::from(to) - i16::from(from)
}

#[test]
fn sketches_have_a_shape() {
    for (key, progression) in progressions() {
        let spans = spans(progression);
        for (index, motif) in motifs().iter().enumerate() {
            for seed in 0..60 {
                let label = format!("{progression} motif {index} seed {seed}");
                let sketch = suggest::melody(key, &spans, motif, MELODY, seed).unwrap();
                let notes = &sketch.value;
                let pitches: Vec<u8> = notes.iter().map(|n| n.pitch).collect();
                let top = *pitches.iter().max().unwrap();
                let bottom = *pitches.iter().min().unwrap();
                let peaks = notes.iter().filter(|n| n.pitch == top);
                assert_eq!(peaks.count(), 1, "{label} {pitches:?}");
                assert!(top - bottom <= 14, "{label} {pitches:?}");
                for note in notes {
                    assert!((MELODY.low..=MELODY.high).contains(&note.pitch));
                    let role = note.role;
                    if note.strong {
                        assert!(
                            matches!(role, NoteRole::ChordTone | NoteRole::Resolution),
                            "{label} {role:?}"
                        );
                    } else {
                        assert!(
                            matches!(
                                role,
                                NoteRole::ChordTone
                                    | NoteRole::Resolution
                                    | NoteRole::Passing
                                    | NoteRole::Neighbour
                            ),
                            "{label} {role:?} {pitches:?}"
                        );
                    }
                }
                for (a, b) in pitches.iter().zip(pitches.iter().cycle().skip(1)) {
                    let leap = step(*a, *b);
                    assert!(leap.abs() < 10 || leap == 12, "{label} {a} {b} in {pitches:?}");
                }
                let around = || pitches.iter().cycle();
                for ((a, b), c) in pitches.iter().zip(around().skip(1)).zip(around().skip(2)) {
                    let leap = step(*a, *b);
                    if leap.abs() > 4 {
                        let back = step(*b, *c);
                        assert!(
                            back.signum() == -leap.signum() && back.abs() <= 2,
                            "{label} {a} {b} {c} in {pitches:?}"
                        );
                    }
                }
                let last = notes.last().unwrap();
                assert!(last.strong, "{label}");
            }
        }
    }
}

#[test]
fn a_sketch_restates_its_figure_and_rests() {
    for (key, progression) in progressions() {
        let spans = spans(progression);
        let motif = &motifs()[0];
        let (mut agreeing, mut pairs) = (0, 0);
        for seed in 0..60 {
            let notes = suggest::melody(key, &spans, motif, MELODY, seed).unwrap().value;
            let cell = |n: u32| -> Vec<(u32, u8)> {
                notes
                    .iter()
                    .filter(|note| note.tick / BAR == n)
                    .map(|note| (note.tick % BAR, note.pitch))
                    .collect()
            };
            let (first, second) = (cell(0), cell(1));
            if spans.len() > 2 {
                assert_eq!(
                    first.iter().map(|n| n.0).collect::<Vec<_>>(),
                    second.iter().map(|n| n.0).collect::<Vec<_>>()
                );
                for (a, b) in first.windows(2).zip(second.windows(2)) {
                    pairs += 1;
                    let one = step(a[0].1, a[1].1).signum();
                    let two = step(b[0].1, b[1].1).signum();
                    agreeing += u32::from(one * two >= 0);
                }
            }
            let sounding: u32 = notes.iter().map(|n| n.gate).sum();
            let total = u32::try_from(spans.len()).unwrap() * BAR;
            assert!(sounding * 5 < total * 4, "no rests");
        }
        assert!(agreeing * 10 >= pairs * 7, "{progression}: {agreeing} of {pairs}");
    }
}

#[test]
fn strong_beats_favour_the_notes_that_colour_the_chord() {
    let spans = spans("Am7 Dm7 Fmaj7 E7");
    let (mut colour, mut roots) = (0, 0);
    for seed in 0..60 {
        let notes = suggest::melody(a_minor(), &spans, &motifs()[0], MELODY, seed).unwrap().value;
        for note in notes.iter().filter(|n| n.strong) {
            let chord = spans[usize::try_from(note.tick / BAR).unwrap()].chord;
            match PitchClass::of(note.pitch).above(chord.root) {
                0 => roots += 1,
                2 | 3 | 4 | 10 | 11 => colour += 1,
                _ => {}
            }
        }
    }
    assert!(colour > 2 * roots, "{colour} against {roots}");
}

#[test]
fn seeds_give_different_sketches() {
    let spans = spans("Am7 Dm7 Fmaj7 E7");
    let mut sketches: Vec<Vec<u8>> = (0..20)
        .map(|seed| {
            let notes =
                suggest::melody(a_minor(), &spans, &motifs()[1], MELODY, seed).unwrap().value;
            notes.iter().map(|n| n.pitch).collect()
        })
        .collect();
    sketches.sort();
    sketches.dedup();
    assert!(sketches.len() >= 10, "{}", sketches.len());
}

fn bass_pattern() -> BassPattern {
    toml::from_str(
        r#"
        length_ticks = 3840
        hits = [
            { tick = 0, gate = 700, velocity = 110, tone = "root" },
            { tick = 960, gate = 240, velocity = 80, tone = "octave" },
            { tick = 1680, gate = 240, velocity = 90, tone = "fifth" },
            { tick = 2400, gate = 240, velocity = 90, tone = "third" },
            { tick = 2880, gate = 240, velocity = 90, tone = "seventh" },
            { tick = 3360, gate = 960, velocity = 90, tone = "approach" },
        ]
        "#,
    )
    .unwrap()
}

#[test]
fn content_with_unknown_fields_is_refused() {
    let bad = "length_ticks = 1\nhits = []\nextra = 1";
    assert!(toml::from_str::<BassPattern>(bad).is_err());
    assert!(toml::from_str::<CompPattern>(bad).is_err());
    assert!(toml::from_str::<Motif>(bad).is_err());
}

#[test]
fn bass_roots_land_on_changes_and_approaches_step_into_them() {
    for (key, progression) in progressions() {
        let spans = spans(progression);
        for seed in 0..40 {
            let notes = suggest::bassline(key, &spans, &bass_pattern(), BASS, seed).unwrap().value;
            for span in &spans {
                let first = notes.iter().find(|n| n.tick >= span.start_tick).unwrap();
                assert_eq!(PitchClass::of(first.pitch), span.chord.root);
            }
            let following = notes.iter().cycle().skip(1);
            for (note, next) in notes.iter().zip(following) {
                assert!((BASS.low..=BASS.high).contains(&note.pitch));
                let span = spans.iter().find(|s| s.contains(note.tick)).unwrap();
                assert!(note.tick + note.gate <= span.end_tick);
                if let BassSound::Approach(kind) = note.sound {
                    let distance = step(note.pitch, next.pitch).abs();
                    assert!((1..=2).contains(&distance), "{progression} {note:?} {next:?}");
                    assert!(distance == 1 || kind == ApproachKind::Scale);
                } else if note.sound != BassSound::Tone(BassTone::Seventh) {
                    assert!(span.chord.contains(PitchClass::of(note.pitch)));
                }
            }
        }
    }
}

#[test]
fn a_slash_chord_gives_the_bass_its_note() {
    let notes = suggest::bassline(c_major(), &spans("C/E F"), &bass_pattern(), BASS, 1).unwrap();
    assert_eq!(PitchClass::of(notes.value[0].pitch), PitchClass::E);
}

#[test]
fn comp_hits_play_the_chord_sounding_under_them() {
    let pattern: CompPattern =
        toml::from_str("length_ticks = 1920\nhits = [{ tick = 480, gate = 3000, velocity = 90 }]")
            .unwrap();
    let spec =
        VoicingSpec { low: 52, high: 76, voices: 4, spread: Spread::Close, lowest: Lowest::Free };
    let spans = spans("Am7 Dm7");
    let notes = suggest::comp(&spans, &pattern, spec).unwrap().value;
    let ticks: Vec<u32> = notes.iter().map(|n| n.tick).step_by(4).collect();
    assert_eq!(ticks, [480, 2400, 4320, 6240]);
    for note in &notes {
        let span = spans.iter().find(|s| s.contains(note.tick)).unwrap();
        assert!(span.chord.contains(PitchClass::of(note.pitch)));
        assert!(note.tick + note.gate <= span.end_tick);
    }
}

fn names(key: Key, progression: &str, count: usize) -> Vec<String> {
    let list = if progression.is_empty() { vec![] } else { chords(progression) };
    suggest::next_chords(key, &list, count, 1).iter().map(|s| s.value.chord.name(key)).collect()
}

#[test]
fn the_next_chord_follows_from_what_was_played() {
    assert_eq!(names(c_major(), "", 1), ["C"]);
    assert_eq!(names(c_major(), "C Dm7 G7", 1), ["Cmaj7"]);
    assert_eq!(names(c_major(), "C A7", 1), ["Dm"]);
    assert!(names(a_minor(), "Am Dm F", 3).iter().any(|n| n == "E" || n == "G"));
    let offered = names(c_major(), "C Am F", 12);
    assert!(offered.contains(&"Fm".to_owned()) && offered.contains(&"G".to_owned()), "{offered:?}");
    assert!(!offered.contains(&"F".to_owned()));
    let sevenths = suggest::next_chords(c_major(), &chords("Cmaj7 Am7 Dm7"), 5, 1);
    assert!(sevenths.iter().all(|s| s.value.chord.depth() != Depth::Triad));
}

#[test]
fn colour_is_always_among_the_offers() {
    for (key, progression) in progressions() {
        for seed in 0..10 {
            let offers = suggest::next_chords(key, &chords(progression), 4, seed);
            assert_eq!(offers.len(), 4, "{progression}");
            assert!(offers.iter().any(|s| s.value.colour), "{progression}");
            assert!(offers.iter().any(|s| !s.value.colour), "{progression}");
        }
    }
}

#[test]
fn borrowed_chords_name_the_note_that_changed() {
    let offers = suggest::next_chords(c_major(), &chords("C Am F"), 20, 1);
    let fm = offers.iter().find(|s| s.value.chord == chord("Fm")).unwrap();
    assert_eq!(fm.reason.key, TextKey::NextBorrowedChromatic);
    let value =
        |slot| fm.reason.values.iter().find(|v| v.slot == slot).map(|v| v.term.render(c_major()));
    assert_eq!(value(Slot::Note).as_deref(), Some("A♭"));
    assert_eq!(value(Slot::Plain).as_deref(), Some("A"));
}

fn any_spans() -> impl Strategy<Value = Vec<ChordSpan>> {
    prop::collection::vec((prop::sample::select(crate::common::every_chord()), 1_u32..24), 0..6)
        .prop_map(|list: Vec<(Chord, u32)>| {
            let mut start_tick = 0;
            list.into_iter()
                .map(|(chord, steps)| {
                    let end_tick = start_tick + steps * 240;
                    let span = ChordSpan { chord, start_tick, end_tick };
                    start_tick = end_tick;
                    span
                })
                .collect()
        })
}

proptest! {
    #[test]
    fn generators_are_pure_and_stay_in_range(
        key in prop::sample::select(crate::common::every_key()),
        spans in any_spans(),
        seed in any::<u32>(),
        which in 0_usize..4,
        low in 0_u8..110,
        width in 0_u8..30,
    ) {
        let motif = &motifs()[which];
        let range = Range { low, high: (low + width).min(127) };
        let melody = suggest::melody(key, &spans, motif, range, seed);
        prop_assert_eq!(&melody, &suggest::melody(key, &spans, motif, range, seed));
        let bass = suggest::bassline(key, &spans, &bass_pattern(), range, seed);
        prop_assert_eq!(&bass, &suggest::bassline(key, &spans, &bass_pattern(), range, seed));
        for note in melody.iter().flat_map(|s| &s.value) {
            prop_assert!((range.low..=range.high).contains(&note.pitch));
        }
        for note in bass.iter().flat_map(|s| &s.value) {
            prop_assert!((range.low..=range.high).contains(&note.pitch));
        }
        let chords: Vec<Chord> = spans.iter().map(|s| s.chord).collect();
        prop_assert_eq!(
            suggest::next_chords(key, &chords, 5, seed),
            suggest::next_chords(key, &chords, 5, seed)
        );
    }
}

#[test]
fn sketches_use_about_an_octave() {
    let spans = spans("Am7 Dm7 Fmaj7 E7");
    for motif in &motifs() {
        let wide = (0..60).filter(|seed| {
            let notes = suggest::melody(a_minor(), &spans, motif, MELODY, *seed).unwrap().value;
            let top = notes.iter().map(|n| n.pitch).max().unwrap();
            let bottom = notes.iter().map(|n| n.pitch).min().unwrap();
            (9..=14).contains(&(top - bottom))
        });
        assert!(wide.count() >= 45);
    }
}

#[test]
fn width_comes_from_steps_and_small_skips() {
    let spans = spans("Am7 Dm7 Fmaj7 E7");
    let (mut large, mut moves) = (0, 0);
    for motif in &motifs() {
        for seed in 0..60 {
            let notes = suggest::melody(a_minor(), &spans, motif, MELODY, seed).unwrap().value;
            for pair in notes.windows(2) {
                moves += 1;
                large += u32::from(step(pair[0].pitch, pair[1].pitch).abs() > 5);
            }
        }
    }
    assert!(large * 10 <= moves, "{large} of {moves}");
}

#[test]
fn a_secondary_dominant_names_the_note_foreign_to_the_key() {
    let offers = suggest::next_chords(c_major(), &chords("Cmaj7 Am7 Fmaj7"), 30, 1);
    let foreign = |name| {
        let offer = offers.iter().find(|s| s.value.chord == chord(name)).unwrap();
        let note = offer.reason.values.iter().find(|v| v.slot == Slot::Note).unwrap();
        note.term.render(c_major())
    };
    assert_eq!(foreign("A7"), "C♯");
    assert_eq!(foreign("C7"), "B♭");
    let triads = suggest::next_chords(c_major(), &chords("C Am G"), 30, 1);
    assert!(triads.iter().any(|s| s.value.chord == chord("A")));
    assert!(triads.iter().all(|s| s.value.chord.depth() == Depth::Triad));
}

#[test]
fn a_line_that_never_steps_into_a_change_is_explained_by_its_roots() {
    let one_chord = suggest::bassline(c_major(), &spans("C"), &bass_pattern(), BASS, 1).unwrap();
    assert_eq!(one_chord.reason.key, TextKey::BassRoots);
}

#[test]
fn generated_parts_explain_themselves_with_every_slot_filled() {
    let comp: CompPattern =
        toml::from_str("length_ticks = 3840\nhits = [{ tick = 0, gate = 480, velocity = 90 }]")
            .unwrap();
    let spec =
        VoicingSpec { low: 52, high: 76, voices: 4, spread: Spread::Open, lowest: Lowest::Free };
    let mut seen = Vec::new();
    for (key, progression) in progressions() {
        let spans = spans(progression);
        for seed in 0..10 {
            let reasons = [
                suggest::melody(key, &spans, &motifs()[0], MELODY, seed).unwrap().reason,
                suggest::bassline(key, &spans, &bass_pattern(), BASS, seed).unwrap().reason,
                suggest::comp(&spans, &comp, spec).unwrap().reason,
            ];
            for reason in reasons {
                let supplied: Vec<Slot> = reason.values.iter().map(|v| v.slot).collect();
                assert_eq!(supplied, reason.key.slots());
                seen.push(reason.key);
            }
        }
    }
    for key in [
        TextKey::MelodySketch,
        TextKey::MelodySketchOpen,
        TextKey::BassApproachScale,
        TextKey::BassApproachChromatic,
        TextKey::CompVoicings,
    ] {
        assert!(seen.contains(&key), "{key:?}");
    }
}

fn minor_progressions() -> Vec<(Key, &'static str)> {
    let harmonic = key(PitchClass::A, ScaleId::HarmonicMinor);
    let mut list = progressions();
    list.extend([
        (a_minor(), "Am7 Dm7 E7 Am7"),
        (harmonic, "Am7 Dm7 E7 Am7"),
        (a_minor(), "Bm7♭5 E7 Am9 Am9"),
        (harmonic, "Fmaj7 E7 Am9 Dm7"),
        (c_major(), "Dm9 G9 Cmaj9 Am9"),
        (c_major(), "Cmaj9 Am9 Dm9 G9"),
        (c_major(), "Cmaj7 Am7 Dm7 Gsus4"),
    ]);
    list
}

#[test]
fn the_leading_note_rises_when_the_dominant_resolves() {
    for (key, progression) in minor_progressions() {
        let spans = spans(progression);
        for motif in &motifs() {
            for seed in 0..40 {
                let notes = suggest::melody(key, &spans, motif, MELODY, seed).unwrap().value;
                let top = notes.iter().map(|n| n.pitch).max();
                let next = notes.iter().cycle().skip(1);
                for (note, next) in notes.iter().zip(next) {
                    let over = |tick: u32| spans[usize::try_from(tick / BAR).unwrap()].chord;
                    let resolves =
                        lp_theory::cadence::between(key, over(note.tick), over(next.tick))
                            == Some(lp_theory::cadence::CadenceKind::Authentic);
                    let leading = PitchClass::of(note.pitch).above(key.tonic) == 11;
                    if leading && resolves {
                        assert_eq!(next.pitch, note.pitch + 1, "{progression} {seed}");
                    }
                    let dominant = over(note.tick).root.above(key.tonic) == 7;
                    assert!(!(leading && dominant) || Some(note.pitch) != top, "{progression}");
                }
            }
        }
    }
}

#[test]
fn only_a_tonic_chord_brings_a_sketch_home() {
    for (key, progression) in minor_progressions() {
        let spans = spans(progression);
        let last = spans.last().unwrap().chord;
        for seed in 0..40 {
            let sketch = suggest::melody(key, &spans, &motifs()[0], MELODY, seed).unwrap();
            let at_home = PitchClass::of(sketch.value.last().unwrap().pitch) == key.tonic
                && last.root == key.tonic;
            assert_eq!(sketch.reason.key == TextKey::MelodySketch, at_home, "{progression}");
        }
    }
    let sus = spans("Cmaj7 Am7 Dm7 Gsus4");
    let roots = (0..40).filter(|seed| {
        let notes = suggest::melody(c_major(), &sus, &motifs()[0], MELODY, *seed).unwrap().value;
        PitchClass::of(notes.last().unwrap().pitch) == PitchClass::C
    });
    assert!(roots.count() < 30);
}

#[test]
fn neighbouring_seeds_give_different_takes_of_short_figures() {
    let short = [
        motif(BAR, &[(960, 900, true), (2640, 900, true)]),
        motif(BAR, &[(0, 900, true)]),
        motif(BAR, &[(1920, 240, true), (2640, 200, false), (3120, 300, true)]),
        motif(BAR, &[(0, 480, true), (720, 240, false), (960, 480, true), (1680, 960, true)]),
    ];
    let range = Range { low: 64, high: 79 };
    for (key, progression) in minor_progressions() {
        let spans = spans(progression);
        for (index, figure) in short.iter().enumerate() {
            for seed in 0..24 {
                let mut takes: Vec<Vec<u8>> = (seed..seed + 4)
                    .map(|seed| {
                        let notes =
                            suggest::melody(key, &spans, figure, range, seed).unwrap().value;
                        notes.iter().map(|n| n.pitch).collect()
                    })
                    .collect();
                takes.sort();
                takes.dedup();
                assert_eq!(takes.len(), 4, "{progression} figure {index} seed {seed}");
            }
        }
    }
}

#[test]
fn basslines_never_leap_further_than_an_octave() {
    let hits = [
        (0, BassTone::Root),
        (720, BassTone::Octave),
        (1440, BassTone::Fifth),
        (2400, BassTone::Third),
        (3120, BassTone::Seventh),
        (3360, BassTone::Approach),
    ];
    let pattern = |chosen: &[(u32, BassTone)]| BassPattern {
        length_ticks: BAR,
        hits: chosen
            .iter()
            .map(|&(tick, tone)| BassHit { tick, gate: 200, velocity: 90, tone })
            .collect(),
    };
    for (key, progression) in minor_progressions() {
        for tonic in PitchClass::ALL {
            let key_there = Key { tonic, ..key };
            let mut spans = spans(progression);
            for span in &mut spans {
                span.chord = lp_theory::roman::transfer(span.chord, key, key_there);
            }
            for chosen in [&hits[..], &hits[3..], &[hits[0], hits[4], hits[5]], &hits[..2]] {
                for high in [48, 50, 52] {
                    let range = Range { low: 28, high };
                    for seed in 0..4 {
                        let notes =
                            suggest::bassline(key_there, &spans, &pattern(chosen), range, seed)
                                .unwrap()
                                .value;
                        for (a, b) in notes.iter().zip(notes.iter().cycle().skip(1)) {
                            assert!(step(a.pitch, b.pitch).abs() <= 12, "{progression} {notes:?}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn every_foreign_note_of_a_borrowed_chord_is_named() {
    for key in common_keys() {
        for context in [vec![], chords("C Am F"), chords("Cmaj9 Am9 Fmaj9")] {
            for offer in suggest::next_chords(key, &context, 40, 1) {
                let reason = &offer.reason;
                let borrowed = matches!(
                    reason.key,
                    TextKey::NextBorrowed
                        | TextKey::NextBorrowedChromatic
                        | TextKey::NextBorrowedSeveral
                );
                let dominant = matches!(
                    reason.key,
                    TextKey::NextSecondaryDominant
                        | TextKey::NextSecondaryDominantSeventh
                        | TextKey::NextSecondaryDominantSeveral
                        | TextKey::NextRaisedSeventh
                );
                if !borrowed && !dominant {
                    continue;
                }
                let classes = |slot| -> Vec<PitchClass> {
                    reason
                        .values
                        .iter()
                        .filter(|v| v.slot == slot)
                        .flat_map(|v| match &v.term {
                            Term::Note { class, .. } => vec![*class],
                            Term::Notes { classes, .. } => classes.clone(),
                            Term::Chord(_) | Term::Numeral(_) => vec![],
                        })
                        .collect()
                };
                let home = lp_theory::key::harmony(key);
                let mut foreign: Vec<PitchClass> = offer
                    .value
                    .chord
                    .pitch_classes()
                    .into_iter()
                    .filter(|c| !lp_theory::key::contains_class(home, *c))
                    .collect();
                foreign.sort_unstable();
                let named = if reason.key == TextKey::NextSecondaryDominantSeveral {
                    classes(Slot::Foreign)
                } else {
                    classes(Slot::Note)
                };
                let mut named = named;
                named.sort_unstable();
                assert_eq!(named, foreign, "{key:?} {:?}", offer.value.chord);
                if borrowed {
                    for plain in classes(Slot::Plain) {
                        assert!(lp_theory::key::contains_class(home, plain), "{key:?}");
                    }
                }
            }
        }
    }
}

fn common_keys() -> Vec<Key> {
    crate::common::every_key().into_iter().filter(|k| k.scale != ScaleId::Chromatic).collect()
}

#[test]
fn a_borrowed_chord_replaces_the_same_degrees_in_every_key() {
    for tonic in PitchClass::ALL {
        let home = key(tonic, ScaleId::Major);
        let flat_seven =
            Chord::new(PitchClass::of(tonic.semitones() + 10), ChordQuality::Dominant7);
        let tonic_seventh = Chord::new(tonic, ChordQuality::Major7);
        let offers = suggest::next_chords(home, &[tonic_seventh], 40, 1);
        let offer = offers.iter().find(|s| s.value.chord == flat_seven).unwrap();
        let plain = offer.reason.values.iter().find(|v| v.slot == Slot::Plain).unwrap();
        let Term::Notes { classes, .. } = &plain.term else { panic!("two notes change") };
        let degrees: Vec<u8> = classes.iter().map(|c| c.above(tonic)).collect();
        assert_eq!(degrees, [11, 9], "{home:?}");
    }
}

#[test]
fn offers_do_not_repeat_a_root_with_the_same_colour() {
    for (key, progression) in minor_progressions() {
        let list = chords(progression);
        for length in 0..=list.len() {
            let offers = suggest::next_chords(key, &list[..length], 40, 1);
            for (index, offer) in offers.iter().enumerate() {
                let within = |inner: Chord, outer: Chord| {
                    inner.pitch_classes().into_iter().all(|c| outer.contains(c))
                };
                let chord = offer.value.chord;
                let twin = offers[..index].iter().any(|other| {
                    let other = other.value.chord;
                    other.root == chord.root && (within(other, chord) || within(chord, other))
                });
                assert!(!twin, "{progression} {:?}", offer.value.chord.name(key));
            }
        }
    }
}

#[test]
fn a_minor_key_never_offers_a_dominant_with_a_natural_ninth() {
    for offer in suggest::next_chords(a_minor(), &chords("Am9 Dm9 Fmaj9"), 40, 1) {
        assert_ne!(offer.value.chord, chord("E9"));
    }
}

#[test]
fn a_step_between_rich_chords_is_not_called_a_full_move() {
    let offers = suggest::next_chords(a_minor(), &chords("Am9 Dm9"), 40, 1);
    let step = offers.iter().find(|s| s.value.chord == chord("Cmaj9")).unwrap();
    assert_eq!(step.reason.key, TextKey::NextSecondDownShared);
}

#[test]
fn an_octave_in_the_pattern_is_heard_as_an_octave() {
    let hits = [(480, BassTone::Root), (1440, BassTone::Octave), (1920, BassTone::Root)];
    let pattern = BassPattern {
        length_ticks: BAR,
        hits: hits.map(|(tick, tone)| BassHit { tick, gate: 200, velocity: 90, tone }).to_vec(),
    };
    let range = Range { low: 28, high: 52 };
    let notes = suggest::bassline(a_minor(), &spans("Am Dm"), &pattern, range, 1).unwrap().value;
    for pair in notes.chunks(3) {
        assert_eq!(pair[1].pitch, pair[0].pitch + 12);
    }
}

#[test]
fn an_empty_lane_is_offered_the_key_before_any_colour() {
    for key in common_keys() {
        let offers = suggest::next_chords(key, &[], 6, 1);
        assert_eq!(offers[0].reason.key, TextKey::NextOpensAtHome, "{key:?}");
        assert!(offers[..4].iter().all(|s| !s.value.colour), "{key:?}");
    }
}

#[test]
fn a_wandering_bassline_keeps_every_move_within_an_octave() {
    let hits = [
        (0, BassTone::Root),
        (720, BassTone::Octave),
        (1200, BassTone::Third),
        (1680, BassTone::Fifth),
        (2400, BassTone::Octave),
        (2880, BassTone::Seventh),
    ];
    let pattern = BassPattern {
        length_ticks: BAR,
        hits: hits.map(|(tick, tone)| BassHit { tick, gate: 200, velocity: 90, tone }).to_vec(),
    };
    for tonic in PitchClass::ALL {
        let home = key(tonic, ScaleId::NaturalMinor);
        for progression in ["Am9 Fmaj7 G Em7", "Dm9 G9 Cmaj9 Am9", "Am7 Dm7 E7 Am7", "Am F"] {
            let mut spans = spans(progression);
            for span in &mut spans {
                span.chord = lp_theory::roman::transfer(span.chord, a_minor(), home);
            }
            for (low, high) in [(26, 50), (28, 48), (24, 52)] {
                let range = Range { low, high };
                let notes = suggest::bassline(home, &spans, &pattern, range, 1).unwrap().value;
                for (a, b) in notes.iter().zip(notes.iter().cycle().skip(1)) {
                    assert!(step(a.pitch, b.pitch).abs() <= 12, "{home:?} {progression} {notes:?}");
                }
            }
        }
    }
}
