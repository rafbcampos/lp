use std::collections::BTreeSet;

use lp_model::{ChordEvent, ChordQuality, Key, PitchClass, Tones};
use serde::{Deserialize, Serialize};

use crate::diatonic::Degree;
use crate::raised;
use crate::spelling::{self, Spelled};
use crate::symbol;

pub const QUALITIES: [ChordQuality; 14] = [
    ChordQuality::Major,
    ChordQuality::Minor,
    ChordQuality::Diminished,
    ChordQuality::Augmented,
    ChordQuality::Sus2,
    ChordQuality::Sus4,
    ChordQuality::Major7,
    ChordQuality::Minor7,
    ChordQuality::Dominant7,
    ChordQuality::HalfDiminished7,
    ChordQuality::Diminished7,
    ChordQuality::Major9,
    ChordQuality::Minor9,
    ChordQuality::Dominant9,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Depth {
    Triad,
    Seventh,
    Ninth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Member {
    Root,
    Second,
    Third,
    Fourth,
    Fifth,
    Sixth,
    Seventh,
    Ninth,
}

impl Member {
    fn letters(self) -> u8 {
        match self {
            Self::Root => 0,
            Self::Second | Self::Ninth => 1,
            Self::Third => 2,
            Self::Fourth => 3,
            Self::Fifth => 4,
            Self::Sixth => 5,
            Self::Seventh => 6,
        }
    }

    fn of_the_quality(interval: u8) -> Self {
        match interval {
            0 => Self::Root,
            2 => Self::Second,
            3 | 4 => Self::Third,
            5 => Self::Fourth,
            6..=8 => Self::Fifth,
            9..=11 => Self::Seventh,
            _ => Self::Ninth,
        }
    }

    fn added_to(sounding: Tones, semitones: u8) -> (Self, u8) {
        let has_third = sounding.contains(3) || sounding.contains(4);
        let has_fifth = sounding.contains(6) || sounding.contains(7);
        match semitones {
            1 => (Self::Ninth, 13),
            2 if has_third => (Self::Ninth, 14),
            2 => (Self::Second, 2),
            3 if sounding.contains(4) => (Self::Ninth, 15),
            3 | 4 => (Self::Third, semitones),
            5 => (Self::Fourth, 5),
            6 if sounding.contains(7) => (Self::Fourth, 6),
            6 | 7 => (Self::Fifth, semitones),
            8 if has_fifth => (Self::Sixth, 8),
            8 => (Self::Fifth, 8),
            9 => (Self::Sixth, 9),
            _ => (Self::Seventh, semitones),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Added,
    Omitted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alteration {
    pub change: Change,
    pub class: PitchClass,
    pub semitones: u8,
    pub member: Member,
}

#[derive(Debug, Clone, Copy)]
struct Tone {
    height: u8,
    member: Member,
    added: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chord {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: Option<PitchClass>,
    pub added: Tones,
    pub omitted: Tones,
}

impl From<ChordEvent> for Chord {
    fn from(event: ChordEvent) -> Self {
        Self {
            root: event.root,
            quality: event.quality,
            bass: event.bass,
            added: event.added,
            omitted: event.omitted,
        }
    }
}

#[must_use]
pub fn intervals(quality: ChordQuality) -> &'static [u8] {
    match quality {
        ChordQuality::Major => &[0, 4, 7],
        ChordQuality::Minor => &[0, 3, 7],
        ChordQuality::Diminished => &[0, 3, 6],
        ChordQuality::Augmented => &[0, 4, 8],
        ChordQuality::Sus2 => &[0, 2, 7],
        ChordQuality::Sus4 => &[0, 5, 7],
        ChordQuality::Major7 => &[0, 4, 7, 11],
        ChordQuality::Minor7 => &[0, 3, 7, 10],
        ChordQuality::Dominant7 => &[0, 4, 7, 10],
        ChordQuality::HalfDiminished7 => &[0, 3, 6, 10],
        ChordQuality::Diminished7 => &[0, 3, 6, 9],
        ChordQuality::Major9 => &[0, 4, 7, 11, 14],
        ChordQuality::Minor9 => &[0, 3, 7, 10, 14],
        ChordQuality::Dominant9 => &[0, 4, 7, 10, 14],
    }
}

#[must_use]
pub fn suffix(quality: ChordQuality) -> &'static str {
    match quality {
        ChordQuality::Major => "",
        ChordQuality::Minor => "m",
        ChordQuality::Diminished => "dim",
        ChordQuality::Augmented => "aug",
        ChordQuality::Sus2 => "sus2",
        ChordQuality::Sus4 => "sus4",
        ChordQuality::Major7 => "maj7",
        ChordQuality::Minor7 => "m7",
        ChordQuality::Dominant7 => "7",
        ChordQuality::HalfDiminished7 => "m7♭5",
        ChordQuality::Diminished7 => "dim7",
        ChordQuality::Major9 => "maj9",
        ChordQuality::Minor9 => "m9",
        ChordQuality::Dominant9 => "9",
    }
}

#[must_use]
pub fn is_minor(quality: ChordQuality) -> bool {
    intervals(quality).contains(&3)
}

#[must_use]
pub fn has_major_third(quality: ChordQuality) -> bool {
    intervals(quality).contains(&4)
}

#[must_use]
pub fn is_diminished(quality: ChordQuality) -> bool {
    is_minor(quality) && intervals(quality).contains(&6)
}

#[must_use]
pub fn is_dominant(quality: ChordQuality) -> bool {
    matches!(quality, ChordQuality::Dominant7 | ChordQuality::Dominant9)
}

fn tones_of(quality: ChordQuality) -> Tones {
    Tones::of(intervals(quality).iter().copied())
}

fn nearest_quality(tones: Tones) -> ChordQuality {
    let distance = |quality: &ChordQuality| {
        let own = tones_of(*quality);
        let missing = own.except(tones).len();
        let extra = tones.except(own);
        let a_major_third_over_a_minor_one = extra.contains(4);
        let a_minor_third_nobody_plays = own.contains(3) && !tones.contains(3);
        (extra.len() + missing, missing, a_major_third_over_a_minor_one, a_minor_third_nobody_plays)
    };
    QUALITIES.into_iter().min_by_key(distance).unwrap_or(ChordQuality::Major)
}

impl Chord {
    #[must_use]
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self { root, quality, bass: None, added: Tones::NONE, omitted: Tones::NONE }
    }

    #[must_use]
    pub fn of_tones(root: PitchClass, tones: Tones) -> Self {
        let tones = tones.joined(Tones::ROOT);
        let quality = nearest_quality(tones);
        let own = tones_of(quality);
        Self { added: tones.except(own), omitted: own.except(tones), ..Self::new(root, quality) }
    }

    #[must_use]
    pub fn over(self, bass: Option<PitchClass>) -> Self {
        Self { bass: bass.filter(|bass| *bass != self.root), ..self }
    }

    #[must_use]
    pub fn toggled(self, class: PitchClass) -> Option<Self> {
        let semitones = class.above(self.root);
        let tones = self.tones();
        let (tones, bass) = match (semitones, tones.contains(semitones)) {
            (0, _) => return None,
            (_, true) => (tones.without(semitones), self.bass.filter(|bass| *bass != class)),
            (_, false) => (tones.with(semitones), self.bass),
        };
        Some(Self::of_tones(self.root, tones).over(bass))
    }

    #[must_use]
    pub fn with_quality(self, quality: ChordQuality) -> Self {
        let own = tones_of(quality);
        let kept = own.joined(self.added.except(own)).except(self.omitted.shared(own).without(0));
        Self::of_tones(self.root, kept).over(self.bass)
    }

    #[must_use]
    pub fn at_step(self, step: u16) -> ChordEvent {
        ChordEvent {
            step,
            root: self.root,
            quality: self.quality,
            bass: self.bass,
            added: self.added,
            omitted: self.omitted,
        }
    }

    #[must_use]
    pub fn tones(self) -> Tones {
        tones_of(self.quality).joined(self.added).except(self.omitted.without(0))
    }

    #[must_use]
    pub fn is_plain(self) -> bool {
        self.tones() == tones_of(self.quality)
    }

    fn stack(self) -> Vec<Tone> {
        let sounding = self.tones();
        let own = intervals(self.quality).iter().filter(|interval| sounding.contains(**interval));
        let own = own.map(|interval| Tone {
            height: *interval,
            member: Member::of_the_quality(*interval),
            added: false,
        });
        let added = sounding.except(tones_of(self.quality)).semitones().map(|semitones| {
            let (member, height) = Member::added_to(sounding, semitones);
            Tone { height, member, added: true }
        });
        let mut stack: Vec<Tone> = own.chain(added).collect();
        stack.sort_by_key(|tone| tone.height);
        stack
    }

    #[must_use]
    pub fn intervals(self) -> Vec<u8> {
        self.stack().into_iter().map(|tone| tone.height).collect()
    }

    #[must_use]
    pub fn pitch_classes(self) -> Vec<PitchClass> {
        self.intervals().into_iter().map(|interval| raised(self.root, interval)).collect()
    }

    #[must_use]
    pub fn members(self) -> Vec<(Member, PitchClass)> {
        self.stack().into_iter().map(|tone| (tone.member, raised(self.root, tone.height))).collect()
    }

    #[must_use]
    pub fn alterations(self) -> Vec<Alteration> {
        let added = self.stack().into_iter().filter(|tone| tone.added).map(|tone| Alteration {
            change: Change::Added,
            class: raised(self.root, tone.height),
            semitones: tone.height % 12,
            member: tone.member,
        });
        let sounding = self.tones();
        let omitted = intervals(self.quality)
            .iter()
            .filter(|interval| !sounding.contains(**interval))
            .map(|interval| Alteration {
                change: Change::Omitted,
                class: raised(self.root, *interval),
                semitones: interval % 12,
                member: Member::of_the_quality(*interval),
            });
        added.chain(omitted).collect()
    }

    #[must_use]
    pub fn member(self, class: PitchClass) -> Option<Member> {
        self.members().into_iter().find_map(|(member, c)| (c == class).then_some(member))
    }

    #[must_use]
    pub fn tone(self, wanted: Member) -> Option<PitchClass> {
        self.members().into_iter().find_map(|(member, c)| (member == wanted).then_some(c))
    }

    #[must_use]
    pub fn contains(self, class: PitchClass) -> bool {
        self.member(class).is_some()
    }

    #[must_use]
    pub fn lowest(self) -> PitchClass {
        self.bass.unwrap_or(self.root)
    }

    #[must_use]
    pub fn depth(self) -> Depth {
        match intervals(self.quality).len() {
            0..=3 => Depth::Triad,
            4 => Depth::Seventh,
            _ => Depth::Ninth,
        }
    }

    #[must_use]
    pub fn spell(self, key: Key, class: PitchClass) -> Spelled {
        let tone = self.stack().into_iter().find(|tone| raised(self.root, tone.height) == class);
        match tone {
            Some(Tone { member: Member::Root, .. }) => self.spell_root(key),
            Some(Tone { member, added, .. }) => {
                let spelled =
                    spelling::chord_member(key, self.spell_root(key), member.letters(), class);
                if added { spelled.single(class) } else { spelled }
            }
            None if self.bass == Some(class) => {
                let letters = spelling::degree_letter(class.above(self.root));
                spelling::chord_member(key, self.spell_root(key), letters, class)
            }
            None => spelling::spell(key, class),
        }
    }

    fn leads_by_semitone(self, key: Key) -> bool {
        is_diminished(self.quality)
            && !crate::key::contains_class(crate::key::harmony(key), self.root)
    }

    fn spell_root(self, key: Key) -> Spelled {
        if self.leads_by_semitone(key) {
            spelling::chord_root(key, raised(self.root, 1)).letters_above(6, self.root)
        } else {
            spelling::chord_root(key, self.root)
        }
    }

    pub(crate) fn root_degree(self, key: Key) -> Degree {
        let semitones = self.root.above(key.tonic);
        if self.leads_by_semitone(key) {
            Degree::holding(semitones + 1).above(6)
        } else {
            Degree::holding(semitones)
        }
    }

    pub(crate) fn degree_of(self, key: Key, class: PitchClass) -> Option<Degree> {
        let letters = self.member(class)?.letters();
        Some(self.root_degree(key).above(usize::from(letters)))
    }

    #[must_use]
    pub fn note_name(self, key: Key, class: PitchClass) -> String {
        self.spell(key, class).to_string()
    }

    #[must_use]
    pub fn name(self, key: Key) -> String {
        let root = self.spell_root(key).single(self.root);
        let symbol = symbol::of(self.tones());
        match self.bass.filter(|bass| *bass != self.root) {
            Some(bass) => format!("{root}{symbol}/{}", self.spell(key, bass).single(bass)),
            None => format!("{root}{symbol}"),
        }
    }
}

#[must_use]
pub fn recognise(pitches: &[u8]) -> Option<Chord> {
    let bass = PitchClass::of(*pitches.iter().min()?);
    let classes: BTreeSet<PitchClass> = pitches.iter().map(|p| PitchClass::of(*p)).collect();
    if classes.len() < 3 {
        return None;
    }
    let upper: BTreeSet<PitchClass> = classes.iter().copied().filter(|c| *c != bass).collect();
    let exact = |notes: &BTreeSet<PitchClass>, root| {
        QUALITIES.into_iter().find_map(|quality| {
            let chord = Chord::new(root, quality);
            (chord.pitch_classes().into_iter().collect::<BTreeSet<_>>() == *notes).then_some(chord)
        })
    };
    let without_fifth = |root| {
        QUALITIES.into_iter().find_map(|quality| {
            let chord = Chord::new(root, quality);
            let fifth = raised(root, 7);
            let drops = chord.depth() > Depth::Triad && chord.contains(fifth);
            let rest: BTreeSet<PitchClass> =
                chord.pitch_classes().into_iter().filter(|c| *c != fifth).collect();
            (drops && rest == classes).then_some(chord)
        })
    };
    let roots = || PitchClass::ALL.into_iter().map(move |p| raised(bass, p.semitones()));
    let over_bass = |chord: Chord| Chord { bass: (chord.root != bass).then_some(bass), ..chord };
    roots()
        .find_map(|root| exact(&classes, root))
        .or_else(|| without_fifth(bass))
        .or_else(|| roots().find_map(|root| exact(&upper, root)))
        .or_else(|| roots().find_map(without_fifth))
        .map(over_bass)
}
