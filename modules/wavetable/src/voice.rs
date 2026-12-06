// The table reading follows `wavetable_engine.rs` of mi-plaits-dsp (MIT, Oliver
// Rockstedt), itself a port of `plaits/dsp/engine/wavetable_engine.cc`,
// Copyright 2016 Emilie Gillet, MIT licence. See PROVENANCE.md.

use lp_dsp::math;
use lp_dsp::ramp::Ramp;
use lp_module::Stereo;
use mi_plaits_dsp::engine::note_to_frequency;
use mi_plaits_dsp::oscillator::wavetable_oscillator::{Differentiator, interpolate_wave_hermite};
use mi_plaits_dsp::resources::waves::WAV_INTEGRATED_WAVES;
use mi_plaits_dsp::utils::one_pole;
use mi_plaits_dsp::utils::parameter_interpolator::SimpleParameterInterpolator;

use crate::params::Settings;

pub(crate) const A0_HZ: f32 = 55.0;

const TABLE_SIZE: f32 = 128.0;
const TABLE_STRIDE: usize = 132;
const WAVES: usize = 192;
const WAVES_PER_ROW: usize = 8;
const WAVES_PER_BANK: usize = 64;
const SHUFFLED_BANK: usize = 3;
const SHUFFLE: usize = 101;
const MIRRORED_FROM_BANK: usize = 4;
const LAST_MIRRORED_BANK: usize = 7;
const UPSTREAM_BLOCK: f32 = 12.0;
const ROW_SMOOTHING: f32 = 0.2;
const BANK_SMOOTHING: f32 = 0.05;
const STEP_SHARPNESS: f32 = 16.0;
const LOFI_BITS: (f32, f32) = (6.5, 3.5);
const HIGHEST_NOTE: f32 = 140.0;
const SPREAD_RATIO: f32 = 1.005_793;

#[derive(Debug, Clone, Default)]
pub struct Voice {
    started: bool,
    fresh: bool,
    pitch: f32,
    pre_smoothed: Place,
    smoothed: Place,
    previous: Place,
    previous_f0: f32,
    main: Reader,
    wide: Reader,
    wide_sounding: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Place {
    x: f32,
    y: f32,
    z: f32,
}

#[derive(Debug, Clone, Default)]
struct Reader {
    phase: f32,
    differentiator: Differentiator,
}

struct Corners {
    waves: [[usize; 4]; 2],
    x: f32,
    y: f32,
    z: f32,
}

impl Voice {
    pub(crate) fn is_started(&self) -> bool {
        self.started
    }

    pub(crate) fn start(&mut self, pitch: f32) {
        *self = Self { started: true, fresh: true, ..Self::default() };
        self.move_to(pitch);
    }

    pub(crate) fn move_to(&mut self, pitch: f32) {
        self.pitch = pitch.min(HIGHEST_NOTE);
    }

    pub(crate) fn render(&mut self, a0: f32, start: &Settings, end: &Settings, out: &mut Stereo) {
        let frames = out.l.len();
        let f0 = note_to_frequency(self.pitch, a0);
        let wanted = Place { x: end.position, y: end.row, z: end.bank };
        if self.fresh {
            self.pre_smoothed = wanted;
            self.previous_f0 = f0;
        }
        let blocks = math::from_usize(frames) / UPSTREAM_BLOCK;
        one_pole(&mut self.pre_smoothed.x, wanted.x, per_block(ROW_SMOOTHING, blocks));
        one_pole(&mut self.pre_smoothed.y, wanted.y, per_block(ROW_SMOOTHING, blocks));
        one_pole(&mut self.pre_smoothed.z, wanted.z, per_block(BANK_SMOOTHING, blocks));
        let quantization = end.quantization;
        let lp_coefficient = (2.0 * f0 * (4.0 - 3.0 * quantization)).clamp(0.01, 0.1);
        let target = Place {
            x: stepped(self.pre_smoothed.x, quantization),
            y: stepped(self.pre_smoothed.y, quantization),
            z: stepped(self.pre_smoothed.z, quantization),
        };
        if self.fresh {
            self.smoothed = target;
            self.previous = target;
            self.main.settle(&Corners::at(target));
            self.fresh = false;
        }
        let x_modulation = SimpleParameterInterpolator::new(self.previous.x, target.x, frames);
        let y_modulation = SimpleParameterInterpolator::new(self.previous.y, target.y, frames);
        let z_modulation = SimpleParameterInterpolator::new(self.previous.z, target.z, frames);
        let f0_modulation = SimpleParameterInterpolator::new(self.previous_f0, f0, frames);

        let wide = start.width > 0.0 || end.width > 0.0;
        if wide && !self.wide_sounding {
            self.wide.quarter_cycle_ahead_of(&self.main, &Corners::at(self.smoothed));
        }
        self.wide_sounding = wide;
        let mut side = Ramp::new(start.width, end.width, frames);
        let mut balance = Ramp::new(balance(start.width), balance(end.width), frames);
        let mut lofi = Ramp::new(start.lofi, end.lofi, frames);
        let mut resolution = Resolution::at(start.lofi);

        for (l, r) in out.l.iter_mut().zip(out.r.iter_mut()) {
            let f0 = f0_modulation.update(&mut self.previous_f0);
            one_pole(
                &mut self.smoothed.x,
                x_modulation.update(&mut self.previous.x),
                lp_coefficient,
            );
            one_pole(
                &mut self.smoothed.y,
                y_modulation.update(&mut self.previous.y),
                lp_coefficient,
            );
            one_pole(
                &mut self.smoothed.z,
                z_modulation.update(&mut self.previous.z),
                lp_coefficient,
            );
            let corners = Corners::at(self.smoothed);
            resolution.follow(lofi.advance());
            let crush = resolution.levels;
            if wide {
                let middle = self.main.next(&corners, f0);
                let side = side.advance() * self.wide.next(&corners, f0 * SPREAD_RATIO);
                let balance = balance.advance();
                *l = crushed((middle + side) * balance, crush);
                *r = crushed((middle - side) * balance, crush);
            } else {
                *l = crushed(self.main.next(&corners, f0), crush);
                *r = *l;
            }
        }
    }
}

impl Reader {
    fn settle(&mut self, corners: &Corners) {
        let p = self.phase * TABLE_SIZE;
        let p_integral = math::to_usize(p);
        self.differentiator.init();
        self.differentiator
            .process(0.0, corners.blend(p_integral, p - math::from_usize(p_integral)));
    }

