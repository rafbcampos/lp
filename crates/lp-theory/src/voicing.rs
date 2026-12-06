use lp_model::PitchClass;
use serde::{Deserialize, Serialize};

use crate::chord::{Chord, Member};
use crate::{pitches_in, voice_leading};

pub const MAX_VOICES: u8 = 6;
const CANDIDATES: usize = 24;
const LOOP_STARTS: usize = 8;
const FOURTH: u8 = 5;
const WIDEST_GAP: u8 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spread {
    Close,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lowest {
    Free,
    Bass,
    Named,
}

impl Lowest {
    fn holds_the_bass(self, chord: Chord) -> bool {
        match self {
            Self::Free => false,
            Self::Bass => true,
            Self::Named => chord.bass.is_some(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoicingSpec {
    pub low: u8,
    pub high: u8,
    pub voices: u8,
    pub spread: Spread,
    pub lowest: Lowest,
}

#[derive(Debug, Clone)]
struct Candidate {
    pitches: Vec<u8>,
    cost: u32,
}

fn next_at_or_above(class: PitchClass, pitch: u8) -> u8 {
    pitch.saturating_add(class.above(PitchClass::of(pitch)))
}

fn stacked(classes: &[PitchClass], low: u8) -> Vec<u8> {
    let mut floor = low;
    classes
        .iter()
        .map(|class| {
            let pitch = next_at_or_above(*class, floor);
            floor = pitch.saturating_add(1);
            pitch
        })
        .filter(|pitch| *pitch <= lp_model::limits::MIDI_MAX)
        .collect()
}

#[must_use]
pub fn close(chord: Chord, low: u8) -> Vec<u8> {
    let mut classes = chord.pitch_classes();
    if let Some(bass) = chord.bass {
        match classes.iter().position(|class| *class == bass) {
            Some(turns) => classes.rotate_left(turns),
            None => classes.insert(0, bass),
        }
    }
    stacked(&classes, low)
}

#[must_use]
pub fn open(chord: Chord, low: u8) -> Vec<u8> {
    let mut pitches = close(chord, low);
    if let Some(second) = pitches.get_mut(1)
        && *second <= lp_model::limits::MIDI_MAX - 12
    {
        *second += 12;
    }
    pitches.sort_unstable();
    pitches
}

#[must_use]
pub fn inversions(chord: Chord, low: u8) -> Vec<Vec<u8>> {
    let classes = chord.pitch_classes();
    let mut floor = low;
    (0..classes.len())
        .map(|turns| {
            let mut turned = classes.clone();
            turned.rotate_left(turns);
            let pitches = stacked(&turned, floor);
            floor = pitches.first().map_or(floor, |lowest| lowest.saturating_add(1));
            pitches
        })
        .collect()
}

fn importance(chord: Chord, member: Member, class: PitchClass) -> u8 {
    match member {
        Member::Third | Member::Second | Member::Fourth => 0,
        Member::Seventh => 1,
        Member::Ninth | Member::Sixth => 2,
        Member::Fifth if class.above(chord.root) != 7 => 3,
        Member::Root => 4,
        Member::Fifth => 5,
    }
}

fn chosen(chord: Chord, voices: usize, lowest: Lowest) -> Vec<PitchClass> {
    let mut members = chord.members();
    members.sort_by_key(|(member, class)| importance(chord, *member, *class));
    let mut classes: Vec<PitchClass> = members.iter().map(|(_, class)| *class).collect();
    if lowest.holds_the_bass(chord) {
        classes.retain(|class| *class != chord.lowest());
        classes.insert(0, chord.lowest());
    }
    let doubles = [Member::Root, Member::Fifth, Member::Third]
        .into_iter()
        .filter_map(|member| chord.tone(member))
        .filter(|class| !crate::chord::is_diminished(chord.quality) || *class != chord.root);
    classes.extend(doubles.collect::<Vec<_>>());
    classes.truncate(voices);
    classes
}

fn smallest_clear_gap(lower: u8) -> u8 {
    match lower {
        0..48 => 7,
        48..53 => 4,
        53..58 => 3,
        _ => 1,
    }
}

fn place(
    remaining: &mut Vec<PitchClass>,
    placed: &mut Vec<u8>,
    spec: VoicingSpec,
    found: &mut Vec<Vec<u8>>,
) {
    if remaining.is_empty() {
        found.push(placed.clone());
        return;
    }
    let (low, high) = match placed.last() {
        Some(last) => (
            last.saturating_add(smallest_clear_gap(*last)),
            spec.high.min(last.saturating_add(WIDEST_GAP)),
        ),
        None => (spec.low, spec.high),
    };
    for pitch in pitches_in(low, high) {
        let class = PitchClass::of(pitch);
        if let Some(index) = remaining.iter().position(|c| *c == class) {
            remaining.remove(index);
            placed.push(pitch);
            place(remaining, placed, spec, found);
            placed.pop();
            remaining.insert(index, class);
        }
    }
}

fn static_cost(pitches: &[u8], spec: VoicingSpec) -> u32 {
    let (Some(first), Some(last)) = (pitches.first(), pitches.last()) else { return 0 };
    let voices = u32::try_from(pitches.len()).unwrap_or(1);
    let span = u32::from(last - first);
    let ideal = match spec.spread {
        Spread::Close => 2 * voices + 2,
        Spread::Open => 7 + 3 * voices.max(3),
    };
    let doubled_centre = u32::from(*first) + u32::from(*last);
    let doubled_middle = u32::from(spec.low) + u32::from(spec.high);
    let gaps = || pitches.windows(2).filter_map(|pair| Some(pair.get(1)? - pair.first()?));
    let semitones = u32::try_from(gaps().filter(|gap| *gap == 1).count()).unwrap_or(0);
    let exposed = u32::from(gaps().next_back() == Some(1));
    let buried = u32::from(gaps().next() == Some(1));
    let clusters = pitches.windows(3).filter(|three| match (three.first(), three.last()) {
        (Some(low), Some(high)) => high - low <= FOURTH,
        _ => false,
    });
    let clusters = u32::try_from(clusters.count()).unwrap_or(0);
    2 * span.abs_diff(ideal)
        + doubled_centre.abs_diff(doubled_middle) / 2
        + 3 * semitones
        + 4 * exposed
        + 400 * clusters
        + 1_000 * buried
}

fn candidates(chord: Chord, spec: VoicingSpec) -> Vec<Candidate> {
    let wanted = spec.voices.min(MAX_VOICES);
    for voices in (1..=wanted).rev() {
        let mut found = Vec::new();
        let mut classes = chosen(chord, usize::from(voices), spec.lowest);
        place(&mut classes, &mut Vec::new(), spec, &mut found);
        if spec.lowest.holds_the_bass(chord) {
            found.retain(|pitches| {
                pitches.first().is_some_and(|p| PitchClass::of(*p) == chord.lowest())
            });
        }
        if !found.is_empty() {
            return best(found, spec);
        }
    }
    let alone = pitches_in(spec.low, spec.high)
        .filter(|pitch| wanted > 0 && chord.contains(PitchClass::of(*pitch)))
        .map(|pitch| vec![pitch])
        .collect();
    best(alone, spec)
}

fn best(found: Vec<Vec<u8>>, spec: VoicingSpec) -> Vec<Candidate> {
    let mut ranked: Vec<Candidate> = found
        .into_iter()
        .map(|pitches| Candidate { cost: static_cost(&pitches, spec), pitches })
        .collect();
    ranked.sort_by(|a, b| a.cost.cmp(&b.cost).then_with(|| a.pitches.cmp(&b.pitches)));
    ranked.truncate(CANDIDATES);
    ranked
}

fn step_cost(from: &[u8], to: &[u8]) -> u32 {
    let parallels = if from.len() == to.len() {
        u32::try_from(voice_leading::check(from, to, 0, u8::MAX).parallels.len()).unwrap_or(0)
    } else {
        0
    };
    let top = match (from.last(), to.last()) {
        (Some(a), Some(b)) => u32::from(a.abs_diff(*b)),
        _ => 0,
    };
    4 * voice_leading::motion(from, to) + 2 * parallels + 2 * top.saturating_sub(4)
}

#[must_use]
pub fn smoothest(previous: &[u8], chord: Chord, spec: VoicingSpec) -> Vec<u8> {
    candidates(chord, spec)
        .into_iter()
        .min_by_key(|candidate| step_cost(previous, &candidate.pitches) + candidate.cost)
        .map_or_default(|candidate| candidate.pitches)
}

struct Link {
    cost: u32,
    from: usize,
}

fn cheapest_loop(
    layers: &[Vec<Candidate>],
    costs: &[Vec<Vec<u32>>],
    start: usize,
) -> Option<(u32, Vec<usize>)> {
    let own = layers.first()?.get(start)?.cost;
    let mut reached: Vec<Link> = Vec::new();
    let mut history: Vec<Vec<usize>> = Vec::new();
    for (layer, steps) in layers.iter().skip(1).zip(costs) {
        let next: Vec<Link> = layer
            .iter()
            .enumerate()
            .filter_map(|(index, candidate)| {
                let arrive = |from: usize, base: u32| {
                    let step = steps.get(from)?.get(index)?;
                    Some(Link { cost: base + step + candidate.cost, from })
                };
                if history.is_empty() {
                    arrive(start, own)
                } else {
                    reached
                        .iter()
                        .enumerate()
                        .filter_map(|(from, link)| arrive(from, link.cost))
                        .min_by_key(|link| link.cost)
                }
            })
            .collect();
        history.push(next.iter().map(|link| link.from).collect());
        reached = next;
    }
    let seam = costs.last()?;
    let (total, last) = reached
        .iter()
        .enumerate()
        .filter_map(|(from, link)| Some((link.cost + seam.get(from)?.get(start)?, from)))
        .min()?;
    let mut path = vec![last];
    for links in history.iter().rev() {
        path.push(*links.get(*path.last()?)?);
    }
    path.reverse();
    Some((total, path))
}

#[must_use]
pub fn lead(chords: &[Chord], spec: VoicingSpec) -> Vec<Vec<u8>> {
    let layers: Vec<Vec<Candidate>> = chords.iter().map(|chord| candidates(*chord, spec)).collect();
    if layers.iter().any(Vec::is_empty) {
        return vec![Vec::new(); chords.len()];
    }
    let pick = |layer: &Vec<Candidate>, index: usize| {
        layer.get(index).map_or_default(|candidate| candidate.pitches.clone())
    };
    if let [only] = layers.as_slice() {
        return vec![pick(only, 0)];
    }
    let costs: Vec<Vec<Vec<u32>>> = layers
        .iter()
        .zip(layers.iter().cycle().skip(1))
        .map(|(from, to)| {
            from.iter()
                .map(|a| to.iter().map(|b| step_cost(&a.pitches, &b.pitches)).collect())
                .collect()
        })
        .collect();
    let path = (0..LOOP_STARTS)
        .filter_map(|start| cheapest_loop(&layers, &costs, start))
        .min_by_key(|(cost, _)| *cost)
        .map_or_default(|(_, path)| path);
    layers.iter().zip(path).map(|(layer, index)| pick(layer, index)).collect()
}
