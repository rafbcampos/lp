use std::path::Path;

use lp_analysis::{
    Audio, Channels, MAX_SLICES, MIN_SLICE_SPACING, Onset, Onsets, detect_onsets, import,
};
use proptest::prelude::*;

use crate::common::{interleaved, mono, sine, stereo};

const DEFAULT_SENSITIVITY: f32 = 0.5;
const TEN_MILLISECONDS: u32 = 480;
const NEAR_ZERO: f32 = 0.02;

struct Loop {
    audio: Audio,
    hits: Vec<u32>,
    ghosts: Vec<u32>,
}

impl Loop {
    fn everything_played(&self) -> Vec<u32> {
        let mut all = [self.hits.as_slice(), self.ghosts.as_slice()].concat();
        all.sort_unstable();
        all
    }
}

fn frames_listed(table: &str, key: &str) -> Vec<u32> {
    let line = table
        .lines()
        .find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('='))
        .unwrap_or_else(|| panic!("loops.toml lists no {key}"));
    line.trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(str::trim)
        .filter(|frame| !frame.is_empty())
        .map(|frame| frame.parse().expect("a frame number"))
        .collect()
}

fn committed_loop(name: &str) -> Loop {
    let loops = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/loops");
    let listing = std::fs::read_to_string(loops.join("loops.toml")).expect("the list of loops");
    let (_, table) = listing
        .split_once(&format!("[{name}]\n"))
        .unwrap_or_else(|| panic!("loops.toml has no {name}"));
    let table = table.split("\n[").next().expect("a table");
    let file = std::fs::read(loops.join(format!("{name}.wav"))).expect("the loop's audio");
    let audio = import(&file).expect("a readable loop");
    assert_eq!(
        frames_listed(table, "frames"),
        [u32::try_from(audio.frame_count()).expect("a short loop")]
    );
    Loop { audio, hits: frames_listed(table, "hits"), ghosts: frames_listed(table, "ghosts") }
}

fn slices_at(audio: &Audio, sensitivity: f32) -> Vec<u32> {
    detect_onsets(audio).slices(sensitivity, MAX_SLICES)
}

fn unmatched(wanted: &[u32], found: &[u32]) -> Vec<u32> {
    wanted
        .iter()
        .copied()
        .filter(|frame| !found.iter().any(|other| other.abs_diff(*frame) <= TEN_MILLISECONDS))
        .collect()
}

fn with_the_start(frames: &[u32]) -> Vec<u32> {
    let mut all = frames.to_vec();
    all.push(0);
    all.sort_unstable();
    all.dedup();
    all
}

#[test]
fn every_hit_of_a_loop_of_separate_hits_is_a_slice_and_nothing_else_is() {
    for name in ["kick_hat_snare", "kick_clap_rim"] {
        let committed = committed_loop(name);
        let slices = slices_at(&committed.audio, DEFAULT_SENSITIVITY);
        let expected = with_the_start(&committed.hits);
        assert_eq!(unmatched(&expected, &slices), [], "{name}: hits missed in {slices:?}");
        assert_eq!(unmatched(&slices, &expected), [], "{name}: slices where nothing was hit");
        assert_eq!(slices.len(), expected.len(), "{name}: {slices:?}");
    }
}

#[test]
fn a_busy_loop_gives_its_loud_hits_first_and_its_ghost_notes_with_more_sensitivity() {
    let committed = committed_loop("ghost_notes");
    let low = slices_at(&committed.audio, 0.0);
    let default = slices_at(&committed.audio, DEFAULT_SENSITIVITY);
    let high = slices_at(&committed.audio, 1.0);

    assert_eq!(unmatched(&committed.hits, &low), [], "loud hits missed at low sensitivity");
    assert_eq!(unmatched(&low, &committed.hits), [], "more than the loud hits at low sensitivity");
    assert_eq!(unmatched(&committed.hits, &default), [], "loud hits missed");
    assert_eq!(unmatched(&committed.everything_played(), &high), [], "ghost notes missed");
    assert_eq!(
        unmatched(&high, &committed.everything_played()),
        [],
        "slices where nothing was played"
    );
    assert!(low.len() < high.len());
    assert_eq!(high.len(), committed.everything_played().len());
}

