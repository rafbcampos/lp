use crate::common::{a_minor, c_major, chord, chords, every_chord, every_key, key, note, toggled};
use lp_model::{ChordEvent, ChordQuality, Key, PitchClass, ScaleId, Tones};
use lp_theory::chord::{Chord, Depth, Member, QUALITIES, recognise, suffix};
use lp_theory::diatonic;
use lp_theory::roman::{self, Numeral};

#[test]
fn chords_are_named_in_their_key() {
    let table = [
        (a_minor(), "Am7"),
        (a_minor(), "E7"),
        (a_minor(), "G♯dim7"),
        (c_major(), "C/E"),
        (c_major(), "A7/C♯"),
        (c_major(), "C♯dim7"),
        (c_major(), "F♯m7♭5"),
        (c_major(), "B♭9"),
        (c_major(), "Gsus4"),
        (c_major(), "Fm"),
        (key(PitchClass::Cs, ScaleId::Major), "G♭maj9"),
        (key(PitchClass::E, ScaleId::Major), "G♯m"),
    ];
    for (key, name) in table {
        assert_eq!(chord(name).name(key), name);
    }
}

#[test]
fn chord_notes_are_spelled_as_their_chord_needs_them() {
    let spell = |name, p| chord(name).note_name(c_major(), p);
    assert_eq!(spell("A7", PitchClass::Cs), "C♯");
    assert_eq!(spell("E7", PitchClass::Gs), "G♯");
    assert_eq!(spell("Fm", PitchClass::Gs), "A♭");
    assert_eq!(spell("C", PitchClass::Fs), "F♯");
}

#[test]
fn events_round_trip() {
    for (step, chord) in (0_u16..).zip(every_chord()) {
        let event: ChordEvent = chord.at_step(step);
        assert_eq!(event.step, step);
        assert_eq!(Chord::from(event), chord);
    }
}

#[test]
fn played_pitches_are_recognised() {
    let table: &[(&[u8], Option<&str>)] = &[
        (&[60, 64, 67], Some("C")),
        (&[64, 67, 72], Some("C/E")),
        (&[57, 60, 64, 67], Some("Am7")),
        (&[60, 64, 67, 69], Some("Am7/C")),
        (&[60, 64, 70], Some("C7")),
        (&[60, 64, 70, 74], Some("C9")),
        (&[60, 62, 67], Some("Csus2")),
        (&[67, 72, 74], Some("Gsus4")),
        (&[59, 62, 65, 68], Some("Bdim7")),
        (&[54, 57, 60, 64], Some("F♯m7♭5")),
        (&[43, 65, 69, 72], Some("F/G")),
        (&[60, 67], None),
        (&[60, 61, 62], None),
        (&[], None),
    ];
    for (pitches, expected) in table {
        let expected = expected.map(chord);
        assert_eq!(recognise(pitches), expected, "{pitches:?}");
    }
}

#[test]
fn every_chord_is_recognised_from_its_own_close_position() {
    for chord in every_chord() {
        let pitches = lp_theory::voicing::close(chord, 48);
        assert_eq!(recognise(&pitches), Some(chord));
    }
}

#[test]
fn diatonic_chords_stack_thirds_from_the_scale() {
    let table = [
        (c_major(), Depth::Triad, "C Dm Em F G Am Bdim"),
        (c_major(), Depth::Seventh, "Cmaj7 Dm7 Em7 Fmaj7 G7 Am7 Bm7♭5"),
        (c_major(), Depth::Ninth, "Cmaj9 Dm9 Em7 Fmaj9 G9 Am9 Bm7♭5"),
        (a_minor(), Depth::Triad, "Am Bdim C Dm Em F G"),
        (key(PitchClass::A, ScaleId::HarmonicMinor), Depth::Triad, "Am Bdim Caug Dm E F G♯dim"),
        (
            key(PitchClass::A, ScaleId::HarmonicMinor),
            Depth::Seventh,
            "Am Bm7♭5 Caug Dm7 E7 Fmaj7 G♯dim7",
        ),
        (key(PitchClass::A, ScaleId::MinorPentatonic), Depth::Triad, "Am Bdim C Dm Em F G"),
    ];
    for (key, depth, expected) in table {
        let names: Vec<String> =
            diatonic::chords(key, depth).iter().map(|d| d.chord.name(key)).collect();
        assert_eq!(names.join(" "), expected);
    }
}

