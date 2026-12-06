use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

use crate::tape::Controls;

pub(crate) const DIVISION_TICKS: [u16; 11] =
    [120, 160, 240, 320, 360, 480, 640, 720, 960, 1440, 1920];

const DIVISION_LABELS: [&str; 11] = [
    "1/32",
    "1/16 triplet",
    "1/16",
    "1/8 triplet",
    "1/16 dotted",
    "1/8",
    "1/4 triplet",
    "1/8 dotted",
    "1/4",
    "1/4 dotted",
    "1/2",
];

pub(crate) const LOUDEST_LOOP_GAIN: f32 = 0.98;
const REGEN_PER_LOOP_GAIN: f32 = 1.0 / 3.0;
const WORN_FREQUENCY: f32 = 0.25;
const NEW_FREQUENCY: f32 = 0.6;
const WORN_RESONANCE: f32 = 0.6;
const NEW_RESONANCE: f32 = 0.15;
const FLUTTER_CURVE: f32 = 0.3;
const SECOND_VERSION_LOOP_GAIN: f32 = 0.95;

const TIME_ID: ParamId = ParamId(0);
const REPEATS_ID: ParamId = ParamId(1);
const PING_PONG_ID: ParamId = ParamId(2);
const TONE_ID: ParamId = ParamId(3);
const WOBBLE_ID: ParamId = ParamId(6);
const FILTERED_ONLY_IDS: [u16; 2] = [4, 5];

const fn percent(id: ParamId, name: &'static str, help: &'static str, default: f32) -> Param {
    Param {
        id,
        name,
        unit: Unit::Percent,
        range: Range { min: 0.0, max: 100.0 },
        curve: Curve::Linear,
        default,
        steps: None,
        labels: &[],
        page: 0,
        main: true,
        visual: Visual::Level,
        help,
    }
}

pub(crate) const TIME: Param = Param {
    unit: Unit::None,
    range: Range { min: 0.0, max: 10.0 },
    steps: Some(11),
    labels: &DIVISION_LABELS,
    visual: Visual::Modulation,
    ..percent(TIME_ID, "Time", "time", 0.7)
};

fn from_filtered_echo(values: &mut dyn StoredValues) {
    if let Some(repeats) = values.get(REPEATS_ID) {
        let loop_gain = repeats * SECOND_VERSION_LOOP_GAIN;
        values.set(REPEATS_ID, (loop_gain / LOUDEST_LOOP_GAIN).clamp(0.0, 1.0));
    }
    for id in FILTERED_ONLY_IDS {
        values.remove(ParamId(id));
    }
}

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.delay",
    name: "Delay",
    kind: Kind::Effect,
    version: 2,
    migrations: &[Migration { from: 1, apply: from_filtered_echo }],
    teaches: "echo in time with the beat",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Medium,
    pages: &[Page { name: "Echo" }, Page { name: "Stereo" }],
    params: &[
        TIME,
        percent(REPEATS_ID, "Repeats", "feedback", 0.4),
        Param { visual: Visual::Response, ..percent(TONE_ID, "Tone", "tone", 0.55) },
        Param { visual: Visual::Modulation, ..percent(WOBBLE_ID, "Wobble", "wobble", 0.2) },
        Param { page: 1, main: false, ..percent(PING_PONG_ID, "Ping-pong", "ping_pong", 1.0) },
    ],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) ticks: f32,
    pub(crate) loop_gain: f32,
    pub(crate) controls: Controls,
    pub(crate) crossing: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[time, repeats, tone, wobble, ping_pong] = values else { return None };
        let ticks = DIVISION_TICKS.get(usize::from(TIME.position(time))).copied()?;
        let loop_gain = repeats * LOUDEST_LOOP_GAIN;
        Some(Self {
            ticks: f32::from(ticks),
            loop_gain,
            controls: Controls {
                regen: loop_gain * REGEN_PER_LOOP_GAIN,
                frequency: math::lerp(WORN_FREQUENCY, NEW_FREQUENCY, tone),
                resonance: math::lerp(WORN_RESONANCE, NEW_RESONANCE, tone),
                flutter: flutter(wobble),
            },
            crossing: ping_pong,
        })
    }

    pub(crate) fn crossing(values: &[f32]) -> Option<f32> {
        values.get(DESCRIPTOR.params.iter().position(|param| param.id == PING_PONG_ID)?).copied()
    }
}

fn flutter(wobble: f32) -> f32 {
    if wobble <= 0.0 {
        return 0.0;
    }
    math::exp2(math::log2(wobble) * FLUTTER_CURVE)
}
