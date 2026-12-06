use lp_model::{ChordQuality, Key, PitchClass};
use lp_theory::chord::{Alteration, Change, Chord, Member};
use lp_theory::key;
use lp_theory::palette::{self, Kind};

use crate::chords;
use crate::content::Content;
use crate::protocol::{
    ChordBass, ChordKind, ChordWord, ChordWords, SaidOfAdded, SaidOfBelow, SaidOfQuality,
    SaidOfRemoved, ShapeTone,
};

fn from_the_root(chord: Chord) -> impl Iterator<Item = PitchClass> {
    (0..12).map(move |semitones| PitchClass::of(chord.root.semitones() + semitones))
}

pub(crate) fn shape(content: &Content, key: Key, chord: Chord) -> Vec<ShapeTone> {
    let words = content.chord_words();
    let added = chord.alterations();
    let is_added = |class: PitchClass| {
        added.iter().any(|change| change.change == Change::Added && change.class == class)
    };
    from_the_root(chord)
        .map(|class| {
            let member = chord.member(class);
            let made = chord.toggled(class);
            let heard = made.filter(|_| member.is_none()).unwrap_or(chord);
            ShapeTone {
                pitch: class,
                name: heard.note_name(key, class),
                sounds: member.is_some(),
                role: member.map(|member| chords::member_word(&words.guide, member).to_owned()),
                added: is_added(class),
                in_key: key::contains_class(key, class),
                makes: made.map(|made| made.name(key)),
            }
        })
        .collect()
}

fn below_word(words: &ChordWords, member: Option<Member>, note: &str) -> String {
    let below = &words.shaper.below;
    match member {
        Some(Member::Root) => below.root.clone(),
        Some(Member::Second) => below.second.clone(),
        Some(Member::Third) => words.colours.third_in_bass.word.clone(),
        Some(Member::Fourth) => below.fourth.clone(),
        Some(Member::Fifth) => words.colours.fifth_in_bass.word.clone(),
        Some(Member::Sixth) => below.sixth.clone(),
        Some(Member::Seventh) => below.seventh.clone(),
        Some(Member::Ninth) => below.ninth.clone(),
        None => below.other.replace("{note}", note),
    }
}

pub(crate) fn inversions(content: &Content, key: Key, chord: Chord) -> Vec<ChordBass> {
    let words = content.chord_words();
    let lowest = chord.lowest();
    let outside = Some(lowest).filter(|bass| !chord.contains(*bass));
    chord
        .pitch_classes()
        .into_iter()
        .chain(outside)
        .map(|bass| {
            let turned = chord.over(Some(bass));
            let note = turned.note_name(key, bass);
            ChordBass {
                bass,
                name: turned.name(key),
                word: below_word(words, chord.member(bass), &note),
                note,
                current: bass == lowest,
            }
        })
        .collect()
}

fn kind_word(words: &ChordWords, kind: Kind) -> &ChordWord {
    match kind {
        Kind::Major => &words.shaper.kinds.major,
        Kind::Minor => &words.shaper.kinds.minor,
        Kind::Seventh => &words.colours.seventh,
        Kind::Ninth => &words.colours.ninth,
        Kind::Sus2 => &words.colours.sus2,
        Kind::Sus4 => &words.colours.sus4,
    }
}

pub(crate) fn kinds(content: &Content, key: Key, chord: Chord) -> Vec<ChordKind> {
    let words = content.chord_words();
    palette::kinds(key, chord)
        .into_iter()
        .map(|kinded| {
            let ChordWord { word, about } = kind_word(words, kinded.kind).clone();
            ChordKind {
                quality: kinded.quality,
                name: kinded.chord.name(key),
                word,
                about,
                current: kinded.chord == chord,
            }
        })
        .collect()
}

