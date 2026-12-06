// Ported from Junologue chorus by Peter Allwin, Copyright 2020 Peter Allwin, MIT licence, and the delay line, LFO and one-pole filter of the logue SDK, Copyright (c) 2018 KORG INC., BSD 3-Clause licence; see PROVENANCE.md.

use lp_dsp::math;

pub(crate) const SAMPLE_RATE: f32 = 48_000.0;
const LINE: usize = 512;
const MASK: u32 = 511;
#[expect(clippy::excessive_precision, reason = "the logue SDK's q31_to_f32_c as printed")]
const Q31_TO_F32: f32 = 4.656_612_873_077_39e-10;
const F32_TO_Q31: f32 = 2_147_483_647.0;
const LFO_START: i32 = i32::MIN;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Span {
    pub(crate) min: f32,
    pub(crate) max: f32,
}

pub(crate) const DELAY_TIMES: [Span; 2] =
    [Span { min: 0.001_54, max: 0.005_15 }, Span { min: 0.001_51, max: 0.005_40 }];
pub(crate) const RATES: [f32; 2] = [0.513, 0.863];
pub(crate) const PRE_CUTOFF: Span = Span { min: 2_000.0, max: 23_500.0 };
pub(crate) const POST_CUTOFF: Span = Span { min: 6_000.0, max: 23_500.0 };
pub(crate) const LONGEST_SECONDS: f32 = 0.005_40;

pub(crate) fn soft_limit(x: f32) -> f32 {
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

pub(crate) fn linint(fraction: f32, from: f32, to: f32) -> f32 {
    from + fraction * (to - from)
}

#[expect(clippy::cast_possible_truncation, reason = "the C (q31_t) cast of a value inside q31")]
pub(crate) fn to_q31(x: f32) -> i32 {
    (x * F32_TO_Q31) as i32
}

#[expect(clippy::cast_precision_loss, reason = "the C (float) cast of a q31 phase")]
pub(crate) fn from_q31(q: i32) -> f32 {
    q as f32 * Q31_TO_F32
}

pub(crate) fn tan_pi(x: f32) -> f32 {
    math::tan(core::f32::consts::PI * x)
}

#[derive(Debug, Clone)]
struct DelayLine {
    line: [f32; LINE],
    write: u32,
}

impl Default for DelayLine {
    fn default() -> Self {
        Self { line: [0.0; LINE], write: 0 }
    }
}

impl DelayLine {
    fn write(&mut self, sample: f32) {
        if let Some(slot) = self.line.get_mut(index(self.write)) {
            *slot = sample;
        }
        self.write = self.write.wrapping_sub(1);
    }

    fn read(&self, position: u32) -> f32 {
        self.line.get(index(self.write.wrapping_add(position))).copied().unwrap_or(0.0)
    }

    fn read_frac(&self, position: f32) -> f32 {
        let base = u32::try_from(math::to_usize(position)).unwrap_or(0);
        let fraction = position - math::from_usize(math::to_usize(position));
        linint(fraction, self.read(base), self.read(base.wrapping_add(1)))
    }
}

fn index(position: u32) -> usize {
    usize::try_from(position & MASK).unwrap_or(0)
}

#[derive(Debug, Clone, Copy)]
struct Lfo {
    phase: i32,
    step: i32,
}

impl Default for Lfo {
    fn default() -> Self {
        Self { phase: LFO_START, step: 0 }
    }
}

impl Lfo {
    fn set_hz(&mut self, hz: f32) {
        self.step = to_q31(2.0 * hz * (1.0 / SAMPLE_RATE));
    }

    fn cycle(&mut self) {
        self.phase = self.phase.wrapping_add(self.step);
    }

    fn triangle(self) -> f32 {
        from_q31(self.phase).abs()
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct OnePole {
    ff0: f32,
    ff1: f32,
    fb1: f32,
    z1: f32,
}

impl OnePole {
    pub(crate) fn set_low_pass(&mut self, k: f32) {
        let (above, below) = (k + 1.0, k - 1.0);
        self.ff0 = k / above;
        self.ff1 = self.ff0;
        self.fb1 = below / above;
    }

    pub(crate) fn set_cutoff(&mut self, span: Span, tone: f32) {
        self.set_low_pass(tan_pi(linint(
            tone * tone,
            span.min / SAMPLE_RATE,
            span.max / SAMPLE_RATE,
        )));
    }

    pub(crate) fn process(&mut self, x: f32) -> f32 {
        let acc = self.ff0 * x + self.z1;
        self.z1 = self.ff1 * x;
        self.z1 -= self.fb1 * acc;
        self.z1 = math::flush(self.z1);
        acc
    }

    pub(crate) fn clear(&mut self) {
        self.z1 = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Controls {
    pub(crate) tone: f32,
    pub(crate) depth: f32,
    pub(crate) speed: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Gains {
    pub(crate) first: f32,
    pub(crate) second: f32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Juno {
    line: DelayLine,
    lfos: [Lfo; 2],
    pre: OnePole,
    post: [OnePole; 2],
    spans: [Span; 2],
    tuned: Option<Controls>,
}

impl Juno {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn tune(&mut self, controls: Controls) {
        if self.tuned == Some(controls) {
            return;
        }
        self.tuned = Some(controls);
        self.pre.set_cutoff(PRE_CUTOFF, controls.tone);
        for post in &mut self.post {
            post.set_cutoff(POST_CUTOFF, controls.tone);
        }
        for (lfo, rate) in self.lfos.iter_mut().zip(RATES) {
            lfo.set_hz(rate * controls.speed);
        }
        let narrowed = 1.0 - controls.depth;
        self.spans = DELAY_TIMES.map(|times| {
            let half = (times.max - times.min) * 0.5;
            Span { min: times.min + narrowed * half, max: times.max - narrowed * half }
        });
    }

    pub(crate) fn frame(&mut self, left: f32, right: f32, gains: Gains) -> (f32, f32) {
        self.line.write(self.pre.process(soft_limit(left + right)));
        for lfo in &mut self.lfos {
            lfo.cycle();
        }
        let [first, second] = self.lfos.map(|lfo| self.taps(lfo.triangle()));
        let main = (
            first.0 * gains.first + second.0 * gains.second,
            first.1 * gains.first + second.1 * gains.second,
        );
        let [post_l, post_r] = &mut self.post;
        (post_l.process(main.0), post_r.process(main.1))
    }

    fn taps(&self, place: f32) -> (f32, f32) {
        let [left, right] = self.spans;
        (self.tap(left, place), self.tap(right, 1.0 - place))
    }

    fn tap(&self, span: Span, place: f32) -> f32 {
        self.line.read_frac((span.min + (span.max - span.min) * place) * SAMPLE_RATE)
    }
}
