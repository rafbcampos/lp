use crate::audio::Audio;

pub const CROSSING_SPAN: usize = 256;
pub const NO_CROSSING: u8 = u8::MAX;

#[must_use]
pub fn crossings(audio: &Audio) -> Vec<u8> {
    let width = audio.channels().count().max(1);
    let level = |frame: usize| -> f32 {
        audio
            .samples()
            .get(frame * width..(frame + 1) * width)
            .map_or(0.0, |values| values.iter().sum())
    };
    let frames = audio.frame_count();
    (0..frames.div_ceil(CROSSING_SPAN))
        .map(|span| {
            let first = span * CROSSING_SPAN;
            let last = (first + CROSSING_SPAN).min(frames);
            (first.max(1)..last)
                .find(|frame| level(frame - 1) <= 0.0 && level(*frame) > 0.0)
                .and_then(|frame| u8::try_from(frame - first).ok())
                .filter(|offset| *offset != NO_CROSSING)
                .unwrap_or(NO_CROSSING)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Channels;

    #[test]
    fn each_span_names_where_its_first_rising_zero_crossing_is() {
        let frames = 3 * CROSSING_SPAN;
        let signal: Vec<f32> =
            (0..frames).map(|frame| if (frame / 100) % 2 == 0 { -0.5 } else { 0.5 }).collect();
        let audio = Audio::new(Channels::Mono, signal).expect("audio");
        let rises: Vec<usize> = crossings(&audio)
            .iter()
            .enumerate()
            .map(|(span, offset)| span * CROSSING_SPAN + usize::from(*offset))
            .collect();
        assert_eq!(rises, [100, 300, 700], "the first rise past zero in each span");
    }

    #[test]
    fn a_span_of_silence_or_one_side_has_none() {
        let audio = Audio::new(Channels::Mono, vec![0.25; 2 * CROSSING_SPAN]).expect("audio");
        assert_eq!(crossings(&audio), [NO_CROSSING, NO_CROSSING]);
    }
}
