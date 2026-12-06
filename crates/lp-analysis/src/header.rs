use std::ops::RangeInclusive;

use crate::audio::{MAX_FRAMES, SAMPLE_RATE};
use crate::import::ImportError;

pub const MAX_FILE_BYTES: usize = 96 * 1024 * 1024;

pub(crate) const READABLE_RATES: RangeInclusive<u32> = 8_000..=192_000;

const MOST_CHANNELS: u16 = 2;
const MOST_CHUNKS: usize = 4_096;
const ID3_HEADER_BYTES: usize = 10;
const ID3_FOOTER_FLAG: u8 = 0x10;
const OGG_PAGE_HEADER_BYTES: usize = 27;
const OGG_LONGEST_PAGE: usize = OGG_PAGE_HEADER_BYTES + 255 + 255 * 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Wave,
    Aiff,
    Flac,
    Ogg,
    Mpeg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declared {
    pub container: Container,
    pub channels: u16,
    pub rate: u32,
    pub frames: Option<u64>,
    pub audio_starts_at: usize,
}

impl Declared {
    #[must_use]
    pub fn frames_at_the_engine_rate(&self) -> Option<u64> {
        self.frames.map(|frames| {
            let exact = u128::from(frames) * u128::from(SAMPLE_RATE);
            u64::try_from(exact.div_ceil(u128::from(self.rate))).unwrap_or(u64::MAX)
        })
    }
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn array<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        let end = at.checked_add(N)?;
        self.0.get(at..end)?.try_into().ok()
    }

    fn tag(&self, at: usize) -> Option<[u8; 4]> {
        self.array(at)
    }

    fn u8(&self, at: usize) -> Option<u8> {
        self.0.get(at).copied()
    }

    fn le16(&self, at: usize) -> Option<u16> {
        self.array(at).map(u16::from_le_bytes)
    }

    fn le32(&self, at: usize) -> Option<u32> {
        self.array(at).map(u32::from_le_bytes)
    }

    fn le64(&self, at: usize) -> Option<u64> {
        self.array(at).map(u64::from_le_bytes)
    }

    fn be16(&self, at: usize) -> Option<u16> {
        self.array(at).map(u16::from_be_bytes)
    }

    fn be32(&self, at: usize) -> Option<u32> {
        self.array(at).map(u32::from_be_bytes)
    }

    fn be64(&self, at: usize) -> Option<u64> {
        self.array(at).map(u64::from_be_bytes)
    }
}

pub fn read_header(bytes: &[u8]) -> Result<Declared, ImportError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ImportError::FileTooLarge);
    }
    let file = Bytes(bytes);
    let declared = match file.tag(0) {
        Some(tag) if &tag == b"RIFF" => wave(&file),
        Some(tag) if &tag == b"FORM" => aiff(&file),
        Some(tag) if &tag == b"fLaC" => flac(&file),
        Some(tag) if &tag == b"OggS" => ogg(&file),
        _ => mpeg(&file),
    }?;
    checked(declared)
}

fn checked(declared: Declared) -> Result<Declared, ImportError> {
    if declared.channels == 0 {
        return Err(ImportError::Unreadable);
    }
    if declared.channels > MOST_CHANNELS {
        return Err(ImportError::TooManyChannels);
    }
    if !READABLE_RATES.contains(&declared.rate) {
        return Err(ImportError::UnsupportedRate);
    }
    if declared.frames == Some(0) {
        return Err(ImportError::Empty);
    }
    let most = u64::try_from(MAX_FRAMES).unwrap_or(u64::MAX);
    if declared.frames_at_the_engine_rate().is_some_and(|frames| frames > most) {
        return Err(ImportError::TooLong);
    }
    Ok(declared)
}

struct Chunk {
    id: [u8; 4],
    body: usize,
    size: u32,
}

#[derive(Clone, Copy)]
enum Order {
    Little,
    Big,
}

