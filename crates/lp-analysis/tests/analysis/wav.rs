use hound::SampleFormat;
use lp_analysis::{Audio, Channels, WavError, decode_wav, encode_wav};
use proptest::prelude::*;

use crate::common::{float_wav, int_wav, mono, stereo};

fn bits(audio: &Audio) -> Vec<u32> {
    audio.samples().iter().map(|sample| sample.to_bits()).collect()
}

proptest! {
    #[test]
    fn storing_and_reading_back_is_bit_exact(
        two_channels in any::<bool>(),
        frames in prop::collection::vec(any::<[u32; 2]>(), 0..300),
    ) {
        let finite = |bits: u32| {
            let value = f32::from_bits(bits);
            if value.is_finite() { value } else { f32::from_bits(bits & 0x807F_FFFF) }
        };
        let (channels, samples): (_, Vec<f32>) = if two_channels {
            (Channels::Stereo, frames.iter().flatten().copied().map(finite).collect())
        } else {
            (Channels::Mono, frames.iter().map(|frame| finite(frame[0])).collect())
        };
        let audio = Audio::new(channels, samples).expect("whole frames");
        let read = decode_wav(&encode_wav(&audio)).expect("the storage format");
        prop_assert_eq!(read.channels(), audio.channels());
        prop_assert_eq!(bits(&read), bits(&audio));
    }

    #[test]
    fn reading_arbitrary_bytes_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        let _ = decode_wav(&bytes);
    }

    #[test]
    fn a_cut_file_is_never_read_as_the_whole_sample(cut in 0_usize..200) {
        let audio = stereo(&[0.1; 64]);
        let stored = encode_wav(&audio);
        let cut = cut.min(stored.len() - 1);
        prop_assert_ne!(decode_wav(&stored[..cut]), Ok(audio));
    }
}

#[test]
fn a_stored_sample_is_a_48_khz_float_wav() {
    let stored = encode_wav(&stereo(&[0.5, -0.5, 0.25, -0.25]));
    let mut reader = hound::WavReader::new(stored.as_slice()).expect("a WAV file");
    let spec = reader.spec();
    assert_eq!(
        (spec.channels, spec.sample_rate, spec.bits_per_sample, spec.sample_format),
        (2, 48_000, 32, SampleFormat::Float)
    );
    let samples: Vec<f32> = reader.samples().map(|sample| sample.expect("a float")).collect();
    assert_eq!(samples, [0.5, -0.5, 0.25, -0.25]);
}

#[test]
fn a_factory_file_written_by_another_tool_is_read() {
    assert_eq!(decode_wav(&float_wav(1, 48_000, &[0.5, -1.0])), Ok(mono(&[0.5, -1.0])));
}

#[test]
fn anything_but_the_storage_format_is_refused() {
    let cases = [
        ("44.1 kHz", float_wav(1, 44_100, &[0.0; 4])),
        ("16-bit", int_wav(1, 48_000, 16, &[0; 4])),
        ("24-bit", int_wav(2, 48_000, 24, &[0; 4])),
        ("32-bit integer", int_wav(2, 48_000, 32, &[0; 4])),
        ("three channels", float_wav(3, 48_000, &[0.0; 6])),
    ];
    for (name, bytes) in cases {
        assert_eq!(decode_wav(&bytes), Err(WavError::NotStorageFormat), "{name}");
    }
}

#[test]
fn a_file_that_is_not_a_whole_wav_is_unreadable() {
    let stored = encode_wav(&stereo(&[0.5; 8]));
    let cases = [
        ("nothing", Vec::new()),
        ("text", b"not a wav file at all".to_vec()),
        ("half a file", stored[..stored.len() - 6].to_vec()),
    ];
    for (name, bytes) in cases {
        assert_eq!(decode_wav(&bytes), Err(WavError::Unreadable), "{name}");
    }
}

#[test]
fn a_stored_file_holding_a_number_that_is_no_sample_is_refused() {
    for odd in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut stored = encode_wav(&mono(&[0.25, 0.5]));
        let last = stored.len() - 4;
        stored[last..].copy_from_slice(&odd.to_le_bytes());
        assert_eq!(decode_wav(&stored), Err(WavError::Unreadable), "{odd}");
    }
}