#[test]
fn every_slice_of_a_loop_starts_where_the_wave_crosses_zero() {
    for name in ["kick_hat_snare", "kick_clap_rim", "ghost_notes"] {
        let committed = committed_loop(name);
        let samples = committed.audio.samples();
        for sensitivity in [DEFAULT_SENSITIVITY, 1.0] {
            let slices = slices_at(&committed.audio, sensitivity);
            assert!(slices.len() > 4, "{name}");
            for at in
                slices.into_iter().skip(1).map(|slice| usize::try_from(slice).expect("a frame"))
            {
                let crosses = samples[at - 1] * samples[at] <= 0.0;
                assert!(
                    crosses || samples[at].abs() <= NEAR_ZERO,
                    "{name}: frame {at} holds {}",
                    samples[at]
                );
            }
        }
    }
}

#[test]
fn candidates_ascend_and_each_has_a_strength() {
    let onsets = detect_onsets(&committed_loop("ghost_notes").audio);
    assert!(onsets.candidates().windows(2).all(|pair| pair[0].frame < pair[1].frame));
    assert!(
        onsets.candidates().iter().all(|onset| onset.strength.is_finite() && onset.strength > 0.0)
    );
}

#[test]
fn a_hit_is_as_strong_however_loud_the_sample_was_recorded() {
    let committed = committed_loop("kick_hat_snare");
    let quiet: Vec<f32> = committed.audio.samples().iter().map(|sample| sample * 0.125).collect();
    assert_eq!(
        slices_at(&mono(&quiet), DEFAULT_SENSITIVITY),
        slices_at(&committed.audio, DEFAULT_SENSITIVITY)
    );
    let loud = detect_onsets(&committed.audio);
    let soft = detect_onsets(&mono(&quiet));
    assert_eq!(loud.candidates().len(), soft.candidates().len());
    for (loud, soft) in loud.candidates().iter().zip(soft.candidates()) {
        assert!((loud.strength - soft.strength).abs() < 1.0e-3 * loud.strength);
    }
}

#[test]
fn a_stereo_sample_is_analysed_as_the_sum_of_its_channels() {
    let committed = committed_loop("kick_hat_snare");
    let samples = committed.audio.samples();
    let silence = vec![0.0; samples.len()];
    let both = Audio::new(Channels::Stereo, interleaved(samples, samples)).expect("whole frames");
    let one_side =
        Audio::new(Channels::Stereo, interleaved(samples, &silence)).expect("whole frames");
    let expected = slices_at(&committed.audio, DEFAULT_SENSITIVITY);
    assert_eq!(slices_at(&both, DEFAULT_SENSITIVITY), expected);
    assert_eq!(slices_at(&one_side, DEFAULT_SENSITIVITY), expected);
}

#[test]
fn audio_without_hits_is_one_slice() {
    let cases = [
        ("nothing", mono(&[])),
        ("a few frames", mono(&[0.5, -0.5, 0.25])),
        ("silence", mono(&vec![0.0; 96_000])),
        ("a held tone", mono(&sine(48_000, 220.0, 96_000, 0.8))),
        ("a held high tone", mono(&sine(48_000, 3_520.0, 96_000, 0.3))),
        ("a held chord", mono(&chord())),
    ];
    for (name, audio) in cases {
        assert_eq!(slices_at(&audio, DEFAULT_SENSITIVITY), [0], "{name}");
    }
    assert_eq!(slices_at(&mono(&vec![0.0; 96_000]), 1.0), [0]);
}

