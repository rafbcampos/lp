use lp_analysis::{ImportError, MAX_FILE_BYTES, MAX_FRAMES, import, read_header};
use proptest::prelude::*;

use crate::common::int_wav;

fn wave_header(format: u16, channels: u16, rate: u32, bits: u16, data_bytes: u32) -> Vec<u8> {
    let frame_bytes = channels.wrapping_mul(bits / 8);
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend(36_u32.wrapping_add(data_bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(format.to_le_bytes());
    file.extend(channels.to_le_bytes());
    file.extend(rate.to_le_bytes());
    file.extend(rate.wrapping_mul(u32::from(frame_bytes)).to_le_bytes());
    file.extend(frame_bytes.to_le_bytes());
    file.extend(bits.to_le_bytes());
    file.extend(b"data");
    file.extend(data_bytes.to_le_bytes());
    file
}

fn with_body(mut header: Vec<u8>, body: usize) -> Vec<u8> {
    header.resize(header.len() + body, 0);
    header
}

const AIFF_44_1_KHZ: [u8; 10] = [0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0];

fn aiff(channels: u16, frames: u32, bits: u16, rate: [u8; 10]) -> Vec<u8> {
    let mut file = Vec::new();
    file.extend(b"FORM");
    file.extend(46_u32.to_be_bytes());
    file.extend(b"AIFFCOMM");
    file.extend(18_u32.to_be_bytes());
    file.extend(channels.to_be_bytes());
    file.extend(frames.to_be_bytes());
    file.extend(bits.to_be_bytes());
    file.extend(rate);
    file.extend(b"SSND");
    file.extend(8_u32.to_be_bytes());
    file.extend([0; 8]);
    file
}

fn crc8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0_u8, |crc, byte| {
        (0..8).fold(crc ^ byte, |crc, _| if crc & 0x80 == 0 { crc << 1 } else { (crc << 1) ^ 0x07 })
    })
}

fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0_u16, |crc, byte| {
        (0..8).fold(crc ^ (u16::from(*byte) << 8), |crc, _| {
            if crc & 0x8000 == 0 { crc << 1 } else { (crc << 1) ^ 0x8005 }
        })
    })
}

fn coded_frame_number(number: u32) -> Vec<u8> {
    char::from_u32(number).expect("a small frame number").to_string().into_bytes()
}

const FLAC_RATE: u32 = 8_000;
const FLAC_BLOCK: u32 = 4_096;

fn flac_of_silence(blocks: u32, declared_samples: u64) -> Vec<u8> {
    let mut file = Vec::new();
    file.extend(b"fLaC");
    file.extend([0x80, 0, 0, 34]);
    let block = u16::try_from(FLAC_BLOCK).expect("a FLAC block size");
    file.extend(block.to_be_bytes());
    file.extend(block.to_be_bytes());
    file.extend([0; 6]);
    let packed = (u64::from(FLAC_RATE) << 44) | (7 << 36) | declared_samples;
    file.extend(packed.to_be_bytes());
    file.extend([0; 16]);
    for number in 0..blocks {
        let mut frame = vec![0xFF, 0xF8, 0b1100_0100, 0b0000_0010];
        frame.extend(coded_frame_number(number));
        frame.push(crc8(&frame));
        frame.extend([0x00, 0x00]);
        frame.extend(crc16(&frame).to_be_bytes());
        file.extend(frame);
    }
    file
}

fn ogg_vorbis_first_page(channels: u8, rate: u32, granule: u64) -> Vec<u8> {
    let mut packet = b"\x01vorbis".to_vec();
    packet.extend(0_u32.to_le_bytes());
    packet.push(channels);
    packet.extend(rate.to_le_bytes());
    packet.extend([0; 12]);
    packet.extend([0xB8, 0x01]);
    let mut page = b"OggS\x00\x02".to_vec();
    page.extend(granule.to_le_bytes());
    page.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    page.push(1);
    page.push(u8::try_from(packet.len()).expect("a short packet"));
    page.extend(packet);
    page
}

fn mp3_with_xing_frames(frames: u32) -> Vec<u8> {
    let mut file = vec![0xFF, 0xFB, 0x90, 0x44];
    file.extend([0; 32]);
    file.extend(b"Xing");
    file.extend(1_u32.to_be_bytes());
    file.extend(frames.to_be_bytes());
    file.resize(417, 0);
    file
}

#[test]
fn a_wave_header_claiming_more_channels_than_a_u16_holds_bytes_for_is_refused_before_decoding() {
    let two_frames = 2 * u32::from(u16::MAX) * 4;
    let hostile = with_body(
        wave_header(1, u16::MAX, 48_000, 32, two_frames),
        usize::try_from(two_frames).expect("half a megabyte"),
    );
    assert_eq!(read_header(&hostile), Err(ImportError::TooManyChannels));
    assert_eq!(import(&hostile), Err(ImportError::TooManyChannels));
}

#[test]
fn a_wave_header_claiming_hours_is_refused_before_memory_is_committed() {
    let hostile = with_body(wave_header(1, 1, 48_000, 16, 0xFFFF_FFF0), 64);
    assert_eq!(read_header(&hostile), Err(ImportError::TooLong));
    assert_eq!(import(&hostile), Err(ImportError::TooLong));
}

#[test]
fn absurd_rates_and_formats_in_a_wave_header_are_refused() {
    let cases = [
        ("no rate", wave_header(1, 1, 0, 16, 64), ImportError::UnsupportedRate),
        ("a rate past any file", wave_header(1, 2, u32::MAX, 16, 64), ImportError::UnsupportedRate),
        ("no channels", wave_header(1, 0, 48_000, 16, 64), ImportError::Unreadable),
        ("twelve bits", wave_header(1, 1, 48_000, 12, 64), ImportError::Unreadable),
        ("a compressed format", wave_header(2, 1, 48_000, 4, 64), ImportError::Unreadable),
        ("no bits", wave_header(1, 1, 48_000, 0, 64), ImportError::Unreadable),
    ];
    for (name, header, expected) in cases {
        assert_eq!(import(&with_body(header, 64)), Err(expected), "{name}");
    }
}