fn chunks<'a>(file: &'a Bytes<'a>, first: usize, order: Order) -> impl Iterator<Item = Chunk> + 'a {
    let size_at = move |at: usize| match order {
        Order::Little => file.le32(at),
        Order::Big => file.be32(at),
    };
    let mut at = Some(first);
    std::iter::from_fn(move || {
        let here = at?;
        let id = file.tag(here)?;
        let size = size_at(here.checked_add(4)?)?;
        let body = here.checked_add(8)?;
        let padded = usize::try_from(size).ok()?.checked_add(usize::from(size % 2 == 1))?;
        at = body.checked_add(padded).filter(|next| *next < file.0.len());
        Some(Chunk { id, body, size })
    })
    .take(MOST_CHUNKS)
}

const WAVE_PCM: u16 = 1;
const WAVE_FLOAT: u16 = 3;
const WAVE_ALAW: u16 = 6;
const WAVE_MULAW: u16 = 7;
const WAVE_EXTENSIBLE: u16 = 0xFFFE;
const WAVE_FORMAT_BYTES: u32 = 16;
const WAVE_EXTENSIBLE_BYTES: u32 = 40;
const WAVE_SUBFORMAT_AT: usize = 24;

struct WaveFormat {
    channels: u16,
    rate: u32,
    frame_bytes: u32,
}

fn wave_format(file: &Bytes<'_>, chunk: &Chunk) -> Result<WaveFormat, ImportError> {
    let field = |offset: usize| chunk.body.checked_add(offset).ok_or(ImportError::Unreadable);
    if chunk.size < WAVE_FORMAT_BYTES {
        return Err(ImportError::Unreadable);
    }
    let mut format = file.le16(field(0)?).ok_or(ImportError::Unreadable)?;
    let channels = file.le16(field(2)?).ok_or(ImportError::Unreadable)?;
    let rate = file.le32(field(4)?).ok_or(ImportError::Unreadable)?;
    let bits = file.le16(field(14)?).ok_or(ImportError::Unreadable)?;
    if format == WAVE_EXTENSIBLE {
        if chunk.size < WAVE_EXTENSIBLE_BYTES {
            return Err(ImportError::Unreadable);
        }
        format = file.le16(field(WAVE_SUBFORMAT_AT)?).ok_or(ImportError::Unreadable)?;
    }
    let bits_allowed = match format {
        WAVE_PCM => matches!(bits, 8 | 16 | 24 | 32),
        WAVE_FLOAT => matches!(bits, 32 | 64),
        WAVE_ALAW | WAVE_MULAW => bits == 8,
        _ => false,
    };
    if !bits_allowed {
        return Err(ImportError::Unreadable);
    }
    Ok(WaveFormat { channels, rate, frame_bytes: u32::from(channels) * u32::from(bits / 8) })
}

fn wave(file: &Bytes<'_>) -> Result<Declared, ImportError> {
    if file.tag(8) != Some(*b"WAVE") {
        return Err(ImportError::Unreadable);
    }
    let mut format = None;
    for chunk in chunks(file, 12, Order::Little) {
        match &chunk.id {
            b"fmt " if format.is_none() => format = Some(wave_format(file, &chunk)?),
            b"data" => {
                let format = format.ok_or(ImportError::Unreadable)?;
                let frames =
                    u64::from(chunk.size).checked_div(u64::from(format.frame_bytes)).unwrap_or(0);
                return Ok(Declared {
                    container: Container::Wave,
                    channels: format.channels,
                    rate: format.rate,
                    frames: Some(frames),
                    audio_starts_at: 0,
                });
            }
            _ => {}
        }
    }
    Err(ImportError::Unreadable)
}

const AIFF_COMMON_BYTES: u32 = 18;
const EXTENDED_BIAS: u16 = 16_383;
const EXTENDED_MANTISSA_BITS: u16 = 63;

fn extended_rate(sign_and_exponent: u16, mantissa: u64) -> Result<u32, ImportError> {
    if sign_and_exponent & 0x8000 != 0 {
        return Err(ImportError::UnsupportedRate);
    }
    let shift = sign_and_exponent
        .checked_sub(EXTENDED_BIAS)
        .and_then(|power| EXTENDED_MANTISSA_BITS.checked_sub(power))
        .ok_or(ImportError::UnsupportedRate)?;
    let whole = mantissa.checked_shr(u32::from(shift)).unwrap_or(0);
    u32::try_from(whole).map_err(|_| ImportError::UnsupportedRate)
}

