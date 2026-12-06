// Port of clouds/dsp/fx/fx_engine.h, diffuser.h and reverb.h, Copyright 2014 Emilie Gillet, MIT licence; see PROVENANCE.md.

use alloc::vec;
use alloc::vec::Vec;

use lp_dsp::math;
use mi_plaits_dsp::utils::cosine_oscillator::{CosineOscillator, CosineOscillatorMode};

use crate::rate::Rate;

const LFO_UPDATE_MASK: usize = 31;
const LFO_UPDATE_FRAMES: f32 = 32.0;
const DIFFUSER_LINES: [usize; 8] = [126, 180, 269, 444, 151, 205, 245, 405];
const DIFFUSER_ALL_PASS: f32 = 0.625;
const REVERB_LINES: [usize; 10] = [113, 162, 241, 399, 1653, 2038, 3411, 1913, 1663, 4782];
const REVERB_LFO_HZ: [f32; 2] = [0.5, 0.3];
const SMEAR_OFFSET: f32 = 10.0;
const SMEAR_DEPTH: f32 = 60.0;
const SMEAR_WRITE: usize = 100;
const LONG_DELAY_OFFSET: f32 = 4_680.0;
const LONG_DELAY_DEPTH: f32 = 100.0;
const LOOP_LINES: core::ops::Range<usize> = 4..10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line {
    base: usize,
    length: usize,
}

impl Line {
    fn tail(self) -> usize {
        self.length - 1
    }
}

fn lines<const N: usize>(upstream: [usize; N], rate: Rate) -> ([Line; N], usize) {
    let mut base = 0;
    let lines = upstream.map(|length| {
        let line = Line { base, length: rate.length(length) };
        base += line.length + 1;
        line
    });
    (lines, base.next_power_of_two())
}

#[derive(Debug)]
struct Memory {
    buffer: Vec<f32>,
    mask: usize,
    write_ptr: usize,
    lfo: [CosineOscillator; 2],
}

struct Context<'a> {
    buffer: &'a mut [f32],
    mask: usize,
    write_ptr: usize,
    accumulator: f32,
    previous_read: f32,
    lfo_value: [f32; 2],
}

impl Memory {
    fn new(size: usize) -> Self {
        Self {
            buffer: vec![0.0; size],
            mask: size - 1,
            write_ptr: 0,
            lfo: [CosineOscillator::default(), CosineOscillator::default()],
        }
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_ptr = 0;
    }

    fn set_lfo_frequency(&mut self, lfo: usize, frequency: f32) {
        if let Some(lfo) = self.lfo.get_mut(lfo) {
            lfo.init(frequency * LFO_UPDATE_FRAMES, CosineOscillatorMode::Approximate);
        }
    }

    fn start(&mut self) -> Context<'_> {
        self.write_ptr = if self.write_ptr == 0 { self.mask } else { self.write_ptr - 1 };
        let [one, other] = &mut self.lfo;
        let lfo_value = if self.write_ptr & LFO_UPDATE_MASK == 0 {
            [one.next(), other.next()]
        } else {
            [one.value(), other.value()]
        };
        Context {
            buffer: &mut self.buffer,
            mask: self.mask,
            write_ptr: self.write_ptr,
            accumulator: 0.0,
            previous_read: 0.0,
            lfo_value,
        }
    }
}

impl Context<'_> {
    fn at(&self, index: usize) -> usize {
        (self.write_ptr + index) & self.mask
    }

    fn load(&mut self, value: f32) {
        self.accumulator = value;
    }

    fn read_value(&mut self, value: f32, scale: f32) {
        self.accumulator += value * scale;
    }

    fn take(&mut self, scale: f32) -> f32 {
        let value = self.accumulator;
        self.accumulator *= scale;
        value
    }

    fn write(&mut self, line: Line, offset: usize, scale: f32) {
        let at = self.at(line.base + offset);
        if let Some(cell) = self.buffer.get_mut(at) {
            *cell = math::flush(self.accumulator);
        }
        self.accumulator *= scale;
    }

    fn write_all_pass(&mut self, line: Line, offset: usize, scale: f32) {
        self.write(line, offset, scale);
        self.accumulator += self.previous_read;
    }

    fn read(&mut self, line: Line, offset: usize, scale: f32) {
        let value = self.buffer.get(self.at(line.base + offset)).copied().unwrap_or(0.0);
        self.previous_read = value;
        self.accumulator += value * scale;
    }

    fn lp(&mut self, state: &mut f32, coefficient: f32) {
        *state = math::flush(*state + coefficient * (self.accumulator - *state));
        self.accumulator = *state;
    }

    fn interpolate(&mut self, line: Line, offset: f32, lfo: usize, amplitude: f32, scale: f32) {
        let offset = offset + amplitude * self.lfo_value.get(lfo).copied().unwrap_or(0.0);
        let integral = math::to_usize(offset);
        let fractional = offset - math::from_usize(integral);
        let a = self.buffer.get(self.at(integral + line.base)).copied().unwrap_or(0.0);
        let b = self.buffer.get(self.at(integral + line.base + 1)).copied().unwrap_or(0.0);
        let x = a + (b - a) * fractional;
        self.previous_read = x;
        self.accumulator += x * scale;
    }

    fn all_pass(&mut self, line: Line, read_scale: f32, write_scale: f32) {
        self.read(line, line.tail(), read_scale);
        self.write_all_pass(line, 0, write_scale);
    }
}

