use lp_model::{ChordQuality, Key, ScaleId};
use serde::{Deserialize, Serialize};

use crate::chord::{Chord, Depth, Member};
use crate::diatonic::{self, Degree};
use crate::key;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Function {
    Home,
    Away,
    Tense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pad {
    pub chord: Chord,
    pub function: Function,
    pub borrowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Colour {
    Seventh,
    Ninth,
    Sus2,
    Sus4,
    ThirdInBass,
    FifthInBass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coloured {
    pub chord: Chord,
    pub colour: Colour,
}

const BORROWED_IN_MAJOR: [(Degree, Function); 4] = [
    (Degree::Fourth, Function::Away),
    (Degree::Third, Function::Home),
    (Degree::Sixth, Function::Away),
    (Degree::Seventh, Function::Away),
];

const BORROWED_IN_MINOR: [(Degree, Function); 3] = [
    (Degree::Fourth, Function::Away),
    (Degree::Fifth, Function::Tense),
    (Degree::First, Function::Home),
];

fn function_of(degree: Degree) -> Function {
    match degree {
        Degree::First | Degree::Third | Degree::Sixth => Function::Home,
        Degree::Second | Degree::Fourth => Function::Away,
        Degree::Fifth | Degree::Seventh => Function::Tense,
    }
}

fn twin(key: Key) -> Key {
    let scale = if key::is_minor(key) { ScaleId::Major } else { ScaleId::NaturalMinor };
    Key { tonic: key.tonic, scale }
}

#[must_use]
pub fn pads(key: Key) -> Vec<Pad> {
    let own = diatonic::chords(key, Depth::Triad).into_iter().map(|found| Pad {
        chord: found.chord,
        function: function_of(found.degree),
        borrowed: false,
    });
    let lent: &[(Degree, Function)] =
        if key::is_minor(key) { &BORROWED_IN_MINOR } else { &BORROWED_IN_MAJOR };
    let twin = twin(key);
    let borrowed = lent
        .iter()
        .map(|(degree, function)| Pad {
            chord: diatonic::chord(twin, *degree, Depth::Triad),
            function: *function,
            borrowed: true,
        })
        .filter(|pad| !diatonic::contains(key, pad.chord));
    let mut pads: Vec<Pad> = Vec::new();
    for pad in own.chain(borrowed) {
        if !pads.iter().any(|known| known.chord == pad.chord) {
            pads.push(pad);
        }
    }
    pads
}

fn home_of(key: Key, chord: Chord) -> Option<(Key, Degree)> {
    [key, twin(key)].into_iter().find_map(|home| {
        let degree = diatonic::degree(home, chord.root)?;
        (diatonic::chord(home, degree, Depth::Triad).quality == chord.quality)
            .then_some((home, degree))
    })
}

#[must_use]
pub fn colours(key: Key, chord: Chord) -> Vec<Coloured> {
    let triad = Chord { bass: None, ..chord };
    let mut found = Vec::new();
    if let Some((home, degree)) = home_of(key, triad) {
        found.push(Coloured {
            chord: diatonic::chord(home, degree, Depth::Seventh),
            colour: Colour::Seventh,
        });
        found.push(Coloured {
            chord: diatonic::chord(home, degree, Depth::Ninth),
            colour: Colour::Ninth,
        });
    }
    let plain = matches!(triad.quality, ChordQuality::Major | ChordQuality::Minor);
    if plain {
        found.push(Coloured {
            chord: Chord::new(triad.root, ChordQuality::Sus2),
            colour: Colour::Sus2,
        });
        found.push(Coloured {
            chord: Chord::new(triad.root, ChordQuality::Sus4),
            colour: Colour::Sus4,
        });
    }
    for (member, colour) in
        [(Member::Third, Colour::ThirdInBass), (Member::Fifth, Colour::FifthInBass)]
    {
        if let Some(bass) = triad.tone(member) {
            found.push(Coloured { chord: Chord { bass: Some(bass), ..triad }, colour });
        }
    }
    let mut kept: Vec<Coloured> = Vec::new();
    for coloured in found {
        if coloured.chord != triad && !kept.iter().any(|known| known.chord == coloured.chord) {
            kept.push(coloured);
        }
    }
    kept
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Major,
    Minor,
    Seventh,
    Ninth,
    Sus2,
    Sus4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kinded {
    pub kind: Kind,
    pub quality: ChordQuality,
    pub chord: Chord,
}

fn seventh_in_the_key(key: Key, triad: Chord) -> Option<ChordQuality> {
    let (home, degree) = home_of(key, triad)?;
    let seventh = diatonic::chord(home, degree, Depth::Seventh);
    (seventh.depth() == Depth::Seventh).then_some(seventh.quality)
}

fn seventh_of(key: Key, chord: Chord) -> Option<ChordQuality> {
    use ChordQuality as Q;
    let in_the_key = |quality| seventh_in_the_key(key, Chord::new(chord.root, quality));
    match chord.quality {
        Q::Major9 => Some(Q::Major7),
        Q::Minor9 => Some(Q::Minor7),
        Q::Dominant9 => Some(Q::Dominant7),
        Q::Major7 | Q::Minor7 | Q::Dominant7 | Q::HalfDiminished7 | Q::Diminished7 => {
            Some(chord.quality)
        }
        Q::Major => in_the_key(Q::Major).or(Some(Q::Dominant7)),
        Q::Minor => in_the_key(Q::Minor).or(Some(Q::Minor7)),
        Q::Diminished => in_the_key(Q::Diminished).or(Some(Q::HalfDiminished7)),
        Q::Sus2 | Q::Sus4 => {
            in_the_key(Q::Major).or_else(|| in_the_key(Q::Minor)).or(Some(Q::Dominant7))
        }
        Q::Augmented => None,
    }
}

fn ninth_above(seventh: ChordQuality) -> Option<ChordQuality> {
    match seventh {
        ChordQuality::Major7 => Some(ChordQuality::Major9),
        ChordQuality::Minor7 => Some(ChordQuality::Minor9),
        ChordQuality::Dominant7 => Some(ChordQuality::Dominant9),
        _ => None,
    }
}

#[must_use]
pub fn kinds(key: Key, chord: Chord) -> Vec<Kinded> {
    let seventh = seventh_of(key, chord);
    let offered = [
        (Kind::Major, Some(ChordQuality::Major)),
        (Kind::Minor, Some(ChordQuality::Minor)),
        (Kind::Seventh, seventh),
        (Kind::Ninth, seventh.and_then(ninth_above)),
        (Kind::Sus2, Some(ChordQuality::Sus2)),
        (Kind::Sus4, Some(ChordQuality::Sus4)),
    ];
    offered
        .into_iter()
        .filter_map(|(kind, quality)| {
            quality.map(|quality| Kinded { kind, quality, chord: chord.with_quality(quality) })
        })
        .collect()
}
