use lp_analysis::{Audio, Channels, ImportError, MAX_FRAMES, decode_wav, encode_wav, import};
use proptest::prelude::*;

use crate::common::{float_wav, int_wav, interleaved, mono, sine, stereo};

const FLOATS: [f32; 6] = [0.0, 0.1, -0.3, 0.999_999, -1.0, 1.0e-7];

fn largest_difference(audio: &[f32], expected: &[f32]) -> f32 {
    audio.iter().zip(expected).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

fn left(audio: &Audio) -> Vec<f32> {
    audio.samples().iter().step_by(2).copied().collect()
}

fn right(audio: &Audio) -> Vec<f32> {
    audio.samples().iter().skip(1).step_by(2).copied().collect()
}

#[test]
fn a_48_khz_float_file_comes_through_bit_for_bit() {
    assert_eq!(import(&float_wav(1, 48_000, &FLOATS)), Ok(mono(&FLOATS)));
    assert_eq!(import(&float_wav(2, 48_000, &FLOATS)), Ok(stereo(&FLOATS)));
}

#[test]
fn a_48_khz_integer_file_is_scaled_exactly() {
    let sixteen = [0, 1, -1, 12_345, i32::from(i16::MAX), i32::from(i16::MIN)];
    let expected =
        [0.0, 1.0 / 32_768.0, -1.0 / 32_768.0, 12_345.0 / 32_768.0, 32_767.0 / 32_768.0, -1.0];
    assert_eq!(import(&int_wav(1, 48_000, 16, &sixteen)), Ok(mono(&expected)));
    assert_eq!(import(&int_wav(2, 48_000, 16, &sixteen)), Ok(stereo(&expected)));

    let twenty_four = [0, 1, -1, 1_234_567, 8_388_607, -8_388_608];
    let expected = [
        0.0,
        1.0 / 8_388_608.0,
        -1.0 / 8_388_608.0,
        1_234_567.0 / 8_388_608.0,
        8_388_607.0 / 8_388_608.0,
        -1.0,
    ];
    assert_eq!(import(&int_wav(1, 48_000, 24, &twenty_four)), Ok(mono(&expected)));
}

#[test]
fn what_was_stored_is_imported_unchanged() {
    let audio = stereo(&FLOATS);
    assert_eq!(import(&encode_wav(&audio)), Ok(audio));
}

#[test]
fn a_44_1_khz_sine_becomes_the_same_sine_at_48_khz_starting_where_it_started() {
    let expected = sine(48_000, 1_000.0, 48_000, 0.5);
    let cases = [
        ("float", float_wav(1, 44_100, &sine(44_100, 1_000.0, 44_100, 0.5)), 1.0e-4),
        (
            "16-bit",
            int_wav(
                1,
                44_100,
                16,
                &sine(44_100, 1_000.0, 44_100, 0.5)
                    .iter()
                    .map(|sample| to_sixteen_bits(*sample))
                    .collect::<Vec<_>>(),
            ),
            1.0e-4,
        ),
    ];
    for (name, file, tolerance) in cases {
        let audio = import(&file).expect("a readable file");
        assert_eq!(audio.channels(), Channels::Mono, "{name}");
        assert_eq!(audio.frame_count(), 48_000, "{name}");
        let (start, settled) = (0..100, 100..47_000);
        let at_the_start = largest_difference(&audio.samples()[start.clone()], &expected[start]);
        let once_settled =
            largest_difference(&audio.samples()[settled.clone()], &expected[settled]);
        assert!(at_the_start < 5.0e-3, "{name}: starts off by {at_the_start}");
        assert!(once_settled < tolerance, "{name}: off by {once_settled}");
    }
}

#[expect(clippy::cast_possible_truncation, reason = "a sample between -1 and 1 scaled to 16 bits")]
fn to_sixteen_bits(sample: f32) -> i32 {
    (sample * 32_767.0).round() as i32
}

#[test]
fn a_click_stays_at_its_time_through_conversion() {
    let cases = [
        (44_100, 22_050, 4_410, 24_000, 4_800),
        (96_000, 48_000, 9_600, 24_000, 4_800),
        (22_050, 11_025, 2_205, 24_000, 4_800),
        (32_000, 16_000, 3_200, 24_000, 4_800),
        (11_025, 5_512, 1_103, 23_998, 4_802),
        (8_000, 4_001, 800, 24_006, 4_800),
        (44_101, 22_050, 4_410, 24_000, 4_800),
    ];
    for (rate, frames, click_at, frames_expected, click_expected) in cases {
        let mut samples = vec![0.0; frames];
        samples[click_at] = 1.0;
        let audio = import(&float_wav(1, rate, &samples)).expect("a readable file");
        assert_eq!(audio.frame_count(), frames_expected, "{rate} Hz");
        let loudest = (0..audio.frame_count())
            .max_by(|a, b| audio.samples()[*a].abs().total_cmp(&audio.samples()[*b].abs()))
            .expect("some frames");
        assert!(loudest.abs_diff(click_expected) <= 1, "{rate} Hz: click at {loudest}");
        let ten_milliseconds_before = &audio.samples()[..click_expected - 480];
        assert!(ten_milliseconds_before.iter().all(|sample| sample.abs() < 0.01), "{rate} Hz");
    }
}

#[test]
fn stereo_channels_are_converted_apart() {
    let tone = sine(44_100, 440.0, 22_050, 0.8);
    let silence = vec![0.0; 22_050];
    let audio =
        import(&float_wav(2, 44_100, &interleaved(&tone, &silence))).expect("a readable file");
    assert_eq!(audio.channels(), Channels::Stereo);
    assert_eq!(audio.frame_count(), 24_000);
    let expected = sine(48_000, 440.0, 24_000, 0.8);
    assert!(largest_difference(&left(&audio)[100..23_000], &expected[100..23_000]) < 1.0e-4);
    assert!(right(&audio).iter().all(|sample| *sample == 0.0));
}

#[test]
fn the_longest_sample_is_sixty_seconds_after_conversion() {
    let exactly = vec![0; 60 * 8_000];
    let audio = import(&int_wav(1, 8_000, 16, &exactly)).expect("sixty seconds are allowed");
    assert_eq!(audio.frame_count(), MAX_FRAMES);

    let one_more = vec![0; 60 * 8_000 + 1];
    assert_eq!(import(&int_wav(1, 8_000, 16, &one_more)), Err(ImportError::TooLong));

    let at_the_engine_rate = vec![0; MAX_FRAMES + 1];
    assert_eq!(import(&int_wav(1, 48_000, 16, &at_the_engine_rate)), Err(ImportError::TooLong));
}

#[test]
fn files_that_cannot_become_a_sample_are_refused() {
    let cases = [
        ("no bytes", Vec::new(), ImportError::Unreadable),
        ("text", b"just some words, not audio".repeat(40), ImportError::Unreadable),
        ("zeros", vec![0; 4_096], ImportError::Unreadable),
        ("no frames", float_wav(2, 48_000, &[]), ImportError::Empty),
        ("three channels", float_wav(3, 48_000, &[0.0; 300]), ImportError::TooManyChannels),
        ("six channels", int_wav(6, 44_100, 16, &[0; 600]), ImportError::TooManyChannels),
        (
            "a rate below any audio file",
            float_wav(1, 100, &[0.0; 300]),
            ImportError::UnsupportedRate,
        ),
        (
            "a rate above any audio file",
            float_wav(1, 4_000_000, &[0.0; 300]),
            ImportError::UnsupportedRate,
        ),
        (
            "a number that is no sample",
            float_wav(1, 48_000, &[0.0, f32::NAN, 0.0]),
            ImportError::Unreadable,
        ),
        (
            "an endless sample",
            float_wav(1, 44_100, &[0.0, f32::INFINITY, 0.0]),
            ImportError::Unreadable,
        ),
    ];
    for (name, bytes, expected) in cases {
        assert_eq!(import(&bytes), Err(expected), "{name}");
    }
}

#[test]
fn an_imported_sample_is_stored_and_read_back_unchanged() {
    let audio =
        import(&float_wav(2, 44_100, &sine(44_100, 300.0, 2_000, 0.7))).expect("a readable file");
    assert_eq!(decode_wav(&encode_wav(&audio)), Ok(audio));
}

fn whole_frames_within_the_limit(result: &Result<Audio, ImportError>) -> bool {
    result
        .as_ref()
        .map_or(true, |audio| audio.frame_count() > 0 && audio.frame_count() <= MAX_FRAMES)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn garbage_is_refused_or_read_but_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..2_000)) {
        prop_assert!(whole_frames_within_the_limit(&import(&bytes)));
    }

    #[test]
    fn garbage_behind_a_known_signature_never_panics(
        signature in prop::sample::select(vec![
            b"RIFF\x24\x08\x00\x00WAVEfmt ".to_vec(),
            b"FORM\x00\x00\x08\x24AIFFCOMM".to_vec(),
            b"fLaC\x00\x00\x00\x22".to_vec(),
            b"OggS\x00\x02\x00\x00\x00\x00\x00\x00\x00\x00".to_vec(),
            b"ID3\x04\x00\x00\x00\x00\x00\x00\xff\xfb\x90\x00".to_vec(),
            b"\xff\xfb\x90\x64".to_vec(),
        ]),
        bytes in prop::collection::vec(any::<u8>(), 0..2_000),
    ) {
        prop_assert!(whole_frames_within_the_limit(&import(&[signature, bytes].concat())));
    }

    #[test]
    fn a_cut_or_damaged_file_never_panics(
        rate in prop::sample::select(vec![44_100_u32, 48_000]),
        cut in 0_usize..4_200,
        damage in prop::collection::vec((0_usize..4_200, any::<u8>()), 0..8),
    ) {
        let mut file = int_wav(2, rate, 16, &[1_000; 2_048]);
        for (at, byte) in damage {
            let at = at % file.len();
            file[at] = byte;
        }
        file.truncate(cut.min(file.len()));
        prop_assert!(whole_frames_within_the_limit(&import(&file)));
    }
}
