use lp_dsp::delay::DelayLine;
use lp_dsp::math;

const FASTEST_GLIDE: f32 = 0.35;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Span {
    pub(crate) start: f32,
    pub(crate) end: f32,
}

impl Span {
    pub(crate) fn plus(self, start: f32, end: f32) -> Self {
        Self { start: self.start + start, end: self.end + end }
    }

    pub(crate) fn read(self, line: &DelayLine, out: &mut [f32]) {
        line.read_ramp(self.start, self.end, out);
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct GlidingLength {
    frames: f32,
}

impl GlidingLength {
    pub(crate) const UNSET: Self = Self { frames: 1.0 };

    pub(crate) fn jump_to(&mut self, target: f32) {
        self.frames = math::floor(target);
    }

    pub(crate) fn glide_toward(&mut self, target: f32, block: usize) -> Span {
        let start = self.frames;
        let distance = math::floor(target) - start;
        if distance != 0.0 {
            let reach = FASTEST_GLIDE * math::from_usize(block);
            self.frames += distance.clamp(-reach, reach);
        }
        Span { start, end: self.frames }
    }
}