#[test]
fn a_constant_offset_is_no_hit() {
    let cases = [
        ("positive", mono(&vec![0.6; 96_000])),
        ("negative", mono(&vec![-0.9; 96_000])),
        ("full scale in stereo", stereo(&vec![1.0; 2 * 96_000])),
    ];
    for (name, audio) in cases {
        assert_eq!(slices_at(&audio, 1.0), [0], "{name}");
    }
}

#[test]
fn a_file_shorter_than_one_window_is_one_slice() {
    let mut burst = vec![0.0; 900];
    for (frame, sample) in burst.iter_mut().enumerate().skip(400) {
        *sample = if frame % 2 == 0 { 0.8 } else { -0.8 };
    }
    assert_eq!(slices_at(&mono(&burst), 1.0), [0]);
    assert_eq!(slices_at(&stereo(&interleaved(&burst, &burst)), 1.0), [0]);
}

fn decaying_noise_bursts(frames: usize, starts: &[usize]) -> Vec<f32> {
    let mut state = 0x2545_f491_u32;
    let mut noise = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f32::from(u16::try_from(state >> 16).unwrap_or(0)) / 32_768.0 - 1.0
    };
    let mut signal = vec![0.0_f32; frames];
    for &start in starts {
        let mut level = 0.8_f32;
        for sample in signal.iter_mut().skip(start).take(9_000) {
            *sample += level * noise();
            level *= 0.9995;
        }
    }
    signal
}

#[test]
fn synthetic_hits_are_found_at_the_frames_they_start() {
    let starts = [0, 10_000, 23_500, 40_000, 61_000, 80_000];
    let signal = decaying_noise_bursts(96_000, &starts);
    for audio in [mono(&signal), stereo(&interleaved(&signal, &signal))] {
        let slices = slices_at(&audio, DEFAULT_SENSITIVITY);
        assert_eq!(slices.len(), starts.len(), "found {slices:?}");
        for (found, wanted) in slices.iter().zip(starts) {
            assert!(
                usize::try_from(*found).is_ok_and(|found| found <= wanted && wanted - found <= 256),
                "a hit at {wanted} was placed at {found}"
            );
        }
    }
}

#[test]
fn a_click_on_the_first_frame_is_the_first_slice_and_no_other() {
    let mut samples = vec![0.0; 48_000];
    samples[0] = 1.0;
    assert_eq!(slices_at(&mono(&samples), 1.0), [0]);

    let mut then_a_hit = decaying_noise_bursts(48_000, &[24_000]);
    then_a_hit[0] = 1.0;
    let slices = slices_at(&mono(&then_a_hit), DEFAULT_SENSITIVITY);
    assert_eq!(slices.len(), 2, "found {slices:?}");
    assert!(slices[1].abs_diff(24_000) <= 256, "found {slices:?}");
}

fn chord() -> Vec<f32> {
    let voices = [220.0, 277.18, 329.63].map(|hertz| sine(48_000, hertz, 96_000, 0.25));
    (0..96_000).map(|frame| voices.iter().map(|voice| voice[frame]).sum()).collect()
}

#[test]
fn numbers_that_are_no_samples_do_not_stop_the_analysis() {
    let mut samples = sine(48_000, 220.0, 9_600, 0.5);
    samples[4_000] = f32::NAN;
    samples[5_000] = f32::INFINITY;
    let slices = slices_at(&mono(&samples), 1.0);
    assert_eq!(slices[0], 0);
    assert!(slices.windows(2).all(|pair| pair[0] < pair[1]));
}

fn onsets(candidates: &[(u32, f32)]) -> Onsets {
    Onsets::new(
        candidates
            .iter()
            .map(|&(frame, strength)| Onset { frame, peak: frame, strength })
            .collect(),
    )
}

type Candidates = &'static [(u32, f32)];
type SlicingCase = (&'static str, Candidates, usize, &'static [u32]);

const APART: u32 = MIN_SLICE_SPACING;