fn aiff(file: &Bytes<'_>) -> Result<Declared, ImportError> {
    if !matches!(file.tag(8).as_ref(), Some(b"AIFF" | b"AIFC")) {
        return Err(ImportError::Unreadable);
    }
    let common = chunks(file, 12, Order::Big)
        .find(|chunk| &chunk.id == b"COMM")
        .ok_or(ImportError::Unreadable)?;
    if common.size < AIFF_COMMON_BYTES {
        return Err(ImportError::Unreadable);
    }
    let field = |offset: usize| common.body.checked_add(offset).ok_or(ImportError::Unreadable);
    let channels = file.be16(field(0)?).ok_or(ImportError::Unreadable)?;
    let frames = file.be32(field(2)?).ok_or(ImportError::Unreadable)?;
    let bits = file.be16(field(6)?).ok_or(ImportError::Unreadable)?;
    let exponent = file.be16(field(8)?).ok_or(ImportError::Unreadable)?;
    let mantissa = file.be64(field(10)?).ok_or(ImportError::Unreadable)?;
    if bits == 0 || bits > 64 {
        return Err(ImportError::Unreadable);
    }
    Ok(Declared {
        container: Container::Aiff,
        channels,
        rate: extended_rate(exponent, mantissa)?,
        frames: Some(u64::from(frames)),
        audio_starts_at: 0,
    })
}

const FLAC_STREAMINFO: u8 = 0;
const FLAC_STREAMINFO_BYTES: u32 = 34;
const FLAC_PACKED_AT: usize = 18;

fn flac(file: &Bytes<'_>) -> Result<Declared, ImportError> {
    let block = file.be32(4).ok_or(ImportError::Unreadable)?;
    let kind = u8::try_from(block >> 24).map_err(|_| ImportError::Unreadable)? & 0x7F;
    if kind != FLAC_STREAMINFO || block & 0x00FF_FFFF != FLAC_STREAMINFO_BYTES {
        return Err(ImportError::Unreadable);
    }
    let packed = file.be64(FLAC_PACKED_AT).ok_or(ImportError::Unreadable)?;
    let rate = u32::try_from(packed >> 44).map_err(|_| ImportError::Unreadable)?;
    let channels = u16::try_from((packed >> 41) & 0x7).map_err(|_| ImportError::Unreadable)? + 1;
    let total = packed & 0xF_FFFF_FFFF;
    Ok(Declared {
        container: Container::Flac,
        channels,
        rate,
        frames: (total != 0).then_some(total),
        audio_starts_at: 0,
    })
}

const VORBIS_IDENTIFICATION: &[u8; 7] = b"\x01vorbis";

fn ogg(file: &Bytes<'_>) -> Result<Declared, ImportError> {
    let segments = file.u8(26).ok_or(ImportError::Unreadable)?;
    let packet = OGG_PAGE_HEADER_BYTES + usize::from(segments);
    if file.array::<7>(packet).as_ref() != Some(VORBIS_IDENTIFICATION) {
        return Err(ImportError::Unreadable);
    }
    let channels = file.u8(packet + 11).ok_or(ImportError::Unreadable)?;
    let rate = file.le32(packet + 12).ok_or(ImportError::Unreadable)?;
    Ok(Declared {
        container: Container::Ogg,
        channels: u16::from(channels),
        rate,
        frames: last_granule(file),
        audio_starts_at: 0,
    })
}

fn last_granule(file: &Bytes<'_>) -> Option<u64> {
    let from = file.0.len().saturating_sub(OGG_LONGEST_PAGE);
    let tail = file.0.get(from..)?;
    let page = tail.windows(4).rposition(|window| window == b"OggS")?;
    let granule = file.le64(from.checked_add(page)?.checked_add(6)?)?;
    (granule != u64::MAX).then_some(granule)
}