fn numerals(key: lp_model::Key, text: &str) -> String {
    let numerals = roman::analyse(key, &chords(text));
    numerals.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
}

#[test]
fn numerals_read_like_a_musician_would_write_them() {
    let table = [
        (a_minor(), "Am F C G", "i ♭VI ♭III ♭VII"),
        (a_minor(), "Am Bm7♭5 E7 Am", "i iiø7 V7 i"),
        (c_major(), "Dm7 G7 Cmaj7", "ii7 V7 Imaj7"),
        (c_major(), "C A7 Dm G", "I V7/ii ii V"),
        (c_major(), "C A7 F G", "I VI7 IV V"),
        (c_major(), "C E7 F G", "I V7/vi IV V"),
        (c_major(), "C A7 A7 D7 G", "I V7/ii V7/ii V7/V V"),
        (c_major(), "C C♯dim7 Dm G", "I vii°7/ii ii V"),
        (c_major(), "C F♯m7♭5 B7 Em", "I ♯ivø7 V7/iii iii"),
        (c_major(), "C7 F7 C7 G7", "I7 IV7 I7 V7"),
        (c_major(), "C C7 F G", "I V7/IV IV V"),
        (c_major(), "C Fm B♭ C", "I iv ♭VII I"),
        (c_major(), "C/E F G7/B C", "I⁶ IV V⁶₅ I"),
        (c_major(), "C/G G Dm7/C F/G", "I⁶₄ V ii⁴₂ IV over 5"),
        (a_minor(), "Am A7 Dm E", "i V7/iv iv V"),
        (a_minor(), "Am G C F", "i ♭VII ♭III ♭VI"),
    ];
    for (key, progression, expected) in table {
        assert_eq!(numerals(key, progression), expected, "{progression}");
    }
}

#[test]
fn a_numeral_names_the_same_function_in_every_key() {
    for key in every_key() {
        for chord in every_chord() {
            assert_eq!(Numeral::of(key, chord).chord(key), chord);
        }
    }
    let secondary = roman::analyse(c_major(), &chords("A7 Dm G C"));
    let in_e_flat: Vec<String> = secondary
        .iter()
        .map(|n| {
            let key = key(PitchClass::Ds, ScaleId::Major);
            n.chord(key).name(key)
        })
        .collect();
    assert_eq!(in_e_flat, ["C7", "Fm", "B♭", "E♭"]);
}

#[test]
fn changing_key_keeps_each_chord_on_its_degree() {
    let table = [
        (a_minor(), c_major(), "Am F C G", "C Am Em B♭"),
        (c_major(), a_minor(), "Cmaj7 Am7 Dm7 G7", "Am7 Fmaj7 Bm7♭5 E7"),
        (c_major(), key(PitchClass::D, ScaleId::Major), "C Fm A7 B♭", "D Gm B7 C"),
        (c_major(), a_minor(), "E7 Fm C/E", "C7 Dm Am/C"),
        (c_major(), key(PitchClass::G, ScaleId::Dorian), "Csus4 G/B", "Gsus4 D/F♯"),
    ];
    for (from, to, before, after) in table {
        let moved: Vec<Chord> =
            chords(before).into_iter().map(|c| roman::transfer(c, from, to)).collect();
        assert_eq!(moved, chords(after), "{before}");
    }
}

#[test]
fn changing_to_the_same_key_changes_nothing() {
    for key in every_key() {
        for plain in every_chord() {
            for bass in PitchClass::ALL.into_iter().map(Some).chain([None]) {
                let chord = Chord { bass, ..plain };
                assert_eq!(roman::transfer(chord, key, key), chord);
            }
        }
    }
}

