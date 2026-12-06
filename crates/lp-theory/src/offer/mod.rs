mod bass;
mod draw;
mod harmony;
mod melody;
mod scales;
mod technique;
mod text;

use std::collections::BTreeMap;

use lp_model::{Key, Meter};

pub use technique::{Family, Spice, Technique, Weight};
pub use text::OfferText;

use crate::chord::{Chord, QUALITIES};
use crate::span::ChordSpan;
use crate::suggest::{BassNote, MelodyNote, Range};
use crate::text::Reason;

#[derive(Debug, Clone, Copy)]
pub struct Written<'a> {
    pub key: Key,
    pub spans: &'a [ChordSpan],
    pub meter: &'a Meter,
    pub onsets: &'a [u32],
}

impl Written<'_> {
    #[must_use]
    pub fn chords(&self) -> Vec<Chord> {
        self.spans.iter().map(|span| span.chord).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OfferId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Idea {
    Next(Chord),
    Continuation(Vec<Chord>),
    Progression(Vec<Chord>),
    Bass(Vec<BassNote>),
    Melody(Vec<MelodyNote>),
    Scale(Key),
}

impl Idea {
    #[must_use]
    pub fn chords(&self) -> &[Chord] {
        match self {
            Self::Next(chord) => std::slice::from_ref(chord),
            Self::Continuation(chords) | Self::Progression(chords) => chords,
            Self::Bass(_) | Self::Melody(_) | Self::Scale(_) => &[],
        }
    }

    fn id(&self) -> OfferId {
        let mut bytes: Vec<u8> = Vec::new();
        let mut number = |value: u32| bytes.extend(value.to_le_bytes());
        match self {
            Self::Next(_) | Self::Continuation(_) | Self::Progression(_) => {
                number(u32::from(matches!(self, Self::Progression(_))));
                for chord in self.chords() {
                    let quality = QUALITIES.iter().position(|q| *q == chord.quality).unwrap_or(0);
                    number(u32::from(chord.root.semitones()));
                    number(u32::try_from(quality).unwrap_or(0));
                    number(chord.bass.map_or(12, |bass| u32::from(bass.semitones())));
                }
            }
            Self::Bass(notes) => {
                number(2);
                for note in notes {
                    [note.tick, note.gate, u32::from(note.pitch)].into_iter().for_each(&mut number);
                }
            }
            Self::Melody(notes) => {
                number(3);
                for note in notes {
                    [note.tick, note.gate, u32::from(note.pitch)].into_iter().for_each(&mut number);
                }
            }
            Self::Scale(key) => {
                number(4);
                number(u32::from(key.tonic.semitones()));
                let scale =
                    lp_model::ScaleId::ALL.iter().position(|s| *s == key.scale).unwrap_or(0);
                number(u32::try_from(scale).unwrap_or(0));
            }
        }
        OfferId(fnv(&bytes))
    }
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub id: OfferId,
    pub technique: Technique,
    pub spice: Spice,
    pub idea: Idea,
    pub reason: Reason<OfferText>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub offer: OfferId,
    pub technique: Technique,
    pub taken: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub shown: Vec<Shown>,
}

impl History {
    pub fn show(&mut self, offers: &[Offer]) {
        self.shown.extend(offers.iter().map(|offer| Shown {
            offer: offer.id,
            technique: offer.technique,
            taken: false,
        }));
    }

    pub fn take(&mut self, offer: OfferId) {
        if let Some(shown) = self.shown.iter_mut().rev().find(|shown| shown.offer == offer) {
            shown.taken = true;
        }
    }

    fn has_shown(&self, offer: OfferId) -> bool {
        self.shown.iter().any(|shown| shown.offer == offer)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StyleHint {
    pub weights: BTreeMap<Technique, Weight>,
}

impl StyleHint {
    fn weight(&self, technique: Technique) -> Weight {
        self.weights.get(&technique).copied().unwrap_or(Weight::NEUTRAL)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Ask<'a> {
    pub count: usize,
    pub seed: u32,
    pub history: &'a History,
    pub style: Option<&'a StyleHint>,
}

#[derive(Debug, Clone)]
pub(crate) struct Draft {
    idea: Idea,
    reason: Reason<OfferText>,
    hotter: bool,
    spice: Option<Spice>,
}

impl Draft {
    pub(crate) fn new(idea: Idea, reason: Reason<OfferText>) -> Self {
        Self { idea, reason, hotter: false, spice: None }
    }

    pub(crate) fn hotter(self) -> Self {
        Self { hotter: true, ..self }
    }

    pub(crate) fn spiced(self, spice: Spice) -> Self {
        Self { spice: Some(spice), ..self }
    }

    fn offer(self, technique: Technique) -> Offer {
        let base = technique.spice();
        let spice = self.spice.unwrap_or(if self.hotter { base.hotter() } else { base });
        Offer { id: self.idea.id(), technique, spice, idea: self.idea, reason: self.reason }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    offer: Offer,
    fit: i32,
}

fn harmony_context(written: &Written) -> harmony::Context {
    harmony::Context::new(written.key, written.chords())
}

#[must_use]
pub fn applies(technique: Technique, written: &Written) -> bool {
    match technique.family() {
        Family::Harmony => harmony::applies(technique, &harmony_context(written)),
        Family::Bass => bass::applies(technique, written),
        Family::Melody => melody::applies(technique, written),
        Family::Scale => true,
    }
}

fn drafts(technique: Technique, written: &Written, range: Range) -> Vec<(Draft, i32)> {
    if !applies(technique, written) {
        return Vec::new();
    }
    match technique.family() {
        Family::Harmony => {
            let context = harmony_context(written);
            harmony::generate(technique, &context)
                .into_iter()
                .filter(|draft| context.reaches_the_phrase_end(&draft.idea))
                .map(|draft| {
                    let fit = context.fit(draft.idea.chords());
                    (draft, fit)
                })
                .collect()
        }
        Family::Bass => bass::generate(technique, written, range),
        Family::Melody => melody::generate(technique, written, range),
        Family::Scale => scales::generate(technique, written),
    }
}

#[must_use]
pub fn technique_pool(technique: Technique, written: &Written, range: Range) -> Vec<Offer> {
    drafts(technique, written, range).into_iter().map(|(draft, _)| draft.offer(technique)).collect()
}

fn candidates(family: Family, written: &Written, range: Range) -> Vec<Candidate> {
    let mut kept: Vec<Candidate> = Vec::new();
    for technique in Technique::ALL.into_iter().filter(|t| t.family() == family) {
        for (draft, fit) in drafts(technique, written, range) {
            let offer = draft.offer(technique);
            match kept.iter_mut().find(|other| other.offer.id == offer.id) {
                Some(other) if other.fit < fit => *other = Candidate { offer, fit },
                Some(_) => {}
                None => kept.push(Candidate { offer, fit }),
            }
        }
    }
    kept
}

const NO_RANGE: Range = Range { low: 0, high: 0 };

fn chord_candidates(written: &Written) -> Vec<Candidate> {
    candidates(Family::Harmony, written, NO_RANGE)
}

fn bass_candidates(written: &Written, range: Range) -> Vec<Candidate> {
    candidates(Family::Bass, written, range)
}

fn melody_candidates(written: &Written, range: Range) -> Vec<Candidate> {
    candidates(Family::Melody, written, range)
}

fn scale_candidates(written: &Written) -> Vec<Candidate> {
    candidates(Family::Scale, written, NO_RANGE)
}

fn offers(candidates: Vec<Candidate>) -> Vec<Offer> {
    candidates.into_iter().map(|candidate| candidate.offer).collect()
}

#[must_use]
pub fn chord_pool(written: &Written) -> Vec<Offer> {
    offers(chord_candidates(written))
}

#[must_use]
pub fn chord_offers(written: &Written, ask: &Ask) -> Vec<Offer> {
    draw::draw(chord_candidates(written), ask)
}

#[must_use]
pub fn bass_pool(written: &Written, range: Range) -> Vec<Offer> {
    offers(bass_candidates(written, range))
}

#[must_use]
pub fn bass_offers(written: &Written, range: Range, ask: &Ask) -> Vec<Offer> {
    draw::draw(bass_candidates(written, range), ask)
}

#[must_use]
pub fn melody_pool(written: &Written, range: Range) -> Vec<Offer> {
    offers(melody_candidates(written, range))
}

#[must_use]
pub fn melody_offers(written: &Written, range: Range, ask: &Ask) -> Vec<Offer> {
    draw::draw(melody_candidates(written, range), ask)
}

#[must_use]
pub fn scale_pool(written: &Written) -> Vec<Offer> {
    offers(scale_candidates(written))
}

#[must_use]
pub fn scale_offers(written: &Written, ask: &Ask) -> Vec<Offer> {
    draw::draw(scale_candidates(written), ask)
}
