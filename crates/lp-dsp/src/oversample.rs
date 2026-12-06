use crate::math;

const PASS_HZ_PER_RATE: f32 = 20_000.0 / 48_000.0;
const FIRST_SECTIONS: usize = 8;
const SECOND_SECTIONS: usize = 4;
const SERIES_TERMS: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Section {
    coefficient: f32,
    input: f32,
    output: f32,
}

impl Section {
    fn process(&mut self, x: f32) -> f32 {
        let y = self.input + self.coefficient * (x - self.output);
        self.input = x;
        self.output = math::flush(y);
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Halfband<const SECTIONS: usize> {
    sections: [Section; SECTIONS],
}

impl<const SECTIONS: usize> Halfband<SECTIONS> {
    #[must_use]
    pub fn new(transition: f32) -> Self {
        let coefficients = design::<SECTIONS>(transition);
        Self {
            sections: coefficients.map(|coefficient| Section {
                coefficient,
                input: 0.0,
                output: 0.0,
            }),
        }
    }

    pub fn reset(&mut self) {
        for section in &mut self.sections {
            section.input = 0.0;
            section.output = 0.0;
        }
    }

    fn branches(&mut self, mut even: f32, mut odd: f32) -> (f32, f32) {
        for (index, section) in self.sections.iter_mut().enumerate() {
            if index % 2 == 0 {
                even = section.process(even);
            } else {
                odd = section.process(odd);
            }
        }
        (even, odd)
    }

    pub fn up(&mut self, x: f32) -> [f32; 2] {
        let (even, odd) = self.branches(x, x);
        [even, odd]
    }

    pub fn down(&mut self, [first, second]: [f32; 2]) -> f32 {
        let (even, odd) = self.branches(second, first);
        f32::midpoint(even, odd)
    }
}

fn design<const SECTIONS: usize>(transition: f32) -> [f32; SECTIONS] {
    let order = math::from_usize(SECTIONS * 2 + 1);
    let edge = math::tan((1.0 - 2.0 * transition) * core::f32::consts::FRAC_PI_4);
    let k = edge * edge;
    let root = math::sqrt(math::sqrt(1.0 - k * k));
    let e = 0.5 * (1.0 - root) / (1.0 + root);
    let e4 = e * e * e * e;
    let q = e * (1.0 + e4 * (2.0 + e4 * (15.0 + 150.0 * e4)));
    let power = |exponent: i32| math::powi(q, exponent);
    core::array::from_fn(|index| {
        let angle = math::from_usize(index + 1) * core::f32::consts::PI / order;
        let mut upper = 0.0;
        let mut lower = 0.5;
        let mut sign = 1.0;
        for (term, turns) in (0..SERIES_TERMS).zip([0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]) {
            upper += sign * power(term * (term + 1)) * math::sin((2.0 * turns + 1.0) * angle);
            if term > 0 {
                lower += sign * power(term * term) * math::cos(2.0 * turns * angle);
            }
            sign = -sign;
        }
        let ratio = math::sqrt(math::sqrt(q)) * upper / lower;
        let squared = ratio * ratio;
        let x = math::sqrt((1.0 - squared * k) * (1.0 - squared / k)) / (1.0 + squared);
        (1.0 - x) / (1.0 + x)
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Stage<const SECTIONS: usize> {
    up: Halfband<SECTIONS>,
    down: Halfband<SECTIONS>,
}

impl<const SECTIONS: usize> Stage<SECTIONS> {
    fn new(transition: f32) -> Self {
        Self { up: Halfband::new(transition), down: Halfband::new(transition) }
    }

    fn reset(&mut self) {
        self.up.reset();
        self.down.reset();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oversample2 {
    stage: Stage<FIRST_SECTIONS>,
}

impl Default for Oversample2 {
    fn default() -> Self {
        Self { stage: Stage::new(0.5 - PASS_HZ_PER_RATE) }
    }
}

impl Oversample2 {
    pub fn reset(&mut self) {
        self.stage.reset();
    }

    pub fn process(&mut self, x: f32, mut shape: impl FnMut(f32) -> f32) -> f32 {
        let shaped = self.stage.up.up(x).map(&mut shape);
        self.stage.down.down(shaped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oversample4 {
    outer: Stage<FIRST_SECTIONS>,
    inner: Stage<SECOND_SECTIONS>,
}

impl Default for Oversample4 {
    fn default() -> Self {
        Self {
            outer: Stage::new(0.5 - PASS_HZ_PER_RATE),
            inner: Stage::new(0.5 - PASS_HZ_PER_RATE / 2.0 - 0.02),
        }
    }
}

impl Oversample4 {
    pub fn reset(&mut self) {
        self.outer.reset();
        self.inner.reset();
    }

    pub fn process(&mut self, x: f32, mut shape: impl FnMut(f32) -> f32) -> f32 {
        let inner = &mut self.inner;
        let shaped = self.outer.up.up(x).map(|x| {
            let shaped = inner.up.up(x).map(&mut shape);
            inner.down.down(shaped)
        });
        self.outer.down.down(shaped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phasor::Phasor;

    const FS: f32 = 48_000.0;

    fn tone(hz: f32, mut process: impl FnMut(f32) -> f32) -> [f32; 2048] {
        let mut phasor = Phasor::default();
        let mut out = [0.0; 2048];
        for _ in 0..4096 {
            process(math::sin(math::TAU * phasor.tick(hz / FS)));
        }
        out.fill_with(|| process(math::sin(math::TAU * phasor.tick(hz / FS))));
        out
    }

    fn level_at(signal: &[f32], hz: f32) -> f32 {
        let (mut re, mut im) = (0.0, 0.0);
        for (frame, x) in signal.iter().enumerate() {
            let turns = math::from_usize(frame) / math::from_usize(signal.len());
            let window = 0.5 - 0.5 * math::cos(math::TAU * turns);
            let phase = math::TAU * math::from_usize(frame) * hz / FS;
            re += window * x * math::cos(phase);
            im += window * x * math::sin(phase);
        }
        let level = 4.0 * math::sqrt(re * re + im * im) / math::from_usize(signal.len());
        20.0 * math::log10(level.max(1.0e-9))
    }

    #[test]
    fn nothing_changes_level_up_to_the_top_of_hearing_when_nothing_is_shaped() {
        for hz in [50.0, 1000.0, 10_000.0, 18_000.0, 20_000.0] {
            let mut twice = Oversample2::default();
            let mut four = Oversample4::default();
            let two = level_at(&tone(hz, |x| twice.process(x, |x| x)), hz);
            let four = level_at(&tone(hz, |x| four.process(x, |x| x)), hz);
            assert!(two.abs() < 0.2, "{two} dB at {hz} twice");
            assert!(four.abs() < 0.2, "{four} dB at {hz} four times");
        }
    }

    #[test]
    fn the_images_a_shaper_would_see_are_far_below_the_signal() {
        for hz in [1000.0, 10_000.0, 19_000.0] {
            let mut half = Halfband::<FIRST_SECTIONS>::new(0.5 - PASS_HZ_PER_RATE);
            let mut phasor = Phasor::default();
            let mut doubled = [0.0; 4096];
            for _ in 0..2048 {
                half.up(math::sin(math::TAU * phasor.tick(hz / FS)));
            }
            for pair in doubled.as_chunks_mut::<2>().0 {
                *pair = half.up(math::sin(math::TAU * phasor.tick(hz / FS)));
            }
            let image = level_at(&doubled, (FS - hz) / 2.0);
            assert!(image < -80.0, "{image} dB image of {hz}");
        }
    }

    #[test]
    fn what_a_shaper_adds_above_hearing_does_not_come_back_as_other_notes() {
        let hz = 9_000.0;
        let cube = |x: f32| x * x * x;
        let folded_by_the_third_harmonic = FS - 3.0 * hz;
        let plain = level_at(&tone(hz, cube), folded_by_the_third_harmonic);
        let mut four = Oversample4::default();
        let clean = level_at(&tone(hz, |x| four.process(x, cube)), folded_by_the_third_harmonic);
        assert!(plain > -15.0 && clean < -80.0, "{plain} dB became {clean} dB");
    }

    #[test]
    fn the_first_frame_out_already_carries_sound_and_lows_lag_by_a_few_frames_only() {
        let mut four = Oversample4::default();
        let mut response = [0.0; 512];
        let mut impulse = 1.0;
        for slot in &mut response {
            *slot = four.process(impulse, |x| x);
            impulse = 0.0;
        }
        let weight: f32 = response.iter().sum();
        let moment: f32 =
            response.iter().enumerate().map(|(frame, x)| math::from_usize(frame) * x).sum();
        let lag = moment / weight;
        assert!(response[0] != 0.0 && lag < 6.0, "{} then {lag} frames", response[0]);
    }

    #[test]
    fn rings_down_to_exact_zero_and_resets() {
        let mut four = Oversample4::default();
        four.process(1.0, |x| x);
        let mut reset = four;
        reset.reset();
        assert_eq!(reset.process(0.0, |x| x).to_bits(), 0.0_f32.to_bits());
        for _ in 0..20_000 {
            four.process(0.0, |x| x);
        }
        assert_eq!(four.process(0.0, |x| x), 0.0);
    }
}
