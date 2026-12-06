use alloc::boxed::Box;
use alloc::vec;

use crate::math;

const WINDOW: usize = 64;

#[derive(Debug, Clone)]
pub struct DelayLine {
    buffer: Box<[f32]>,
    mask: usize,
    max_delay: usize,
    position: usize,
    written: usize,
}

impl DelayLine {
    #[must_use]
    pub fn new(max_delay: usize) -> Self {
        let length = (max_delay + 2).next_power_of_two();
        Self {
            buffer: vec![0.0; length].into_boxed_slice(),
            mask: length - 1,
            max_delay,
            position: 0,
            written: 0,
        }
    }

    #[must_use]
    pub fn max_delay(&self) -> usize {
        self.max_delay
    }

    pub fn clear(&mut self) {
        self.written = 0;
    }

    pub fn write(&mut self, x: f32) {
        if let Some(slot) = self.buffer.get_mut(self.position) {
            *slot = math::flush(x);
        }
        self.position = (self.position + 1) & self.mask;
        self.written = (self.written + 1).min(self.mask);
    }

    pub fn write_block(&mut self, block: &[f32]) {
        let room = self.buffer.len() - self.position;
        let (before_wrap, after_wrap) = block.split_at(block.len().min(room));
        if let Some(slots) = self.buffer.get_mut(self.position..self.position + before_wrap.len()) {
            slots.copy_from_slice(before_wrap);
        }
        if let Some(slots) = self.buffer.get_mut(..after_wrap.len()) {
            slots.copy_from_slice(after_wrap);
        }
        self.position = (self.position + block.len()) & self.mask;
        self.written = (self.written + block.len()).min(self.mask);
    }

    pub fn read_block(&self, delay: usize, out: &mut [f32]) {
        let (unwritten, parts) = self.past(delay, out.len());
        out.fill(0.0);
        let mut rest = out.split_at_mut(unwritten).1;
        for part in parts {
            let (slots, next) = rest.split_at_mut(part.len());
            slots.copy_from_slice(part);
            rest = next;
        }
    }

    pub fn add_block(&self, delay: usize, gain: f32, out: &mut [f32]) {
        let (unwritten, parts) = self.past(delay, out.len());
        let mut rest = out.split_at_mut(unwritten).1;
        for part in parts {
            let (slots, next) = rest.split_at_mut(part.len());
            for (slot, x) in slots.iter_mut().zip(part) {
                *slot += gain * x;
            }
            rest = next;
        }
    }

    pub fn read_ramp(&self, start: f32, end: f32, out: &mut [f32]) {
        let frames = math::from_usize(out.len());
        let step = (end - start) / frames;
        let first = start + step;
        let newest = math::to_usize(first.min(end));
        let oldest = math::to_usize(first.max(end)) + 1;
        if start.to_bits() == end.to_bits() && math::from_usize(newest).to_bits() == end.to_bits() {
            self.read_block(newest, out);
            return;
        }
        let mut window = [0.0; WINDOW];
        let window_frames = oldest - newest + out.len();
        if window_frames > WINDOW || step.abs() >= 1.0 {
            self.read_distant_ramp(first, step, out);
            return;
        }
        self.read_block(oldest, window.split_at_mut(window_frames).0);
        let place = math::from_usize(oldest) - first;
        let mut whole = math::to_usize(place);
        let mut fraction = place - math::from_usize(whole);
        for slot in out {
            let before = window.get(whole & (WINDOW - 1)).copied().unwrap_or(0.0);
            let after = window.get((whole + 1) & (WINDOW - 1)).copied().unwrap_or(0.0);
            *slot = math::lerp(before, after, fraction);
            whole += 1;
            fraction -= step;
            if fraction >= 1.0 {
                fraction -= 1.0;
                whole += 1;
            } else if fraction < 0.0 {
                fraction += 1.0;
                whole = whole.wrapping_sub(1);
            }
        }
    }

    fn read_distant_ramp(&self, first: f32, step: f32, out: &mut [f32]) {
        let mut delay = first;
        for (frame, slot) in out.iter_mut().enumerate() {
            *slot = self.read_at(delay - math::from_usize(frame));
            delay += step;
        }
    }

    fn past(&self, delay: usize, frames: usize) -> (usize, [&[f32]; 2]) {
        let unwritten = delay.saturating_sub(self.written).min(frames);
        let oldest = delay - unwritten;
        let length = oldest.min(frames - unwritten);
        let start = self.position.wrapping_sub(oldest) & self.mask;
        let before_wrap = length.min(self.buffer.len() - start);
        let first = self.buffer.get(start..start + before_wrap).unwrap_or(&[]);
        let second = self.buffer.get(..length - before_wrap).unwrap_or(&[]);
        (unwritten, [first, second])
    }

    #[must_use]
    pub fn read(&self, delay: usize) -> f32 {
        if delay == 0 || delay > self.written {
            return 0.0;
        }
        self.buffer.get(self.position.wrapping_sub(delay) & self.mask).copied().unwrap_or(0.0)
    }