#[derive(Debug)]
pub(crate) struct Diffuser {
    memory: Memory,
    lines: [Line; 8],
    amount: f32,
}

impl Diffuser {
    pub(crate) fn new(rate: Rate) -> Self {
        let (lines, size) = lines(DIFFUSER_LINES, rate);
        Self { memory: Memory::new(size), lines, amount: 0.0 }
    }

    pub(crate) fn clear(&mut self) {
        self.memory.clear();
    }

    pub(crate) fn set_amount(&mut self, amount: f32) {
        self.amount = amount;
    }

    pub(crate) fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let kap = DIFFUSER_ALL_PASS;
        let [l1, l2, l3, l4, r1, r2, r3, r4] = self.lines;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let mut c = self.memory.start();
            c.read_value(*l, 1.0);
            for line in [l1, l2, l3, l4] {
                c.all_pass(line, kap, -kap);
            }
            let wet = c.take(0.0);
            *l += self.amount * (wet - *l);

            c.read_value(*r, 1.0);
            for line in [r1, r2, r3, r4] {
                c.all_pass(line, kap, -kap);
            }
            let wet = c.take(0.0);
            *r += self.amount * (wet - *r);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ReverbSettings {
    pub(crate) amount: f32,
    pub(crate) input_gain: f32,
    pub(crate) time: f32,
    pub(crate) diffusion: f32,
    pub(crate) lp: f32,
}

#[derive(Debug)]
pub(crate) struct Reverb {
    memory: Memory,
    lines: [Line; 10],
    rate: Rate,
    lp_decay_1: f32,
    lp_decay_2: f32,
}

impl Reverb {
    pub(crate) fn new(rate: Rate) -> Self {
        let (lines, size) = lines(REVERB_LINES, rate);
        let mut reverb =
            Self { memory: Memory::new(size), lines, rate, lp_decay_1: 0.0, lp_decay_2: 0.0 };
        reverb.clear();
        reverb
    }

    pub(crate) fn clear(&mut self) {
        self.memory.clear();
        for (lfo, hz) in REVERB_LFO_HZ.iter().enumerate() {
            self.memory.set_lfo_frequency(lfo, hz / self.rate.sample_rate);
        }
        self.lp_decay_1 = 0.0;
        self.lp_decay_2 = 0.0;
    }

    pub(crate) fn loop_frames(&self) -> usize {
        self.lines.get(LOOP_LINES).map_or(0, |lines| lines.iter().map(|line| line.length).sum())
    }

    pub(crate) fn process(
        &mut self,
        settings: &ReverbSettings,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let [
            smear,
            input_2,
            input_3,
            input_4,
            left_1,
            left_2,
            left_delay,
            right_1,
            right_2,
            right_delay,
        ] = self.lines;
        let kap = settings.diffusion;
        let klp = settings.lp;
        let krt = settings.time;
        let amount = settings.amount;
        let gain = settings.input_gain;
        let smear_offset = self.rate.frames(SMEAR_OFFSET);
        let smear_depth = self.rate.frames(SMEAR_DEPTH);
        let smear_write = self.rate.length(SMEAR_WRITE);
        let long_offset = self.rate.frames(LONG_DELAY_OFFSET);
        let long_depth = self.rate.frames(LONG_DELAY_DEPTH);
        let mut lp_1 = self.lp_decay_1;
        let mut lp_2 = self.lp_decay_2;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let mut c = self.memory.start();

            c.interpolate(smear, smear_offset, 0, smear_depth, 1.0);
            c.write(smear, smear_write, 0.0);

            c.read_value(*l + *r, gain);
            for line in [smear, input_2, input_3, input_4] {
                c.all_pass(line, kap, -kap);
            }
            let apout = c.take(1.0);

            c.load(apout);
            c.interpolate(right_delay, long_offset, 1, long_depth, krt);
            c.lp(&mut lp_1, klp);
            c.all_pass(left_1, -kap, kap);
            c.all_pass(left_2, kap, -kap);
            c.write(left_delay, 0, 2.0);
            let wet = c.take(0.0);
            *l += (wet - *l) * amount;

            c.load(apout);
            c.read(left_delay, left_delay.tail(), krt);
            c.lp(&mut lp_2, klp);
            c.all_pass(right_1, kap, -kap);
            c.all_pass(right_2, -kap, kap);
            c.write(right_delay, 0, 2.0);
            let wet = c.take(0.0);
            *r += (wet - *r) * amount;
        }
        self.lp_decay_1 = lp_1;
        self.lp_decay_2 = lp_2;
    }
}
