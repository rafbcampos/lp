use crate::common::{self, a_minor, c_major, chord, chords, every_key, key};
use lp_model::{PitchClass, ScaleId};
use lp_theory::cadence::{self, CadenceKind};
use lp_theory::progression::{self, Class};
use lp_theory::region::{self, Relation};
use lp_theory::text::TextKey;

#[test]
fn root_motion_is_classed_by_degree() {
    use Class::{Ascending, Descending, Repeat, Superstrong, Tritone};
    let harmonic = key(PitchClass::A, ScaleId::HarmonicMinor);
    let table = [
        (c_major(), "C", "F", Ascending),
        (c_major(), "C", "Am", Ascending),
        (c_major(), "C", "G", Descending),
        (c_major(), "C", "Em", Descending),
        (c_major(), "G", "Am", Superstrong),
        (c_major(), "G", "F", Superstrong),
        (c_major(), "C", "Cmaj7", Repeat),
        (c_major(), "F", "Bdim", Tritone),
        (c_major(), "Bdim", "F", Tritone),
        (c_major(), "D♭", "G7", Tritone),
        (c_major(), "B♭", "Em", Tritone),
        (a_minor(), "F", "G♯dim7", Superstrong),
        (a_minor(), "C", "G♯dim7", Descending),
        (a_minor(), "G♯dim7", "Am", Superstrong),
        (c_major(), "C", "A♭", Ascending),
        (c_major(), "C", "C♯dim", Superstrong),
        (harmonic, "F", "G♯dim", Superstrong),
        (harmonic, "G♯dim", "Caug", Ascending),
    ];
    for (key, from, to, class) in table {
        let motion = progression::classify(key, chord(from), chord(to));
        assert_eq!(motion.class(), class, "{from} {to}");
    }
}

#[test]
fn cadences_are_named_only_where_they_close_something() {
    type Found = (CadenceKind, usize, bool);
    use CadenceKind::{Authentic, Deceptive, Half, Modal, Plagal};
    let table: &[(lp_model::Key, &str, &[Found])] = &[
        (c_major(), "Dm7 G7 Cmaj7", &[(Authentic, 2, false)]),
        (c_major(), "C Am F G", &[(Authentic, 0, true)]),
        (c_major(), "C G Am F", &[(Plagal, 0, true)]),
        (c_major(), "F C Dm G", &[(Half, 3, false)]),
        (c_major(), "Am F G C", &[(Authentic, 3, false)]),
        (c_major(), "Am Dm G", &[(Deceptive, 0, true)]),
        (c_major(), "C F G Am", &[(Deceptive, 3, false)]),
        (a_minor(), "Am F C G", &[(Modal, 0, true)]),
        (a_minor(), "Am F G Am", &[(Modal, 3, false)]),
        (a_minor(), "Am Dm F E7", &[(Authentic, 0, true)]),
        (a_minor(), "Am Em F C", &[]),
        (c_major(), "C Em Am Em", &[]),
        (c_major(), "C C C C", &[]),
        (c_major(), "Dm G Dm G", &[]),
        (c_major(), "C Am F G C F G C", &[(Half, 3, false), (Authentic, 7, false)]),
        (c_major(), "Dm7 G7 C C", &[(Authentic, 2, false)]),
        (c_major(), "C G/B Am F", &[(Plagal, 0, true)]),
        (c_major(), "C", &[]),
        (c_major(), "C Am Bdim C", &[(Authentic, 3, false)]),
        (a_minor(), "Am Dm G♯dim7 Am", &[(Authentic, 3, false)]),
        (a_minor(), "Am F Em Am", &[(Modal, 3, false)]),
        (a_minor(), "Am F C Em", &[(Modal, 0, true)]),
        (key(PitchClass::E, ScaleId::Phrygian), "Em Am F Em", &[(Modal, 3, false)]),
        (c_major(), "C Am Dm Gsus4 G C C C", &[(Authentic, 5, false)]),
        (c_major(), "Dm G7 C Am", &[(Authentic, 2, false)]),
    ];
    for (key, progression, expected) in table {
        let found: Vec<_> = cadence::detect(*key, &chords(progression))
            .into_iter()
            .map(|c| (c.kind, c.arrival, c.wraps))
            .collect();
        assert_eq!(&found[..], *expected, "{progression}");
    }
}

#[test]
fn the_aeolian_close_spans_three_chords() {
    let found = cadence::detect(a_minor(), &chords("Am C F G"));
    assert_eq!(found.iter().map(|c| c.start).collect::<Vec<_>>(), [2]);
}

