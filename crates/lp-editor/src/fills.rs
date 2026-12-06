use std::collections::BTreeMap;

use lp_model::{
    Clip, Condition, Pattern, Project, RowId, Step, StepCommand, StepDiv, TrackId, TrackKind,
};

use crate::content::Content;
use crate::protocol::Spice;
use crate::roles::{Role, rows_playing};

const LOUD: u8 = 70;
const GHOST: u8 = 32;
const ROLL_FROM: u8 = 40;
const ROLL_TO: u8 = 110;
const PICKUP: u8 = 64;
const LIFT: u8 = 84;
const BACKBEAT: u8 = 112;
const ROLL_RISE: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum DrumIdea {
    GhostNotes,
    HatRoll,
    DroppedKick,
    SnareFill,
    KickPickup,
    OpenHatLift,
    HalfTime,
}

impl DrumIdea {
    pub(crate) fn spice(self) -> Spice {
        match self {
            Self::GhostNotes | Self::KickPickup => Spice::Safe,
            Self::HatRoll | Self::SnareFill | Self::OpenHatLift => Spice::Warm,
            Self::DroppedKick => Spice::Bold,
            Self::HalfTime => Spice::Surprising,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DrumSlot {
    Kick,
    Snare,
    Hat,
    Open,
    Beats,
    Count,
    Grid,
    Roll,
    Pulse,
}

impl DrumSlot {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Snare => "snare",
            Self::Hat => "hat",
            Self::Open => "open",
            Self::Beats => "beats",
            Self::Count => "count",
            Self::Grid => "grid",
            Self::Roll => "roll",
            Self::Pulse => "pulse",
        }
    }
}

macro_rules! drum_texts {
    ($($key:ident $idea:ident [$($slot:ident),*],)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub(crate) enum DrumText {
            $($key,)*
        }

        impl DrumText {
            pub(crate) const ALL: &[Self] = &[$(Self::$key,)*];

            #[cfg(test)]
            pub(crate) fn slots(self) -> &'static [DrumSlot] {
                match self {
                    $(Self::$key => &[$(DrumSlot::$slot,)*],)*
                }
            }

            pub(crate) fn idea(self) -> DrumIdea {
                match self {
                    $(Self::$key => DrumIdea::$idea,)*
                }
            }
        }
    };
}

