use lp_model::{Key, PitchClass, TICKS_PER_QUARTER, TICKS_PER_WHOLE};
use serde::{Deserialize, Serialize};

use super::{Range, Suggestion, chord_scale, one_voice, safe_velocity, starts};
use crate::cadence::{self, CadenceKind};
use crate::chord::{Chord, Member};
use crate::melody::{LineNote, NoteRole, embellishes, interval, is_step, roles};
use crate::raised;
use crate::rng::Rng;
use crate::span::{self, ChordSpan};
use crate::text::{Reason, Slot, Term, TextKey};

const BELOW_CENTRE: i16 = 8;
const ABOVE_CENTRE: i16 = 6;
const LARGEST_SKIP: i16 = 4;
const PHRASE_CELLS: u32 = 4;
const UNRESOLVED_LEAP: i32 = 10_000;
const ABANDONED_LEADING_NOTE: i32 = 10_000;
const FORBIDDEN_LEAP: i32 = 20_000;
const FAULT: i32 = 10_000;
const REST_TICKS: u32 = 480;
const WIDE_ENOUGH: i16 = 9;
const DRAFTS_FOR_WIDTH: usize = 12;
const TAKES: usize = 4;
const AGAINST_FIGURE: i32 = 26;
const OSCILLATION: i32 = 10;
const OPENINGS: u32 = 3;
const PEAK_PLACES: usize = 6;
const PEAK_PITCHES: usize = 2;
const PEAK_PITCHES_OF_SHORT_LINE: usize = 8;
const SHORT_LINE: usize = 8;
const UNNAMED_NOTE: i32 = 100_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motif {
    pub length_ticks: u32,
    pub hits: Vec<MotifHit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotifHit {
    pub tick: u32,
    pub gate: u32,
    pub velocity: u8,
    pub strong: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MelodyNote {
    pub tick: u32,
    pub gate: u32,
    pub velocity: u8,
    pub pitch: u8,
    pub strong: bool,
    pub role: NoteRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Statement,
    Variation,
    HalfClose,
    Answer,
}

#[derive(Debug, Clone, Copy)]
struct Choice {
    pitch: u8,
    chord_tone: bool,
    cost: i32,
    leading: bool,
    must_rise: bool,
}

#[derive(Debug, Clone)]
struct Place {
    tick: u32,
    gate: u32,
    velocity: u8,
    strong: bool,
    cell: u32,
    hit: usize,
    span: usize,
    chord: Chord,
    after_rest: bool,
    choices: Vec<Choice>,
}

#[derive(Debug, Clone, Copy)]
struct Target {
    pitch: i16,
    weight: i32,
    heading: i16,
}

#[derive(Debug, Clone, Copy)]
struct Peak {
    place: usize,
    pitch: u8,
}

#[derive(Debug, Clone, Copy)]
struct Link {
    cost: i32,
    back: usize,
}

fn section(cell: u32, cells: u32) -> Section {
    if cell + 1 == cells {
        return Section::Answer;
    }
    match cell % PHRASE_CELLS {
        2 => Section::Variation,
        3 => Section::HalfClose,
        _ => Section::Statement,
    }
}

fn peak_cell(cells: u32) -> u32 {
    (0..cells)
        .rev()
        .find(|cell| section(*cell, cells) == Section::Variation)
        .unwrap_or_else(|| u32::from(cells > 1))
}

fn strong_cost(member: Member) -> i32 {
    match member {
        Member::Third | Member::Seventh | Member::Second | Member::Fourth => 0,
        Member::Ninth | Member::Sixth => 2,
        Member::Fifth => 4,
        Member::Root => 7,
    }
}

fn choices(home: Key, chord: Chord, strong: bool, range: Range) -> Vec<Choice> {
    let centre = i16::midpoint(i16::from(range.low), i16::from(range.high));
    let window = centre - BELOW_CENTRE..=centre + ABOVE_CENTRE;
    let scale = chord_scale(home, chord);
    let leading = cadence::is_dominant(home, chord) || cadence::is_leading_chord(home, chord);
    range
        .pitches()
        .filter(|pitch| window.contains(&i16::from(*pitch)))
        .filter_map(|pitch| {
            let class = PitchClass::of(pitch);
            let cost = match chord.member(class) {
                Some(member) if strong => Some(strong_cost(member)),
                Some(_) => Some(3),
                None => (!strong && scale.contains(&class)).then_some(0),
            }?;
            Some(Choice {
                pitch,
                chord_tone: chord.contains(class),
                cost,
                leading: leading && class == raised(home.tonic, 11),
                must_rise: false,
            })
        })
        .collect()
}

fn lead_home(places: &mut [Place], home: Key) {
    let following: Vec<Chord> =
        places.iter().cycle().skip(1).take(places.len()).map(|place| place.chord).collect();
    for (place, next) in places.iter_mut().zip(following) {
        let resolves = cadence::between(home, place.chord, next) == Some(CadenceKind::Authentic);
        for choice in &mut place.choices {
            choice.must_rise = resolves && choice.leading;
        }
    }
}

fn places(home: Key, spans: &[ChordSpan], motif: &Motif, range: Range) -> Vec<Place> {
    let total = span::length(spans);
    let mut hits = motif.hits.clone();
    hits.retain(|hit| hit.gate > 0);
    hits.sort_by_key(|hit| hit.tick);
    if hits.iter().all(|hit| !hit.strong)
        && let Some(first) = hits.first_mut()
    {
        first.strong = true;
    }
    let indexed: Vec<(usize, MotifHit)> = hits.into_iter().enumerate().collect();
    let cells = total.div_ceil(motif.length_ticks.max(1));
    let lightened = indexed.iter().rev().find(|(_, hit)| !hit.strong).map(|(index, _)| *index);
    let mut placed = one_voice(starts(&indexed, |(_, hit)| hit.tick, motif.length_ticks, total));
    placed.retain(|(tick, (index, _))| {
        let answers = section(tick / motif.length_ticks.max(1), cells) == Section::Answer;
        !answers || cells < 2 || indexed.len() < 4 || Some(*index) != lightened
    });
    while placed.last().is_some_and(|(_, (_, hit))| !hit.strong) {
        placed.pop();
    }
    let final_tick = placed.last().map(|(tick, _)| *tick);
    let next_start = placed.iter().skip(1).map(|(tick, _)| *tick).chain([total]);
    let mut ended = None;
    placed
        .iter()
        .zip(next_start)
        .filter_map(|((tick, (index, hit)), next)| {
            let closes = Some(*tick) == final_tick;
            let wanted = if closes { hit.gate.max(TICKS_PER_QUARTER) } else { hit.gate };
            let gate = wanted.min(next - tick);
            let (span, heard) = span::heard(spans, *tick, gate)?;
            let choices = choices(home, heard.chord, hit.strong, range);
            let after_rest = ended.is_some_and(|end: u32| tick.saturating_sub(end) >= REST_TICKS);
            let place = Place {
                tick: *tick,
                gate,
                velocity: safe_velocity(hit.velocity),
                strong: hit.strong,
                cell: tick / motif.length_ticks.max(1),
                hit: *index,
                span,
                chord: heard.chord,
                after_rest,
                choices,
            };
            let playable = place.choices.iter().any(|choice| choice.chord_tone);
            playable.then(|| {
                ended = Some(tick.saturating_add(gate));
                place
            })
        })
        .collect()
}

fn anchor_ends_and_gaps(places: &mut [Place], total: u32) {
    let ticks: Vec<u32> = places.iter().map(|place| place.tick).collect();
    let last = places.len().saturating_sub(1);
    let first_tick = ticks.first().copied().unwrap_or(0);
    for (index, place) in places.iter_mut().enumerate() {
        let next = ticks.get(index + 1).copied().unwrap_or(first_tick + total);
        let previous = index.checked_sub(1).and_then(|i| ticks.get(i)).copied();
        let far = next - place.tick > TICKS_PER_WHOLE
            || previous.is_some_and(|tick| place.tick - tick > TICKS_PER_WHOLE);
        if index == 0 || index == last || far {
            place.choices.retain(|choice| choice.chord_tone);
        }
    }
}

fn favour_rest(places: &mut [Place], home: Key) {
    let Some(last) = places.last_mut() else { return };
    let chord = last.chord;
    for choice in &mut last.choices {
        let class = PitchClass::of(choice.pitch);
        choice.cost = match chord.member(class) {
            Some(_) if class == home.tonic && cadence::is_tonic(home, chord) => 0,
            Some(Member::Root | Member::Third) => 14,
            Some(Member::Fifth) => 18,
            _ => 34,
        };
    }
}

fn peaks(places: &[Place], rng: &mut Rng) -> Vec<Peak> {
    let cells = places.last().map_or(1, |place| place.cell + 1);
    let wanted = peak_cell(cells);
    let inner = |index: usize| index > 0 && index + 1 < places.len();
    let strong: Vec<usize> = places
        .iter()
        .enumerate()
        .filter(|(index, place)| place.strong && inner(*index))
        .map(|(index, _)| index)
        .collect();
    let here: Vec<usize> = strong
        .iter()
        .copied()
        .filter(|index| places.get(*index).is_some_and(|place| place.cell == wanted))
        .collect();
    let after_opening = here.get(1..).filter(|rest| !rest.is_empty());
    let favourite = rng.pick(after_opening.unwrap_or(&here));
    let ends = [0, places.len().saturating_sub(1)];
    let others = here.iter().chain(strong.iter().rev()).chain(&ends).copied();
    let mut order: Vec<usize> = Vec::new();
    for place in favourite.into_iter().chain(others) {
        if !order.contains(&place) {
            order.push(place);
        }
    }
    order.into_iter().take(PEAK_PLACES).flat_map(|place| peaks_at(places, place)).collect()
}

fn peaks_at(places: &[Place], place: usize) -> Vec<Peak> {
    let choices = places.get(place).map_or_default(|place| place.choices.as_slice());
    choices
        .iter()
        .rev()
        .filter(|choice| !choice.leading)
        .take(if places.len() <= SHORT_LINE { PEAK_PITCHES_OF_SHORT_LINE } else { PEAK_PITCHES })
        .map(|choice| Peak { place, pitch: choice.pitch })
        .filter(|peak| {
            places.iter().enumerate().all(|(index, other)| {
                let has_room =
                    || other.choices.iter().any(|c| c.chord_tone && c.pitch < peak.pitch);
                index == place || has_room()
            })
        })
        .collect()
}

fn keep_below(places: &mut [Place], peak: Peak) {
    for (index, place) in places.iter_mut().enumerate() {
        if index == peak.place {
            place.choices.retain(|choice| choice.pitch == peak.pitch);
        } else {
            place.choices.retain(|choice| choice.pitch < peak.pitch);
        }
    }
}

fn contour(shape: u32, count: usize, centre: i16, rng: &mut Rng) -> Vec<Target> {
    let shapes: [[i16; 3]; 8] = [
        [-5, 5, -2],
        [5, 1, -5],
        [4, -5, 3],
        [-6, -1, 5],
        [5, -4, -6],
        [0, 5, 2],
        [1, -6, 0],
        [-4, 4, 5],
    ];
    let [start, middle, end] =
        shapes.into_iter().cycle().nth(usize::from(shape.to_le_bytes()[0] % 8)).unwrap_or([0; 3]);
    let count = i16::try_from(count).unwrap_or(i16::MAX);
    let last = (count - 1).max(1);
    (0..count)
        .map(|index| {
            let doubled = 2 * index;
            let offset = if doubled <= last {
                start + (middle - start) * doubled / last
            } else {
                middle + (end - middle) * (doubled - last) / last
            };
            let jitter = i16::try_from(rng.below(7)).unwrap_or(0) - 3;
            Target { pitch: centre + offset + jitter, weight: 4, heading: 0 }
        })
        .collect()
}

fn skip_cost(from: u8, to: u8, after_rest: bool) -> i32 {
    match interval(from, to) {
        0 => 9,
        -2..=2 => 0,
        -4..=4 => 1,
        -5 | 5 => 3,
        -6 | 6 => 20,
        -7 | 7 => 6,
        -9..=9 => 14,
        12 if after_rest => 24,
        _ => FORBIDDEN_LEAP,
    }
}

fn move_cost(from: Choice, to: Choice, after_rest: bool, target: Target) -> i32 {
    let step = interval(from.pitch, to.pitch);
    let against = step.signum() * target.heading.signum() < 0;
    skip_cost(from.pitch, to.pitch, after_rest)
        + i32::from(against) * AGAINST_FIGURE
        + abandoned(from, to)
}

fn abandoned(from: Choice, to: Choice) -> i32 {
    i32::from(from.must_rise && interval(from.pitch, to.pitch) != 1) * ABANDONED_LEADING_NOTE
}

fn turn_cost(a: Choice, b: Choice, c: Choice) -> i32 {
    let (arrival, departure) = (interval(a.pitch, b.pitch), interval(b.pitch, c.pitch));
    let unnamed = !b.chord_tone && !embellishes(a.pitch, b.pitch, c.pitch);
    let unresolved = leaves_leap_open(a.pitch, b.pitch, c.pitch);
    let static_line = arrival == 0 && departure == 0;
    let oscillates = arrival != 0 && arrival == -departure;
    i32::from(unnamed) * UNNAMED_NOTE
        + i32::from(unresolved) * UNRESOLVED_LEAP
        + i32::from(static_line) * 14
        + i32::from(oscillates) * OSCILLATION
}

fn own_cost(choice: Choice, target: Target) -> i32 {
    choice.cost + i32::from((i16::from(choice.pitch) - target.pitch).abs()) * target.weight
}

fn closing_cost(before: Choice, last: Choice, first: Choice) -> i32 {
    let seam = interval(last.pitch, first.pitch).abs();
    turn_cost(before, last, first)
        + skip_cost(last.pitch, first.pitch, false)
        + abandoned(last, first)
        + i32::from(seam > LARGEST_SKIP) * UNRESOLVED_LEAP
}

type Links = [Link; TAKES];

const UNREACHED: Links = [Link { cost: i32::MAX, back: 0 }; TAKES];

fn take_of(pitch: u8) -> usize {
    usize::from(pitch) % TAKES
}

fn improve(links: &mut Links, take: usize, found: Link) {
    if let Some(link) = links.get_mut(take)
        && found.cost < link.cost
    {
        *link = found;
    }
}

struct Ending {
    cost: i32,
    before: usize,
    last: usize,
    take: usize,
}

fn best_from(
    places: &[Place],
    targets: &[Target],
    opening: Choice,
    take: Option<usize>,
) -> Option<(i32, Vec<u8>)> {
    let (first_target, rest_targets) = targets.split_first()?;
    let (_, rest) = places.split_first()?;
    let wanted = |found: usize| take.is_none_or(|take| take == found);
    let start = own_cost(opening, *first_target);
    let Some((second, later)) = rest.split_first() else {
        return wanted(take_of(opening.pitch)).then(|| (start, vec![opening.pitch]));
    };
    let (second_target, later_targets) = rest_targets.split_first()?;
    let mut earlier = vec![opening];
    let mut current = second.choices.clone();
    let opened = |choice: &Choice| {
        let cost = start
            + move_cost(opening, *choice, second.after_rest, *second_target)
            + own_cost(*choice, *second_target);
        let mut links = UNREACHED;
        let reached = (take_of(opening.pitch) + take_of(choice.pitch)) % TAKES;
        improve(&mut links, reached, Link { cost, back: 0 });
        links
    };
    let mut table: Vec<Vec<Links>> = vec![current.iter().map(opened).collect()];
    let mut history: Vec<Vec<Vec<Links>>> = Vec::new();
    for (place, target) in later.iter().zip(later_targets) {
        let mut grown = Vec::with_capacity(current.len());
        for (b_index, b) in current.iter().enumerate() {
            let row = place.choices.iter().map(|c| {
                let added = move_cost(*b, *c, place.after_rest, *target) + own_cost(*c, *target);
                let mut links = UNREACHED;
                for (back, (a, row)) in earlier.iter().zip(&table).enumerate() {
                    let Some(before) = row.get(b_index) else { continue };
                    let turned = added + turn_cost(*a, *b, *c);
                    for (came, link) in before.iter().enumerate() {
                        if link.cost < i32::MAX {
                            let reached = (came + take_of(c.pitch)) % TAKES;
                            let cost = link.cost.saturating_add(turned);
                            improve(&mut links, reached, Link { cost, back });
                        }
                    }
                }
                links
            });
            grown.push(row.collect());
        }
        history.push(std::mem::replace(&mut table, grown));
        earlier = std::mem::replace(&mut current, place.choices.clone());
    }
    let mut ending: Option<Ending> = None;
    for (before, (a, row)) in earlier.iter().zip(&table).enumerate() {
        for (last, (b, links)) in current.iter().zip(row).enumerate() {
            let closing = closing_cost(*a, *b, opening);
            for (take, link) in links.iter().enumerate() {
                let cost = link.cost.saturating_add(closing);
                let reached = link.cost < i32::MAX && wanted(take);
                if reached && ending.as_ref().is_none_or(|best| cost < best.cost) {
                    ending = Some(Ending { cost, before, last, take });
                }
            }
        }
    }
    let Ending { cost, mut before, last: mut index, mut take } = ending?;
    history.push(table);
    let mut pitches = Vec::with_capacity(places.len());
    for (place, table) in places.iter().skip(1).zip(&history).rev() {
        let pitch = place.choices.get(index)?.pitch;
        pitches.push(pitch);
        let back = table.get(before)?.get(index)?.get(take)?.back;
        take = (take + TAKES - take_of(pitch)) % TAKES;
        index = before;
        before = back;
    }
    pitches.push(opening.pitch);
    pitches.reverse();
    Some((cost, pitches))
}

fn solve(places: &[Place], targets: &[Target], take: Option<usize>) -> Option<(i32, Vec<u8>)> {
    places
        .first()?
        .choices
        .iter()
        .filter_map(|opening| best_from(places, targets, *opening, take))
        .min_by_key(|(cost, _)| *cost)
}

fn nearest_shift(from: PitchClass, to: PitchClass) -> i16 {
    let up = i16::from(to.above(from));
    if up > 6 { up - 12 } else { up }
}

struct Figure {
    pitches: Vec<(usize, u8, PitchClass)>,
    mean: i16,
}

impl Figure {
    fn new(places: &[Place], solved: &[u8]) -> Option<Self> {
        let pitches: Vec<_> = places
            .iter()
            .zip(solved)
            .map(|(place, pitch)| (place.hit, *pitch, place.chord.root))
            .collect();
        let sum: i16 = pitches.iter().map(|(_, pitch, _)| i16::from(*pitch)).sum();
        let mean = sum.checked_div(i16::try_from(pitches.len()).ok()?)?;
        Some(Self { pitches, mean })
    }

    fn pitch(&self, hit: usize) -> i16 {
        self.pitches
            .iter()
            .find(|(index, _, _)| *index == hit)
            .map_or(self.mean, |(_, pitch, _)| i16::from(*pitch))
    }

    fn mirrored(&self, hit: usize) -> i16 {
        let position = self.pitches.iter().position(|(index, _, _)| *index == hit);
        position
            .and_then(|position| self.pitches.iter().rev().nth(position))
            .map_or(self.mean, |(_, pitch, _)| i16::from(*pitch))
    }

    fn root(&self, hit: usize) -> Option<PitchClass> {
        self.pitches.iter().find(|(index, _, _)| *index == hit).map(|(_, _, root)| *root)
    }
}

fn targets(places: &[Place], figure: &Figure, peak: Option<Peak>, mood: Mood) -> Vec<Target> {
    let cells = places.last().map_or(1, |place| place.cell + 1);
    let position = |index: usize, cell: u32| {
        let before = places.iter().take(index).filter(|place| place.cell == cell).count();
        let total = places.iter().filter(|place| place.cell == cell).count();
        let number = |n: usize| i16::try_from(n).unwrap_or(0);
        (number(before), number(total.saturating_sub(1).max(1)))
    };
    places
        .iter()
        .enumerate()
        .map(|(index, place)| {
            let stated = figure.pitch(place.hit);
            let (at, last) = position(index, place.cell);
            let shift = figure
                .root(place.hit)
                .map(|root| nearest_shift(root, place.chord.root))
                .filter(|shift| mood.sequence && shift.abs() <= LARGEST_SKIP)
                .unwrap_or(0);
            let heading = index
                .checked_sub(1)
                .and_then(|before| places.get(before))
                .filter(|before| before.cell == place.cell)
                .map_or(0, |before| stated - figure.pitch(before.hit));
            match section(place.cell, cells) {
                _ if place.cell == 0 => Target { pitch: stated, weight: 8, heading },
                Section::Statement => Target { pitch: stated + shift, weight: 4, heading },
                Section::Variation => {
                    let turned = if mood.invert { 2 * figure.mean - stated } else { stated };
                    let climb = peak
                        .map_or(2, |peak| if index < peak.place { 2 + 2 * at / last } else { 1 });
                    Target { pitch: turned + climb, weight: 3, heading: 0 }
                }
                Section::HalfClose => {
                    Target { pitch: figure.mirrored(place.hit), weight: 3, heading: 0 }
                }
                Section::Answer => {
                    let fall = 2 - 8 * at / last;
                    let pitch = i16::midpoint(stated, figure.mean) + fall;
                    Target { pitch, weight: 3, heading: 0 }
                }
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Merit {
    faults: i32,
    narrowness: i16,
}

fn narrowness(pitches: &[u8]) -> i16 {
    let bottom = pitches.iter().min().copied().unwrap_or(0);
    let top = pitches.iter().max().copied().unwrap_or(0);
    (WIDE_ENOUGH - interval(bottom, top)).max(0)
}

#[derive(Debug, Clone, Copy)]
struct Mood {
    sequence: bool,
    invert: bool,
}

impl Mood {
    fn draw(rng: &mut Rng) -> Self {
        Self { sequence: rng.below(2) == 0, invert: rng.below(2) == 0 }
    }
}

fn opening_cell(places: &[Place]) -> usize {
    let cell = places.first().map(|place| place.cell);
    places.iter().take_while(|place| Some(place.cell) == cell).count()
}

fn draft(
    places: &[Place],
    opening: &[Target],
    total: u32,
    peak: Option<Peak>,
    mood: Mood,
    take: Option<usize>,
) -> Option<(i32, Vec<u8>)> {
    let mut places = places.to_vec();
    if let Some(peak) = peak {
        keep_below(&mut places, peak);
    }
    let mut statement: Vec<Place> = places.iter().take(opening.len()).cloned().collect();
    anchor_ends_and_gaps(&mut statement, total);
    let (_, solved) = solve(&statement, opening, None)?;
    let figure = Figure::new(&statement, &solved)?;
    let targets = targets(&places, &figure, peak, mood);
    solve(&places, &targets, take)
}

fn leaves_leap_open(a: u8, b: u8, c: u8) -> bool {
    let (arrival, departure) = (interval(a, b), interval(b, c));
    let answered = is_step(departure) && departure.signum() != arrival.signum();
    arrival.abs() > LARGEST_SKIP && !answered
}

#[must_use]
pub fn melody(
    home: Key,
    spans: &[ChordSpan],
    motif: &Motif,
    range: Range,
    seed: u32,
) -> Option<Suggestion<Vec<MelodyNote>>> {
    let mut rng = Rng::new(seed);
    let total = span::length(spans);
    let mut places = places(home, spans, motif, range);
    anchor_ends_and_gaps(&mut places, total);
    favour_rest(&mut places, home);
    lead_home(&mut places, home);
    let peaks = peaks(&places, &mut rng);
    let mood = Mood::draw(&mut rng);
    let centre = i16::midpoint(i16::from(range.low), i16::from(range.high)) - 1;
    let peaks: Vec<Option<Peak>> =
        if peaks.is_empty() { vec![None] } else { peaks.into_iter().map(Some).collect() };
    let figure_length = opening_cell(&places);
    let openings: Vec<Vec<Target>> = (0..OPENINGS)
        .map(|retry| contour(seed.wrapping_add(retry * 3), figure_length, centre, &mut rng))
        .collect();
    let take = usize::try_from(seed).map_or(0, |seed| seed % TAKES);
    let mut tries = Vec::new();
    for take in [Some(take), None] {
        for opening in &openings {
            tries.extend(peaks.iter().map(|peak| (opening, *peak, take)));
        }
    }
    let mut best: Option<(Merit, Vec<u8>)> = None;
    let mut sound_drafts = 0;
    for (opening, peak, take) in tries {
        let faultless = best.as_ref().is_some_and(|(merit, _)| merit.faults == 0);
        if faultless && (take.is_none() || sound_drafts >= DRAFTS_FOR_WIDTH) {
            break;
        }
        let Some((cost, pitches)) = draft(&places, opening, total, peak, mood, take) else {
            continue;
        };
        let merit = Merit { faults: cost / FAULT, narrowness: narrowness(&pitches) };
        sound_drafts += usize::from(merit.faults == 0);
        let enough = merit == Merit { faults: 0, narrowness: 0 };
        if best.as_ref().is_none_or(|(previous, _)| merit < *previous) {
            best = Some((merit, pitches));
        }
        if enough {
            break;
        }
    }
    let (_, pitches) = best?;
    let notes = finish(home, spans, &places, &pitches);
    let reason = explain(home, spans, &places, &pitches)?;
    Some(Suggestion { value: notes, reason })
}

fn finish(home: Key, spans: &[ChordSpan], places: &[Place], pitches: &[u8]) -> Vec<MelodyNote> {
    let line: Vec<LineNote> = places
        .iter()
        .zip(pitches)
        .map(|(place, pitch)| LineNote {
            tick: place.tick,
            pitch: *pitch,
            gate: release(spans, place, *pitch),
        })
        .collect();
    let roles = roles(home, &line, spans);
    places
        .iter()
        .zip(&line)
        .zip(roles)
        .filter_map(|((place, note), analysis)| {
            Some(MelodyNote {
                tick: note.tick,
                gate: note.gate,
                velocity: place.velocity,
                pitch: note.pitch,
                strong: place.strong,
                role: analysis?.role,
            })
        })
        .collect()
}

fn release(spans: &[ChordSpan], place: &Place, pitch: u8) -> u32 {
    let Some((current, span)) = span::at(spans, place.tick) else { return place.gate };
    let until_change = span.end_tick - place.tick;
    let clashes = span::after(spans, current)
        .is_some_and(|(_, next)| !next.chord.contains(PitchClass::of(pitch)));
    if place.span == current && clashes { place.gate.min(until_change) } else { place.gate }
}

fn explain(home: Key, spans: &[ChordSpan], places: &[Place], pitches: &[u8]) -> Option<Reason> {
    let peak_index =
        pitches.iter().enumerate().max_by_key(|(_, pitch)| **pitch).map(|(index, _)| index)?;
    let peak = places.get(peak_index)?;
    let last = places.last()?;
    let note = |pitch: u8, chord| Term::Note { class: PitchClass::of(pitch), over: Some(chord) };
    let closing = *pitches.last()?;
    let values = [
        (Slot::First, Term::Chord(places.first()?.chord)),
        (Slot::Peak, note(*pitches.get(peak_index)?, peak.chord)),
        (Slot::Chord, Term::Chord(peak.chord)),
        (Slot::Final, note(closing, last.chord)),
        (Slot::Last, Term::Chord(last.chord)),
    ];
    if PitchClass::of(closing) == home.tonic && cadence::is_tonic(home, last.chord) {
        return Some(Reason::new(TextKey::MelodySketch, values));
    }
    let target = (Slot::Target, Term::Chord(spans.first()?.chord));
    Some(Reason::new(TextKey::MelodySketchOpen, values.into_iter().chain([target])))
}
