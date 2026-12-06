// Ported from TapeDelay2, with the regeneration of PitchDelay, by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see PROVENANCE.md.

use alloc::vec;
use alloc::vec::Vec;

use lp_dsp::math;
use lp_module::Stereo;

use crate::numbers::{narrow, truncate, widen};

const GOLDEN_RATIO: f64 = core::f64::consts::GOLDEN_RATIO;
const SWEEP_PER_POWER: f64 = 0.05;
const FULL_TURN: f64 = core::f64::consts::TAU;
const PI: f64 = core::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) regen: f32,
    pub(crate) frequency: f32,
    pub(crate) resonance: f32,
    pub(crate) flutter: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Bandpass {
    a0: f64,
    a2: f64,
    b1: f64,
    b2: f64,
}

impl Bandpass {
    fn new(frequency: f64, resonance: f64) -> Self {
        let k = f64::from(math::tan(narrow(PI * frequency)));
        let norm = 1.0 / (1.0 + k / resonance + k * k);
        let a0 = k / resonance * norm;
        Self {
            a0,
            a2: -a0,
            b1: 2.0 * (k * k - 1.0) * norm,
            b2: (1.0 - k / resonance + k * k) * norm,
        }
    }

    fn filter(&self, state: &mut [f64; 2], input: f64) -> f64 {
        let output = (input * self.a0) + state[0];
        state[0] = -(output * self.b1) + state[1];
        state[1] = (input * self.a2) - (output * self.b2);
        output
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Coefficients {
    feedback: f64,
    regen_filter: Bandpass,
    out_filter: Bandpass,
    flutter_power: f64,
    flutter_reach: f64,
}

impl Coefficients {
    pub(crate) fn new(controls: &Controls) -> Self {
        let c = f64::from(controls.frequency);
        let d = f64::from(controls.resonance);
        let e = f64::from(controls.flutter);
        let frequency = (c * c * c * 0.4) + 0.0001;
        let resonance = d * d + 0.01;
        Self {
            feedback: f64::from(controls.regen),
            regen_filter: Bandpass::new(frequency, resonance),
            out_filter: Bandpass::new(frequency, resonance * GOLDEN_RATIO),
            flutter_power: e * e * e * e * e,
            flutter_reach: (frequency * 0.09) + 0.025,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Pair {
    pub(crate) left: f64,
    pub(crate) right: f64,
}

fn lerp(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

#[derive(Debug)]
struct Reel {
    cells: Vec<f64>,
    previous: f64,
    position: f64,
    origin: f64,
    sweep: f64,
    regen_state: [f64; 2],
    out_state: [f64; 2],
}

impl Reel {
    fn new(cells: usize, origin: f64) -> Self {
        Self {
            cells: vec![0.0; cells],
            previous: 0.0,
            position: origin,
            origin,
            sweep: 0.0,
            regen_state: [0.0; 2],
            out_state: [0.0; 2],
        }
    }

    fn clear(&mut self) {
        self.cells.fill(0.0);
        self.previous = 0.0;
        self.position = self.origin;
        self.sweep = 0.0;
        self.regen_state = [0.0; 2];
        self.out_state = [0.0; 2];
    }

    fn head(&self) -> f64 {
        self.cells.get(truncate(self.position)).copied().unwrap_or(0.0)
    }

    fn speed(&mut self, k: &Coefficients, base: f64, input: f64) -> f64 {
        let flutter = k.flutter_power * base * k.flutter_reach;
        let speed = base + (flutter * (math::sin_f64(self.sweep) + 1.0));
        self.sweep += SWEEP_PER_POWER * input * input;
        if self.sweep > FULL_TURN {
            self.sweep -= FULL_TURN;
        }
        speed
    }

    fn record(&mut self, k: &Coefficients, sample: f64, speed: f64) -> f64 {
        let length = self.cells.len();
        let sample = k.regen_filter.filter(&mut self.regen_state, sample);
        let mut place = truncate(self.position);
        self.position -= speed;
        if self.position < 0.0 {
            self.position += widen(length);
        }
        let reached = truncate(self.position);
        let increment = (sample - self.previous) / speed;
        if let Some(cell) = self.cells.get_mut(place) {
            *cell = self.previous;
        }
        for _ in 0..length {
            if place == reached {
                break;
            }
            if let Some(cell) = self.cells.get_mut(place) {
                *cell = self.previous;
            }
            self.previous += increment;
            place = place.checked_sub(1).unwrap_or(length - 1);
        }
        self.previous = sample;
        let played = self.head();
        k.out_filter.filter(&mut self.out_state, played)
    }
}

#[derive(Debug)]
pub(crate) struct Tape {
    left: Reel,
    right: Reel,
}

impl Tape {
    pub(crate) fn new(cells: usize, origin: f64) -> Self {
        Self { left: Reel::new(cells, origin), right: Reel::new(cells, origin) }
    }

    pub(crate) fn cells(&self) -> usize {
        self.left.cells.len()
    }

    pub(crate) fn clear(&mut self) {
        self.left.clear();
        self.right.clear();
    }

    pub(crate) fn frame(
        &mut self,
        k: &Coefficients,
        speed: f64,
        crossing: f64,
        input: Pair,
    ) -> Pair {
        let speed_left = self.left.speed(k, speed, input.left);
        let speed_right = self.right.speed(k, speed, input.right);
        let heads =
            Pair { left: math::sin_f64(self.left.head()), right: math::sin_f64(self.right.head()) };
        let fed = Pair {
            left: lerp(heads.left, heads.right, crossing),
            right: lerp(heads.right, heads.left, crossing),
        };
        let both = f64::midpoint(input.left, input.right);
        let into = Pair {
            left: lerp(input.left, both, crossing),
            right: lerp(input.right, 0.0, crossing),
        };
        let regenerated = |fed: f64| fed * (k.feedback * (3.0 - (fed * 2.0).abs()));
        Pair {
            left: self.left.record(k, into.left + regenerated(fed.left), speed_left),
            right: self.right.record(k, into.right + regenerated(fed.right), speed_right),
        }
    }

    pub(crate) fn process(
        &mut self,
        k: &Coefficients,
        speeds: impl Iterator<Item = f64>,
        crossings: impl Iterator<Item = f64>,
        io: &mut Stereo,
    ) -> f32 {
        let mut peak = 0.0_f32;
        let frames = io.l.iter_mut().zip(io.r.iter_mut()).zip(speeds.zip(crossings));
        for ((left, right), (speed, crossing)) in frames {
            let input = Pair { left: f64::from(*left), right: f64::from(*right) };
            let output = self.frame(k, speed, crossing, input);
            *left = narrow(output.left);
            *right = narrow(output.right);
            peak = peak.max(left.abs()).max(right.abs());
        }
        peak
    }
}
