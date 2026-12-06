use std::collections::{BTreeMap, VecDeque};

use lp_model::{ChordQuality, Key, PitchClass, ScaleId};
use serde::{Deserialize, Serialize};

use crate::chord::{self, Chord, Depth};
use crate::diatonic::{self, Degree};
use crate::roman::Numeral;
use crate::text::{Reason, Slot, Term, TextKey};
use crate::{key, raised};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    Relative,
    Dominant,
    Subdominant,
    Parallel,
    RelativeOfDominant,
    RelativeOfSubdominant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub key: Key,
    pub relation: Relation,
}

impl Region {
    #[must_use]
    pub fn reason(&self, from: Key) -> Reason {
        let text = match self.relation {
            Relation::Relative => TextKey::RegionRelative,
            Relation::Dominant => TextKey::RegionDominant,
            Relation::Subdominant => TextKey::RegionSubdominant,
            Relation::Parallel => TextKey::RegionParallel,
            Relation::RelativeOfDominant => TextKey::RegionRelativeOfDominant,
            Relation::RelativeOfSubdominant => TextKey::RegionRelativeOfSubdominant,
        };
        Reason::new(
            text,
            [
                (Slot::From, Term::Chord(tonic_chord(from))),
                (Slot::Target, Term::Chord(tonic_chord(self.key))),
            ],
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecondaryDominant {
    pub dominant: Chord,
    pub target: Chord,
}

impl SecondaryDominant {
    #[must_use]
    pub fn reason(&self) -> Reason {
        Reason::new(
            TextKey::SecondaryDominant,
            [
                (Slot::Chord, Term::Chord(self.dominant)),
                (Slot::Target, Term::Chord(self.target)),
                (
                    Slot::Note,
                    Term::Note { class: raised(self.target.root, 11), over: Some(self.dominant) },
                ),
            ],
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pivot {
    pub chord: Chord,
    pub from: Key,
    pub to: Key,
    pub before: Numeral,
    pub after: Numeral,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub pivots: Vec<Pivot>,
    pub chords: Vec<Chord>,
}

impl Route {
    #[must_use]
    pub fn reason(&self) -> Option<Reason> {
        let first = self.pivots.first()?;
        let last = self.pivots.last()?;
        let target = tonic_chord(last.to);
        let mut values = vec![
            (Slot::From, Term::Chord(tonic_chord(first.from))),
            (Slot::Pivot, Term::Chord(first.chord)),
        ];
        let text = if self.pivots.len() == 1 {
            values.extend([
                (Slot::Before, Term::Numeral(first.before)),
                (Slot::After, Term::Numeral(first.after)),
                (Slot::Dominant, Term::Chord(dominant(last.to))),
            ]);
            TextKey::ModulationPivot
        } else {
            values.push((Slot::Through, Term::Chord(tonic_chord(first.to))));
            TextKey::ModulationChain
        };
        values.push((Slot::Target, Term::Chord(target)));
        Some(Reason::new(text, values))
    }
}

fn tonic_chord(key: Key) -> Chord {
    diatonic::chord(key, Degree::First, Depth::Triad)
}

fn dominant(key: Key) -> Chord {
    Chord::new(raised(key.tonic, 7), ChordQuality::Dominant7)
}

fn relative(home: Key) -> Key {
    let (semitones, scale) = match key::harmony(home).scale {
        ScaleId::Dorian => (10, ScaleId::Major),
        ScaleId::Phrygian => (8, ScaleId::Major),
        ScaleId::NaturalMinor | ScaleId::HarmonicMinor => (3, ScaleId::Major),
        ScaleId::Lydian => (4, ScaleId::NaturalMinor),
        ScaleId::Mixolydian => (2, ScaleId::NaturalMinor),
        _ => (9, ScaleId::NaturalMinor),
    };
    Key { tonic: raised(home.tonic, semitones), scale }
}

#[must_use]
pub fn related(home: Key) -> Vec<Region> {
    let home = key::harmony(home);
    let shifted = |semitones| Key { tonic: raised(home.tonic, semitones), ..home };
    let parallel = if key::is_minor(home) { ScaleId::Major } else { ScaleId::NaturalMinor };
    let candidates = [
        (Relation::Relative, relative(home)),
        (Relation::Dominant, shifted(7)),
        (Relation::Subdominant, shifted(5)),
        (Relation::Parallel, Key { scale: parallel, ..home }),
        (Relation::RelativeOfDominant, relative(shifted(7))),
        (Relation::RelativeOfSubdominant, relative(shifted(5))),
    ];
    let mut regions: Vec<Region> = Vec::new();
    for (relation, key) in candidates {
        if regions.iter().all(|region| region.key != key) {
            regions.push(Region { key, relation });
        }
    }
    regions
}

#[must_use]
pub fn secondary_dominants(home: Key) -> Vec<SecondaryDominant> {
    diatonic::chords(home, Depth::Triad)
        .into_iter()
        .filter(|d| d.degree != Degree::First)
        .filter(|d| matches!(d.chord.quality, ChordQuality::Major | ChordQuality::Minor))
        .map(|d| SecondaryDominant {
            dominant: Chord::new(raised(d.chord.root, 7), ChordQuality::Dominant7),
            target: d.chord,
        })
        .filter(|s| !diatonic::contains(home, s.dominant))
        .collect()
}

fn pivots(from: Key, to: Key) -> Vec<Pivot> {
    let after = |degree: Degree| match degree {
        Degree::Second => 0,
        Degree::Fourth => 1,
        Degree::Sixth => 2,
        Degree::Third => 4,
        Degree::First | Degree::Fifth | Degree::Seventh => 6,
    };
    let mut ranked: Vec<(u8, Pivot)> = diatonic::chords(to, Depth::Triad)
        .into_iter()
        .filter(|d| !chord::is_diminished(d.chord.quality) && d.chord.root != from.tonic)
        .filter(|d| diatonic::chords(from, Depth::Triad).iter().any(|other| other.chord == d.chord))
        .map(|d| {
            let pivot = Pivot {
                chord: d.chord,
                from,
                to,
                before: Numeral::of(from, d.chord),
                after: Numeral::of(to, d.chord),
            };
            (after(d.degree), pivot)
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, pivot)| pivot).collect()
}

fn chords_of(from: Key, pivots: &[Pivot]) -> Vec<Chord> {
    let mut chords = vec![tonic_chord(from)];
    for pivot in pivots {
        chords.extend([pivot.chord, dominant(pivot.to), tonic_chord(pivot.to)]);
    }
    chords.dedup();
    chords
}

#[must_use]
pub fn routes(from: Key, to: Key) -> Vec<Route> {
    let (from, to) = (key::harmony(from), key::harmony(to));
    if from == to {
        return Vec::new();
    }
    let direct = pivots(from, to);
    if direct.is_empty() {
        return shortest_chain(from, to)
            .into_iter()
            .map(|pivots| Route { chords: chords_of(from, &pivots), pivots })
            .collect();
    }
    direct
        .into_iter()
        .map(|pivot| Route { chords: chords_of(from, &[pivot]), pivots: vec![pivot] })
        .collect()
}

fn shortest_chain(from: Key, to: Key) -> Option<Vec<Pivot>> {
    let mut reached: BTreeMap<(PitchClass, ScaleId), Vec<Pivot>> = BTreeMap::new();
    reached.insert((from.tonic, from.scale), Vec::new());
    let mut queue = VecDeque::from([from]);
    while let Some(here) = queue.pop_front() {
        let path = reached.get(&(here.tonic, here.scale))?.clone();
        if here == to {
            return Some(path);
        }
        for scale in [from.scale, to.scale] {
            for tonic in PitchClass::ALL {
                let next = Key { tonic, scale };
                if reached.contains_key(&(tonic, scale)) {
                    continue;
                }
                if let Some(pivot) = pivots(here, next).into_iter().next() {
                    let mut longer = path.clone();
                    longer.push(pivot);
                    reached.insert((tonic, scale), longer);
                    queue.push_back(next);
                }
            }
        }
    }
    None
}
