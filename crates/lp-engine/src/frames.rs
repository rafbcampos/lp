use crate::SUB_BLOCK;

pub(crate) type Frames = [f32; SUB_BLOCK];

pub(crate) const FRAMES: f32 = 16.0;
pub(crate) const SILENT: Frames = [0.0; SUB_BLOCK];

#[derive(Debug, Clone, Copy)]
pub(crate) struct Pair {
    pub(crate) left: Frames,
    pub(crate) right: Frames,
}

impl Pair {
    pub(crate) const SILENT: Self = Self { left: SILENT, right: SILENT };

    pub(crate) fn is_silent(&self) -> bool {
        self.left.iter().chain(&self.right).all(|sample| *sample == 0.0)
    }

    pub(crate) fn peak(&self) -> f32 {
        peak(&self.left).max(peak(&self.right))
    }

    pub(crate) fn add(&mut self, other: &Self) {
        mix_ramped(&mut self.left, &other.left, (1.0, 1.0));
        mix_ramped(&mut self.right, &other.right, (1.0, 1.0));
    }

    pub(crate) fn add_ramped(&mut self, other: &Self, left: (f32, f32), right: (f32, f32)) {
        mix_ramped(&mut self.left, &other.left, left);
        mix_ramped(&mut self.right, &other.right, right);
    }
}

fn mix_ramped(out: &mut Frames, input: &Frames, (from, to): (f32, f32)) {
    let step = (to - from) / FRAMES;
    let mut gain = from;
    for (out, sample) in out.iter_mut().zip(input) {
        *out += sample * gain;
        gain += step;
    }
}

pub(crate) fn peak(frames: &[f32]) -> f32 {
    frames.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}