#[test]
fn moving_the_tonic_transposes_every_chord_and_back() {
    for scale in ScaleId::ALL {
        let from = key(PitchClass::C, scale);
        let to = key(PitchClass::Fs, scale);
        for chord in every_chord() {
            let moved = roman::transfer(chord, from, to);
            assert_eq!(moved.root.above(chord.root), 6, "{chord:?} {scale:?}");
            assert_eq!(roman::transfer(moved, to, from), chord);
        }
    }
}

const FROM_MINOR: [&str; 12] = [
    "Bm7♭5 E7 Am9",
    "Fmaj7 E7 Am9 Dm7",
    "Am9 Dm9",
    "Fmaj7 G Am7",
    "Am7 G Fmaj7 E7",
    "Am7 Dm7 E7 Am7",
    "Am9 Fmaj7 G Em7",
    "Dm9 G9 Cmaj9 Am9",
    "Fmaj9 G7 Am9",
    "Am F C G",
    "Am Bdim E Am",
    "Dm G C F",
];
const FROM_MAJOR: [&str; 6] = [
    "Fmaj7 Em7 Dm7 Cmaj7",
    "Cmaj9 Am9 Dm9 G9",
    "Cmaj7 Am7 Dm7 Gsus4",
    "Cmaj9 Em7 Am9 Fmaj7",
    "Dm9 G9 Cmaj9 Am9",
    "C E7 Am A7 Dm G",
];
const FROM_DORIAN: [&str; 2] = ["Dm9 G9", "Dm7 G7 Dm G"];

fn homes() -> Vec<(lp_model::Key, &'static str)> {
    let minor = [ScaleId::NaturalMinor, ScaleId::HarmonicMinor];
    let mut homes = Vec::new();
    for scale in minor {
        homes.extend(FROM_MINOR.map(|text| (key(PitchClass::A, scale), text)));
    }
    homes.extend(FROM_MAJOR.map(|text| (c_major(), text)));
    homes.extend(FROM_DORIAN.map(|text| (key(PitchClass::D, ScaleId::Dorian), text)));
    homes
}

fn without_ninth(chord: Chord) -> Chord {
    let quality = match chord.quality {
        ChordQuality::Major9 => ChordQuality::Major7,
        ChordQuality::Minor9 => ChordQuality::Minor7,
        ChordQuality::Dominant9 => ChordQuality::Dominant7,
        shallower => shallower,
    };
    Chord { quality, ..chord }
}

fn assert_survived(after: Chord, before: Chord, label: &str) {
    assert!(after == before || after == without_ninth(before), "{label}: {before:?} {after:?}");
}

#[test]
fn a_progression_survives_a_visit_to_any_scale_and_back() {
    for (home, text) in homes() {
        for scale in ScaleId::ALL {
            let away = key(PitchClass::Fs, scale);
            for chord in chords(text) {
                let there = roman::transfer(chord, home, away);
                let back = roman::transfer(there, away, home);
                assert_survived(back, chord, &format!("{text} by {away:?}"));
                let seventh = chord.depth() >= Depth::Seventh;
                assert_eq!(there.depth() >= Depth::Seventh, seventh, "{text} in {away:?}");
            }
        }
    }
}

#[test]
fn a_progression_survives_a_walk_through_every_scale() {
    for (home, text) in homes() {
        let scales = lp_theory::scale::BRIGHTEST_FIRST;
        let start = scales.iter().position(|s| *s == home.scale).unwrap();
        let up = scales[..=start].iter().rev();
        let path: Vec<ScaleId> = up.chain(scales[..=start].iter()).copied().collect();
        for chord in chords(text) {
            let mut here = home;
            let mut moved = chord;
            for scale in &path {
                let next = lp_model::Key { scale: *scale, ..home };
                moved = roman::transfer(moved, here, next);
                here = next;
            }
            assert_survived(moved, chord, text);
        }
    }
}

