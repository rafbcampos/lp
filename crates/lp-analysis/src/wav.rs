use crate::audio::{Audio, Channels, MAX_FRAMES, SAMPLE_RATE};

const IEEE_FLOAT: u16 = 3;
const BITS_PER_SAMPLE: u16 = 32;
const BYTES_PER_SAMPLE: u16 = BITS_PER_SAMPLE / 8;
const FORMAT_CHUNK_SIZE: u32 = 16;
const BYTES_BEFORE_THE_DATA: u32 = 36;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WavError {
    Unreadable,
    NotStorageFormat,
}

#[must_use]
pub fn encode_wav(audio: &Audio) -> Vec<u8> {
    let channels = u16::from(audio.channels().count_byte());
    let frame_bytes = channels * BYTES_PER_SAMPLE;
    let data_size =
        u32::try_from(audio.samples().len() * usize::from(BYTES_PER_SAMPLE)).unwrap_or(u32::MAX);

    let mut file = Vec::with_capacity(audio.samples().len() * usize::from(BYTES_PER_SAMPLE) + 44);
    file.extend(b"RIFF");
    file.extend(data_size.saturating_add(BYTES_BEFORE_THE_DATA).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(FORMAT_CHUNK_SIZE.to_le_bytes());
    file.extend(IEEE_FLOAT.to_le_bytes());
    file.extend(channels.to_le_bytes());
    file.extend(SAMPLE_RATE.to_le_bytes());
    file.extend((SAMPLE_RATE * u32::from(frame_bytes)).to_le_bytes());
    file.extend(frame_bytes.to_le_bytes());
    file.extend(BITS_PER_SAMPLE.to_le_bytes());
    file.extend(b"data");
    file.extend(data_size.to_le_bytes());
    file.extend(audio.samples().iter().flat_map(|sample| sample.to_le_bytes()));
    file
}

struct Field<'a>(&'a [u8]);

impl Field<'_> {
    fn le16(&self, at: usize) -> Result<u16, WavError> {
        let end = at.checked_add(2).ok_or(WavError::Unreadable)?;
        let bytes = self.0.get(at..end).ok_or(WavError::Unreadable)?;
        bytes.try_into().map(u16::from_le_bytes).map_err(|_| WavError::Unreadable)
    }

    fn le32(&self, at: usize) -> Result<u32, WavError> {
        let end = at.checked_add(4).ok_or(WavError::Unreadable)?;
        let bytes = self.0.get(at..end).ok_or(WavError::Unreadable)?;
        bytes.try_into().map(u32::from_le_bytes).map_err(|_| WavError::Unreadable)
    }

    fn tag(&self, at: usize) -> Option<&[u8]> {
        self.0.get(at..at.checked_add(4)?)
    }
}

const WAVE_EXTENSIBLE: u16 = 0xFFFE;
const EXTENSIBLE_SUBFORMAT_AT: usize = 24;
const MOST_CHUNKS: usize = 64;

fn storage_channels(file: &Field<'_>, body: usize, size: u32) -> Result<Channels, WavError> {
    if size < u32::from(BITS_PER_SAMPLE / 2) {
        return Err(WavError::Unreadable);
    }
    let mut format = file.le16(body)?;
    if format == WAVE_EXTENSIBLE {
        format =
            file.le16(body.checked_add(EXTENSIBLE_SUBFORMAT_AT).ok_or(WavError::Unreadable)?)?;
    }
    let channels = file.le16(body + 2)?;
    let rate = file.le32(body + 4)?;
    let bits = file.le16(body + 14)?;
    let channels = Channels::of(usize::from(channels)).ok_or(WavError::NotStorageFormat)?;
    if format != IEEE_FLOAT || bits != BITS_PER_SAMPLE || rate != SAMPLE_RATE {
        return Err(WavError::NotStorageFormat);
    }
    Ok(channels)
}

pub fn decode_wav(bytes: &[u8]) -> Result<Audio, WavError> {
    let file = Field(bytes);
    if file.tag(0) != Some(b"RIFF") || file.tag(8) != Some(b"WAVE") {
        return Err(WavError::Unreadable);
    }
    let mut channels = None;
    let mut at = 12_usize;
    for _ in 0..MOST_CHUNKS {
        let id = file.tag(at).ok_or(WavError::Unreadable)?;
        let size = file.le32(at + 4)?;
        let body = at + 8;
        let length = usize::try_from(size).map_err(|_| WavError::Unreadable)?;
        let end = body.checked_add(length).ok_or(WavError::Unreadable)?;
        let data = bytes.get(body..end).ok_or(WavError::Unreadable)?;
        match id {
            b"fmt " => channels = Some(storage_channels(&file, body, size)?),
            b"data" => {
                let channels = channels.ok_or(WavError::Unreadable)?;
                let frame_bytes = channels.count() * usize::from(BYTES_PER_SAMPLE);
                if length % frame_bytes != 0 || length / frame_bytes > MAX_FRAMES {
                    return Err(WavError::Unreadable);
                }
                let samples: Vec<f32> = data
                    .chunks_exact(usize::from(BYTES_PER_SAMPLE))
                    .filter_map(|value| value.try_into().ok().map(f32::from_le_bytes))
                    .collect();
                if samples.len() * usize::from(BYTES_PER_SAMPLE) != length
                    || !samples.iter().all(|sample| sample.is_finite())
                {
                    return Err(WavError::Unreadable);
                }
                return Audio::new(channels, samples).map_err(|_| WavError::Unreadable);
            }
            _ => {}
        }
        at = end.checked_add(length % 2).ok_or(WavError::Unreadable)?;
    }
    Err(WavError::Unreadable)
}
