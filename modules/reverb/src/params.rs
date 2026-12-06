use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

use crate::numbers::narrow;
use crate::room::{Controls, SIZE_SPAN, SMALLEST_SIZE, STAGE_LENGTHS, STEREO_SPREAD};

pub(crate) const MAX_PREDELAY_SECONDS: f32 = 0.25;
pub(crate) const LONGEST_DECAY_SECONDS: f32 = 16.0;
const LOOP_GAIN_AT_SHORTEST: f32 = 0.1;
const DARKEST_MULCH: f32 = 1.0;
const BRIGHTEST_MULCH: f32 = 0.15;
pub(crate) const SAMPLE_RATE: f32 = 48_000.0;
const DB_AT_DECAY_TIME: f32 = 60.0;
const PEAKS_OVER_LEVEL_DB: f32 = 20.0;
const SLOWER_THAN_PROMISED: f32 = 1.15;
const FRAMES_PER_CELL_OF_GLIDE: f32 = 16.0;

const SIZE_ID: ParamId = ParamId(3);
const DECAY_ID: ParamId = ParamId(4);
const TONE_ID: ParamId = ParamId(9);
const PREDELAY_ID: ParamId = ParamId(0);
const PLATE_DAMPING_ID: ParamId = ParamId(5);
const PLATE_ONLY_IDS: [u16; 6] = [1, 2, 5, 6, 7, 8];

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
        visual: Visual::Envelope,
        help,
    }
}

const PREDELAY: Param = Param {
    unit: Unit::Seconds,
    range: Range { min: 0.0, max: MAX_PREDELAY_SECONDS },
    ..percent(PREDELAY_ID, "Pre-delay", "predelay", 0.08)
};

const PLATE_SIZE_DEFAULT: f32 = 0.6;
const PLATE_DECAY_DEFAULT: f32 = 0.5;
const PLATE_DAMPING_DEFAULT: f32 = 0.4;
const PLATE_DECAY_SECONDS: (f32, f32) = (0.2, 20.0);

fn from_plate(values: &mut dyn StoredValues) {
    let size = values.get(SIZE_ID).unwrap_or(PLATE_SIZE_DEFAULT).clamp(0.0, 1.0);
    values.set(SIZE_ID, size);
    let plate_decay = values.get(DECAY_ID).unwrap_or(PLATE_DECAY_DEFAULT).clamp(0.0, 1.0);
    let (shortest, longest) = PLATE_DECAY_SECONDS;
    let seconds = math::exponential(plate_decay, shortest, longest);
    values.set(DECAY_ID, decay_position(seconds, scale_of_size(size)));
    let damping = values.get(PLATE_DAMPING_ID).unwrap_or(PLATE_DAMPING_DEFAULT);
    values.set(TONE_ID, 1.0 - damping.clamp(0.0, 1.0));
    for id in PLATE_ONLY_IDS {
        values.remove(ParamId(id));
    }
}

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.reverb",
    name: "Reverb",
    kind: Kind::Effect,
    version: 2,
    migrations: &[Migration { from: 1, apply: from_plate }],
    teaches: "space around a sound",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Medium,
    pages: &[Page { name: "Room" }],
    params: &[
        percent(SIZE_ID, "Size", "size", 0.5),
        percent(DECAY_ID, "Decay", "decay", 0.5),
        Param { visual: Visual::Response, ..percent(TONE_ID, "Tone", "tone", 0.55) },
        PREDELAY,
    ],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) controls: Controls,
    pub(crate) decay_seconds: f32,
    pub(crate) predelay_frames: f32,
    pub(crate) longest_gap_frames: f32,
}

pub(crate) fn scale_for(values: &[f32]) -> Option<f32> {
    let &[size, ..] = values else { return None };
    Some(scale_of_size(size))
}

fn scale_of_size(size: f32) -> f32 {
    size * size * narrow(SIZE_SPAN) + narrow(SMALLEST_SIZE)
}

fn shortest_decay_seconds(scale: f32) -> f32 {
    let loop_seconds = mean_loop_length() * scale / SAMPLE_RATE;
    decay_exponent() * loop_seconds / -math::log2(LOOP_GAIN_AT_SHORTEST) / core::f32::consts::LN_2
}

fn decay_position(seconds: f32, scale: f32) -> f32 {
    let shortest = shortest_decay_seconds(scale);
    let position = math::log2(seconds / shortest) / math::log2(LONGEST_DECAY_SECONDS / shortest);
    position.clamp(0.0, 1.0)
}

fn size_at(scale: f32) -> f32 {
    math::sqrt(((scale - narrow(SMALLEST_SIZE)) / narrow(SIZE_SPAN)).max(0.0))
}

pub(crate) fn fastest_scale_change_per_frame() -> f32 {
    let longest_line = STAGE_LENGTHS.iter().flatten().copied().fold(0.0, f64::max);
    1.0 / (FRAMES_PER_CELL_OF_GLIDE * narrow(longest_line) * (1.0 + STEREO_SPREAD))
}

impl Settings {
    pub(crate) fn read(values: &[f32], scale: f32) -> Option<Self> {
        let &[_, decay, tone, predelay] = values else { return None };
        let size = size_at(scale);
        let loop_seconds = mean_loop_length() * scale / SAMPLE_RATE;
        let decay_seconds =
            math::exponential(decay, shortest_decay_seconds(scale), LONGEST_DECAY_SECONDS);
        let loop_gain = math::exp(-decay_exponent() * loop_seconds / decay_seconds);
        let predelay_frames = PREDELAY.linear_value(predelay) * SAMPLE_RATE;
        Some(Self {
            controls: Controls {
                size,
                sustain: 1.0 - cube_root(1.0 - loop_gain),
                mulch: math::lerp(DARKEST_MULCH, BRIGHTEST_MULCH, tone),
                spread: STEREO_SPREAD,
            },
            decay_seconds,
            predelay_frames,
            longest_gap_frames: longest_path() * scale * (1.0 + STEREO_SPREAD)
                + predelay_frames
                + 2.0,
        })
    }

    pub(crate) fn fall_over(&self, frames: f32) -> f32 {
        math::exp(-decay_exponent() * frames / (self.decay_seconds * SAMPLE_RATE))
    }

    pub(crate) fn frames_to_fall(&self, from: f32, to: f32) -> f32 {
        let db = 20.0 * math::log10(from / to) + PEAKS_OVER_LEVEL_DB;
        let decay_frames = self.decay_seconds * SLOWER_THAN_PROMISED * SAMPLE_RATE;
        db.max(0.0) / DB_AT_DECAY_TIME * decay_frames
    }
}

fn cube_root(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    math::exp2(math::log2(x) / 3.0)
}

fn decay_exponent() -> f32 {
    DB_AT_DECAY_TIME / 20.0 * core::f32::consts::LN_10
}

fn mean_loop_length() -> f32 {
    narrow(STAGE_LENGTHS.iter().flatten().sum::<f64>() / 5.0)
}

fn longest_path() -> f32 {
    narrow(STAGE_LENGTHS.iter().map(|stage| stage.iter().copied().fold(0.0, f64::max)).sum())
}