#[test]
fn a_dominant_keeps_its_leading_note_in_every_scale() {
    for (from, name) in [(a_minor(), "E7"), (a_minor(), "E"), (c_major(), "G7")] {
        for scale in ScaleId::ALL {
            let to = key(PitchClass::C, scale);
            let moved = roman::transfer(chord(name), from, to);
            assert_eq!(moved.root, PitchClass::G);
            assert_eq!(moved.quality, chord(name).quality);
        }
    }
    let ninth = |scale| roman::transfer(chord("G9"), c_major(), key(PitchClass::C, scale));
    assert_eq!(ninth(ScaleId::Mixolydian), chord("G9"));
    assert_eq!(ninth(ScaleId::NaturalMinor), chord("G7"));
}

fn keeps_its_sound(home: Key, chord: Chord) -> bool {
    use ChordQuality::{
        Diminished, Diminished7, Dominant7, Dominant9, HalfDiminished7, Major, Major7, Major9,
        Minor, Minor7, Minor9,
    };
    match chord.root.above(home.tonic) {
        7 => matches!(chord.quality, Major | Dominant7 | Dominant9 | Minor | Minor7 | Minor9),
        10 => matches!(chord.quality, Major | Dominant7 | Dominant9 | Major7 | Major9),
        11 => matches!(chord.quality, Diminished | HalfDiminished7 | Diminished7),
        _ => false,
    }
}

#[test]
fn a_chord_of_the_key_moves_to_the_same_degree_of_the_new_key() {
    let seven_note =
        ScaleId::ALL.into_iter().filter(|s| lp_theory::scale::intervals(*s).len() == 7);
    let scales: Vec<ScaleId> = seven_note.collect();
    for from_scale in &scales {
        for to_scale in &scales {
            let from = key(PitchClass::C, *from_scale);
            let to = key(PitchClass::G, *to_scale);
            for depth in [Depth::Triad, Depth::Seventh, Depth::Ninth] {
                for d in diatonic::chords(from, depth) {
                    let moved = roman::transfer(d.chord, from, to);
                    if keeps_its_sound(from, d.chord) {
                        continue;
                    }
                    let borrowed = Key { scale: ScaleId::NaturalMinor, ..to };
                    let at_home = diatonic::contains(to, moved)
                        || (*to_scale == ScaleId::HarmonicMinor
                            && diatonic::contains(borrowed, moved));
                    assert!(at_home, "{} {from:?} {to:?} {}", d.chord.name(from), moved.name(to));
                    let own = diatonic::note(to, d.degree);
                    assert!(
                        moved.root == own || moved.root == diatonic::note(borrowed, d.degree),
                        "{} {from:?} {to:?} {}",
                        d.chord.name(from),
                        moved.name(to)
                    );
                }
            }
        }
    }
}

#[test]
fn a_modes_own_note_is_heard_in_the_chords_that_hold_it() {
    let table = [
        (ScaleId::Dorian, "Am", "Adim"),
        (ScaleId::Dorian, "F", "F"),
        (ScaleId::Lydian, "F", "F♯dim"),
        (ScaleId::Lydian, "Dm9", "D9"),
        (ScaleId::Mixolydian, "Em7", "Em7♭5"),
        (ScaleId::Phrygian, "Dm7", "D♭maj7"),
        (ScaleId::NaturalMinor, "Dm9", "Dm7♭5"),
        (ScaleId::NaturalMinor, "Am7", "A♭maj7"),
    ];
    for (scale, before, after) in table {
        let to = key(PitchClass::C, scale);
        assert_eq!(roman::transfer(chord(before), c_major(), to), chord(after), "{scale:?}");
    }
}

#[test]
fn harmonic_minor_borrows_its_other_chords_from_natural_minor() {
    let harmonic = key(PitchClass::A, ScaleId::HarmonicMinor);
    for text in FROM_MINOR {
        for chord in chords(text) {
            assert_eq!(roman::transfer(chord, a_minor(), harmonic), chord);
        }
    }
}

