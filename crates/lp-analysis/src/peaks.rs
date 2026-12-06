use crate::audio::Audio;

pub const PEAK_BUCKETS: usize = 2_048;

const FULL_SCALE: f32 = 127.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peak {
    pub low: i8,
    pub high: i8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Peaks {
    pairs: Vec<Peak>,
}

impl Peaks {
    #[must_use]
    pub fn pairs(&self) -> &[Peak] {
        &self.pairs
    }

    #[must_use]
    pub fn into_pairs(self) -> Vec<Peak> {
        self.pairs
    }
}

#[must_use]
pub fn peaks(audio: &Audio, buckets: usize) -> Peaks {
    let frames = audio.frame_count();
    let spans = buckets.min(frames);
    let width = audio.channels().count();
    let pairs = (0..spans)
        .map(|span| {
            let from = first_frame_of_span(span, spans, frames) * width;
            let to = first_frame_of_span(span + 1, spans, frames) * width;
            let (low, high) = audio.samples()[from..to]
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), sample| {
                    (low.min(*sample), high.max(*sample))
                });
            Peak { low: scaled(low), high: scaled(high) }
        })
        .collect();
    Peaks { pairs }
}

fn first_frame_of_span(span: usize, spans: usize, frames: usize) -> usize {
    let frame = span as u128 * frames as u128 / spans as u128;
    usize::try_from(frame).unwrap_or(frames)
}

#[expect(clippy::cast_possible_truncation, reason = "clamped to what an i8 holds")]
fn scaled(sample: f32) -> i8 {
    (sample * FULL_SCALE).round().clamp(-FULL_SCALE, FULL_SCALE) as i8
}
