// Ported from ToTape9 by Chris Johnson, Copyright (c) airwindows, MIT licence; see PROVENANCE.md.

use crate::numbers::{floor_index, unit};
use lp_dsp::math::wide;

const GOLDEN: f64 = core::f64::consts::GOLDEN_RATIO;
const FLUTTER_LENGTH: usize = 1000;
const THRESHOLDS: usize = 9;
const TAPE_HACK_LIMIT: f64 = 2.305_929_007_734_908;
const CLIP_START: f64 = 0.908_509_7;
const CLIP_TOP: f64 = 0.94;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) input: f64,
    pub(crate) tilt: f64,
    pub(crate) shape: f64,
    pub(crate) flutter: f64,
    pub(crate) flutter_speed: f64,
    pub(crate) bias: f64,
    pub(crate) head_bump: f64,
    pub(crate) head_frequency: f64,
    pub(crate) output: f64,
}

impl Controls {
    pub(crate) const DEFAULT: Self = Self {
        input: 0.5,
        tilt: 0.5,
        shape: 0.5,
        flutter: 0.5,
        flutter_speed: 0.5,
        bias: 0.5,
        head_bump: 0.5,
        head_frequency: 0.5,
        output: 0.5,
    };
}

#[derive(Debug, Clone, Copy, Default)]
struct Biquad {
    a0: f64,
    a1: f64,
    a2: f64,
    b1: f64,
    b2: f64,
}

impl Biquad {
    fn band_pass(frequency: f64, reso: f64) -> Self {
        let k = wide::tan(core::f64::consts::PI * frequency);
        let norm = 1.0 / (1.0 + k / reso + k * k);
        let a0 = k / reso * norm;
        Self {
            a0,
            a1: 0.0,
            a2: -a0,
            b1: 2.0 * (k * k - 1.0) * norm,
            b2: (1.0 - k / reso + k * k) * norm,
        }
    }