#[test]
fn chord_roots_keep_the_letter_of_their_degree() {
    let d_flat = key(PitchClass::Cs, ScaleId::Major);
    assert_eq!(chord("B7").name(d_flat), "C♭7");
    assert_eq!(chord("A").name(d_flat), "A");
}

#[test]
fn a_tone_added_or_removed_that_makes_a_named_chord_takes_its_name() {
    let table = [
        ("C", "B♭", "C7"),
        ("C", "E F", "Csus4"),
        ("C", "F E", "Csus4"),
        ("Cmaj7", "B", "C"),
        ("Cm7", "D", "Cm9"),
        ("Cdim", "B♭", "Cm7♭5"),
        ("C", "E E♭", "Cm"),
        ("G7", "A", "G9"),
        ("C/E", "B", "Cmaj7/E"),
    ];
    for (from, notes, made) in table {
        assert_eq!(toggled(from, notes), chord(made), "{from} with {notes}");
    }
}

#[test]
fn a_shaped_chord_takes_the_symbol_the_world_writes_for_its_notes() {
    let table = [
        ("C", "A", "C6"),
        ("Cm", "A", "Cm6"),
        ("C", "E", "C5"),
        ("Csus4", "B♭", "C7sus4"),
        ("Csus2", "B♭", "C7sus2"),
        ("C", "A D", "C6/9"),
        ("Cm", "D A", "Cm6/9"),
        ("C7", "D♭", "C7♭9"),
        ("C7", "E♭", "C7♯9"),
        ("C7", "F♯", "C7♯11"),
        ("C7", "A♭", "C7♭13"),
        ("Cmaj7", "F♯", "Cmaj7♯11"),
        ("C9", "E F", "C9sus4"),
        ("C9", "F", "C11"),
        ("Cm9", "F", "Cm11"),
        ("C9", "A", "C13"),
        ("C9", "F A", "C13"),
        ("Cm9", "A", "Cm13"),
        ("Cmaj9", "A", "Cmaj13"),
        ("Cmaj9", "F♯", "Cmaj9♯11"),
        ("C9", "E F A", "C13sus4"),
        ("C7", "G G♭", "C7♭5"),
        ("C7", "G A♭", "C7♯5"),
        ("Cmaj7", "G A♭", "Cmaj7♯5"),
        ("Cm", "B", "Cm(maj7)"),
        ("Cm9", "B♭ B", "Cm(maj9)"),
        ("C9", "A D♭", "C13♭9"),
        ("C", "D", "Cadd9"),
        ("Cm", "D", "Cm(add9)"),
        ("C", "F", "Cadd4"),
        ("Cm", "F", "Cm(add4)"),
        ("C", "D♭", "C(add♭9)"),
        ("C", "F♯", "C(add♯11)"),
        ("C", "G G♭", "C(♭5)"),
        ("C7", "A", "C7(add13)"),
        ("Cm7", "F", "Cm7(add11)"),
        ("F♯m7♭5", "B", "F♯m7♭5(add11)"),
        ("F♯m7♭5", "E", "F♯dim"),
        ("C7", "G", "C7(no5)"),
        ("C7", "E", "C7(no3)"),
        ("C", "D G", "C(add9,no5)"),
        ("C", "A G", "C6(no5)"),
        ("C", "E G", "C(no3,no5)"),
        ("C7", "D♭ F♯", "C7(♭9,♯11)"),
        ("C7", "A♭ F♯ E♭ D♭", "C7(♭9,♯9,♯11,♭13)"),
        ("C7", "D♭ G", "C7(♭9,no5)"),
        ("C7", "B", "C7(addmaj7)"),
        ("Caug", "D", "Caug(add9)"),
        ("Cdim7", "D", "Cdim7(add9)"),
        ("Csus4", "D", "Csus4(add9)"),
        ("C/E", "D", "Cadd9/E"),
        ("C/E", "A", "C6/E"),
        ("C/E", "A D", "C6/9/E"),
        ("C7/E", "D♭", "C7♭9/E"),
        ("Cmaj9", "B", "Cadd9"),
    ];
    for (from, notes, name) in table {
        assert_eq!(toggled(from, notes).name(c_major()), name, "{from} with {notes}");
    }
}

