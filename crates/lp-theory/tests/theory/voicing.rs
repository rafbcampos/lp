use crate::common::{chord, chords, every_chord, toggled};
use lp_model::PitchClass;
use lp_theory::chord::Chord;
use lp_theory::voice_leading::{self, Parallel, PerfectInterval};
use lp_theory::voicing::{self, Lowest, Spread, VoicingSpec};
use proptest::prelude::*;

fn spec(voices: u8) -> VoicingSpec {
    VoicingSpec { low: 52, high: 79, voices, spread: Spread::Close, lowest: Lowest::Free }
}

fn loop_motion(voicings: &[Vec<u8>]) -> u32 {
    let next = voicings.iter().cycle().skip(1);
    voicings.iter().zip(next).map(|(a, b)| voice_leading::motion(a, b)).sum()
}

#[test]
fn close_open_and_inverted_positions() {
    assert_eq!(voicing::close(chord("Am7"), 57), [57, 60, 64, 67]);
    assert_eq!(voicing::close(chord("C/E"), 48), [52, 55, 60]);
    assert_eq!(voicing::open(chord("C"), 48), [48, 55, 64]);
    assert_eq!(
        voicing::inversions(chord("C"), 60),
        [vec![60, 64, 67], vec![64, 67, 72], vec![67, 72, 76]]
    );
}

#[test]
fn common_progressions_barely_move() {
    let table = [("Am F C G", 3, 12), ("Dm7 G7 Cmaj7", 4, 14), ("Am7 Dm7 Fmaj7 E7", 4, 24)];
    for (progression, voices, limit) in table {
        let voicings = voicing::lead(&chords(progression), spec(voices));
        let motion = loop_motion(&voicings);
        assert!(motion <= limit, "{progression} moved {motion}: {voicings:?}");
    }
}

#[test]
fn the_next_voicing_keeps_what_it_can() {
    let next = voicing::smoothest(&[57, 60, 64], chord("F"), spec(3));
    assert_eq!(next, [57, 60, 65]);
}

#[test]
fn few_voices_keep_the_notes_that_tell_the_chord_apart() {
    use PitchClass::{A, B, C, D, E, F};
    let classes = |name, voices| {
        let voicings = voicing::lead(&[chord(name)], spec(voices));
        let mut classes: Vec<PitchClass> = voicings[0].iter().map(|p| PitchClass::of(*p)).collect();
        classes.sort_unstable();
        classes
    };
    assert_eq!(classes("Cmaj7", 3), [C, E, B]);
    assert_eq!(classes("G7", 2), [F, B]);
    assert_eq!(classes("Cmaj9", 3), [D, E, B]);
    assert_eq!(classes("Dm9", 4), [C, D, E, F]);
    assert_eq!(classes("Bm7♭5", 3), [D, F, A]);
}

#[test]
fn the_bass_can_be_kept_at_the_bottom() {
    let spec = VoicingSpec { lowest: Lowest::Bass, ..spec(4) };
    let voicings = voicing::lead(&chords("C/E F G/B Am9"), spec);
    let lowest: Vec<PitchClass> = voicings.iter().map(|v| PitchClass::of(v[0])).collect();
    assert_eq!(lowest, [PitchClass::E, PitchClass::F, PitchClass::B, PitchClass::A]);
}

#[test]
fn open_voicings_are_wider_than_close_ones() {
    let width = |spread| {
        let voicings = voicing::lead(&chords("Am Dm"), VoicingSpec { spread, ..spec(3) });
        voicings.iter().map(|v| v[v.len() - 1] - v[0]).min()
    };
    assert!(width(Spread::Open) > width(Spread::Close));
    assert!(width(Spread::Open) > Some(12));
}

#[test]
fn parallels_common_tones_and_range_are_reported() {
    let report = voice_leading::check(&[48, 55, 60], &[50, 57, 62], 50, 60);
    assert_eq!(
        report.parallels,
        [
            Parallel { lower: 0, upper: 1, interval: PerfectInterval::Fifth },
            Parallel { lower: 0, upper: 2, interval: PerfectInterval::Octave },
        ]
    );
    assert_eq!(report.out_of_range, [2]);
    assert_eq!((report.common_tones, report.motion), (0, 6));
    let held = voice_leading::check(&[48, 55], &[48, 55], 0, 127);
    assert_eq!(held.parallels.len(), 0);
    assert_eq!(held.common_tones, 2);
}