drum_texts! {
    GhostRunUp GhostNotes [Snare, Beats, Grid],
    GhostAnswer GhostNotes [Snare, Beats, Grid],
    GhostBoth GhostNotes [Snare, Beats, Grid],
    HatRollBeat HatRoll [Hat, Roll],
    HatRollTwo HatRoll [Hat, Roll],
    DroppedLastBeat DroppedKick [Kick, Count],
    DroppedHalf DroppedKick [Kick, Count],
    FillLastBeat SnareFill [Snare, Roll, Pulse],
    FillTurnaround SnareFill [Snare, Roll, Pulse],
    PickupSixteenth KickPickup [Kick, Roll],
    PickupOffBeat KickPickup [Kick, Pulse],
    OpenLift OpenHatLift [Open, Hat, Pulse],
    HalfTimeSnare HalfTime [Snare, Beats],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PutHit {
    pub(crate) row: RowId,
    pub(crate) step: u16,
    pub(crate) velocity: u8,
    pub(crate) fill: bool,
    pub(crate) retrig: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DrumDraft {
    pub(crate) text: DrumText,
    pub(crate) facts: Vec<(DrumSlot, String)>,
    pub(crate) put: Vec<PutHit>,
    pub(crate) remove: Vec<(RowId, u16)>,
}

impl DrumDraft {
    pub(crate) fn idea(&self) -> DrumIdea {
        self.text.idea()
    }

    pub(crate) fn fill(&self, template: &str) -> String {
        self.facts.iter().fold(template.to_owned(), |text, (slot, value)| {
            text.replace(&format!("{{{}}}", slot.name()), value)
        })
    }

    pub(crate) fn key(&self) -> u64 {
        let text = DrumText::ALL.iter().position(|known| *known == self.text);
        let mut bytes: Vec<u8> = vec![text.and_then(|at| u8::try_from(at).ok()).unwrap_or(u8::MAX)];
        for hit in &self.put {
            bytes.extend([hit.row.0, u8::from(hit.fill), hit.retrig.unwrap_or(1)]);
            bytes.extend(hit.step.to_le_bytes());
        }
        bytes.push(u8::MAX);
        for (row, step) in &self.remove {
            bytes.push(row.0);
            bytes.extend(step.to_le_bytes());
        }
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }
}

struct Row<'a> {
    id: RowId,
    name: &'a str,
    hits: &'a BTreeMap<u16, Step>,
}

impl Row<'_> {
    fn has(&self, step: u16) -> bool {
        self.hits.contains_key(&step)
    }

    fn loud(&self, step: u16) -> bool {
        self.hits.get(&step).is_some_and(|hit| hit.notes.iter().any(|note| note.velocity >= LOUD))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Units {
    step: u32,
    roll: StepDiv,
    pulse: StepDiv,
}

impl Units {
    fn of(grid: StepDiv) -> Self {
        let triplet = matches!(grid, StepDiv::EighthTriplet | StepDiv::SixteenthTriplet);
        let (roll, pulse) = if triplet {
            (StepDiv::SixteenthTriplet, StepDiv::EighthTriplet)
        } else {
            (StepDiv::Sixteenth, StepDiv::Eighth)
        };
        Self { step: u32::from(grid.ticks()), roll, pulse }
    }
}

struct Beat<'a> {
    steps: u16,
    bar: u32,
    groups: Vec<u32>,
    units: Units,
    words: [String; 3],
    rows: Vec<(Role, Row<'a>)>,
}

impl<'a> Beat<'a> {
    fn of(
        content: &Content,
        project: &'a Project,
        pattern: &Pattern,
        track: TrackId,
    ) -> Option<Self> {
        let clip: &Clip = project.clip(pattern.clips.get(track.index()).copied().flatten()?)?;
        let TrackKind::Kit { rows } = &project.track(track)?.kind else { return None };
        let bar = pattern.meter.bar_ticks();
        let units = Units::of(clip.step);
        let steps = u16::try_from(clip.steps_in(pattern)).ok()?;
        let lap = u32::from(steps) * units.step;
        if bar == 0 || !bar.is_multiple_of(units.step) || lap == 0 || !lap.is_multiple_of(bar) {
            return None;
        }
        let groups: Vec<u32> = pattern
            .meter
            .grouping
            .iter()
            .scan(0_u32, |at, group| {
                let start = *at;
                *at += u32::from(*group) * pattern.meter.beat_ticks();
                Some(start)
            })
            .collect();
        let words = [clip.step, units.roll, units.pulse].map(|unit| content.grid_word(unit));
        let roles = rows_playing(content, project, track);
        let kit_rows = rows.iter().zip(&clip.lanes).zip(roles).enumerate();
        let rows = kit_rows
            .filter_map(|(index, ((row, hits), role))| {
                let id = RowId::from_index(index)?;
                Some((role, Row { id, name: row.name.as_str(), hits }))
            })
            .collect();
        Some(Self { steps, bar, groups, units, words, rows })
    }

    fn row(&self, wanted: &[Role]) -> Option<&Row<'a>> {
        wanted.iter().find_map(|role| {
            self.rows.iter().find(|(played, _)| played == role).map(|(_, row)| row)
        })
    }

    fn tick(&self, step: u16) -> u32 {
        u32::from(step) * self.units.step
    }

    fn lap(&self) -> u32 {
        self.tick(self.steps)
    }

    fn step_at(&self, tick: u32) -> Option<u16> {
        let fits = tick.is_multiple_of(self.units.step) && tick < self.lap();
        fits.then(|| u16::try_from(tick / self.units.step).ok()).flatten()
    }

    fn first_step_from(&self, tick: u32) -> u16 {
        u16::try_from(tick.div_ceil(self.units.step)).unwrap_or(u16::MAX)
    }

    fn on_beat(&self, step: u16) -> bool {
        self.groups.contains(&(self.tick(step) % self.bar))
    }

    fn beat_number(&self, step: u16) -> Option<usize> {
        let within = self.tick(step) % self.bar;
        self.groups.iter().position(|group| *group == within).map(|index| index + 1)
    }

    fn last_beats(&self, count: usize) -> Option<u32> {
        let from = self.groups.len().checked_sub(count)?;
        Some(self.lap() - self.bar + self.groups.get(from)?)
    }

    fn next_beat_after(&self, step: u16) -> u32 {
        let tick = self.tick(step);
        let bar_start = tick - tick % self.bar;
        let within = self.groups.iter().find(|group| **group > tick % self.bar);
        within.map_or(bar_start + self.bar, |group| bar_start + group)
    }

    fn backbeat(&self, snare: &Row) -> Vec<u16> {
        (0..self.steps)
            .filter(|step| !self.tick(*step).is_multiple_of(self.bar) && self.on_beat(*step))
            .filter(|step| snare.loud(*step))
            .collect()
    }

    fn beats_named(&self, steps: &[u16]) -> String {
        let mut numbers: Vec<usize> =
            steps.iter().filter_map(|step| self.beat_number(*step)).collect();
        numbers.sort_unstable();
        numbers.dedup();
        let words: Vec<String> = numbers.iter().map(ToString::to_string).collect();
        words.join(" & ")
    }

    fn word(&self, slot: DrumSlot) -> (DrumSlot, String) {
        let [grid, roll, pulse] = &self.words;
        let word = match slot {
            DrumSlot::Roll => roll,
            DrumSlot::Pulse => pulse,
            _ => grid,
        };
        (slot, word.clone())
    }

    fn every(&self, unit: StepDiv, from: u32, to: u32) -> Vec<Strike> {
        let unit_ticks = u32::from(unit.ticks());
        if unit_ticks >= self.units.step {
            let gap = usize::try_from(unit_ticks / self.units.step).unwrap_or(1).max(1);
            let first = self.first_step_from(from);
            let last = self.first_step_from(to);
            (first..last).step_by(gap).map(|step| Strike { step, retrig: None }).collect()
        } else {
            let strikes = u8::try_from(self.units.step / unit_ticks.max(1)).ok();
            (self.first_step_from(from)..self.first_step_from(to))
                .map(|step| Strike { step, retrig: strikes })
                .collect()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Strike {
    step: u16,
    retrig: Option<u8>,
}

fn ramp(count: usize, index: usize) -> u8 {
    let span = u32::from(ROLL_TO - ROLL_FROM);
    let steps = u32::try_from(count.saturating_sub(1).max(1)).unwrap_or(1);
    let at = u32::try_from(index).unwrap_or(0);
    ROLL_FROM + u8::try_from(span * at / steps).unwrap_or(0)
}

fn adds(
    row: &Row,
    strikes: impl IntoIterator<Item = Strike>,
    velocity: impl Fn(usize) -> u8,
    fill: bool,
) -> Vec<PutHit> {
    let strikes: Vec<Strike> = strikes.into_iter().collect();
    strikes
        .iter()
        .enumerate()
        .filter(|(_, strike)| !row.has(strike.step))
        .map(|(index, strike)| PutHit {
            row: row.id,
            step: strike.step,
            velocity: velocity(index),
            fill,
            retrig: strike.retrig,
        })
        .collect()
}

fn plain(steps: impl IntoIterator<Item = u16>) -> impl Iterator<Item = Strike> {
    steps.into_iter().map(|step| Strike { step, retrig: None })
}

fn draft(
    text: DrumText,
    facts: Vec<(DrumSlot, String)>,
    put: Vec<PutHit>,
    remove: Vec<(RowId, u16)>,
) -> Option<DrumDraft> {
    (!put.is_empty() || !remove.is_empty()).then_some(DrumDraft { text, facts, put, remove })
}

fn ghosts(beat: &Beat) -> Vec<DrumDraft> {
    let Some(snare) = beat.row(&[Role::Snare, Role::Clap]) else { return Vec::new() };
    let backbeat = beat.backbeat(snare);
    if backbeat.is_empty() {
        return Vec::new();
    }
    let facts = vec![
        (DrumSlot::Snare, snare.name.to_owned()),
        (DrumSlot::Beats, beat.beats_named(&backbeat)),
        beat.word(DrumSlot::Grid),
    ];
    let off_the_beat = |step: &u16| *step < beat.steps && !beat.on_beat(*step);
    let run_up: Vec<u16> =
        backbeat.iter().filter_map(|step| step.checked_sub(1)).filter(off_the_beat).collect();
    let answer: Vec<u16> = backbeat
        .iter()
        .filter_map(|step| beat.first_step_from(beat.next_beat_after(*step)).checked_sub(1))
        .filter(|step| !backbeat.contains(step) && !run_up.contains(step))
        .filter(off_the_beat)
        .collect();
    let both: Vec<u16> = run_up.iter().chain(&answer).copied().collect();
    [(DrumText::GhostRunUp, run_up), (DrumText::GhostAnswer, answer), (DrumText::GhostBoth, both)]
        .into_iter()
        .filter_map(|(text, steps)| {
            draft(text, facts.clone(), adds(snare, plain(steps), |_| GHOST, false), Vec::new())
        })
        .collect()
}

fn roll(row: &Row, strikes: Vec<Strike>) -> Vec<PutHit> {
    let count = strikes.len();
    adds(row, strikes, |index| ramp(count, index), true)
}

fn hat_rolls(beat: &Beat) -> Vec<DrumDraft> {
    let Some(hat) = beat.row(&[Role::ClosedHat, Role::OpenHat]) else { return Vec::new() };
    let facts = vec![(DrumSlot::Hat, hat.name.to_owned()), beat.word(DrumSlot::Roll)];
    let groups = beat.groups.len();
    [(DrumText::HatRollBeat, 1), (DrumText::HatRollTwo, 2)]
        .into_iter()
        .filter(|(_, beats)| *beats < groups || *beats == 1)
        .filter_map(|(text, beats)| {
            let from = beat.last_beats(beats)?;
            let strikes = beat.every(beat.units.roll, from, beat.lap());
            draft(text, facts.clone(), roll(hat, strikes), Vec::new())
        })
        .collect()
}

fn snare_fills(beat: &Beat) -> Vec<DrumDraft> {
    let Some(snare) = beat.row(&[Role::Snare, Role::Clap]) else { return Vec::new() };
    let facts = vec![
        (DrumSlot::Snare, snare.name.to_owned()),
        beat.word(DrumSlot::Roll),
        beat.word(DrumSlot::Pulse),
    ];
    let end = beat.lap();
    let last = beat.last_beats(1).map(|from| roll(snare, beat.every(beat.units.roll, from, end)));
    let turnaround = beat.last_beats(2).zip(beat.last_beats(1)).map(|(two, one)| {
        let mut strikes = beat.every(beat.units.pulse, two, one);
        strikes.extend(beat.every(beat.units.roll, one, end));
        roll(snare, strikes)
    });
    [(DrumText::FillLastBeat, last), (DrumText::FillTurnaround, turnaround)]
        .into_iter()
        .filter_map(|(text, put)| draft(text, facts.clone(), put?, Vec::new()))
        .collect()
}

fn dropped_kicks(beat: &Beat) -> Vec<DrumDraft> {
    let Some(kick) = beat.row(&[Role::Kick]) else { return Vec::new() };
    let half = beat.groups.len().div_ceil(2);
    [(DrumText::DroppedLastBeat, 1), (DrumText::DroppedHalf, half)]
        .into_iter()
        .filter(|(text, beats)| *text == DrumText::DroppedLastBeat || *beats > 1)
        .filter_map(|(text, beats)| {
            let from = beat.first_step_from(beat.last_beats(beats)?);
            let removed: Vec<(RowId, u16)> = (from..beat.steps)
                .filter(|step| kick.has(*step))
                .map(|step| (kick.id, step))
                .collect();
            let facts = vec![
                (DrumSlot::Kick, kick.name.to_owned()),
                (DrumSlot::Count, removed.len().to_string()),
            ];
            draft(text, facts, Vec::new(), removed)
        })
        .collect()
}

fn pickups(beat: &Beat) -> Vec<DrumDraft> {
    let Some(kick) = beat.row(&[Role::Kick]) else { return Vec::new() };
    if !kick.has(0) {
        return Vec::new();
    }
    let unit = |slot: DrumSlot, div: StepDiv| (slot, div);
    [
        (DrumText::PickupSixteenth, unit(DrumSlot::Roll, beat.units.roll)),
        (DrumText::PickupOffBeat, unit(DrumSlot::Pulse, beat.units.pulse)),
    ]
    .into_iter()
    .filter_map(|(text, (slot, div))| {
        let step = beat.step_at(beat.lap().checked_sub(u32::from(div.ticks()))?)?;
        let facts = vec![(DrumSlot::Kick, kick.name.to_owned()), beat.word(slot)];
        draft(text, facts, adds(kick, plain([step]), |_| PICKUP, false), Vec::new())
    })
    .collect()
}

fn lifts(beat: &Beat) -> Vec<DrumDraft> {
    let (Some(open), Some(hat)) = (beat.row(&[Role::OpenHat]), beat.row(&[Role::ClosedHat])) else {
        return Vec::new();
    };
    let pulse = u32::from(beat.units.pulse.ticks());
    let Some(step) = beat.lap().checked_sub(pulse).and_then(|tick| beat.step_at(tick)) else {
        return Vec::new();
    };
    let facts = vec![
        (DrumSlot::Open, open.name.to_owned()),
        (DrumSlot::Hat, hat.name.to_owned()),
        beat.word(DrumSlot::Pulse),
    ];
    draft(DrumText::OpenLift, facts, adds(open, plain([step]), |_| LIFT, false), Vec::new())
        .into_iter()
        .collect()
}

fn half_time(beat: &Beat) -> Vec<DrumDraft> {
    let Some(snare) = beat.row(&[Role::Snare, Role::Clap]) else { return Vec::new() };
    let even = beat.groups.len().is_multiple_of(2);
    let middle = beat.groups.get(beat.groups.len() / 2).copied();
    let (true, Some(middle)) = (even, middle) else { return Vec::new() };
    let backbeat = beat.backbeat(snare);
    let moved: Vec<u16> =
        backbeat.iter().copied().filter(|step| beat.tick(*step) % beat.bar != middle).collect();
    if moved.is_empty() {
        return Vec::new();
    }
    let bars = beat.lap() / beat.bar;
    let landing = (0..bars).filter_map(|bar| beat.step_at(bar * beat.bar + middle));
    let facts = vec![
        (DrumSlot::Snare, snare.name.to_owned()),
        (DrumSlot::Beats, beat.beats_named(&backbeat)),
    ];
    let remove = moved.iter().map(|step| (snare.id, *step)).collect();
    draft(DrumText::HalfTimeSnare, facts, adds(snare, plain(landing), |_| BACKBEAT, false), remove)
        .into_iter()
        .collect()
}

pub(crate) fn ideas(
    content: &Content,
    project: &Project,
    pattern: &Pattern,
    track: TrackId,
) -> Vec<DrumDraft> {
    let Some(beat) = Beat::of(content, project, pattern, track) else { return Vec::new() };
    if beat.rows.iter().all(|(_, row)| row.hits.is_empty()) {
        return Vec::new();
    }
    [ghosts, hat_rolls, dropped_kicks, snare_fills, pickups, lifts, half_time]
        .iter()
        .flat_map(|idea| idea(&beat))
        .collect()
}

pub(crate) fn condition(hit: PutHit) -> Condition {
    if hit.fill { Condition::Fill } else { Condition::Always }
}

pub(crate) fn commands(hit: PutHit) -> Vec<StepCommand> {
    hit.retrig
        .map(|count| StepCommand::Retrig { count, velocity_ramp: ROLL_RISE })
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use lp_model::{ClipId, Meter, Note};

    use super::*;
    use crate::content::drum_text;

    const KICK: usize = 0;
    const SNARE: usize = 1;
    const HAT: usize = 3;

    struct Case {
        meter: Meter,
        grid: StepDiv,
        bars: u8,
    }

    fn case(numerator: u8, denominator: u8, grouping: &[u8], grid: StepDiv) -> Case {
        let meter = Meter { numerator, denominator, grouping: grouping.to_vec() };
        Case { meter, grid, bars: 2 }
    }

    fn cases() -> Vec<Case> {
        vec![
            case(4, 4, &[1, 1, 1, 1], StepDiv::Sixteenth),
            case(12, 8, &[3, 3, 3, 3], StepDiv::Sixteenth),
            case(12, 8, &[3, 3, 3, 3], StepDiv::Eighth),
            case(2, 4, &[1, 1], StepDiv::Sixteenth),
            case(6, 8, &[3, 3], StepDiv::Eighth),
            case(6, 8, &[3, 3], StepDiv::Sixteenth),
            case(4, 4, &[1, 1, 1, 1], StepDiv::SixteenthTriplet),
            case(4, 4, &[1, 1, 1, 1], StepDiv::EighthTriplet),
            case(7, 8, &[2, 2, 3], StepDiv::Sixteenth),
            case(3, 4, &[1, 1, 1], StepDiv::ThirtySecond),
        ]
    }

    fn hit(velocity: u8) -> Step {
        Step::new(vec![Note { pitch: 36, velocity, gate_ticks: 60, offset_ticks: 0 }])
    }

    fn group_ticks(meter: &Meter) -> Vec<u32> {
        let mut at = 0;
        meter
            .grouping
            .iter()
            .map(|group| {
                let start = at;
                at += u32::from(*group) * meter.beat_ticks();
                start
            })
            .collect()
    }

    fn song_in(case: &Case) -> (Content, Project) {
        let content = Content::load();
        let mut song = content.new_song();
        let rows = rows_playing(&content, &song, TrackId(0)).len();
        let ticks = u32::from(case.grid.ticks());
        let bar = case.meter.bar_ticks();
        let steps = bar / ticks * u32::from(case.bars);
        let at = |tick: u32| u16::try_from(tick / ticks).expect("a step");
        let mut lanes = vec![BTreeMap::new(); rows];
        for start in (0..u32::from(case.bars)).map(|number| number * bar) {
            lanes[KICK].insert(at(start), hit(120));
            for group in group_ticks(&case.meter).into_iter().skip(1) {
                lanes[SNARE].insert(at(start + group), hit(110));
            }
        }
        for start in (0..steps * ticks).step_by(usize::try_from(bar).expect("a bar")) {
            for group in group_ticks(&case.meter) {
                lanes[HAT].insert(at(start + group), hit(80));
            }
        }
        let clip = ClipId::from_index(song.clips.len()).expect("a clip id");
        song.clips.push(Arc::new(Clip { step: case.grid, length: None, lanes }));
        let pattern = Arc::make_mut(&mut song.patterns[0]);
        pattern.meter = case.meter.clone();
        pattern.bars = case.bars;
        pattern.clips[0] = Some(clip);
        (content, song)
    }

    fn named(case: &Case) -> String {
        format!("{}/{} on {:?}", case.meter.numerator, case.meter.denominator, case.grid)
    }

    #[test]
    fn breaks_and_fills_follow_the_meter_and_grid_of_the_beat() {
        for case in cases() {
            let (content, song) = song_in(&case);
            let ticks = u32::from(case.grid.ticks());
            let bar = case.meter.bar_ticks();
            let lap = bar * u32::from(case.bars);
            let groups = group_ticks(&case.meter);
            let last_group = lap - bar + groups.last().copied().unwrap_or(0);
            let drafts = ideas(&content, &song, &song.patterns[0], TrackId(0));
            let name = named(&case);
            let kinds: Vec<DrumIdea> = drafts.iter().map(DrumDraft::idea).collect();
            for wanted in [DrumIdea::GhostNotes, DrumIdea::HatRoll, DrumIdea::SnareFill] {
                assert!(kinds.contains(&wanted), "{name}: no {wanted:?} in {kinds:?}");
            }
            let coarse = ticks > u32::from(StepDiv::Sixteenth.ticks());
            for draft in &drafts {
                let reason = draft.fill(drum_text(draft.text));
                assert!(!reason.contains('{') && !reason.is_empty(), "{name}: {reason}");
                let at = |hit: &PutHit| u32::from(hit.step) * ticks;
                match draft.idea() {
                    DrumIdea::GhostNotes => {
                        for hit in &draft.put {
                            assert!(hit.velocity < 50, "{name}: {hit:?}");
                            assert!(!groups.contains(&(at(hit) % bar)), "{name}: ghost on a beat");
                        }
                    }
                    DrumIdea::HatRoll | DrumIdea::SnareFill => {
                        let walked = draft.text == DrumText::FillTurnaround;
                        for hit in &draft.put {
                            assert!(hit.fill && at(hit) >= lap - bar, "{name}: {hit:?}");
                            let fast = !walked || at(hit) >= last_group;
                            assert_eq!(hit.retrig.is_some(), coarse && fast, "{name}: {hit:?}");
                        }
                        let rolled = draft.put.iter().filter(|hit| at(hit) >= last_group);
                        assert!(rolled.count() > 0, "{name}: nothing in the last beat");
                    }
                    DrumIdea::DroppedKick => {
                        for (row, step) in &draft.remove {
                            assert_eq!(row.index(), KICK);
                            assert!(u32::from(*step) * ticks >= lap - bar, "{name}");
                        }
                    }
                    DrumIdea::KickPickup | DrumIdea::OpenHatLift | DrumIdea::HalfTime => {}
                }
            }
        }
    }

    #[test]
    fn a_roll_on_an_eighth_grid_strikes_each_step_twice_to_reach_sixteenths() {
        let (content, song) = song_in(&case(12, 8, &[3, 3, 3, 3], StepDiv::Eighth));
        let drafts = ideas(&content, &song, &song.patterns[0], TrackId(0));
        let roll = drafts.iter().find(|draft| draft.text == DrumText::HatRollBeat).expect("a roll");
        let struck: Vec<(u16, Option<u8>)> =
            roll.put.iter().map(|hit| (hit.step, hit.retrig)).collect();
        assert_eq!(struck, [(22, Some(2)), (23, Some(2))], "21 already holds the hat");
        let commands = commands(roll.put[0]);
        assert_eq!(commands, [StepCommand::Retrig { count: 2, velocity_ramp: ROLL_RISE }]);
    }

    #[test]
    fn a_roll_on_a_sixteenth_grid_plays_every_step_of_the_last_beat() {
        let (content, song) = song_in(&case(12, 8, &[3, 3, 3, 3], StepDiv::Sixteenth));
        let drafts = ideas(&content, &song, &song.patterns[0], TrackId(0));
        let roll =
            drafts.iter().find(|draft| draft.text == DrumText::FillLastBeat).expect("a fill");
        let steps: Vec<u16> = roll.put.iter().map(|hit| hit.step).collect();
        assert_eq!(steps, [43, 44, 45, 46, 47], "42 already holds the snare");
        assert!(roll.fill(drum_text(roll.text)).contains("every sixteenth"));
    }

    #[test]
    fn half_time_lands_in_the_middle_of_a_twelve_eight_bar() {
        let (content, song) = song_in(&case(12, 8, &[3, 3, 3, 3], StepDiv::Sixteenth));
        let drafts = ideas(&content, &song, &song.patterns[0], TrackId(0));
        let half = drafts.iter().find(|draft| draft.idea() == DrumIdea::HalfTime).expect("half");
        let removed: Vec<u16> = half.remove.iter().map(|(_, step)| *step).collect();
        assert_eq!(removed, [6, 18, 30, 42]);
        let put: Vec<u16> = half.put.iter().map(|hit| hit.step).collect();
        assert_eq!(put, Vec::<u16>::new(), "the middle of each bar already holds the snare");
        assert!(half.fill(drum_text(half.text)).contains("beat 2 & 3 & 4"));
    }

    #[test]
    fn a_bar_of_two_offers_the_dropped_kick_once() {
        let (content, mut song) = song_in(&case(2, 4, &[1, 1], StepDiv::Sixteenth));
        let clip = song.patterns[0].clips[0].expect("a beat");
        Arc::make_mut(&mut song.clips[clip.index()]).lanes[KICK].insert(12, hit(100));
        let drafts = ideas(&content, &song, &song.patterns[0], TrackId(0));
        let dropped = drafts.iter().filter(|draft| draft.idea() == DrumIdea::DroppedKick);
        assert_eq!(dropped.count(), 1, "the last beat is also the second half of the bar");
        let rolls = drafts.iter().filter(|draft| draft.idea() == DrumIdea::HatRoll);
        assert_eq!(rolls.count(), 1, "a roll through both beats would be the whole bar");
    }

    #[test]
    fn pickups_sit_one_unit_before_the_downbeat_in_units_the_grid_holds() {
        let pickups = |grid| {
            let (content, song) = song_in(&case(12, 8, &[3, 3, 3, 3], grid));
            ideas(&content, &song, &song.patterns[0], TrackId(0))
                .iter()
                .filter(|draft| draft.idea() == DrumIdea::KickPickup)
                .flat_map(|draft| draft.put.iter().map(|hit| hit.step))
                .collect::<Vec<u16>>()
        };
        assert_eq!(pickups(StepDiv::SixteenthTriplet), [71, 70]);
        assert_eq!(pickups(StepDiv::Eighth), [23], "an eighth grid holds no sixteenth");
    }
}
