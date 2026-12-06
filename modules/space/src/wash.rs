// Ported from Galactic3 by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see PROVENANCE.md.

use alloc::vec;
use alloc::vec::Vec;

use lp_dsp::math;
use lp_module::Stereo;

use crate::numbers::{narrow, truncate, widen};

pub(crate) const OVERALL_SCALE: f64 = 48_000.0 / 44_100.0;
const SQRT_OVERALL_SCALE: f64 = 1.043_281_061_914_602_2;
pub(crate) const FIRST_LENGTHS: [f64; 4] = [3407.0, 1823.0, 859.0, 331.0];
pub(crate) const SECOND_LENGTHS: [f64; 4] = [4801.0, 2909.0, 1153.0, 461.0];
pub(crate) const THIRD_LENGTHS: [f64; 4] = [7607.0, 4217.0, 2269.0, 1597.0];
pub(crate) const VIBRATO_LENGTH: usize = 256;
const VIBRATO_REACH: f64 = 127.0;
const BIGNESS_SPAN: f64 = 1.77;
const SMALLEST_SIZE: f64 = 0.1;
pub(crate) const LARGEST_SIZE: f64 = BIGNESS_SPAN + SMALLEST_SIZE;
const FULL_REGEN: f64 = 0.125;
const FIRST_VIBRATO: f64 = 3.0;
const FIRST_VIBRATO_SPEED: f64 = 429_496.729_5;
const SLOWEST_VIBRATO_SPEED: f64 = 0.429_496_729_5;
const VIBRATO_SPEED_SPREAD: f64 = 0.000_000_000_061_8;
const SEED: u32 = 0x2545_F491;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) replace: f32,
    pub(crate) brightness: f32,
    pub(crate) detune: f32,
    pub(crate) derez: f32,
    pub(crate) bigness: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Coefficients {
    regen: f64,
    attenuate: f64,
    lowpass: f64,
    drift: f64,
    derez: f64,
    first: [usize; 4],
    second: [usize; 4],
    third: [usize; 4],
}

impl Coefficients {
    pub(crate) fn new(controls: &Controls) -> Self {
        let regen = 0.0625 + ((1.0 - f64::from(controls.replace)) * 0.0625);
        let open = 1.000_01 - (1.0 - f64::from(controls.brightness));
        let detune = f64::from(controls.detune);
        let size = (f64::from(controls.bigness) * BIGNESS_SPAN) + SMALLEST_SIZE;
        let lengths = |base: [f64; 4]| base.map(|length| truncate(length * size));
        Self {
            regen,
            attenuate: (1.0 - (regen / FULL_REGEN)) * 1.333,
            lowpass: open * open / SQRT_OVERALL_SCALE,
            drift: detune * detune * detune * 0.001,
            derez: derez_step(f64::from(controls.derez)),
            first: lengths(FIRST_LENGTHS),
            second: lengths(SECOND_LENGTHS),
            third: lengths(THIRD_LENGTHS),
        }
    }
}

