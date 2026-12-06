// Ported from Verbity2 by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see PROVENANCE.md.

use alloc::vec;
use alloc::vec::Vec;

use lp_module::{MAX_SUB_BLOCK, Stereo};

use crate::numbers::{narrow, truncate};

pub(crate) const SQRT_OVERALL_SCALE: f64 = 1.043_281_061_914_602_2;
pub(crate) const STAGE_LENGTHS: [[f64; 5]; 5] = [
    [5003.0, 4349.0, 3323.0, 2141.0, 677.0],
    [4951.0, 4157.0, 2791.0, 1811.0, 643.0],
    [4919.0, 3929.0, 2767.0, 1733.0, 439.0],
    [4799.0, 3529.0, 2389.0, 1171.0, 349.0],
    [4751.0, 3329.0, 2347.0, 787.0, 281.0],
];
pub(crate) const SIZE_SPAN: f64 = 0.9;
pub(crate) const SMALLEST_SIZE: f64 = 0.1;
pub(crate) const FULL_REGEN: f64 = 0.000_32;
const OUTPUT_SCALE: f64 = 0.0016;
const DENORMAL: f64 = 1.18e-37;
const LARGEST_FPD: f64 = 4_294_967_295.0;
pub(crate) const STEREO_SPREAD: f32 = 0.01;
pub(crate) const SEEDS: [u32; 2] = [0x2545_F491, 0x1357_9BDF];
const RING_ROOM: usize = 256;
const RING_MARGIN: usize = 2 * MAX_SUB_BLOCK;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) size: f32,
    pub(crate) sustain: f32,
    pub(crate) mulch: f32,
    pub(crate) spread: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Coefficients {
    regen: f64,
    lowpass: f64,
    highpass: f64,
    interpolate_max: f64,
    pub(crate) lengths: [[Lengths; 5]; 5],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lengths {
    pub(crate) left: usize,
    pub(crate) right: usize,
}

impl Coefficients {
    pub(crate) fn new(controls: &Controls) -> Self {
        let room = f64::from(controls.size);
        let size = (room * room * SIZE_SPAN) + SMALLEST_SIZE;
        let unsustained = 1.0 - f64::from(controls.sustain);
        let mulch = f64::from(controls.mulch);
        let spread = f64::from(controls.spread.clamp(0.0, STEREO_SPREAD));
        Self {
            regen: (1.0 - unsustained * unsustained * unsustained) * FULL_REGEN,
            lowpass: (1.0 - (mulch * 0.75)) / SQRT_OVERALL_SCALE,
            highpass: (0.007 + (mulch * 0.022)) / SQRT_OVERALL_SCALE,
            interpolate_max: 0.07 + (mulch * 0.4),
            lengths: STAGE_LENGTHS.map(|stage| {
                stage.map(|length| Lengths {
                    left: truncate(length * size),
                    right: truncate(length * size * (1.0 + spread)),
                })
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Pair {
    left: f64,
    right: f64,
}

#[derive(Debug)]
struct Side {
    buffer: Vec<f64>,
    ring: usize,
    write: usize,
}

impl Side {
    fn new(longest: usize) -> Self {
        Self { buffer: vec![0.0; longest + 1], ring: 0, write: 0 }
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.ring = 0;
        self.write = 0;
    }

    fn back(&self, length: usize) -> usize {
        length.min(self.buffer.len() - 1)
    }

    fn fit_ring(&mut self, back: usize) {
        let fitted = (back + RING_ROOM).min(self.buffer.len());
        let too_short = back + RING_MARGIN > self.ring;
        let too_long = back + 2 * RING_ROOM < self.ring;
        if fitted != self.ring && (too_short || too_long) {
            self.resize_ring(fitted);
        }
    }

    fn resize_ring(&mut self, fitted: usize) {
        let old = self.ring;
        let kept = old.min(fitted);
        if let Some(ring) = self.buffer.get_mut(..old) {
            ring.rotate_left((self.write + old - kept) % old.max(1));
        }
        if let Some(unheard) = self.buffer.get_mut(old..fitted) {
            unheard.fill(0.0);
        }
        self.ring = fitted;
        self.write = kept % fitted;
    }

    fn listen_ahead(&mut self, length: usize, heard: &mut [f64]) {
        let back = self.back(length);
        self.fit_ring(back);
        let read =
            if self.write >= back { self.write - back } else { self.write + self.ring - back };
        let ring = self.buffer.get(..self.ring).unwrap_or(&[]);
        let (before, from_read) = ring.split_at(read.min(ring.len()));
        let (wrapped, unwrapped) = heard.split_at_mut(from_read.len().min(heard.len()));
        for (heard, cell) in wrapped.iter_mut().zip(from_read) {
            *heard = *cell;
        }
        for (heard, cell) in unwrapped.iter_mut().zip(before) {
            *heard = *cell;
        }
    }

    fn record(&mut self, recorded: &[f64]) {
        let ring = self.buffer.get_mut(..self.ring).unwrap_or(&mut []);
        let (before, from_write) = ring.split_at_mut(self.write.min(ring.len()));
        let (unwrapped, wrapped) = recorded.split_at(from_write.len().min(recorded.len()));
        for (cell, recorded) in from_write.iter_mut().zip(unwrapped) {
            *cell = *recorded;
        }
        for (cell, recorded) in before.iter_mut().zip(wrapped) {
            *cell = *recorded;
        }
        self.write = (self.write + recorded.len()) % self.ring.max(1);
    }
}

#[derive(Debug)]
struct Line {
    left: Side,
    right: Side,
}

impl Line {
    fn new(length: f64) -> Self {
        let widest = length * (1.0 + f64::from(STEREO_SPREAD));
        Self { left: Side::new(truncate(length)), right: Side::new(truncate(widest)) }
    }

    fn clear(&mut self) {
        self.left.clear();
        self.right.clear();
    }

    fn shortest_back(&self, lengths: Lengths) -> usize {
        self.left.back(lengths.left).min(self.right.back(lengths.right))
    }
}

type Stage = [Line; 5];
type Bank = [f64; 5];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Banks {
    left: Bank,
    right: Bank,
}

type Tap = [f64; MAX_SUB_BLOCK];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Taps {
    left: [Tap; 5],
    right: [Tap; 5],
}

impl Taps {
    const SILENT: Self = Self { left: [[0.0; MAX_SUB_BLOCK]; 5], right: [[0.0; MAX_SUB_BLOCK]; 5] };

    fn at(&self, frame: usize) -> Banks {
        Banks { left: bank_at(&self.left, frame), right: bank_at(&self.right, frame) }
    }

    fn put(&mut self, frame: usize, banks: &Banks) {
        put_bank(&mut self.left, frame, &banks.left);
        put_bank(&mut self.right, frame, &banks.right);
    }
}

fn bank_at(taps: &[Tap; 5], frame: usize) -> Bank {
    let [t0, t1, t2, t3, t4] = taps;
    [t0, t1, t2, t3, t4].map(|tap| tap.get(frame).copied().unwrap_or(0.0))
}

fn put_bank(taps: &mut [Tap; 5], frame: usize, bank: &Bank) {
    for (tap, value) in taps.iter_mut().zip(bank) {
        if let Some(cell) = tap.get_mut(frame) {
            *cell = *value;
        }
    }
}

fn householder([v0, v1, v2, v3, v4]: Bank) -> Bank {
    [
        (v0 * 3.0) - ((v1 + v2 + v3 + v4) * 2.0),
        (v1 * 3.0) - ((v0 + v2 + v3 + v4) * 2.0),
        (v2 * 3.0) - ((v0 + v1 + v3 + v4) * 2.0),
        (v3 * 3.0) - ((v0 + v1 + v2 + v4) * 2.0),
        (v4 * 3.0) - ((v0 + v1 + v2 + v3) * 2.0),
    ]
}

fn mixed(outputs: &Banks) -> Banks {
    Banks { left: householder(outputs.left), right: householder(outputs.right) }
}

fn crossed(mixed: Banks) -> Banks {
    let [l0, l1, l2, l3, l4] = mixed.left;
    let [r0, r1, r2, r3, r4] = mixed.right;
    Banks { left: [r0, l1, r2, l3, r4], right: [l0, r1, l2, r3, l4] }
}

fn total([v0, v1, v2, v3, v4]: Bank) -> f64 {
    (v0 + v1 + v2 + v3 + v4) * OUTPUT_SCALE
}

fn flushed(state: f64) -> f64 {
    if state.abs() < DENORMAL { 0.0 } else { state }
}

fn advance(fpd: &mut u32) {
    *fpd ^= *fpd << 13;
    *fpd ^= *fpd >> 17;
    *fpd ^= *fpd << 5;
}

#[derive(Debug)]
pub(crate) struct Room {
    stages: [Stage; 5],
    heard: [Taps; 5],
    recorded: [Taps; 5],
    tank: Tank,
}

impl Room {
    pub(crate) fn new() -> Self {
        Self {
            stages: STAGE_LENGTHS.map(|stage| stage.map(Line::new)),
            heard: [Taps::SILENT; 5],
            recorded: [Taps::SILENT; 5],
            tank: Tank::new(),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.stages.iter_mut().flatten().for_each(Line::clear);
        self.tank = Tank::new();
    }

    pub(crate) fn process(&mut self, k: &Coefficients, io: &mut Stereo) -> f32 {
        let mut peak = 0.0_f32;
        let ahead = self.frames_heard_ahead(k);
        for (left, right) in io.l.chunks_mut(ahead).zip(io.r.chunks_mut(ahead)) {
            let frames = left.len();
            self.listen_ahead(k, frames);
            for (frame, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                let input = Pair { left: f64::from(*left), right: f64::from(*right) };
                let output = self.tank.frame(k, frame, &self.heard, &mut self.recorded, input);
                *left = narrow(output.left);
                *right = narrow(output.right);
                peak = peak.max(left.abs()).max(right.abs());
            }
            self.record(frames);
        }
        peak
    }

    fn listen_ahead(&mut self, k: &Coefficients, frames: usize) {
        let stages = self.stages.iter_mut().zip(&k.lengths).zip(&mut self.heard);
        for ((lines, lengths), taps) in stages {
            let lines =
                lines.iter_mut().zip(lengths).zip(taps.left.iter_mut().zip(&mut taps.right));
            for ((sides, lengths), (left, right)) in lines {
                sides.left.listen_ahead(lengths.left, left.get_mut(..frames).unwrap_or(&mut []));
                sides.right.listen_ahead(lengths.right, right.get_mut(..frames).unwrap_or(&mut []));
            }
        }
    }

    fn record(&mut self, frames: usize) {
        for (lines, taps) in self.stages.iter_mut().zip(&self.recorded) {
            for (sides, (left, right)) in lines.iter_mut().zip(taps.left.iter().zip(&taps.right)) {
                sides.left.record(left.get(..frames).unwrap_or(&[]));
                sides.right.record(right.get(..frames).unwrap_or(&[]));
            }
        }
    }

    fn frames_heard_ahead(&self, k: &Coefficients) -> usize {
        self.stages
            .iter()
            .flatten()
            .zip(k.lengths.iter().flatten())
            .map(|(line, lengths)| line.shortest_back(*lengths))
            .fold(MAX_SUB_BLOCK, usize::min)
            .max(1)
    }
}

#[derive(Debug)]
struct Tank {
    feedback: Banks,
    previous: Banks,
    high_pass: Pair,
    low_pass: Pair,
    fpd: [u32; 2],
}

impl Tank {
    fn new() -> Self {
        Self {
            feedback: Banks::default(),
            previous: Banks::default(),
            high_pass: Pair::default(),
            low_pass: Pair::default(),
            fpd: SEEDS,
        }
    }

    fn frame(
        &mut self,
        k: &Coefficients,
        frame: usize,
        heard: &[Taps; 5],
        recorded: &mut [Taps; 5],
        input: Pair,
    ) -> Pair {
        let input = self.high_passed(k, input);
        let [fpd_left, fpd_right] = self.fpd.map(f64::from);
        let interpolate = Pair {
            left: k.interpolate_max + (k.interpolate_max * (fpd_left / LARGEST_FPD)),
            right: k.interpolate_max + (k.interpolate_max * (fpd_right / LARGEST_FPD)),
        };
        self.soften_feedback(interpolate);
        let regenerated = |feedback: f64| feedback * (k.regen * (1.0 - (feedback * k.regen).abs()));
        let mut signal = Banks {
            left: self.feedback.left.map(|feedback| input.left + regenerated(feedback)),
            right: self.feedback.right.map(|feedback| input.right + regenerated(feedback)),
        };
        let mut outputs = Banks::default();
        for (stage, (heard, recorded)) in heard.iter().zip(recorded.iter_mut()).enumerate() {
            if stage > 0 {
                signal = mixed(&outputs);
            }
            recorded.put(frame, &signal);
            outputs = heard.at(frame);
        }
        self.feedback = crossed(mixed(&outputs));
        let output = Pair { left: total(outputs.left), right: total(outputs.right) };
        let output = self.low_passed(k, output);
        self.fpd.iter_mut().for_each(advance);
        output
    }

    fn high_passed(&mut self, k: &Coefficients, input: Pair) -> Pair {
        let state =
            Pair { left: flushed(self.high_pass.left), right: flushed(self.high_pass.right) };
        self.high_pass = Pair {
            left: (state.left * (1.0 - k.highpass)) + (input.left * k.highpass),
            right: (state.right * (1.0 - k.highpass)) + (input.right * k.highpass),
        };
        Pair { left: input.left - self.high_pass.left, right: input.right - self.high_pass.right }
    }

    fn soften_feedback(&mut self, interpolate: Pair) {
        let sides = [
            (&mut self.feedback.left, &mut self.previous.left, interpolate.left),
            (&mut self.feedback.right, &mut self.previous.right, interpolate.right),
        ];
        for (feedback, previous, interpolate) in sides {
            for (feedback, previous) in feedback.iter_mut().zip(previous.iter_mut()) {
                *feedback = (*feedback * (1.0 - interpolate)) + (*previous * interpolate);
                *previous = *feedback;
            }
        }
    }

    fn low_passed(&mut self, k: &Coefficients, input: Pair) -> Pair {
        let state = Pair { left: flushed(self.low_pass.left), right: flushed(self.low_pass.right) };
        self.low_pass = Pair {
            left: (state.left * (1.0 - k.lowpass)) + (input.left * k.lowpass),
            right: (state.right * (1.0 - k.lowpass)) + (input.right * k.lowpass),
        };
        self.low_pass
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use lp_dsp::noise::Noise;

    use super::Side;

    const LONGEST: usize = 5055;
    const CELLS_PER_SUB_BLOCK_OF_FASTEST_GLIDE: usize = 2;

    struct Tape {
        heard: Vec<f64>,
    }

    impl Tape {
        fn cycle(&mut self, length: usize, input: f64) -> f64 {
            self.heard.push(input);
            let now = self.heard.len() - 1;
            now.checked_sub(length.min(LONGEST)).map_or(0.0, |then| self.heard[then])
        }
    }

    fn glide(from: usize, to: usize) -> impl Iterator<Item = usize> {
        let steps = from.abs_diff(to) / CELLS_PER_SUB_BLOCK_OF_FASTEST_GLIDE;
        (0..=steps).map(move |step| {
            let moved = step * CELLS_PER_SUB_BLOCK_OF_FASTEST_GLIDE;
            if to > from { from + moved } else { from - moved }
        })
    }

    fn held(length: usize, sub_blocks: usize) -> impl Iterator<Item = usize> {
        core::iter::repeat_n(length, sub_blocks)
    }

    fn play(side: &mut Side, tape: &mut Tape, noise: &mut Noise, lengths: &[usize]) {
        let mut sub_block = (1..=16).cycle();
        for length in lengths {
            let frames = sub_block.next().unwrap_or(16).min(side.back(*length).max(1));
            let mut heard = [0.0; 16];
            side.listen_ahead(*length, &mut heard[..frames]);
            let fed: Vec<f64> = (0..frames).map(|_| f64::from(noise.bipolar())).collect();
            for (heard, input) in heard.iter().zip(&fed) {
                assert_eq!(heard.to_bits(), tape.cycle(*length, *input).to_bits(), "{length}");
            }
            side.record(&fed);
        }
    }

    #[test]
    fn a_line_hears_exactly_what_it_was_fed_while_its_length_glides_or_jumps_after_a_clear() {
        let mut noise = Noise::new(4);
        let mut side = Side::new(LONGEST);
        let mut tape = Tape { heard: Vec::new() };
        let lengths: Vec<usize> = held(500, 2_000)
            .chain(glide(500, LONGEST + 40))
            .chain(held(LONGEST + 40, 1_000))
            .chain(glide(LONGEST, 28))
            .chain(held(28, 500))
            .chain(glide(28, 3_000))
            .chain(held(3_000, 800))
            .collect();
        play(&mut side, &mut tape, &mut noise, &lengths);
        side.clear();
        let mut tape = Tape { heard: Vec::new() };
        let after_clear: Vec<usize> =
            held(4_000, 1_000).chain(glide(4_000, 1_200)).chain(held(1_200, 500)).collect();
        play(&mut side, &mut tape, &mut noise, &after_clear);
    }
}