    fn quarter_cycle_ahead_of(&mut self, other: &Self, corners: &Corners) {
        self.phase = other.phase + 0.25;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        self.settle(corners);
    }

    fn next(&mut self, corners: &Corners, f0: f32) -> f32 {
        let gain = (1.0 / (f0 * 131_072.0)) * (0.95 - f0);
        let cutoff = (TABLE_SIZE * f0).min(1.0);
        self.phase += f0;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let p = self.phase * TABLE_SIZE;
        let p_integral = math::to_usize(p);
        let p_fractional = p - math::from_usize(p_integral);
        let mix = corners.blend(p_integral, p_fractional);
        self.differentiator.process(cutoff, mix) * gain
    }
}

impl Corners {
    fn blend(&self, phase_integral: usize, phase_fractional: f32) -> f32 {
        let [lower, upper] = self.waves.map(|face| {
            let [here, along, above, beyond] =
                face.map(|wave| read_wave(wave, phase_integral, phase_fractional));
            math::lerp(math::lerp(here, along, self.x), math::lerp(above, beyond, self.x), self.y)
        });
        math::lerp(lower, upper, self.z)
    }

    fn at(place: Place) -> Self {
        let x0 = math::to_usize(place.x);
        let y0 = math::to_usize(place.y);
        let z0 = math::to_usize(place.z);
        let fraction = |value: f32, integral: usize| value - math::from_usize(integral);
        let face = |z| [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| wave_index(x0 + x, y0 + y, z));
        let waves = [face(z0), face(z0 + 1)];
        Self { waves, x: fraction(place.x, x0), y: fraction(place.y, y0), z: fraction(place.z, z0) }
    }
}

fn wave_index(x: usize, y: usize, z: usize) -> usize {
    let bank = if z >= MIRRORED_FROM_BANK { LAST_MIRRORED_BANK.saturating_sub(z) } else { z };
    let shuffle = if bank == SHUFFLED_BANK { SHUFFLE } else { 1 };
    ((x + y * WAVES_PER_ROW + bank * WAVES_PER_BANK) * shuffle) % WAVES
}

fn read_wave(wave: usize, phase_integral: usize, phase_fractional: f32) -> f32 {
    let from = wave * TABLE_STRIDE;
    WAV_INTEGRATED_WAVES
        .get(from..from + TABLE_STRIDE)
        .map_or(0.0, |table| interpolate_wave_hermite(table, phase_integral, phase_fractional))
}

fn stepped(value: f32, quantization: f32) -> f32 {
    let integral = math::floor(value);
    let fractional = value - integral;
    let sharpened = ((fractional - 0.5) * STEP_SHARPNESS).clamp(-0.5, 0.5) + 0.5;
    integral + fractional + quantization * (sharpened - fractional)
}

fn per_block(coefficient: f32, blocks: f32) -> f32 {
    1.0 - math::exp2(math::log2(1.0 - coefficient) * blocks)
}

pub(crate) fn lofi_for_bits(bits: f32) -> f32 {
    let (finest, coarsest) = LOFI_BITS;
    ((finest - bits) / (finest - coarsest)).clamp(0.0, 1.0)
}

struct Resolution {
    amount: f32,
    levels: Option<f32>,
}

impl Resolution {
    fn at(amount: f32) -> Self {
        let levels =
            (amount > 0.0).then(|| math::exp2(math::lerp(LOFI_BITS.0, LOFI_BITS.1, amount)));
        Self { amount, levels }
    }

    fn follow(&mut self, amount: f32) {
        if amount.to_bits() != self.amount.to_bits() {
            *self = Self::at(amount);
        }
    }
}

fn crushed(mix: f32, levels: Option<f32>) -> f32 {
    let Some(levels) = levels else { return mix };
    let scaled = mix * levels;
    let truncated = if scaled < 0.0 { 0.0 - math::floor(-scaled) } else { math::floor(scaled) };
    truncated / levels
}

fn balance(width: f32) -> f32 {
    1.0 / math::sqrt(1.0 + width * width)
}
