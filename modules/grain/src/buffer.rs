// Port of clouds/dsp/audio_buffer.h, Copyright 2014 Emilie Gillet, MIT licence; see PROVENANCE.md.

use alloc::vec;
use alloc::vec::Vec;

use lp_dsp::math;

pub(crate) const CROSSFADE_FRAMES: usize = 256;
const INTERPOLATION_TAIL: usize = 8;
const FRACTION: f32 = 65_536.0;
const INAUDIBLE: f32 = 1.0e-5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Interpolation {
    Linear,
    Hermite,
}

#[derive(Debug)]
pub(crate) struct Recording {
    samples: Vec<f32>,
    size: usize,
    write_head: usize,
    tail: [f32; CROSSFADE_FRAMES],
    crossfade_counter: usize,
    quiet_frames: usize,
}

fn clip(x: f32) -> f32 {
    x.clamp(-1.0, 1.0)
}

impl Recording {
    pub(crate) fn new(size: usize) -> Self {
        Self {
            samples: vec![0.0; size + INTERPOLATION_TAIL],
            size,
            write_head: 0,
            tail: [0.0; CROSSFADE_FRAMES],
            crossfade_counter: 0,
            quiet_frames: size,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.samples.fill(0.0);
        self.write_head = 0;
        self.tail = [0.0; CROSSFADE_FRAMES];
        self.crossfade_counter = 0;
        self.quiet_frames = self.size;
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    pub(crate) fn head(&self) -> usize {
        self.write_head
    }

    pub(crate) fn holds_sound(&self) -> bool {
        self.quiet_frames < self.size
    }

    pub(crate) fn frames_until_quiet(&self) -> usize {
        self.size.saturating_sub(self.quiet_frames)
    }

    fn write(&mut self, x: f32) {
        let head = self.write_head;
        if let Some(sample) = self.samples.get_mut(head) {
            *sample = clip(x);
        }
        if head < INTERPOLATION_TAIL
            && let Some(written) = self.samples.get(head).copied()
            && let Some(mirror) = self.samples.get_mut(head + self.size)
        {
            *mirror = written;
        }
        self.write_head += 1;
        if self.write_head >= self.size {
            self.write_head = 0;
        }
    }

    pub(crate) fn write_fade(&mut self, input: &[f32], write: bool) {
        if !write {
            for x in input {
                if let Some(slot) = self.tail.get_mut(self.crossfade_counter) {
                    *slot = clip(*x);
                    self.crossfade_counter += 1;
                }
            }
            return;
        }
        let loud = input.iter().any(|x| x.abs() >= INAUDIBLE);
        self.quiet_frames = if loud { 0 } else { self.quiet_frames.saturating_add(input.len()) };
        let fast = self.crossfade_counter == 0
            && self.write_head >= INTERPOLATION_TAIL
            && self.write_head + input.len() < self.size;
        if fast {
            let start = self.write_head;
            if let Some(span) = self.samples.get_mut(start..start + input.len()) {
                for (sample, x) in span.iter_mut().zip(input) {
                    *sample = clip(*x);
                }
            }
            self.write_head += input.len();
            return;
        }
        for x in input {
            let mut sample = *x;
            if self.crossfade_counter > 0 {
                self.crossfade_counter -= 1;
                let from_tail = CROSSFADE_FRAMES - self.crossfade_counter;
                let tail_sample = self.tail.get(from_tail).copied().unwrap_or(0.0);
                let gain =
                    math::from_usize(self.crossfade_counter) / math::from_usize(CROSSFADE_FRAMES);
                sample += (tail_sample - sample) * gain;
            }
            self.write(sample);
        }
    }

    fn at(&self, index: usize) -> f32 {
        self.samples.get(index).copied().unwrap_or(0.0)
    }

    pub(crate) fn read(
        &self,
        interpolation: Interpolation,
        integral: usize,
        fractional: u32,
    ) -> f32 {
        let integral = if integral >= self.size { integral - self.size } else { integral };
        let fraction = math::from_usize(usize::try_from(fractional).unwrap_or(0)) / FRACTION;
        match interpolation {
            Interpolation::Linear => {
                let x0 = self.at(integral);
                let x1 = self.at(integral + 1);
                x0 + (x1 - x0) * fraction
            }
            Interpolation::Hermite => {
                let xm1 = self.at(integral);
                let x0 = self.at(integral + 1);
                let x1 = self.at(integral + 2);
                let x2 = self.at(integral + 3);
                let tangent = (x1 - xm1) * 0.5;
                let step = x0 - x1;
                let bend = tangent + step;
                let cubic = bend + step + (x2 - x0) * 0.5;
                let quadratic = bend + cubic;
                (((cubic * fraction) - quadratic) * fraction + tangent) * fraction + x0
            }
        }
    }
}
