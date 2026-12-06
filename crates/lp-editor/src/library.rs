use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use lp_model::{Key, Meter, StepDiv, Swing, limits};
use lp_theory::text::{Entry, Reason, TextKey};
use serde::Deserialize;

use crate::protocol::{TemplateId, TermView};
use crate::roles::Role;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LoopKind {
    Basic,
    Variation,
    Groove,
    Fill,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum NudgeFile {
    Every(i16),
    Cycle(Vec<i16>),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RetrigFile {
    bar: usize,
    step: usize,
    count: u8,
    ramp: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LaneFile {
    role: Role,
    bars: Vec<String>,
    nudge: Option<NudgeFile>,
    #[serde(default)]
    retrig: Vec<RetrigFile>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateFile {
    id: String,
    name: String,
    kind: LoopKind,
    meter: Option<Meter>,
    grid: Option<StepDiv>,
    swing: Option<Swing>,
    why: String,
    lane: Vec<LaneFile>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BankFile {
    genre: String,
    name: String,
    tempo_range_cbpm: [u32; 2],
    meter: Meter,
    grid: StepDiv,
    swing: Swing,
    pattern: Vec<TemplateFile>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Retrig {
    pub(crate) count: u8,
    pub(crate) ramp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hit {
    pub(crate) step: u16,
    pub(crate) velocity: u8,
    pub(crate) offset_ticks: i16,
    pub(crate) retrig: Option<Retrig>,
}

#[derive(Debug, Clone)]
pub(crate) struct Lane {
    pub(crate) role: Role,
    pub(crate) hits: Vec<Hit>,
}

#[derive(Debug, Clone)]
pub(crate) struct PatternTemplate {
    pub(crate) id: TemplateId,
    pub(crate) genre: String,
    pub(crate) name: String,
    pub(crate) kind: LoopKind,
    pub(crate) tempo_range_cbpm: [u32; 2],
    pub(crate) meter: Meter,
    pub(crate) grid: StepDiv,
    pub(crate) swing: Swing,
    pub(crate) steps: u16,
    pub(crate) lanes: Vec<Lane>,
    pub(crate) why: String,
}

const QUIETEST: u32 = 14;

impl NudgeFile {
    fn at(&self, step: usize) -> i16 {
        match self {
            Self::Every(ticks) => *ticks,
            Self::Cycle(ticks) => ticks.get(step % ticks.len().max(1)).copied().unwrap_or(0),
        }
    }

    fn fits(&self, grid: StepDiv) -> bool {
        let within = |ticks: &i16| ticks.unsigned_abs() <= grid.ticks() / 2;
        match self {
            Self::Every(ticks) => within(ticks),
            Self::Cycle(ticks) => !ticks.is_empty() && ticks.iter().all(within),
        }
    }
}

impl RetrigFile {
    fn retrig(&self) -> Result<Retrig, String> {
        let count_ok = (2..=limits::RETRIG_HITS).contains(&self.count);
        if count_ok && (-1.0..=1.0).contains(&self.ramp) {
            Ok(Retrig { count: self.count, ramp: self.ramp })
        } else {
            Err(format!("{} hits with a ramp of {} is not a retrigger", self.count, self.ramp))
        }
    }

    fn step(&self, steps_per_bar: usize) -> Option<usize> {
        let within = (1..=steps_per_bar).contains(&self.step);
        (within && self.bar > 0).then(|| (self.bar - 1) * steps_per_bar + self.step - 1)
    }
}

fn hits(lane: &LaneFile, grid: StepDiv, steps_per_bar: usize) -> Result<Vec<Hit>, String> {
    if lane.nudge.as_ref().is_some_and(|nudge| !nudge.fits(grid)) {
        return Err(format!("a nudge of {:?} is more than half a step", lane.nudge));
    }
    let mut hits = Vec::new();
    for (bar, text) in lane.bars.iter().enumerate() {
        if text.chars().count() != steps_per_bar {
            return Err(format!("a bar of {steps_per_bar} steps is written {text:?}"));
        }
        for (position, mark) in text.chars().enumerate() {
            let at = bar * steps_per_bar + position;
            let step = u16::try_from(at).map_err(|e| e.to_string())?;
            match mark.to_digit(10) {
                Some(level @ 1..=9) => {
                    let velocity = u8::try_from(level * QUIETEST).map_err(|e| e.to_string())?;
                    let offset_ticks = lane.nudge.as_ref().map_or(0, |nudge| nudge.at(at));
                    hits.push(Hit { step, velocity, offset_ticks, retrig: None });
                }
                None if mark == '.' => {}
                _ => return Err(format!("{mark:?} is not a hit")),
            }
        }
    }
    for roll in &lane.retrig {
        let step = roll.step(steps_per_bar).and_then(|at| u16::try_from(at).ok());
        let struck = hits.iter_mut().find(|hit| Some(hit.step) == step);
        let struck = struck.ok_or_else(|| {
            format!("bar {} step {} has no hit to strike again", roll.bar, roll.step)
        })?;
        struck.retrig = Some(roll.retrig()?);
    }
    Ok(hits)
}

fn template(bank: &BankFile, file: &TemplateFile) -> Result<PatternTemplate, String> {
    let grid = file.grid.unwrap_or(bank.grid);
    let meter = file.meter.as_ref().unwrap_or(&bank.meter);
    if !lp_theory::meter::presets().contains(meter) {
        return Err(format!("{} is in a meter the app does not name", file.id));
    }
    let steps_per_bar = meter
        .steps_per_bar(grid)
        .and_then(|steps| usize::try_from(steps).ok())
        .ok_or_else(|| format!("{} does not divide a bar into its grid", file.id))?;
    let bars = file.lane.first().map_or(0, |lane| lane.bars.len());
    if bars == 0 || file.lane.iter().any(|lane| lane.bars.len() != bars) {
        return Err(format!("{} has lanes of different lengths", file.id));
    }
    if bars * steps_per_bar > usize::from(limits::STEPS) {
        return Err(format!("{} is longer than a clip can be", file.id));
    }
    if file.why.trim().is_empty() {
        return Err(format!("{} does not say why it works", file.id));
    }
    let lanes = file
        .lane
        .iter()
        .map(|lane| Ok(Lane { role: lane.role, hits: hits(lane, grid, steps_per_bar)? }))
        .collect::<Result<_, String>>()?;
    Ok(PatternTemplate {
        id: TemplateId(format!("{}/{}", bank.genre, file.id)),
        genre: bank.name.clone(),
        name: file.name.clone(),
        kind: file.kind,
        tempo_range_cbpm: bank.tempo_range_cbpm,
        meter: meter.clone(),
        grid,
        swing: file.swing.unwrap_or(bank.swing),
        steps: u16::try_from(bars * steps_per_bar).map_err(|e| e.to_string())?,
        lanes,
        why: file.why.clone(),
    })
}

fn check_tempos([slowest, fastest]: [u32; 2]) -> Result<(), String> {
    let known = limits::TEMPO_MIN..=limits::TEMPO_MAX;
    if slowest <= fastest && known.contains(&slowest) && known.contains(&fastest) {
        Ok(())
    } else {
        Err(format!("{slowest} to {fastest} is not a tempo range"))
    }
}

pub(crate) fn check_unique<T: Ord + Debug>(ids: impl Iterator<Item = T>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if let Some(again) = seen.replace(id) {
            return Err(format!("{again:?} is used twice"));
        }
    }
    Ok(())
}

pub(crate) fn bank(text: &str) -> Result<Vec<PatternTemplate>, String> {
    let file: BankFile = toml::from_str(text).map_err(|error| error.to_string())?;
    check_tempos(file.tempo_range_cbpm)?;
    let swings = file.pattern.iter().filter_map(|pattern| pattern.swing).chain([file.swing]);
    if !swings.into_iter().all(Swing::is_valid) {
        return Err(format!("{} has an invalid meter or swing", file.genre));
    }
    file.pattern.iter().map(|pattern| template(&file, pattern)).collect()
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct GridWords {
    eighth: String,
    eighth_triplet: String,
    sixteenth: String,
    sixteenth_triplet: String,
    thirty_second: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopText {
    basic: String,
    variation: String,
    groove: String,
    fill: String,
    elsewhere: String,
    replaces: String,
    replaced: String,
    grid: GridWords,
    meters: BTreeMap<String, String>,
}

fn meter_key(meter: &Meter) -> String {
    format!("{}/{}", meter.numerator, meter.denominator)
}

impl LoopText {
    pub(crate) fn kind(&self, kind: LoopKind) -> &str {
        match kind {
            LoopKind::Basic => &self.basic,
            LoopKind::Variation => &self.variation,
            LoopKind::Groove => &self.groove,
            LoopKind::Fill => &self.fill,
        }
    }

    pub(crate) fn grid(&self, grid: StepDiv) -> &str {
        match grid {
            StepDiv::Eighth => &self.grid.eighth,
            StepDiv::EighthTriplet => &self.grid.eighth_triplet,
            StepDiv::Sixteenth => &self.grid.sixteenth,
            StepDiv::SixteenthTriplet => &self.grid.sixteenth_triplet,
            StepDiv::ThirtySecond => &self.grid.thirty_second,
        }
    }

    pub(crate) fn meter(&self, meter: &Meter) -> &str {
        self.meters.get(&meter_key(meter)).map_or("", String::as_str)
    }

    pub(crate) fn elsewhere(&self) -> &str {
        &self.elsewhere
    }

    pub(crate) fn replaces(&self) -> &str {
        &self.replaces
    }

    pub(crate) fn replaced(&self) -> &str {
        &self.replaced
    }

    pub(crate) fn is_complete(&self) -> bool {
        let grids = [
            StepDiv::Eighth,
            StepDiv::EighthTriplet,
            StepDiv::Sixteenth,
            StepDiv::SixteenthTriplet,
            StepDiv::ThirtySecond,
        ]
        .map(|grid| self.grid(grid));
        let meters = lp_theory::meter::presets();
        let named = meters.iter().map(|meter| self.meter(meter));
        let kinds = [
            &self.basic,
            &self.variation,
            &self.groove,
            &self.fill,
            &self.elsewhere,
            &self.replaces,
            &self.replaced,
        ];
        let texts = kinds.into_iter().map(String::as_str).chain(grids).chain(named);
        let known = |key: &String| meters.iter().any(|meter| meter_key(meter) == *key);
        !texts.into_iter().any(|text| text.trim().is_empty()) && self.meters.keys().all(known)
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct TheoryText(BTreeMap<TextKey, Entry>);

impl TheoryText {
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let entries: BTreeMap<TextKey, Entry> =
            toml::from_str(text).map_err(|error| error.to_string())?;
        match TextKey::ALL.into_iter().find(|key| !entries.contains_key(key)) {
            Some(missing) => Err(format!("no text for {missing:?}")),
            None => Ok(Self(entries)),
        }
    }

    pub(crate) fn fill(&self, reason: &Reason, key: Key) -> String {
        self.0.get(&reason.key).map_or_else(String::new, |entry| reason.fill(&entry.text, key))
    }

    pub(crate) fn term(&self, reason: &Reason, key: Key) -> TermView {
        let name = self.0.get(&reason.key).and_then(|entry| entry.name.clone());
        TermView { name: name.unwrap_or_default(), text: self.fill(reason, key) }
    }
}

#[cfg(test)]
mod tests {
    use lp_model::StepDiv;

    use super::*;

    const BANK: &str = r#"
genre = "g"
name = "G"
tempo_range_cbpm = [9000, 10000]
meter = { numerator = 4, denominator = 4, grouping = [1, 1, 1, 1] }
grid = "sixteenth"
swing = { interval = "sixteenth", delay_ticks = 10 }
[[pattern]]
id = "a"
name = "A"
kind = "basic"
why = "Because."
[[pattern.lane]]
role = "kick"
bars = ["9...5...9......."]
"#;

    #[test]
    fn a_loop_is_read_step_by_step() {
        let loops = bank(BANK).expect("a bank");
        let hits: Vec<(u16, u8)> =
            loops[0].lanes[0].hits.iter().map(|hit| (hit.step, hit.velocity)).collect();
        assert_eq!(hits, [(0, 126), (4, 70), (8, 126)]);
        assert_eq!((loops[0].steps, loops[0].id.0.as_str()), (16, "g/a"));
    }

    const TWELVE_EIGHT: &str = r#"
genre = "g"
name = "G"
tempo_range_cbpm = [9000, 10000]
meter = { numerator = 12, denominator = 8, grouping = [3, 3, 3, 3] }
grid = "eighth"
swing = { interval = "sixteenth", delay_ticks = 0 }
[[pattern]]
id = "bell"
name = "Bell"
kind = "basic"
why = "Because."
[[pattern.lane]]
role = "percussion"
bars = ["9.7.79.7.7.7"]
nudge = [0, 12, -12]
[[pattern.lane]]
role = "closed_hat"
bars = ["5.5.5.5.5.5."]
nudge = 20
retrig = [{ bar = 1, step = 11, count = 3, ramp = 0.5 }]
"#;

    type Shape = (u16, u8, i16, Option<(u8, f32)>);

    fn shape(lane: &Lane) -> Vec<Shape> {
        lane.hits
            .iter()
            .map(|hit| {
                let retrig = hit.retrig.map(|roll| (roll.count, roll.ramp));
                (hit.step, hit.velocity, hit.offset_ticks, retrig)
            })
            .collect()
    }

    #[test]
    fn a_loop_says_its_meter_grid_nudges_and_rolls() {
        let loops = bank(TWELVE_EIGHT).expect("a bank");
        let bell = &loops[0];
        assert_eq!(bell.grid, StepDiv::Eighth);
        assert_eq!(bell.meter.grouping, [3, 3, 3, 3]);
        assert_eq!(bell.steps, 12);
        assert_eq!(
            shape(&bell.lanes[0]),
            [
                (0, 126, 0, None),
                (2, 98, -12, None),
                (4, 98, 12, None),
                (5, 126, -12, None),
                (7, 98, 12, None),
                (9, 98, 0, None),
                (11, 98, -12, None),
            ]
        );
        let hats = shape(&bell.lanes[1]);
        assert!(hats.iter().all(|hit| hit.2 == 20), "{hats:?}");
        assert_eq!(hats.last(), Some(&(10, 70, 20, Some((3, 0.5)))));
        assert!(hats.iter().rev().skip(1).all(|hit| hit.3.is_none()));
    }

    #[test]
    fn a_pattern_may_take_another_grid_than_its_bank() {
        let triplets = TWELVE_EIGHT
            .replace("why = \"Because.\"", "why = \"Because.\"\ngrid = \"sixteenth\"")
            .replace("9.7.79.7.7.7", "9...7...7.9...7...7...7.")
            .replace("5.5.5.5.5.5.", "5...5...5...5...5...5...")
            .replace("step = 11", "step = 21");
        let loops = bank(&triplets).expect("a bank");
        assert_eq!((loops[0].grid, loops[0].steps), (StepDiv::Sixteenth, 24));
    }

    #[test]
    fn a_pattern_may_take_another_meter_than_its_bank() {
        let four = BANK.replace(
            "why = \"Because.\"",
            "why = \"Because.\"\nmeter = { numerator = 2, denominator = 4, grouping = [1, 1] }",
        );
        assert!(bank(&four).is_err(), "sixteen steps are two bars of two");
        let two = four.replace("9...5...9.......", "9...5...");
        let loops = bank(&two).expect("a bank");
        assert_eq!((loops[0].meter.numerator, loops[0].steps), (2, 8));
    }

    #[test]
    fn a_rhythm_the_model_cannot_hold_is_refused() {
        let broken = [
            ("grid = \"eighth\"", "grid = \"eighth_triplet\""),
            ("count = 3", "count = 1"),
            ("count = 3", "count = 17"),
            ("ramp = 0.5", "ramp = 1.5"),
            ("step = 11", "step = 12"),
            ("step = 11", "step = 13"),
            ("bar = 1", "bar = 2"),
            ("nudge = 20", "nudge = 241"),
            ("nudge = [0, 12, -12]", "nudge = [0, 12, -250]"),
            ("nudge = [0, 12, -12]", "nudge = []"),
            ("grouping = [3, 3, 3, 3]", "grouping = [6, 6]"),
        ];
        for (good, bad) in broken {
            assert!(TWELVE_EIGHT.contains(good), "{good}");
            assert!(bank(&TWELVE_EIGHT.replace(good, bad)).is_err(), "{bad}");
        }
        let bars = |count: usize| {
            TWELVE_EIGHT
                .replace("\"9.7.79.7.7.7\"", &["\"9.7.79.7.7.7\""; 11][..count].join(", "))
                .replace("\"5.5.5.5.5.5.\"", &["\"5.5.5.5.5.5.\""; 11][..count].join(", "))
        };
        assert!(bank(&bars(10)).is_ok(), "120 steps fit");
        assert!(bank(&bars(11)).is_err(), "a loop over the model's 128 steps");
    }

    #[test]
    fn a_bank_that_cannot_be_played_is_refused() {
        let broken = [
            ("[9000, 10000]", "[10000, 9000]"),
            ("[9000, 10000]", "[100, 10000]"),
            ("delay_ticks = 10", "delay_ticks = 9000"),
            ("numerator = 4", "numerator = 3"),
            ("9...5...9.......", "9...5...9......"),
            ("9...5...9.......", "9...x...9......."),
            ("9...5...9.......", "9...0...9......."),
            ("Because.", " "),
            ("name = \"G\"\n", ""),
        ];
        for (good, bad) in broken {
            assert!(bank(&BANK.replace(good, bad)).is_err(), "{bad}");
        }
    }
}
