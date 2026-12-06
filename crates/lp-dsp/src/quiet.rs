const INAUDIBLE: f32 = 1.0e-6;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Quiet {
    frames: usize,
}

impl Quiet {
    pub fn reset(&mut self) {
        self.frames = 0;
    }

    pub fn has_lasted(&mut self, frames: usize, fed: bool, output: [&[f32]; 2]) -> bool {
        let heard = output.iter().copied().flatten().any(|x| x.abs() >= INAUDIBLE);
        self.frames = if fed || heard { 0 } else { self.frames + output[0].len() };
        self.frames >= frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lasts_only_after_enough_silent_frames_in_a_row() {
        let mut quiet = Quiet::default();
        let (silence, sound) = ([0.0; 16], [1.0e-3; 16]);
        assert!(!quiet.has_lasted(32, false, [&silence, &silence]));
        assert!(!quiet.has_lasted(32, false, [&silence, &sound]));
        assert!(!quiet.has_lasted(32, false, [&silence, &silence]));
        assert!(quiet.has_lasted(32, false, [&silence, &silence]));
        assert!(!quiet.has_lasted(32, true, [&silence, &silence]));
    }
}