#[test]
fn slices_keep_the_strongest_candidates_apart_and_within_the_limit() {
    let cases: [SlicingCase; 8] = [
        ("no candidates", &[], 64, &[0]),
        ("in frame order", &[(30_000, 1.0), (10_000, 1.0)], 64, &[0, 10_000, 30_000]),
        ("a flam is one slice", &[(10_000, 0.5), (10_500, 1.0)], 64, &[0, 10_500]),
        (
            "far enough apart",
            &[(10_000, 1.0), (10_000 + APART, 1.0)],
            64,
            &[0, 10_000, 10_000 + APART],
        ),
        ("not right after the start", &[(APART - 1, 1.0), (APART, 1.0)], 64, &[0, APART]),
        ("a candidate at the start", &[(0, 1.0)], 64, &[0]),
        (
            "too many",
            &[(10_000, 0.75), (20_000, 0.25), (30_000, 0.5), (40_000, 1.0)],
            3,
            &[0, 10_000, 40_000],
        ),
        ("no room", &[(10_000, 1.0)], 0, &[]),
    ];
    for (name, candidates, limit, expected) in cases {
        assert_eq!(onsets(candidates).slices(1.0, limit), expected, "{name}");
    }
}

#[test]
fn sensitivity_decides_how_weak_a_slice_may_be() {
    let found =
        onsets(&[(10_000, 1.0), (20_000, 0.3), (30_000, 0.1), (40_000, 0.04), (50_000, 0.01)]);
    let cases: [(f32, &[u32]); 6] = [
        (0.0, &[0, 10_000, 20_000]),
        (0.5, &[0, 10_000, 20_000, 30_000]),
        (1.0, &[0, 10_000, 20_000, 30_000, 40_000]),
        (-3.0, &[0, 10_000, 20_000]),
        (7.0, &[0, 10_000, 20_000, 30_000, 40_000]),
        (f32::NAN, &[0]),
    ];
    for (sensitivity, expected) in cases {
        assert_eq!(found.slices(sensitivity, 64), expected, "sensitivity {sensitivity}");
    }
}

proptest! {
    #[test]
    fn more_sensitivity_keeps_every_slice_and_may_add_some(
        candidates in prop::collection::vec((0_u32..2_880_000, 0.0_f32..=1.0), 0..200),
        lower in 0.0_f32..=1.0,
        higher in 0.0_f32..=1.0,
        limit in 0_usize..=64,
    ) {
        let (lower, higher) = (lower.min(higher), lower.max(higher));
        let found = onsets(&candidates);
        let few = found.slices(lower, limit);
        let many = found.slices(higher, limit);
        prop_assert!(few.iter().all(|slice| many.contains(slice)), "{:?} lost from {:?}", few, many);
    }

    #[test]
    fn slices_start_at_zero_ascend_and_stay_apart(
        candidates in prop::collection::vec((0_u32..2_880_000, 0.0_f32..=1.0), 0..200),
        sensitivity in -1.0_f32..=2.0,
        limit in 1_usize..=64,
    ) {
        let slices = onsets(&candidates).slices(sensitivity, limit);
        prop_assert_eq!(slices[0], 0);
        prop_assert!(slices.len() <= limit);
        prop_assert!(slices.windows(2).all(|pair| pair[1] - pair[0] >= MIN_SLICE_SPACING));
        prop_assert!(slices[1..].iter().all(|slice| candidates.iter().any(|(frame, _)| frame == slice)));
    }
}

#[test]
fn ten_seconds_are_analysed_well_within_the_time_an_import_may_take() {
    let committed = committed_loop("ghost_notes");
    let ten_seconds: Vec<f32> =
        committed.audio.samples().iter().copied().cycle().take(480_000).collect();
    let audio = mono(&ten_seconds);
    let fastest = (0..5)
        .map(|_| {
            let started = std::time::Instant::now();
            let found = detect_onsets(&audio);
            assert!(found.candidates().len() > 16);
            started.elapsed()
        })
        .min()
        .expect("five runs");
    assert!(fastest < std::time::Duration::from_millis(200), "took {fastest:?}");
}