#[test]
fn related_keys_carry_their_relation() {
    let related = region::related(c_major());
    let find = |relation| related.iter().find(|r| r.relation == relation).map(|r| r.key);
    assert_eq!(find(Relation::Relative), Some(a_minor()));
    assert_eq!(find(Relation::Dominant), Some(key(PitchClass::G, ScaleId::Major)));
    assert_eq!(find(Relation::Subdominant), Some(key(PitchClass::F, ScaleId::Major)));
    assert_eq!(find(Relation::Parallel), Some(key(PitchClass::C, ScaleId::NaturalMinor)));
    assert_eq!(find(Relation::RelativeOfDominant), Some(key(PitchClass::E, ScaleId::NaturalMinor)));
    assert_eq!(
        find(Relation::RelativeOfSubdominant),
        Some(key(PitchClass::D, ScaleId::NaturalMinor))
    );
    let minor = region::related(a_minor());
    assert_eq!(
        minor.iter().find(|r| r.relation == Relation::Relative).map(|r| r.key),
        Some(c_major())
    );
}

#[test]
fn secondary_dominants_point_at_the_major_and_minor_degrees() {
    let pairs: Vec<(String, String)> = region::secondary_dominants(c_major())
        .iter()
        .map(|s| (s.dominant.name(c_major()), s.target.name(c_major())))
        .collect();
    let expected = [("A7", "Dm"), ("B7", "Em"), ("C7", "F"), ("D7", "G"), ("E7", "Am")];
    assert_eq!(pairs, expected.map(|(a, b)| (a.to_owned(), b.to_owned())));
    assert!(
        !region::secondary_dominants(a_minor()).iter().any(|s| s.dominant == chord("G7")),
        "G7 already belongs to A minor"
    );
}

#[test]
fn routes_turn_on_a_chord_both_keys_own() {
    let to = key(PitchClass::G, ScaleId::Major);
    let best = &region::routes(c_major(), to)[0];
    assert_eq!(best.chords, chords("C Am D7 G"));
    assert_eq!(best.pivots[0].before.to_string(), "vi");
    assert_eq!(best.pivots[0].after.to_string(), "ii");
    assert_eq!(region::routes(c_major(), c_major()).len(), 0);
}

#[test]
fn every_pair_of_keys_is_connected_by_shared_chords() {
    for from in every_key() {
        for tonic in PitchClass::ALL {
            let to = key(tonic, from.scale);
            if from == to {
                continue;
            }
            let routes = region::routes(from, to);
            assert!(!routes.is_empty(), "{from:?} {to:?}");
            for route in &routes {
                let last = route.chords.last().unwrap();
                assert_eq!(last.root, tonic);
                for pivot in &route.pivots {
                    assert_eq!(pivot.before.chord(pivot.from), pivot.chord);
                    assert_eq!(pivot.after.chord(pivot.to), pivot.chord);
                }
            }
        }
    }
}

#[test]
fn phrases_are_counted_in_bars() {
    let bars = |text: &str, per_chord: u32| -> Vec<_> {
        let spans: Vec<_> = chords(text)
            .into_iter()
            .zip(0..)
            .map(|(chord, index)| lp_theory::span::ChordSpan {
                chord,
                start_tick: index * per_chord,
                end_tick: (index + 1) * per_chord,
            })
            .collect();
        cadence::detect_in_bars(c_major(), &spans, common::BAR)
            .into_iter()
            .map(|c| (c.kind, c.arrival, c.wraps))
            .collect()
    };
    let eight = "C Em F G C Em Am F";
    assert_eq!(
        bars(eight, common::BAR),
        [(CadenceKind::Half, 3, false), (CadenceKind::Plagal, 0, true)]
    );
    assert_eq!(
        bars(eight, common::BAR / 2),
        [(CadenceKind::Authentic, 4, false), (CadenceKind::Plagal, 0, true)]
    );
    assert_eq!(bars("C F G Am", 2 * common::BAR), [(CadenceKind::Deceptive, 3, false)]);
}

#[test]
fn a_step_between_rich_chords_admits_what_they_share() {
    let key_of = |from, to| {
        let (from, to) = (chord(from), chord(to));
        progression::classify(a_minor(), from, to).reason(from, to).key
    };
    assert_eq!(key_of("F", "G"), TextKey::ProgressionSuperstrong);
    assert_eq!(key_of("Dm9", "Cmaj9"), TextKey::ProgressionSuperstrongShared);
    assert_eq!(key_of("F", "Bdim"), TextKey::ProgressionTritone);
}