#[test]
fn a_chord_nobody_shaped_keeps_the_name_it_always_had() {
    let suffixes = [
        "", "m", "dim", "aug", "sus2", "sus4", "maj7", "m7", "7", "m7♭5", "dim7", "maj9", "m9", "9",
    ];
    assert_eq!(QUALITIES.map(suffix), suffixes);
    for (quality, suffix) in QUALITIES.into_iter().zip(suffixes) {
        let plain = Chord::new(PitchClass::C, quality);
        assert_eq!(plain.name(c_major()), format!("C{suffix}"));
        let over_g = plain.over(Some(PitchClass::G));
        assert_eq!(over_g.name(c_major()), format!("C{suffix}/G"));
    }
}

#[test]
fn a_name_follows_the_notes_that_sound_however_the_chord_is_stored() {
    let sixth = Chord::of_tones(PitchClass::C, Tones::of([0, 4, 7, 9]));
    for quality in QUALITIES {
        let own = Chord::new(PitchClass::C, quality).tones();
        let stored = Chord {
            added: sixth.tones().except(own),
            omitted: own.except(sixth.tones()),
            ..Chord::new(PitchClass::C, quality)
        };
        assert_eq!(stored.name(c_major()), "C6", "{quality:?}");
    }
}

#[test]
fn a_change_of_quality_keeps_the_shaping_that_still_makes_sense() {
    use ChordQuality::{Dominant7, Major7, Minor, Minor7, Sus2, Sus4};
    let table = [
        ("C", "A", Minor, "Cm6"),
        ("C", "A", Major7, "Cmaj7(add13)"),
        ("C", "A D♭", Minor7, "Cm7(♭9,add13)"),
        ("C", "D", Dominant7, "C9"),
        ("C", "D", Sus2, "Csus2"),
        ("C", "F", Sus4, "Csus4"),
        ("C7", "G", Minor, "Cm(no5)"),
        ("C7", "G D♭", Major7, "Cmaj7(♭9,no5)"),
        ("C", "E", Sus4, "Csus4"),
        ("C7", "E", Sus2, "Csus2"),
        ("C/E", "A", Minor, "Cm6/E"),
        ("C/E", "A", Sus4, "Csus4(add6)/E"),
        ("C7/B♭", "D", Minor, "Cm/B♭"),
    ];
    for (from, notes, quality, name) in table {
        let made = toggled(from, notes).with_quality(quality);
        assert_eq!(made.name(c_major()), name, "{from} with {notes} as {quality:?}");
        assert_eq!(Chord::of_tones(made.root, made.tones()).over(made.bass), made);
    }
    let sixth = toggled("C", "A").with_quality(Minor);
    assert_eq!((sixth.quality, sixth.added, sixth.omitted), (Minor, Tones::of([9]), Tones::NONE));
    let thirdless = toggled("C7", "E");
    assert_eq!((thirdless.quality, thirdless.omitted), (Dominant7, Tones::of([4])));
    let bare = toggled("C7", "G").with_quality(Major7);
    assert_eq!((bare.quality, bare.added, bare.omitted), (Major7, Tones::NONE, Tones::of([7])));
}

#[test]
fn a_chord_nobody_shaped_changes_quality_to_the_plain_chord_of_that_quality() {
    for chord in every_chord() {
        for quality in QUALITIES {
            assert_eq!(chord.with_quality(quality), Chord::new(chord.root, quality));
        }
    }
    for shaped in [toggled("C", "A"), toggled("C7/E", "G D♭"), toggled("Csus4", "B♭ D")] {
        assert_eq!(shaped.with_quality(shaped.quality), shaped);
    }
}