    #[must_use]
    pub fn read_at(&self, delay: f32) -> f32 {
        let delay = delay.clamp(1.0, math::from_usize(self.max_delay).max(1.0));
        let whole = math::to_usize(delay);
        let near = self.read(whole);
        let fraction = delay - math::from_usize(whole);
        if fraction > 0.0 { math::lerp(near, self.read(whole + 1), fraction) } else { near }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(line: &mut DelayLine, from: u16, to: u16) {
        for x in from..to {
            line.write(f32::from(x));
        }
    }

    #[test]
    fn reads_back_exactly_what_was_written_across_the_wrap() {
        let mut line = DelayLine::new(100);
        assert_eq!(line.max_delay(), 100);
        ramp(&mut line, 0, 1000);
        for delay in 1..=100_u16 {
            let expected = f32::from(1000 - delay);
            assert!((line.read(usize::from(delay)) - expected).abs() < f32::EPSILON);
            assert!((line.read_at(f32::from(delay)) - expected).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn a_fractional_read_lies_between_its_neighbours() {
        let mut line = DelayLine::new(64);
        ramp(&mut line, 0, 64);
        assert!((line.read_at(10.25) - 53.75).abs() < 1.0e-4);
    }

    #[test]
    fn a_read_outside_the_line_is_held_to_its_ends() {
        let mut line = DelayLine::new(20);
        ramp(&mut line, 0, 50);
        assert!((line.read_at(0.0) - 49.0).abs() < f32::EPSILON);
        assert!((line.read_at(1.0e9) - 30.0).abs() < f32::EPSILON);
        assert!(line.read(0).abs() < f32::EPSILON);
        assert!(line.read(5000).abs() < f32::EPSILON);
    }

    #[test]
    fn clearing_hides_everything_written_before() {
        let mut line = DelayLine::new(50);
        ramp(&mut line, 100, 200);
        line.clear();
        assert!((1..=50).all(|delay| line.read(delay) == 0.0));
        line.write(7.0);
        assert!((line.read(1) - 7.0).abs() < f32::EPSILON);
        assert!((2..=50).all(|delay| line.read(delay) == 0.0));
    }

    #[test]
    fn values_too_small_to_hear_are_stored_as_zero() {
        let mut line = DelayLine::new(4);
        line.write(1.0e-30);
        assert_eq!(line.read(1).to_bits(), 0);
    }

    const BLOCK: usize = 16;

    fn noisy_line(writes: usize) -> DelayLine {
        let mut line = DelayLine::new(100);
        let mut noise = crate::noise::Noise::new(1);
        for _ in 0..writes {
            line.write(noise.bipolar());
        }
        line
    }

    #[test]
    fn a_block_read_matches_single_reads_interleaved_with_writes() {
        for writes in [0, 10, 90, 121, 500] {
            for delay in [16, 37, 100] {
                let line = noisy_line(writes);
                let mut block = [9.0; BLOCK];
                line.read_block(delay, &mut block);
                let mut added = [1.0; BLOCK];
                line.add_block(delay, 0.5, &mut added);
                let mut single = line.clone();
                for (x, y) in block.into_iter().zip(added) {
                    assert_eq!(x.to_bits(), single.read(delay).to_bits());
                    assert!((y - 1.0 - 0.5 * x).abs() < 1.0e-6);
                    single.write(5.0);
                }
            }
        }
    }

    #[test]
    fn a_block_read_closer_than_its_length_is_silent_where_nothing_is_written_yet() {
        let mut line = DelayLine::new(100);
        line.write_block(&[1.0; 50]);
        let mut block = [9.0; 4];
        line.read_block(2, &mut block);
        assert_eq!(block.map(f32::to_bits), [1.0, 1.0, 0.0, 0.0_f32].map(f32::to_bits));
    }

    #[test]
    fn a_block_write_matches_single_writes() {
        let mut blocks = noisy_line(0);
        let mut singles = noisy_line(0);
        let mut noise = crate::noise::Noise::new(2);
        for length in [1, 16, 7, 16, 16, 16, 16, 16, 16, 16] {
            let mut input = [0.0; BLOCK];
            input.fill_with(|| noise.bipolar());
            blocks.write_block(&input[..length]);
            for x in &input[..length] {
                singles.write(*x);
            }
            for delay in 1..=100 {
                assert_eq!(blocks.read(delay).to_bits(), singles.read(delay).to_bits());
            }
        }
    }

    #[test]
    fn a_moving_block_read_matches_single_moving_reads() {
        for (start, end) in [(40.0, 40.0), (40.3, 40.3), (50.25, 47.0), (30.5, 38.0), (90.0, 20.0)]
        {
            let line = noisy_line(400);
            let mut block = [9.0; BLOCK];
            line.read_ramp(start, end, &mut block);
            let mut single = line.clone();
            let mut delay = crate::ramp::Ramp::new(start, end, BLOCK);
            for x in block {
                assert!((x - single.read_at(delay.advance())).abs() < 2.0e-3);
                single.write(0.0);
            }
        }
    }
}
