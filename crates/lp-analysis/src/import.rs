use std::io::Cursor;

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::{Hint, Probe};
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

use symphonia::default::formats::{AiffReader, FlacReader, MpaReader, OggReader, WavReader};

use crate::audio::{Audio, Channels, MAX_FRAMES, SAMPLE_RATE};
use crate::header::{Container, Declared, READABLE_RATES, read_header};

const RESAMPLER_CHUNK: usize = 1_024;
const MOST_DAMAGED_PACKETS_IN_A_ROW: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    Unreadable,
    UnsupportedRate,
    TooManyChannels,
    Empty,
    TooLong,
    FileTooLarge,
    OutOfMemory,
}

pub fn import(bytes: &[u8]) -> Result<Audio, ImportError> {
    converted_to_the_engine_rate(bytes)
}

fn converted_to_the_engine_rate(bytes: &[u8]) -> Result<Audio, ImportError> {
    let decoded = decode(bytes)?.ok_or(ImportError::Empty)?;
    if decoded.samples.is_empty() {
        return Err(ImportError::Empty);
    }
    if !decoded.samples.iter().all(|sample| sample.is_finite()) {
        return Err(ImportError::Unreadable);
    }
    let samples = if decoded.layout.rate == SAMPLE_RATE {
        decoded.samples
    } else {
        converted(&decoded.samples, decoded.layout)?
    };
    let audio =
        Audio::new(decoded.layout.channels, samples).map_err(|_| ImportError::Unreadable)?;
    if audio.frame_count() > MAX_FRAMES {
        return Err(ImportError::TooLong);
    }
    Ok(audio)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Layout {
    rate: u32,
    channels: Channels,
}

impl Layout {
    fn new(rate: u32, channel_count: usize) -> Result<Self, ImportError> {
        if channel_count > Channels::Stereo.count() {
            return Err(ImportError::TooManyChannels);
        }
        let channels = Channels::of(channel_count).ok_or(ImportError::Unreadable)?;
        if !READABLE_RATES.contains(&rate) {
            return Err(ImportError::UnsupportedRate);
        }
        Ok(Self { rate, channels })
    }

    fn of(buffer: &GenericAudioBufferRef<'_>) -> Result<Self, ImportError> {
        Self::new(buffer.spec().rate(), buffer.spec().channels().count())
    }

    fn most_samples(self) -> u64 {
        let most_frames = MAX_FRAMES as u64 * u64::from(self.rate) / u64::from(SAMPLE_RATE);
        most_frames * self.channels.count() as u64
    }
}

struct Decoded {
    layout: Layout,
    samples: Vec<f32>,
}

fn probe_for(container: Container) -> Probe {
    let mut probe = Probe::new();
    match container {
        Container::Wave => probe.register_format::<WavReader<'_>>(),
        Container::Aiff => probe.register_format::<AiffReader<'_>>(),
        Container::Flac => probe.register_format::<FlacReader<'_>>(),
        Container::Ogg => probe.register_format::<OggReader<'_>>(),
        Container::Mpeg => probe.register_format::<MpaReader<'_>>(),
    }
    probe
}

fn opened<'a>(
    bytes: &'a [u8],
    declared: &Declared,
) -> Result<Box<dyn FormatReader + 'a>, ImportError> {
    let audio = bytes.get(declared.audio_starts_at..).ok_or(ImportError::Unreadable)?;
    let source =
        MediaSourceStream::new(Box::new(Cursor::new(audio)), MediaSourceStreamOptions::default());
    probe_for(declared.container)
        .probe(&Hint::new(), source, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| ImportError::Unreadable)
}

fn decode(bytes: &[u8]) -> Result<Option<Decoded>, ImportError> {
    let declared = read_header(bytes)?;
    let expected = Layout::new(declared.rate, usize::from(declared.channels))?;
    let mut format = opened(bytes, &declared)?;
    let track = format.default_track(TrackType::Audio).ok_or(ImportError::Unreadable)?;
    let track_id = track.id;
    let parameters = track
        .codec_params
        .as_ref()
        .and_then(CodecParameters::audio)
        .ok_or(ImportError::Unreadable)?;
    if let (Some(rate), Some(channels)) = (parameters.sample_rate, &parameters.channels)
        && Layout::new(rate, channels.count())? != expected
    {
        return Err(ImportError::Unreadable);
    }
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(parameters, &AudioDecoderOptions::default())
        .map_err(|_| ImportError::Unreadable)?;

    let most = usize::try_from(expected.most_samples()).map_err(|_| ImportError::TooLong)?;
    let mut samples: Vec<f32> = Vec::new();
    let mut packet_samples = Vec::new();
    let mut damaged_in_a_row = 0;
    while let Some(packet) = format.next_packet().map_err(|_| ImportError::Unreadable)? {
        if packet.track_id != track_id {
            continue;
        }
        let buffer = match decoder.decode(&packet) {
            Ok(buffer) => buffer,
            Err(Error::DecodeError(_)) if damaged_in_a_row < MOST_DAMAGED_PACKETS_IN_A_ROW => {
                damaged_in_a_row += 1;
                continue;
            }
            Err(_) => return Err(ImportError::Unreadable),
        };
        damaged_in_a_row = 0;
        if Layout::of(&buffer)? != expected {
            return Err(ImportError::Unreadable);
        }
        let incoming = buffer.samples_interleaved();
        if samples.len().saturating_add(incoming) > most {
            return Err(ImportError::TooLong);
        }
        packet_samples.clear();
        packet_samples.try_reserve(incoming).map_err(|_| ImportError::OutOfMemory)?;
        buffer.copy_to_vec_interleaved(&mut packet_samples);
        samples.try_reserve(packet_samples.len()).map_err(|_| ImportError::OutOfMemory)?;
        samples.extend_from_slice(&packet_samples);
    }
    Ok((!samples.is_empty()).then_some(Decoded { layout: expected, samples }))
}

fn converted(samples: &[f32], layout: Layout) -> Result<Vec<f32>, ImportError> {
    let channels = layout.channels.count();
    let frames = samples.len() / channels;
    let rate = usize::try_from(layout.rate).map_err(|_| ImportError::UnsupportedRate)?;
    let engine_rate = usize::try_from(SAMPLE_RATE).map_err(|_| ImportError::UnsupportedRate)?;
    let smallest_block = rate / greatest_common_divisor(rate, engine_rate);
    let block_pairs = RESAMPLER_CHUNK.div_ceil(2 * smallest_block);
    let chunk_with_a_whole_frame_delay = 2 * block_pairs * smallest_block;
    let mut resampler = Fft::<f32>::new(
        rate,
        engine_rate,
        chunk_with_a_whole_frame_delay,
        channels,
        FixedSync::Both,
    )
    .map_err(|_| ImportError::UnsupportedRate)?;
    let input =
        InterleavedSlice::new(samples, channels, frames).map_err(|_| ImportError::Unreadable)?;
    let mut output = resampler
        .process_all(&input, frames, None)
        .map_err(|_| ImportError::Unreadable)?
        .take_data();
    output.truncate(frames_at_the_engine_rate(frames, layout.rate) * channels);
    Ok(output)
}

fn frames_at_the_engine_rate(frames: usize, rate: u32) -> usize {
    let exact = (frames as u128 * u128::from(SAMPLE_RATE)).div_ceil(u128::from(rate));
    usize::try_from(exact).unwrap_or(usize::MAX)
}

fn greatest_common_divisor(a: usize, b: usize) -> usize {
    if b == 0 { a } else { greatest_common_divisor(b, a % b) }
}
