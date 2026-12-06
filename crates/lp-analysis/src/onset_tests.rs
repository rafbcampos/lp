use crate::audio::{Audio, Channels};
use crate::onsets::{
    COMPRESSION, FULL_SCALE_SINE_MAGNITUDE, HOP, POST_AVERAGE, PRE_AVERAGE, compressed_spectra,
    detect_onsets, frames_in,
};
use crate::reference::{self, PeakPick};

const LIBROSA_DELTA: f64 = 0.07;

fn librosa_defaults() -> PeakPick {
    PeakPick {
        pre_max: frames_in(30),
        post_max: 1,
        pre_avg: PRE_AVERAGE,
        post_avg: POST_AVERAGE,
        delta: LIBROSA_DELTA,
        wait: frames_in(30),
    }
}

fn bursts(frames: usize, starts: &[usize]) -> Vec<f32> {
    let mut state = 0x2545_f491_u32;
    let mut noise = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f32::from(u16::try_from(state >> 16).unwrap_or(0)) / 32_768.0 - 1.0
    };
    let mut signal = vec![0.0_f32; frames];
    for (&start, level) in starts.iter().zip([0.9, 0.6, 0.8, 0.5].iter().cycle()) {
        let mut level: f32 = *level;
        for sample in signal.iter_mut().skip(start).take(12_000) {
            *sample += level * noise();
            level *= 0.9993;
        }
    }
    signal
}

fn cases() -> [Vec<usize>; 3] {
    [vec![6_000, 30_000, 54_100], vec![9_131, 21_700, 40_013, 60_555], vec![12_345, 44_444]]
}

fn heard_at(audio: &Audio) -> Vec<(usize, usize)> {
    let onsets = detect_onsets(audio);
    onsets
        .slices(0.5, 64)
        .iter()
        .skip(1)
        .filter_map(|slice| {
            let found = onsets.candidates().iter().find(|onset| onset.frame == *slice)?;
            Some((usize::try_from(found.frame).ok()?, usize::try_from(found.peak).ok()? / HOP))
        })
        .collect()
}

#[test]
fn hits_are_heard_within_two_hops_of_the_frames_librosa_picks() {
    for starts in cases() {
        let signal = bursts(72_000, &starts);
        let (picked, _) = reference::onset_detect(&signal, &librosa_defaults());
        let audio = Audio::new(Channels::Mono, signal).expect("mono");
        let ours: Vec<usize> = heard_at(&audio).into_iter().map(|(_, peak)| peak).collect();
        assert_eq!(ours.len(), picked.len(), "hits at {starts:?}: {ours:?} and {picked:?}");
        for (ours, theirs) in ours.iter().zip(&picked) {
            assert!(ours.abs_diff(*theirs) <= 2, "hits at {starts:?}: {ours} and {theirs}");
        }
    }
}

#[test]
fn a_slice_starts_between_the_minimum_librosa_backtracks_to_and_the_hit() {
    for starts in cases() {
        let signal = bursts(72_000, &starts);
        let (_, backtracked) = reference::onset_detect(&signal, &librosa_defaults());
        let audio = Audio::new(Channels::Mono, signal).expect("mono");
        let ours = heard_at(&audio);
        assert_eq!(ours.len(), starts.len(), "{ours:?}");
        for (((slice, _), coarse), start) in ours.iter().zip(&backtracked).zip(&starts) {
            assert!(coarse * HOP <= slice + HOP && slice <= start, "{coarse} {slice} {start}");
        }
    }
}

#[test]
fn the_spectra_are_librosas_frames_with_our_compression() {
    let signal = bursts(36_000, &[9_131, 21_700]);
    let theirs = reference::magnitude_stft(&signal);
    let ours = compressed_spectra(&signal);
    assert_eq!(ours.len(), theirs.len(), "librosa's frame count");
    let compressed = |magnitude: f64| {
        (f64::from(COMPRESSION) * magnitude / f64::from(FULL_SCALE_SINE_MAGNITUDE)).ln_1p()
    };
    for (ours, theirs) in ours.iter().zip(&theirs) {
        assert_eq!(ours.len(), theirs.len());
        for (ours, theirs) in ours.iter().zip(theirs) {
            let theirs = compressed(*theirs);
            assert!((f64::from(*ours) - theirs).abs() < 1.0e-3, "{ours} {theirs}");
        }
    }
}
