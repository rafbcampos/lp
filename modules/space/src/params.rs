use lp_dsp::math;
use lp_module::{Curve, Descriptor, Flags, Kind, Page, Param, ParamId, Range, Unit, Visual};

use crate::numbers::narrow;
use crate::wash::{
    Controls, FIRST_LENGTHS, OVERALL_SCALE, SECOND_LENGTHS, THIRD_LENGTHS, derez_step,
};

const SMALLEST_BIGNESS: f32 = 0.1;
const DARKEST_BRIGHTNESS: f32 = 0.25;
const WIDEST_DETUNE: f32 = 0.7;
const LOFI_STEPS: u16 = 5;
pub(crate) const LONGEST_DECAY_SECONDS: f32 = 60.0;
const SAMPLE_RATE: f32 = 48_000.0;
const DB_AT_DECAY_TIME: f32 = 60.0;
const BIGNESS_SPAN: f32 = 1.77;
const SMALLEST_SIZE: f32 = 0.1;
const HALVING_LOOP_GAIN: f32 = 0.5;
const VIBRATO_FRAMES: f32 = 256.0;
const PEAKS_OVER_LEVEL_DB: f32 = 20.0;
const SLOWER_THAN_PROMISED: f32 = 1.15;

const fn percent(id: u16, name: &'static str, help: &'static str, default: f32) -> Param {
    Param {
        id: ParamId(id),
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

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.space",
    name: "Space",
    kind: Kind::Effect,
    version: 1,
    migrations: &[],
    teaches: "an endless wash of sound",
    flags: Flags::NONE,
    gain: 1.0,
    cost: lp_module::Cost::Light,
    pages: &[Page { name: "Space" }, Page { name: "Texture" }],
    params: &[
        percent(0, "Size", "size", 1.0),
        percent(1, "Sustain", "sustain", 0.4),
        Param { visual: Visual::Modulation, ..percent(2, "Drift", "drift", 0.7) },
        Param { visual: Visual::Response, ..percent(3, "Tone", "tone", 0.34) },
        Param {
            unit: Unit::None,
            range: Range { min: 0.0, max: 4.0 },
            steps: Some(LOFI_STEPS),
            labels: &["Off", "Light", "Medium", "Heavy", "Extreme"],
            page: 1,
            main: false,
            visual: Visual::Response,
            ..percent(4, "Lo-fi", "lofi", 0.0)
        },
    ],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) controls: Controls,
    pub(crate) decay_seconds: f32,
    pub(crate) longest_gap_frames: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[size, sustain, drift, tone, lofi] = values else { return None };
        let bigness = math::lerp(SMALLEST_BIGNESS, 1.0, size);
        let derez = derez_for(DESCRIPTOR.params.get(4)?.position(lofi));
        let frames_per_step = narrow(1.0 / derez_step(f64::from(derez))) + 1.0;
        let size = bigness * BIGNESS_SPAN + SMALLEST_SIZE;
        let loop_seconds = mean_loop_length() * size * frames_per_step / SAMPLE_RATE;
        let shortest = decay_seconds_at(HALVING_LOOP_GAIN, loop_seconds);
        let decay_seconds = math::exponential(sustain, shortest, LONGEST_DECAY_SECONDS);
        let loop_gain = math::exp(-decay_exponent() * loop_seconds / decay_seconds);
        Some(Self {
            controls: Controls {
                replace: 2.0 - 2.0 * loop_gain,
                brightness: math::lerp(DARKEST_BRIGHTNESS, 1.0, tone),
                detune: drift * WIDEST_DETUNE,
                derez,
                bigness,
            },
            decay_seconds,
            longest_gap_frames: longest_path() * size * frames_per_step
                + 2.0 * VIBRATO_FRAMES
                + 4.0 * frames_per_step,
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

fn derez_for(position: u16) -> f32 {
    if position == 0 {
        return 1.0;
    }
    narrow(OVERALL_SCALE) / (f32::from(position) + 1.5)
}

fn decay_exponent() -> f32 {
    DB_AT_DECAY_TIME / 20.0 * core::f32::consts::LN_10
}

fn decay_seconds_at(loop_gain: f32, loop_seconds: f32) -> f32 {
    decay_exponent() * loop_seconds / -math::log2(loop_gain) / core::f32::consts::LN_2
}

fn mean_loop_length() -> f32 {
    let banks = [FIRST_LENGTHS, SECOND_LENGTHS, THIRD_LENGTHS];
    narrow(banks.iter().flatten().sum::<f64>() / 4.0)
}

fn longest_path() -> f32 {
    let banks = [FIRST_LENGTHS, SECOND_LENGTHS, THIRD_LENGTHS];
    narrow(banks.iter().map(|bank| bank.iter().copied().fold(0.0, f64::max)).sum::<f64>())
}