const MPEG_RATES: [[u32; 3]; 3] =
    [[44_100, 48_000, 32_000], [22_050, 24_000, 16_000], [11_025, 12_000, 8_000]];
const MPEG_SAMPLES_PER_FRAME: [[u32; 3]; 2] = [[384, 1_152, 1_152], [384, 1_152, 576]];

fn id3_skipped(file: &Bytes<'_>) -> Result<usize, ImportError> {
    if file.array::<3>(0).as_ref() != Some(b"ID3") {
        return Ok(0);
    }
    let flags = file.u8(5).ok_or(ImportError::Unreadable)?;
    let size = file.array::<4>(6).ok_or(ImportError::Unreadable)?;
    if size.iter().any(|byte| byte & 0x80 != 0) {
        return Err(ImportError::Unreadable);
    }
    let body = size.iter().fold(0_usize, |sum, byte| (sum << 7) | usize::from(*byte));
    let footer = if flags & ID3_FOOTER_FLAG == 0 { 0 } else { ID3_HEADER_BYTES };
    Ok(ID3_HEADER_BYTES + body + footer)
}

struct MpegFrame {
    channels: u16,
    rate: u32,
    samples: u32,
    side_info: usize,
}

fn mpeg_frame(file: &Bytes<'_>, at: usize) -> Result<MpegFrame, ImportError> {
    let header = file.be32(at).ok_or(ImportError::Unreadable)?;
    if header >> 21 != 0x7FF {
        return Err(ImportError::Unreadable);
    }
    let version = (header >> 19) & 0x3;
    let layer = (header >> 17) & 0x3;
    let bitrate = (header >> 12) & 0xF;
    let rate_index = (header >> 10) & 0x3;
    let mono = (header >> 6) & 0x3 == 0x3;
    let generation = match version {
        3 => 0,
        2 => 1,
        0 => 2,
        _ => return Err(ImportError::Unreadable),
    };
    let layer_index = match layer {
        3 => 0,
        2 => 1,
        1 => 2,
        _ => return Err(ImportError::Unreadable),
    };
    if bitrate == 0 || bitrate == 0xF {
        return Err(ImportError::Unreadable);
    }
    let rates = MPEG_RATES.get(generation).ok_or(ImportError::Unreadable)?;
    let rate = *rates
        .get(usize::try_from(rate_index).map_err(|_| ImportError::Unreadable)?)
        .ok_or(ImportError::Unreadable)?;
    let samples = *MPEG_SAMPLES_PER_FRAME
        .get(generation.min(1))
        .and_then(|row| row.get(layer_index))
        .ok_or(ImportError::Unreadable)?;
    let side_info = match (generation, mono) {
        (0, true) | (1 | 2, false) => 17,
        (0, false) => 32,
        _ => 9,
    };
    Ok(MpegFrame { channels: if mono { 1 } else { 2 }, rate, samples, side_info })
}

fn xing_frames(file: &Bytes<'_>, at: usize, frame: &MpegFrame) -> Option<u64> {
    let tag = at.checked_add(4)?.checked_add(frame.side_info)?;
    if matches!(file.tag(tag).as_ref(), Some(b"Xing" | b"Info")) {
        let flags = file.be32(tag + 4)?;
        if flags & 0x1 == 0 {
            return None;
        }
        return Some(u64::from(file.be32(tag + 8)?) * u64::from(frame.samples));
    }
    let vbri = at.checked_add(36)?;
    if file.tag(vbri).as_ref() == Some(b"VBRI") {
        return Some(u64::from(file.be32(vbri + 14)?) * u64::from(frame.samples));
    }
    None
}

fn mpeg(file: &Bytes<'_>) -> Result<Declared, ImportError> {
    let at = id3_skipped(file)?;
    let frame = mpeg_frame(file, at)?;
    Ok(Declared {
        container: Container::Mpeg,
        channels: frame.channels,
        rate: frame.rate,
        frames: xing_frames(file, at, &frame),
        audio_starts_at: at,
    })
}