fn progressions() -> impl Strategy<Value = Vec<Chord>> {
    prop::collection::vec(prop::sample::select(every_chord()), 1..6)
}

proptest! {
    #[test]
    fn led_chords_stay_inside_their_spec(
        chords in progressions(),
        voices in 1_u8..8,
        low in 36_u8..64,
        width in 12_u8..36,
    ) {
        let spec = VoicingSpec { low, high: low + width, voices, ..spec(4) };
        let voicings = voicing::lead(&chords, spec);
        prop_assert_eq!(&voicings, &voicing::lead(&chords, spec));
        prop_assert_eq!(voicings.len(), chords.len());
        for (chord, voicing) in chords.iter().zip(&voicings) {
            prop_assert!(!voicing.is_empty());
            prop_assert!(voicing.len() <= usize::from(voices.min(6)));
            prop_assert!(voicing.iter().all(|p| (low..=low + width).contains(p)));
            prop_assert!(voicing.iter().all(|p| chord.contains(PitchClass::of(*p))));
            for pair in voicing.windows(2) {
                prop_assert!(pair[0] < pair[1]);
                prop_assert!(pair[0] >= 48 || pair[1] - pair[0] >= 5, "mud {:?}", voicing);
            }
        }
    }
}

#[test]
fn a_backwards_range_yields_silence() {
    let spec = VoicingSpec { low: 80, high: 40, ..spec(4) };
    assert_eq!(voicing::lead(&chords("C F"), spec), [Vec::<u8>::new(), Vec::new()]);
}

#[test]
fn ninth_chords_are_spread_rather_than_clustered() {
    let spec = VoicingSpec { low: 55, high: 76, ..spec(4) };
    for progression in ["Dm9", "Dm9 Gm9", "A7 Dm9 Gm7", "Cmaj9 Am9 Dm9 G9", "D♯m7♭5 G♯7 C♯m9"]
    {
        for voicing in voicing::lead(&chords(progression), spec) {
            assert!(voicing[1] - voicing[0] > 1, "{progression} {voicing:?}");
            assert!(voicing.windows(3).all(|w| w[2] - w[0] > 5), "{progression} {voicing:?}");
        }
    }
}

#[test]
fn a_named_bass_sounds_lowest_and_an_unnamed_one_leaves_the_inversion_free() {
    let named = VoicingSpec { lowest: Lowest::Named, ..spec(4) };
    let voicings = voicing::lead(&chords("C/E F G/B C"), named);
    let lowest: Vec<PitchClass> =
        voicings.iter().map(|voicing| PitchClass::of(voicing[0])).collect();
    assert_eq!(lowest[0], PitchClass::E);
    assert_eq!(lowest[2], PitchClass::B);
    let plain = chords("C Am F G");
    assert_eq!(
        voicing::lead(&plain, named),
        voicing::lead(&plain, spec(4)),
        "chords that name no bass are voiced as they would be freely"
    );
}

#[test]
fn a_shaped_chord_is_voiced_with_the_tones_it_has_and_any_named_bass_under_them() {
    use PitchClass::{As, C, D, E, Fs, G};
    let named = VoicingSpec { lowest: Lowest::Named, ..spec(4) };
    let classes = |chord: Chord| {
        let voicings = voicing::lead(&[chord], named);
        let mut classes: Vec<PitchClass> = voicings[0].iter().map(|p| PitchClass::of(*p)).collect();
        classes.sort_unstable();
        classes.dedup();
        (PitchClass::of(voicings[0][0]), classes)
    };
    assert_eq!(classes(toggled("C", "D")).1, [C, D, E, G]);
    assert_eq!(classes(toggled("C7", "G")).1, [C, E, As]);
    assert_eq!(classes(toggled("C", "E")).1, [C, G]);
    assert_eq!(classes(toggled("C", "D").over(Some(D))), (D, vec![C, D, E, G]));
    assert_eq!(classes(chord("C").over(Some(Fs))), (Fs, vec![C, E, Fs, G]));
    assert_eq!(voicing::close(toggled("C", "D"), 48), [48, 52, 55, 62]);
    assert_eq!(voicing::close(toggled("C7", "G").over(Some(Fs)), 48), [54, 60, 64, 70]);
}
