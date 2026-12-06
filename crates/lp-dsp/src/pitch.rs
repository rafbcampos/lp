use crate::math;

#[must_use]
pub fn note_to_hz(note: f32) -> f32 {
    440.0 * math::exp2((note - 69.0) / 12.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= b * 1.0e-5
    }

    #[test]
    fn a4_is_440_hz() {
        assert!(close(note_to_hz(69.0), 440.0));
    }

    #[test]
    fn an_octave_doubles_the_frequency() {
        assert!(close(note_to_hz(81.0), 880.0));
        assert!(close(note_to_hz(57.0), 220.0));
    }

    #[test]
    fn middle_c_is_261_63_hz() {
        assert!(close(note_to_hz(60.0), 261.625_58));
    }

    #[test]
    fn a_fractional_note_sits_between_its_neighbours() {
        let quarter_tone = note_to_hz(69.5);
        assert!(quarter_tone > note_to_hz(69.0) && quarter_tone < note_to_hz(70.0));
        assert!(close(quarter_tone * quarter_tone, 440.0 * note_to_hz(70.0)));
    }
}