pub(crate) fn derez_step(derez: f64) -> f64 {
    let scaled = (derez / OVERALL_SCALE).clamp(0.0005, 1.0);
    1.0 / widen(truncate(1.0 / scaled))
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Pair {
    left: f64,
    right: f64,
}

#[derive(Debug)]
struct Line {
    left: Vec<f64>,
    right: Vec<f64>,
    count: usize,
}

impl Line {
    fn new(longest: usize) -> Self {
        Self { left: vec![0.0; longest + 1], right: vec![0.0; longest + 1], count: 1 }
    }

    fn clear(&mut self) {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.count = 1;
    }

    fn write(&mut self, length: usize, input: Pair) {
        if let Some(left) = self.left.get_mut(self.count) {
            *left = input.left;
        }
        if let Some(right) = self.right.get_mut(self.count) {
            *right = input.right;
        }
        self.count += 1;
        if self.count > length {
            self.count = 0;
        }
    }

    fn at(&self, index: usize) -> Pair {
        Pair {
            left: self.left.get(index).copied().unwrap_or(0.0),
            right: self.right.get(index).copied().unwrap_or(0.0),
        }
    }

    fn cycle(&mut self, length: usize, input: Pair) -> Pair {
        self.write(length, input);
        self.at(self.count)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Bank {
    outputs: [Pair; 4],
}

impl Bank {
    fn cycle(lines: &mut [Line; 4], lengths: &[usize; 4], inputs: [Pair; 4]) -> Self {
        let mut outputs = [Pair::default(); 4];
        for (((line, length), input), output) in
            lines.iter_mut().zip(lengths).zip(inputs).zip(&mut outputs)
        {
            *output = line.cycle(*length, input);
        }
        Self { outputs }
    }

    fn mixed(&self) -> [Pair; 4] {
        let side = |pick: fn(&Pair) -> f64| {
            let [a, b, c, d] = self.outputs.each_ref().map(pick);
            [a - (b + c + d), b - (a + c + d), c - (a + b + d), d - (a + b + c)]
        };
        let (left, right) = (side(|pair| pair.left), side(|pair| pair.right));
        core::array::from_fn(|index| Pair {
            left: left.get(index).copied().unwrap_or(0.0),
            right: right.get(index).copied().unwrap_or(0.0),
        })
    }

    fn sum(&self) -> Pair {
        let total = |pick: fn(&Pair) -> f64| self.outputs.iter().map(pick).sum::<f64>();
        Pair { left: total(|pair| pair.left) / 8.0, right: total(|pair| pair.right) / 8.0 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Bezier {
    a: Pair,
    b: Pair,
    c: Pair,
    input: Pair,
    un_input: Pair,
    sample: Pair,
    cycle: f64,
}

impl Bezier {
    const START: Self = Self {
        a: Pair { left: 0.0, right: 0.0 },
        b: Pair { left: 0.0, right: 0.0 },
        c: Pair { left: 0.0, right: 0.0 },
        input: Pair { left: 0.0, right: 0.0 },
        un_input: Pair { left: 0.0, right: 0.0 },
        sample: Pair { left: 0.0, right: 0.0 },
        cycle: 1.0,
    };

    fn gather(&mut self, input: Pair, derez: f64) -> bool {
        self.cycle += derez;
        self.sample.left += (input.left + self.input.left) * derez;
        self.sample.right += (input.right + self.input.right) * derez;
        self.input = input;
        if self.cycle > 1.0 {
            self.cycle = 0.0;
            return true;
        }
        false
    }

    fn reverb_input(&mut self) -> Pair {
        let input = Pair {
            left: self.sample.left + self.un_input.left,
            right: self.sample.right + self.un_input.right,
        };
        self.un_input = self.sample;
        input
    }

    fn push(&mut self, output: Pair) {
        self.c = self.b;
        self.b = self.a;
        self.a = output;
        self.sample = Pair::default();
    }

    fn curve(&self) -> Pair {
        let t = self.cycle;
        let side = |a: f64, b: f64, c: f64| {
            let cb = (c * (1.0 - t)) + (b * t);
            let ba = (b * (1.0 - t)) + (a * t);
            (b + (cb * (1.0 - t)) + (ba * t)) * 0.125
        };
        Pair {
            left: side(self.a.left, self.b.left, self.c.left),
            right: side(self.a.right, self.b.right, self.c.right),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Wash {
    first: [Line; 4],
    second: [Line; 4],
    third: [Line; 4],
    vibrato: Line,
    feedback: [Pair; 4],
    filter_in: Pair,
    filter_out: Pair,
    bezier: Bezier,
    vibrato_phase: f64,
    vibrato_speed: f64,
    fpd: u32,
}

impl Wash {
    pub(crate) fn new() -> Self {
        let longest =
            |base: [f64; 4]| base.map(|length| Line::new(truncate(length * LARGEST_SIZE)));
        Self {
            first: longest(FIRST_LENGTHS),
            second: longest(SECOND_LENGTHS),
            third: longest(THIRD_LENGTHS),
            vibrato: Line::new(VIBRATO_LENGTH),
            feedback: [Pair::default(); 4],
            filter_in: Pair::default(),
            filter_out: Pair::default(),
            bezier: Bezier::START,
            vibrato_phase: FIRST_VIBRATO,
            vibrato_speed: FIRST_VIBRATO_SPEED,
            fpd: SEED,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.first.iter_mut().chain(&mut self.second).chain(&mut self.third).for_each(Line::clear);
        self.vibrato.clear();
        self.feedback = [Pair::default(); 4];
        self.filter_in = Pair::default();
        self.filter_out = Pair::default();
        self.bezier = Bezier::START;
        self.vibrato_phase = FIRST_VIBRATO;
        self.vibrato_speed = FIRST_VIBRATO_SPEED;
        self.fpd = SEED;
    }

    pub(crate) fn process(&mut self, k: &Coefficients, io: &mut Stereo) -> f32 {
        let mut peak = 0.0_f32;
        for (left, right) in io.l.iter_mut().zip(io.r.iter_mut()) {
            let input = Pair { left: f64::from(*left), right: f64::from(*right) };
            let output = self.frame(k, input);
            *left = narrow(output.left);
            *right = narrow(output.right);
            peak = peak.max(left.abs()).max(right.abs());
        }
        peak
    }

    fn frame(&mut self, k: &Coefficients, input: Pair) -> Pair {
        let vibrated = self.vibrate(k, input);
        self.filter_in = low_pass(self.filter_in, vibrated, k.lowpass);
        if self.bezier.gather(self.filter_in, k.derez) {
            let reverb_input = self.bezier.reverb_input();
            let output = self.reverb_step(k, reverb_input);
            self.bezier.push(output);
        }
        self.filter_out = low_pass(self.filter_out, self.bezier.curve(), k.lowpass);
        self.fpd ^= self.fpd << 13;
        self.fpd ^= self.fpd >> 17;
        self.fpd ^= self.fpd << 5;
        self.filter_out
    }

    fn vibrate(&mut self, k: &Coefficients, input: Pair) -> Pair {
        self.vibrato_phase += self.vibrato_speed * k.drift;
        if self.vibrato_phase > core::f64::consts::TAU {
            self.vibrato_phase = 0.0;
            self.vibrato_speed =
                SLOWEST_VIBRATO_SPEED + (f64::from(self.fpd) * VIBRATO_SPEED_SPREAD);
        }
        let attenuated = Pair { left: input.left * k.attenuate, right: input.right * k.attenuate };
        self.vibrato.write(VIBRATO_LENGTH, attenuated);
        let swing = |phase: f64| (f64::from(math::sin(narrow(phase))) + 1.0) * VIBRATO_REACH;
        let left = swing(self.vibrato_phase);
        let right = swing(self.vibrato_phase + core::f64::consts::FRAC_PI_2);
        Pair { left: self.tap(left, |pair| pair.left), right: self.tap(right, |pair| pair.right) }
    }

    fn tap(&self, offset: f64, side: fn(&Pair) -> f64) -> f64 {
        let working = truncate(widen(self.vibrato.count) + offset);
        let fraction = offset - widen(truncate(offset));
        let here = side(&self.vibrato.at(wrap(working)));
        let next = side(&self.vibrato.at(wrap(working + 1)));
        (here * (1.0 - fraction)) + (next * fraction)
    }

    fn reverb_step(&mut self, k: &Coefficients, input: Pair) -> Pair {
        let crossed = self.feedback.map(|feedback| Pair {
            left: input.left + (feedback.right * k.regen),
            right: input.right + (feedback.left * k.regen),
        });
        let first = Bank::cycle(&mut self.first, &k.first, crossed);
        let second = Bank::cycle(&mut self.second, &k.second, first.mixed());
        let third = Bank::cycle(&mut self.third, &k.third, second.mixed());
        self.feedback = third.mixed();
        third.sum()
    }
}

fn wrap(working: usize) -> usize {
    if working > VIBRATO_LENGTH { working - (VIBRATO_LENGTH + 1) } else { working }
}

fn low_pass(state: Pair, input: Pair, lowpass: f64) -> Pair {
    Pair {
        left: (state.left * (1.0 - lowpass)) + (input.left * lowpass),
        right: (state.right * (1.0 - lowpass)) + (input.right * lowpass),
    }
}
