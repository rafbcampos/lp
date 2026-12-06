use std::f64::consts::TAU;
use std::io::Cursor;

use hound::{SampleFormat, WavSpec, WavWriter};
use lp_analysis::{Audio, Channels};

pub fn mono(samples: &[f32]) -> Audio {
    Audio::new(Channels::Mono, samples.to_vec()).expect("mono frames are never ragged")
}

pub fn stereo(samples: &[f32]) -> Audio {
    Audio::new(Channels::Stereo, samples.to_vec()).expect("an even number of samples")
}

#[expect(clippy::cast_possible_truncation, reason = "a sample between -1 and 1")]
pub fn sine(rate: u32, hertz: f64, frames: u32, level: f64) -> Vec<f32> {
    (0..frames)
        .map(|frame| (level * (TAU * hertz * f64::from(frame) / f64::from(rate)).sin()) as f32)
        .collect()
}

pub fn interleaved(left: &[f32], right: &[f32]) -> Vec<f32> {
    left.iter().zip(right).flat_map(|(left, right)| [*left, *right]).collect()
}

pub fn float_wav(channels: u16, rate: u32, samples: &[f32]) -> Vec<u8> {
    let spec = WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = WavWriter::new(&mut bytes, spec).expect("a valid float specification");
    for sample in samples {
        writer.write_sample(*sample).expect("writing to memory");
    }
    writer.finalize().expect("writing to memory");
    bytes.into_inner()
}

pub fn int_wav(channels: u16, rate: u32, bits: u16, samples: &[i32]) -> Vec<u8> {
    let spec = WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: bits,
        sample_format: SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = WavWriter::new(&mut bytes, spec).expect("a valid integer specification");
    for sample in samples {
        writer.write_sample(*sample).expect("writing to memory");
    }
    writer.finalize().expect("writing to memory");
    bytes.into_inner()
}