#[test]
fn every_set_of_tones_on_a_root_has_one_shape_and_a_named_chord_when_there_is_one() {
    for chord in every_chord() {
        assert_eq!(Chord::of_tones(chord.root, chord.tones()), chord);
    }
    for bits in 0..1_u16 << 11 {
        let tones = Tones::of((1..12).filter(|semitones| bits & 1 << (semitones - 1) != 0));
        let shaped = Chord::of_tones(PitchClass::D, tones);
        assert_eq!(shaped.tones(), tones.with(0), "{shaped:?}");
        assert!(shaped.added.shared(shaped.omitted).is_empty(), "{shaped:?}");
        assert_eq!(shaped.root, PitchClass::D);
    }
}

#[test]
fn a_tone_toggled_twice_leaves_the_chord_as_it_was_and_the_root_never_leaves() {
    for chord in every_chord() {
        assert_eq!(chord.toggled(chord.root), None);
        for class in PitchClass::ALL.into_iter().filter(|class| *class != chord.root) {
            let once = chord.toggled(class).unwrap();
            assert_ne!(once.contains(class), chord.contains(class));
            assert_eq!(once.root, chord.root);
            assert_eq!(once.toggled(class), Some(chord), "{chord:?} {class:?}");
        }
    }
}

#[test]
fn a_shaped_chord_sounds_its_own_tones_and_each_has_its_part() {
    let add9 = toggled("C", "D");
    assert_eq!(add9.pitch_classes(), [note("C"), note("E"), note("G"), note("D")]);
    assert_eq!(add9.member(note("D")), Some(Member::Ninth));
    let bare = toggled("C7", "G");
    assert_eq!(bare.pitch_classes(), [note("C"), note("E"), note("B♭")]);
    assert_eq!((bare.contains(note("G")), bare.tone(Member::Fifth)), (false, None));
    assert_eq!(toggled("C", "A").member(note("A")), Some(Member::Sixth));
    assert_eq!(toggled("C7", "A").member(note("B♭")), Some(Member::Seventh));
    assert_eq!(toggled("Cmaj7", "F♯").member(note("F♯")), Some(Member::Fourth));
    assert_eq!(toggled("C", "G G♭").member(note("G♭")), Some(Member::Fifth));
}

#[test]
fn added_tones_are_spelled_for_the_part_they_take() {
    let spell = |from, notes, class| toggled(from, notes).note_name(c_major(), note(class));
    assert_eq!(spell("C7", "D♭", "D♭"), "D♭");
    assert_eq!(spell("E7", "G", "G"), "G");
    assert_eq!(spell("A7", "B♭", "B♭"), "B♭");
    assert_eq!(spell("Dmaj7", "G♯", "G♯"), "G♯");
    assert_eq!(spell("F", "D", "D"), "D");
    assert_eq!(spell("E", "C", "C"), "C");
    assert_eq!(spell("B♭", "A♭", "A♭"), "A♭");
}

#[test]
fn a_tone_taken_out_no_longer_holds_the_bass_and_any_other_note_can() {
    let first_inversion = toggled("C/E", "E");
    assert_eq!((first_inversion.bass, first_inversion.name(c_major())), (None, "C5".to_owned()));
    assert_eq!(toggled("C/D", "A").name(c_major()), "C6/D");
    assert_eq!(chord("C").over(Some(note("F♯"))).name(c_major()), "C/F♯");
    assert_eq!(chord("C/E").over(Some(note("C"))), chord("C"));
    assert_eq!(chord("C/E").over(None), chord("C"));
}

#[test]
fn a_shaped_chord_keeps_its_shape_through_a_change_of_key() {
    let d_major = key(PitchClass::D, ScaleId::Major);
    let c_minor = key(PitchClass::C, ScaleId::NaturalMinor);
    let moved = |from, notes, to| roman::transfer(toggled(from, notes), c_major(), to).name(to);
    assert_eq!(moved("C", "D", d_major), "Dadd9");
    assert_eq!(moved("C", "D", c_minor), "Cm(add9)");
    assert_eq!(moved("G7", "D", d_major), "A7(no5)");
    assert_eq!(moved("C/E", "A", d_major), "D6/F♯");
}
