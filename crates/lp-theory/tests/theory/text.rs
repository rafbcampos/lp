use std::collections::BTreeMap;

use crate::common::{a_minor, c_major, spans};
use lp_theory::text::{Entry, Slot, TextKey};
use lp_theory::{cadence, melody, progression, region, suggest};

fn texts() -> BTreeMap<TextKey, Entry> {
    toml::from_str(include_str!("../../../../content/theory/text.toml")).unwrap()
}

fn placeholders(text: &str) -> Vec<String> {
    text.split('{')
        .skip(1)
        .map(|rest| rest.split_once('}').expect("placeholder is closed").0.to_owned())
        .collect()
}

#[test]
fn every_key_has_text_and_every_placeholder_is_supplied() {
    let texts = texts();
    for key in TextKey::ALL {
        let entry = texts.get(&key).unwrap_or_else(|| panic!("no text for {key:?}"));
        let slots: Vec<String> = key.slots().iter().map(Slot::to_string).collect();
        for used in placeholders(&entry.text) {
            assert!(slots.contains(&used), "{key:?} has no {used}");
        }
        assert_eq!(entry.name.is_some(), key.is_term(), "{key:?}");
        assert!(entry.text.chars().count() <= 200, "{key:?} is long");
    }
    assert_eq!(texts.len(), TextKey::ALL.len());
}

#[test]
fn reasons_supply_the_slots_their_key_declares() {
    let texts = texts();
    let mut seen = Vec::new();
    for key in [c_major(), a_minor()] {
        let progression = crate::common::chords("C Am F G7");
        let mut reasons = vec![];
        for length in 0..=4 {
            let next = suggest::next_chords(key, &progression[..length], 30, 4);
            reasons.extend(next.into_iter().map(|s| s.reason));
        }
        for progression in ["C Am F G", "Dm7 G7 Am", "Am F C G", "C F C F"] {
            let list = crate::common::chords(progression);
            reasons.extend(cadence::detect(key, &list).iter().map(cadence::Cadence::reason));
            for pair in list.windows(2) {
                reasons.push(progression::classify(key, pair[0], pair[1]).reason(pair[0], pair[1]));
            }
        }
        reasons.extend(region::related(key).iter().map(|r| r.reason(key)));
        reasons.extend(
            region::related(key)
                .iter()
                .flat_map(|r| region::routes(key, r.key))
                .filter_map(|r| r.reason()),
        );
        reasons
            .extend(region::secondary_dominants(key).iter().map(region::SecondaryDominant::reason));
        let line: Vec<melody::LineNote> = (0_u32..)
            .zip([60, 62, 64, 65, 64, 69, 67, 61, 60])
            .map(|(i, pitch)| melody::LineNote { tick: i * 480, pitch, gate: 240 })
            .collect();
        reasons.extend(
            melody::roles(key, &line, &spans("C F")).into_iter().flatten().map(|n| n.reason),
        );
        for reason in reasons {
            let supplied: Vec<Slot> = reason.values.iter().map(|v| v.slot).collect();
            assert_eq!(supplied, reason.key.slots(), "{:?}", reason.key);
            let filled = reason.fill(&texts[&reason.key].text, key);
            assert!(!filled.contains(['{', '}']), "{filled}");
            seen.push(reason.key);
        }
    }
    seen.sort_unstable();
    seen.dedup();
    assert!(seen.len() > 25, "only {seen:?}");
}
