use crate::common::{a_minor, c_major, every_key, key};
use lp_model::{PitchClass, ScaleId};
use lp_theory::{key as keys, meter, scale, spelling};

#[test]
fn a_key_contains_its_scale_in_every_octave() {
    let in_key: Vec<u8> = (57..=69).filter(|p| keys::contains(a_minor(), *p)).collect();
    assert_eq!(in_key, [57, 59, 60, 62, 64, 65, 67, 69]);
    let pentatonic = key(PitchClass::Fs, ScaleId::MajorPentatonic);
    let in_key: Vec<u8> = (0..12).filter(|p| keys::contains(pentatonic, *p)).collect();
    assert_eq!(in_key, [1, 3, 6, 8, 10]);
    assert!(keys::contains(a_minor(), 127) && !keys::contains(a_minor(), 126));
}

#[test]
fn relative_modes_share_their_pitches() {
    let modes = [
        (PitchClass::C, ScaleId::Major),
        (PitchClass::D, ScaleId::Dorian),
        (PitchClass::E, ScaleId::Phrygian),
        (PitchClass::F, ScaleId::Lydian),
        (PitchClass::G, ScaleId::Mixolydian),
        (PitchClass::A, ScaleId::NaturalMinor),
    ];
    for (tonic, scale) in modes {
        let pitches: Vec<u8> = (0..12).filter(|p| keys::contains(key(tonic, scale), *p)).collect();
        assert_eq!(pitches, [0, 2, 4, 5, 7, 9, 11], "{scale:?}");
    }
}

#[test]
fn scales_run_from_lydian_to_phrygian() {
    use ScaleId::{
        Chromatic, Dorian, HarmonicMinor, Lydian, Major, MinorPentatonic, Mixolydian, NaturalMinor,
        Phrygian,
    };
    let from_brightest = [Lydian, Major, Mixolydian, Dorian, HarmonicMinor, NaturalMinor, Phrygian];
    assert!(from_brightest.windows(2).all(|w| scale::brightness(w[0]) > scale::brightness(w[1])));
    assert_eq!(scale::brighter(Lydian), None);
    assert_eq!(scale::darker(Phrygian), None);
    assert_eq!(scale::brightness(Chromatic), None);
    assert_eq!(scale::darker(NaturalMinor), Some(Phrygian));
    assert_eq!(scale::brighter(NaturalMinor), Some(HarmonicMinor));
    assert_eq!(scale::darker(HarmonicMinor), Some(NaturalMinor));
    assert!(scale::brightness(MinorPentatonic) < scale::brightness(Dorian));
    assert!(scale::brightness(MinorPentatonic) > scale::brightness(NaturalMinor));
}

#[test]
fn every_scale_has_seven_notes_to_build_chords_on() {
    for id in ScaleId::ALL {
        let parent = scale::harmony(id);
        assert_eq!(scale::intervals(parent).len(), 7, "{id:?}");
        if id != ScaleId::Chromatic {
            let notes = scale::intervals(parent);
            assert!(scale::intervals(id).iter().all(|i| notes.contains(i)), "{id:?}");
        }
    }
}

#[test]
fn presets_are_the_eight_meters_of_the_design() {
    let presets = meter::presets();
    let names: Vec<(u8, u8)> = presets.iter().map(|m| (m.numerator, m.denominator)).collect();
    assert_eq!(names, [(2, 4), (3, 4), (4, 4), (5, 4), (6, 8), (7, 8), (9, 8), (12, 8)]);
    assert!(presets.iter().all(lp_model::Meter::is_valid));
}

#[test]
fn scale_degrees_are_spelled_with_one_letter_each() {
    let table = [
        (PitchClass::C, ScaleId::Major, "C D E F G A B"),
        (PitchClass::E, ScaleId::Major, "E F♯ G♯ A B C♯ D♯"),
        (PitchClass::D, ScaleId::NaturalMinor, "D E F G A B♭ C"),
        (PitchClass::F, ScaleId::Dorian, "F G A♭ B♭ C D E♭"),
        (PitchClass::A, ScaleId::HarmonicMinor, "A B C D E F G♯"),
        (PitchClass::C, ScaleId::HarmonicMinor, "C D E♭ F G A♭ B"),
        (PitchClass::Gs, ScaleId::HarmonicMinor, "G♯ A♯ B C♯ D♯ E F♯♯"),
        (PitchClass::Ds, ScaleId::HarmonicMinor, "E♭ F G♭ A♭ B♭ C♭ D"),
        (PitchClass::Ds, ScaleId::NaturalMinor, "E♭ F G♭ A♭ B♭ C♭ D♭"),
        (PitchClass::As, ScaleId::Phrygian, "B♭ C♭ D♭ E♭ F G♭ A♭"),
        (PitchClass::Gs, ScaleId::NaturalMinor, "G♯ A♯ B C♯ D♯ E F♯"),
        (PitchClass::Fs, ScaleId::Major, "F♯ G♯ A♯ B C♯ D♯ E♯"),
        (PitchClass::Cs, ScaleId::Major, "D♭ E♭ F G♭ A♭ B♭ C"),
        (PitchClass::E, ScaleId::Phrygian, "E F G A B C D"),
        (PitchClass::B, ScaleId::MinorPentatonic, "B D E F♯ A"),
    ];
    for (tonic, id, expected) in table {
        let key = key(tonic, id);
        let names: Vec<String> =
            keys::pitch_classes(key).into_iter().map(|p| spelling::note_name(key, p)).collect();
        assert_eq!(names.join(" "), expected, "{key:?}");
    }
}

#[test]
fn notes_outside_the_key_use_the_harmonic_chromatic_spelling() {
    let name = |key, pitch| spelling::note_name(key, pitch);
    assert_eq!(name(a_minor(), PitchClass::Gs), "G♯");
    assert_eq!(name(c_major(), PitchClass::As), "B♭");
    assert_eq!(name(c_major(), PitchClass::Fs), "F♯");
    assert_eq!(name(key(PitchClass::C, ScaleId::Chromatic), PitchClass::As), "A♯");
}

#[test]
fn octave_numbers_follow_the_letter() {
    let name = |tonic, scale, pitch| spelling::pitch_name(key(tonic, scale), pitch);
    assert_eq!(name(PitchClass::C, ScaleId::Major, 60), "C4");
    assert_eq!(name(PitchClass::E, ScaleId::Major, 66), "F♯4");
    assert_eq!(name(PitchClass::D, ScaleId::NaturalMinor, 70), "B♭4");
    assert_eq!(name(PitchClass::F, ScaleId::Dorian, 63), "E♭4");
    assert_eq!(name(PitchClass::C, ScaleId::Major, 0), "C-1");
    assert_eq!(name(PitchClass::Cs, ScaleId::Major, 61), "D♭4");
    assert_eq!(name(PitchClass::Ds, ScaleId::HarmonicMinor, 71), "C♭5");
}

#[test]
fn diatonic_degrees_never_repeat_a_letter() {
    for key in every_key() {
        if key.scale == ScaleId::Chromatic {
            continue;
        }
        let mut letters: Vec<char> = keys::pitch_classes(key)
            .into_iter()
            .filter_map(|p| spelling::note_name(key, p).chars().next())
            .collect();
        let count = letters.len();
        letters.sort_unstable();
        letters.dedup();
        assert_eq!(letters.len(), count, "{key:?}");
    }
}