    fn process(&self, state: &mut [f64; 2], x: f64) -> f64 {
        let y = (x * self.a0) + state[0];
        state[0] = (x * self.a1) - (y * self.b1) + state[1];
        state[1] = (x * self.a2) - (y * self.b2);
        y
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Coefficients {
    spacing: usize,
    slewsing: usize,
    overallscale: f64,
    input_gain: f64,
    dubly_amount: f64,
    outly_amount: f64,
    iir_enc_freq: f64,
    iir_dec_freq: f64,
    flut_depth: f64,
    flut_frequency: f64,
    bias: f64,
    under_bias: f64,
    thresholds: [f64; THRESHOLDS],
    head_bump_drive: f64,
    head_bump_mix: f64,
    hdb_a: Biquad,
    hdb_b: Biquad,
    output_gain: f64,
}

impl Coefficients {
    pub(crate) fn new(controls: &Controls, sample_rate: f64) -> Self {
        let overallscale = sample_rate / 44_100.0;
        let spacing = floor_index(overallscale).clamp(1, 16);
        let slewsing = floor_index(overallscale * 2.0).clamp(2, 32);
        let bias = (controls.bias * 2.0) - 1.0;
        let mut under_bias = (wide::pow(bias, 4.0) * 0.25) / overallscale;
        let mut over_bias = wide::pow(1.0 - bias, 3.0) / overallscale;
        if bias > 0.0 {
            under_bias = 0.0;
        }
        if bias < 0.0 {
            over_bias = 1.0 / overallscale;
        }
        let mut thresholds = [0.0; THRESHOLDS];
        for threshold in thresholds.iter_mut().rev() {
            *threshold = over_bias;
            over_bias *= GOLDEN;
        }
        let head_a =
            (((controls.head_frequency * controls.head_frequency) * 175.0) + 25.0) / sample_rate;
        let reso = GOLDEN - 1.0;
        Self {
            spacing,
            slewsing,
            overallscale,
            input_gain: wide::pow(controls.input * 2.0, 2.0),
            dubly_amount: controls.tilt * 2.0,
            outly_amount: ((1.0 - controls.tilt) * -2.0).max(-1.0),
            iir_enc_freq: (1.0 - controls.shape) / overallscale,
            iir_dec_freq: controls.shape / overallscale,
            flut_depth: (wide::pow(controls.flutter, 6.0) * overallscale * 50.0).min(498.0),
            flut_frequency: (0.02 * wide::pow(controls.flutter_speed, 3.0)) / overallscale,
            bias,
            under_bias,
            thresholds,
            head_bump_drive: (controls.head_bump * 0.1) / overallscale,
            head_bump_mix: controls.head_bump * 0.5,
            hdb_a: Biquad::band_pass(head_a, reso),
            hdb_b: Biquad::band_pass(head_a * 0.9375, reso),
            output_gain: controls.output * 2.0,
        }
    }
}

#[derive(Debug, Clone)]
struct Averages {
    by32: [f64; 33],
    by16: [f64; 17],
    by8: [f64; 9],
    by4: [f64; 5],
    by2: [f64; 3],
}

impl Default for Averages {
    fn default() -> Self {
        Self { by32: [0.0; 33], by16: [0.0; 17], by8: [0.0; 9], by4: [0.0; 5], by2: [0.0; 3] }
    }
}

impl Averages {
    fn smooth(&mut self, mut dark: f64, slewsing: usize, position: usize) -> f64 {
        let stage = |buffer: &mut [f64], length: usize, dark: f64| {
            if let Some(slot) = buffer.get_mut(position % length) {
                *slot = dark;
            }
            buffer.iter().take(length).sum::<f64>() / unit(length)
        };
        if slewsing > 31 {
            dark = stage(&mut self.by32, 32, dark);
        }
        if slewsing > 15 {
            dark = stage(&mut self.by16, 16, dark);
        }
        if slewsing > 7 {
            dark = stage(&mut self.by8, 8, dark);
        }
        if slewsing > 3 {
            dark = stage(&mut self.by4, 4, dark);
        }
        if slewsing > 1 {
            dark = stage(&mut self.by2, 2, dark);
        }
        dark
    }
}

#[derive(Debug, Clone)]
struct Channel {
    iir_enc: f64,
    comp_enc: f64,
    avg_enc: f64,
    iir_dec: f64,
    comp_dec: f64,
    avg_dec: f64,
    flutter: [f64; FLUTTER_LENGTH + 2],
    sweep: f64,
    next_max: f64,
    slews: [f64; THRESHOLDS],
    hysteresis: f64,
    before: Averages,
    after: Averages,
    last_dark: f64,
    head_bump: f64,
    hdb_a: [f64; 2],
    hdb_b: [f64; 2],
    last_sample: f64,
    was_pos_clip: bool,
    was_neg_clip: bool,
    intermediate: [f64; 18],
    slew: [f64; 34],
    fpd: u32,
}

impl Channel {
    fn new(fpd: u32) -> Self {
        Self {
            iir_enc: 0.0,
            comp_enc: 1.0,
            avg_enc: 0.0,
            iir_dec: 0.0,
            comp_dec: 1.0,
            avg_dec: 0.0,
            flutter: [0.0; FLUTTER_LENGTH + 2],
            sweep: core::f64::consts::PI,
            next_max: 0.5,
            slews: [0.0; THRESHOLDS],
            hysteresis: 0.0,
            before: Averages::default(),
            after: Averages::default(),
            last_dark: 0.0,
            head_bump: 0.0,
            hdb_a: [0.0; 2],
            hdb_b: [0.0; 2],
            last_sample: 0.0,
            was_pos_clip: false,
            was_neg_clip: false,
            intermediate: [0.0; 18],
            slew: [0.0; 34],
            fpd,
        }
    }

    fn dubly_encode(&mut self, x: f64, k: &Coefficients) -> f64 {
        self.iir_enc = (self.iir_enc * (1.0 - k.iir_enc_freq)) + (x * k.iir_enc_freq);
        let mut high_part = (x - self.iir_enc) * 2.848;
        high_part += self.avg_enc;
        self.avg_enc = (x - self.iir_enc) * 1.152;
        high_part = high_part.clamp(-1.0, 1.0);
        let mut dubly = high_part.abs();
        if dubly > 0.0 {
            let adjust = wide::ln(1.0 + (255.0 * dubly)) / 2.408_239_965_31;
            if adjust > 0.0 {
                dubly /= adjust;
            }
            self.comp_enc = (self.comp_enc * (1.0 - k.iir_enc_freq)) + (dubly * k.iir_enc_freq);
            return x + ((high_part * self.comp_enc) * k.dubly_amount);
        }
        x
    }

    fn dubly_decode(&mut self, x: f64, k: &Coefficients) -> f64 {
        self.iir_dec = (self.iir_dec * (1.0 - k.iir_dec_freq)) + (x * k.iir_dec_freq);
        let mut high_part = (x - self.iir_dec) * 2.628;
        high_part += self.avg_dec;
        self.avg_dec = (x - self.iir_dec) * 1.372;
        high_part = high_part.clamp(-1.0, 1.0);
        let mut dubly = high_part.abs();
        if dubly > 0.0 {
            let adjust = wide::ln(1.0 + (255.0 * dubly)) / 2.408_239_965_31;
            if adjust > 0.0 {
                dubly /= adjust;
            }
            self.comp_dec = (self.comp_dec * (1.0 - k.iir_dec_freq)) + (dubly * k.iir_dec_freq);
            return x + ((high_part * self.comp_dec) * k.outly_amount);
        }
        x
    }

    fn flutter_read(&self, gcount: usize, offset: f64) -> f64 {
        let count = gcount + floor_index(offset);
        let wrapped =
            |count: usize| if count > FLUTTER_LENGTH - 1 { count - FLUTTER_LENGTH } else { count };
        let fraction = offset - wide::floor(offset);
        let at = |index: usize| self.flutter.get(index).copied().unwrap_or(0.0);
        (at(wrapped(count)) * (1.0 - fraction)) + (at(wrapped(count + 1)) * fraction)
    }

    fn turn_flutter(&mut self, other_sweep: f64, other_next_max: f64) {
        let flut_a = 0.24 + (f64::from(self.fpd) / f64::from(u32::MAX) * 0.74);
        self.fpd = xorshift(self.fpd);
        let flut_b = 0.24 + (f64::from(self.fpd) / f64::from(u32::MAX) * 0.74);
        let target = wide::sin(other_sweep + other_next_max);
        self.next_max =
            if (flut_a - target).abs() < (flut_b - target).abs() { flut_a } else { flut_b };
    }

    fn bias(&mut self, mut x: f64, k: &Coefficients) -> f64 {
        for (slew, threshold) in self.slews.iter_mut().zip(k.thresholds) {
            if k.under_bias > 0.0 {
                let stuck = (x - (*slew / 0.975)).abs() / k.under_bias;
                if stuck < 1.0 {
                    x = (x * stuck) + ((*slew / 0.975) * (1.0 - stuck));
                }
            }
            if (x - *slew) > threshold {
                x = *slew + threshold;
            }
            if -(x - *slew) > threshold {
                x = *slew - threshold;
            }
            *slew = x * 0.975;
        }
        x
    }

    fn hysteresis(&mut self, x: f64) -> f64 {
        let apply = (1.0 - x.abs()) * (1.0 - x.abs()) * 0.012;
        self.hysteresis = (self.hysteresis + (x * x.abs())).clamp(-0.011_449, 0.011_449) * 0.999;
        x + (self.hysteresis * apply)
    }

    fn tape_hack(&mut self, x: f64, k: &Coefficients, position: usize) -> (f64, f64) {
        let dark = self.before.smooth(x, k.slewsing, position);
        let mut avg_slew = ((self.last_dark - x).abs() * 0.12 * k.overallscale).min(1.0);
        avg_slew = 1.0 - (1.0 - avg_slew * 1.0 - avg_slew);
        let mut x = (x * (1.0 - avg_slew)) + (dark * avg_slew);
        self.last_dark = dark;
        x = x.clamp(-TAPE_HACK_LIMIT, TAPE_HACK_LIMIT);
        let addtwo = x * x;
        let mut empower = x * addtwo;
        x -= empower / 6.0;
        empower *= addtwo;
        x += empower / 69.0;
        empower *= addtwo;
        x -= empower / 2530.08;
        empower *= addtwo;
        x += empower / 224_985.6;
        empower *= addtwo;
        x -= empower / f64::from(9_979_200.0_f32);
        (x, avg_slew)
    }

    fn head_bump(&mut self, x: f64, k: &Coefficients) -> f64 {
        if k.head_bump_mix <= 0.0 {
            return 0.0;
        }
        self.head_bump += x * k.head_bump_drive;
        self.head_bump -= self.head_bump
            * self.head_bump
            * self.head_bump
            * (0.0618 / wide::sqrt(k.overallscale));
        let biq = k.hdb_a.process(&mut self.hdb_a, self.head_bump);
        k.hdb_b.process(&mut self.hdb_b, biq)
    }

    fn clip(&mut self, mut x: f64, spacing: usize) -> f64 {
        let noise = 1.0 - ((f64::from(self.fpd) / f64::from(u32::MAX)) * 0.076);
        if self.was_pos_clip {
            if x < self.last_sample {
                self.last_sample = (CLIP_START * noise) + (x * (1.0 - noise));
            } else {
                self.last_sample = CLIP_TOP;
            }
        }
        self.was_pos_clip = false;
        if x > CLIP_START {
            self.was_pos_clip = true;
            x = (CLIP_START * noise) + (self.last_sample * (1.0 - noise));
        }
        if self.was_neg_clip {
            if x > self.last_sample {
                self.last_sample = (-CLIP_START * noise) + (x * (1.0 - noise));
            } else {
                self.last_sample = -CLIP_TOP;
            }
        }
        self.was_neg_clip = false;
        if x < -CLIP_START {
            self.was_neg_clip = true;
            x = (-CLIP_START * noise) + (self.last_sample * (1.0 - noise));
        }
        if let Some(slot) = self.slew.get_mut(spacing * 2) {
            *slot = (self.last_sample - x).abs();
        }
        for index in (1..=spacing * 2).rev() {
            let later = self.slew.get(index).copied().unwrap_or(0.0);
            if let Some(slot) = self.slew.get_mut(index - 1) {
                *slot = later;
            }
        }
        if let Some(slot) = self.intermediate.get_mut(spacing) {
            *slot = x;
        }
        x = self.last_sample;
        for index in (1..=spacing).rev() {
            let later = self.intermediate.get(index).copied().unwrap_or(0.0);
            if let Some(slot) = self.intermediate.get_mut(index - 1) {
                *slot = later;
            }
        }
        self.last_sample = self.intermediate.first().copied().unwrap_or(0.0);
        if self.was_pos_clip || self.was_neg_clip {
            for index in (1..=spacing).rev() {
                self.last_sample += self.intermediate.get(index).copied().unwrap_or(0.0);
            }
            self.last_sample /= unit(spacing);
        }
        let final_slew = self.slew.iter().take(spacing * 2 + 1).copied().fold(0.0, f64::max);
        let postclip = CLIP_TOP / (1.0 + (final_slew * 1.398_601_3));
        x.clamp(-postclip, postclip)
    }
}

pub(crate) fn xorshift(mut fpd: u32) -> u32 {
    fpd ^= fpd << 13;
    fpd ^= fpd >> 17;
    fpd ^= fpd << 5;
    fpd
}

pub(crate) const SEEDS: [u32; 2] = [0x2545_F491, 0x1357_9BDF];

#[derive(Debug, Clone)]
pub(crate) struct Tape {
    left: Channel,
    right: Channel,
    gcount: usize,
    avg_pos: usize,
}

impl Default for Tape {
    fn default() -> Self {
        Self { left: Channel::new(SEEDS[0]), right: Channel::new(SEEDS[1]), gcount: 0, avg_pos: 0 }
    }
}

impl Tape {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn frame(&mut self, k: &Coefficients, left: f64, right: f64) -> (f64, f64) {
        let (mut l, mut r) = (left * k.input_gain, right * k.input_gain);
        l = self.left.dubly_encode(l, k);
        r = self.right.dubly_encode(r, k);
        if k.flut_depth > 0.0 {
            (l, r) = self.flutter(k, l, r);
        }
        if k.bias.abs() > 0.001 {
            l = self.left.bias(l, k);
            r = self.right.bias(r, k);
        }
        l = self.left.hysteresis(l);
        r = self.right.hysteresis(r);
        if self.avg_pos > 31 {
            self.avg_pos = 0;
        }
        let (hacked_l, slew_l) = self.left.tape_hack(l, k, self.avg_pos);
        let (hacked_r, slew_r) = self.right.tape_hack(r, k, self.avg_pos);
        let dark_l = self.left.after.smooth(hacked_l, k.slewsing, self.avg_pos);
        let dark_r = self.right.after.smooth(hacked_r, k.slewsing, self.avg_pos);
        self.avg_pos += 1;
        l = (hacked_l * (1.0 - slew_l)) + (dark_l * slew_l);
        r = (hacked_r * (1.0 - slew_r)) + (dark_r * slew_r);
        let bump_l = self.left.head_bump(l, k);
        let bump_r = self.right.head_bump(r, k);
        l += bump_l * k.head_bump_mix;
        r += bump_r * k.head_bump_mix;
        l = self.left.dubly_decode(l, k) * k.output_gain;
        r = self.right.dubly_decode(r, k) * k.output_gain;
        l = self.left.clip(l, k.spacing);
        r = self.right.clip(r, k.spacing);
        self.left.fpd = xorshift(self.left.fpd);
        self.right.fpd = xorshift(self.right.fpd);
        (l, r)
    }

    fn flutter(&mut self, k: &Coefficients, l: f64, r: f64) -> (f64, f64) {
        if self.gcount > FLUTTER_LENGTH - 1 {
            self.gcount = FLUTTER_LENGTH - 1;
        }
        if let Some(slot) = self.left.flutter.get_mut(self.gcount) {
            *slot = l;
        }
        let offset = k.flut_depth + (k.flut_depth * wide::sin(self.left.sweep));
        self.left.sweep += self.left.next_max * k.flut_frequency;
        if self.left.sweep > core::f64::consts::TAU {
            self.left.sweep -= core::f64::consts::TAU;
            self.left.turn_flutter(self.right.sweep, self.right.next_max);
        }
        let l = self.left.flutter_read(self.gcount, offset);
        if let Some(slot) = self.right.flutter.get_mut(self.gcount) {
            *slot = r;
        }
        let offset = k.flut_depth + (k.flut_depth * wide::sin(self.right.sweep));
        self.right.sweep += self.right.next_max * k.flut_frequency;
        if self.right.sweep > core::f64::consts::TAU {
            self.right.sweep -= core::f64::consts::TAU;
            self.right.turn_flutter(self.left.sweep, self.left.next_max);
        }
        let r = self.right.flutter_read(self.gcount, offset);
        self.gcount = self.gcount.checked_sub(1).unwrap_or(FLUTTER_LENGTH - 1);
        (l, r)
    }
}
