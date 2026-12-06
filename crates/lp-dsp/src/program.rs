use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;

use crate::math;
use crate::noise::Noise;

const RATE: f32 = 48_000.0;
const FRAMES_PER_SECOND: usize = 48_000;
const SIXTEENTH: usize = 6_000;
const RING_OUT: usize = 3 * FRAMES_PER_SECOND;
const MEASURED_AFTER: usize = FRAMES_PER_SECOND;
const EDGE_FRAMES: usize = 240;
const DRUMS_DB: f32 = -23.0;
const BASS_DB: f32 = -25.5;
const CHORDS_DB: f32 = -22.7;
const BASS_ROOT_HZ: f32 = 55.0;
const BASS_LINE: [f32; 8] = [0.0, 0.0, 12.0, 0.0, 7.0, 0.0, 10.0, 12.0];
const CHORD_ROOT_HZ: f32 = 220.0;
const MINOR_SEVENTH: [f32; 4] = [0.0, 3.0, 7.0, 10.0];
const CHORD_ROOTS: [f32; 4] = [0.0, 0.0, 5.0, 3.0];

#[derive(Debug, Clone, PartialEq)]
pub struct Take {
    pub samples: Vec<f32>,
    pub measured: Range<usize>,
}

impl Take {
    #[must_use]
    pub fn loudness_db(&self, signal: &[f32]) -> f32 {
        let part = signal.get(self.measured.clone()).unwrap_or(&[]);
        let power: f32 = part.iter().map(|x| x * x).sum();
        10.0 * math::log10((power / math::from_usize(part.len().max(1))).max(1.0e-24))
    }

    fn levelled(samples: Vec<f32>, played: usize, target_db: f32) -> Self {
        let measured = 0..(played + MEASURED_AFTER).min(samples.len());
        let mut take = Self { samples, measured };
        let gain = math::db_to_gain(target_db - take.loudness_db(&take.samples));
        take.samples.iter_mut().for_each(|x| *x *= gain);
        take
    }
}

fn semitones(hz: f32, steps: f32) -> f32 {
    hz * math::exp2(steps / 12.0)
}

fn seconds(frames: usize) -> f32 {
    math::from_usize(frames) / RATE
}

fn edges(frame: usize, length: usize) -> f32 {
    let rise = math::from_usize(frame) / math::from_usize(EDGE_FRAMES);
    let fall = math::from_usize(length.saturating_sub(frame)) / math::from_usize(EDGE_FRAMES);
    rise.min(fall).min(1.0)
}

fn add_note(out: &mut [f32], start: usize, length: usize, hz: f32, low_pass_hz: f32) {
    let coefficient = 1.0 - math::exp(-math::TAU * low_pass_hz / RATE);
    let mut smoothed = 0.0;
    let mut phase = 0.0_f32;
    for (frame, x) in out.iter_mut().skip(start).take(length).enumerate() {
        phase += hz / RATE;
        phase -= math::floor(phase);
        smoothed += coefficient * (2.0 * phase - 1.0 - smoothed);
        *x += smoothed * edges(frame, length);
    }
}

#[must_use]
pub fn drums() -> Take {
    let bars = 2;
    let played = bars * 16 * SIXTEENTH;
    let mut out = vec![0.0; played + RING_OUT];
    let mut noise = Noise::new(5);
    for step in 0..bars * 16 {
        let start = step * SIXTEENTH;
        let hit = out.get_mut(start..start + SIXTEENTH).unwrap_or(&mut []);
        let mut phase = 0.0_f32;
        let mut previous = 0.0;
        for (frame, x) in hit.iter_mut().enumerate() {
            let time = seconds(frame);
            if step % 4 == 0 {
                phase += (45.0 + 75.0 * math::exp(-time / 0.03)) / RATE;
                *x += 0.8
                    * math::exp(-time / 0.12)
                    * math::sin(math::TAU * (phase - math::floor(phase)));
            }
            let white = noise.bipolar();
            if step % 8 == 4 {
                *x += 0.4 * math::exp(-time / 0.06) * white;
            }
            if step % 2 == 0 {
                *x += 0.3 * math::exp(-time / 0.012) * (white - previous);
            }
            previous = white;
        }
    }
    Take::levelled(out, played, DRUMS_DB)
}

#[must_use]
pub fn bass() -> Take {
    let eighth = 2 * SIXTEENTH;
    let notes = 16;
    let played = notes * eighth;
    let mut out = vec![0.0; played + RING_OUT];
    for (note, steps) in BASS_LINE.iter().cycle().take(notes).enumerate() {
        add_note(&mut out, note * eighth, eighth * 3 / 4, semitones(BASS_ROOT_HZ, *steps), 900.0);
    }
    Take::levelled(out, played, BASS_DB)
}

#[must_use]
pub fn chords() -> Take {
    let played = CHORD_ROOTS.len() * FRAMES_PER_SECOND;
    let mut out = vec![0.0; played + RING_OUT];
    for (chord, root) in CHORD_ROOTS.iter().enumerate() {
        for interval in MINOR_SEVENTH {
            let hz = semitones(CHORD_ROOT_HZ, root + interval);
            add_note(&mut out, chord * FRAMES_PER_SECOND, FRAMES_PER_SECOND * 9 / 10, hz, 3_000.0);
        }
    }
    Take::levelled(out, played, CHORDS_DB)
}

#[must_use]
pub fn all() -> [(&'static str, Take); 3] {
    [("drums", drums()), ("bass", bass()), ("chords", chords())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_part_plays_at_the_level_a_track_has_and_then_rings_out() {
        for (take, target) in [(drums(), DRUMS_DB), (bass(), BASS_DB), (chords(), CHORDS_DB)] {
            let heard = take.loudness_db(&take.samples);
            assert!((heard - target).abs() < 0.01, "{heard} dB for {target} dB");
            let tail = take.samples.get(take.measured.end..).unwrap_or(&[]);
            assert!(tail.len() >= 2 * FRAMES_PER_SECOND && tail.iter().all(|x| *x == 0.0));
            assert!(
                take.samples.iter().all(|x| x.abs() < 1.0),
                "{target} dB stays below full scale"
            );
        }
    }
}