fn of_quality(words: &SaidOfQuality, quality: ChordQuality) -> &str {
    match quality {
        ChordQuality::Major => &words.major,
        ChordQuality::Minor => &words.minor,
        ChordQuality::Diminished => &words.diminished,
        ChordQuality::Augmented => &words.augmented,
        ChordQuality::Sus2 => &words.sus2,
        ChordQuality::Sus4 => &words.sus4,
        ChordQuality::Major7 => &words.major7,
        ChordQuality::Minor7 => &words.minor7,
        ChordQuality::Dominant7 => &words.dominant7,
        ChordQuality::HalfDiminished7 => &words.half_diminished7,
        ChordQuality::Diminished7 => &words.diminished7,
        ChordQuality::Major9 => &words.major9,
        ChordQuality::Minor9 => &words.minor9,
        ChordQuality::Dominant9 => &words.dominant9,
    }
}

fn of_added(words: &SaidOfAdded, semitones: u8, member: Member) -> &str {
    match (semitones, member) {
        (1, _) => &words.flat_ninth,
        (2, Member::Second) => &words.second,
        (2, _) => &words.ninth,
        (3, Member::Third) => &words.minor_third,
        (3, _) => &words.sharp_ninth,
        (4, _) => &words.major_third,
        (5, _) => &words.fourth,
        (6, Member::Fifth) => &words.flat_fifth,
        (6, _) => &words.sharp_fourth,
        (7, _) => &words.fifth,
        (8, Member::Fifth) => &words.sharp_fifth,
        (8, _) => &words.flat_sixth,
        (9, _) => &words.sixth,
        (10, _) => &words.flat_seventh,
        _ => &words.major_seventh,
    }
}

fn of_removed(words: &SaidOfRemoved, member: Member) -> &str {
    match member {
        Member::Third => &words.third,
        Member::Fifth => &words.fifth,
        Member::Root
        | Member::Second
        | Member::Fourth
        | Member::Sixth
        | Member::Seventh
        | Member::Ninth => &words.other,
    }
}

fn of_below(words: &SaidOfBelow, member: Option<Member>) -> &str {
    match member {
        Some(Member::Third) => &words.third,
        Some(Member::Fifth) => &words.fifth,
        Some(Member::Seventh) => &words.seventh,
        Some(Member::Root | Member::Second | Member::Fourth | Member::Sixth | Member::Ninth) => {
            &words.tone
        }
        None => &words.outside,
    }
}

fn listed(items: &[String], and: &str) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} {and} {last}", first.join(", ")),
    }
}

fn is_bare(changes: &[Alteration]) -> bool {
    changes.iter().any(|change| change.change == Change::Omitted && change.member == Member::Third)
}

pub(crate) fn said(content: &Content, key: Key, chord: Chord) -> String {
    let words = &content.chord_words().shaper.said;
    let about =
        |text: &str, class: PitchClass| text.replace("{note}", &chord.note_name(key, class));
    let of_change = |added: &SaidOfAdded, removed: &SaidOfRemoved, change: &Alteration| {
        let text = match change.change {
            Change::Added => of_added(added, change.semitones, change.member),
            Change::Omitted => of_removed(removed, change.member),
        };
        about(text, change.class)
    };
    let alone = |change: &Alteration| of_change(&words.added, &words.removed, change);
    let whole = |changes: &[Alteration]| {
        let among: Vec<String> = changes
            .iter()
            .map(|change| of_change(&words.whole.added, &words.whole.removed, change))
            .collect();
        let base = if is_bare(changes) {
            &words.whole.bare
        } else {
            of_quality(&words.whole.base, chord.quality)
        };
        let shape = words.whole.shape.replace("{base}", base);
        shape.replace("{changes}", &listed(&among, &words.whole.and))
    };
    let below = chord
        .bass
        .filter(|bass| *bass != chord.root)
        .map(|bass| about(of_below(&words.below, chord.member(bass)), bass));
    let quality = of_quality(&words.quality, chord.quality).to_owned();
    let changes = chord.alterations();
    let colour = match (changes.as_slice(), &below) {
        ([], _) => vec![quality],
        ([only @ Alteration { change: Change::Added, .. }], None) => vec![quality, alone(only)],
        ([only], None) => vec![alone(only)],
        (several, _) => vec![whole(several)],
    };
    colour.into_iter().chain(below).collect::<Vec<String>>().join(" ")
}
