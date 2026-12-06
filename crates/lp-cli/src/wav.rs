use std::path::Path;

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use lp_engine::log::Rendered;

use crate::Error;

const SPEC: WavSpec = WavSpec {
    channels: 2,
    sample_rate: 48_000,
    bits_per_sample: 32,
    sample_format: SampleFormat::Float,
};

pub fn write(path: &Path, rendered: &Rendered) -> Result<(), Error> {
    let mut writer = WavWriter::create(path, SPEC)?;
    for (left, right) in rendered.left.iter().zip(&rendered.right) {
        writer.write_sample(*left)?;
        writer.write_sample(*right)?;
    }
    writer.finalize()?;
    Ok(())
}

pub fn read(path: &Path) -> Result<(Vec<f32>, Vec<f32>), Error> {
    let mut reader = WavReader::open(path)?;
    if reader.spec() != SPEC {
        return Err(format!("{} is not stereo 48 kHz 32-bit float", path.display()).into());
    }
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut samples = reader.samples::<f32>();
    while let (Some(l), Some(r)) = (samples.next(), samples.next()) {
        left.push(l?);
        right.push(r?);
    }
    Ok((left, right))
}