#[test]
fn an_aiff_header_is_checked_by_our_own_code() {
    let cases = [
        ("claims a day", aiff(1, u32::MAX, 16, AIFF_44_1_KHZ), ImportError::TooLong),
        (
            "claims many channels",
            aiff(u16::MAX, 100, 16, AIFF_44_1_KHZ),
            ImportError::TooManyChannels,
        ),
        (
            "a rate of two to the thousandth",
            aiff(1, 100, 16, [0x43, 0xE7, 0x80, 0, 0, 0, 0, 0, 0, 0]),
            ImportError::UnsupportedRate,
        ),
        (
            "a negative rate",
            aiff(1, 100, 16, [0xC0, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]),
            ImportError::UnsupportedRate,
        ),
        ("no bits", aiff(1, 100, 0, AIFF_44_1_KHZ), ImportError::Unreadable),
    ];
    for (name, file, expected) in cases {
        assert_eq!(import(&file), Err(expected), "{name}");
    }
    assert_eq!(read_header(&aiff(2, 44_100, 16, AIFF_44_1_KHZ)).map(|d| d.rate), Ok(44_100));
}

#[test]
fn a_flac_stream_that_expands_without_end_is_cut_off_at_the_longest_sample() {
    let under_a_minute = 100;
    let audio = import(&flac_of_silence(under_a_minute, 0)).expect("51 s of silence");
    let frames = u64::from(under_a_minute * FLAC_BLOCK) * 48_000 / u64::from(FLAC_RATE);
    assert_eq!(audio.frame_count(), usize::try_from(frames).expect("frames"));

    let past_a_minute = 130;
    assert_eq!(import(&flac_of_silence(past_a_minute, 0)), Err(ImportError::TooLong));
}

#[test]
fn a_flac_header_claiming_hours_is_refused() {
    assert_eq!(import(&flac_of_silence(1, 0xF_FFFF_FFFF)), Err(ImportError::TooLong));
}

#[test]
fn an_ogg_header_claiming_many_channels_or_hours_is_refused() {
    assert_eq!(import(&ogg_vorbis_first_page(255, 44_100, 0)), Err(ImportError::TooManyChannels));
    assert_eq!(import(&ogg_vorbis_first_page(2, 44_100, 1 << 40)), Err(ImportError::TooLong));
    assert_eq!(import(&ogg_vorbis_first_page(2, 7, 100)), Err(ImportError::UnsupportedRate));
}

#[test]
fn an_mp3_whose_frame_count_claims_hours_is_refused() {
    assert_eq!(import(&mp3_with_xing_frames(0x00FF_FFFF)), Err(ImportError::TooLong));
}

#[test]
fn a_file_larger_than_any_sample_needs_is_refused_unread() {
    let mut huge = int_wav(1, 48_000, 16, &[0; 16]);
    huge.resize(MAX_FILE_BYTES + 1, 0);
    assert_eq!(read_header(&huge), Err(ImportError::FileTooLarge));
    assert_eq!(import(&huge), Err(ImportError::FileTooLarge));
}

fn whole_frames_within_the_limit(bytes: &[u8]) -> bool {
    import(bytes).map_or(true, |audio| audio.frame_count() > 0 && audio.frame_count() <= MAX_FRAMES)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_wave_header_is_refused_or_read_within_the_limit(
        format in prop::sample::select(vec![1_u16, 3, 6, 7, 0xFFFE, 2, 0]),
        channels in any::<u16>(),
        rate in any::<u32>(),
        bits in any::<u16>(),
        data_bytes in any::<u32>(),
        body in 0_usize..512,
    ) {
        prop_assert!(whole_frames_within_the_limit(&with_body(
            wave_header(format, channels, rate, bits, data_bytes),
            body,
        )));
    }

    #[test]
    fn any_aiff_header_is_refused_or_read_within_the_limit(
        channels in any::<u16>(),
        frames in any::<u32>(),
        bits in any::<u16>(),
        rate in any::<[u8; 10]>(),
    ) {
        prop_assert!(whole_frames_within_the_limit(&aiff(channels, frames, bits, rate)));
    }

    #[test]
    fn any_flac_stream_info_is_refused_or_read_within_the_limit(
        info in any::<[u8; 34]>(),
        tail in prop::collection::vec(any::<u8>(), 0..256),
    ) {
        let mut file = b"fLaC\x80\x00\x00\x22".to_vec();
        file.extend(info);
        file.extend(tail);
        prop_assert!(whole_frames_within_the_limit(&file));
    }

    #[test]
    fn any_ogg_identification_is_refused_or_read_within_the_limit(
        channels in any::<u8>(),
        rate in any::<u32>(),
        granule in any::<u64>(),
        tail in prop::collection::vec(any::<u8>(), 0..256),
    ) {
        let mut file = ogg_vorbis_first_page(channels, rate, granule);
        file.extend(tail);
        prop_assert!(whole_frames_within_the_limit(&file));
    }

    #[test]
    fn any_mpeg_frame_header_is_refused_or_read_within_the_limit(
        header in any::<u32>(),
        tail in prop::collection::vec(any::<u8>(), 0..1_024),
    ) {
        let mut file = (header | 0xFFE0_0000).to_be_bytes().to_vec();
        file.extend(tail);
        prop_assert!(whole_frames_within_the_limit(&file));
    }
}
