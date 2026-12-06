// A literal transcription of librosa 0.11.0's onset detection (librosa/onset.py: onset_detect,
// onset_strength_multi, onset_backtrack; librosa/util/utils.py: __peak_pick, match_events;
// librosa/core/spectrum.py: stft with center=True and pad_mode="constant", amplitude_to_db;
// librosa/feature/spectral.py: rms), Copyright (c) 2013--2023 librosa development team, ISC
// licence; see PROVENANCE.md. Arrays are numpy's, written out as loops; the STFT is a plain DFT.

use std::f64::consts::TAU;

use crate::onsets::{HOP, WINDOW};

const AMIN: f64 = 1.0e-5;
const TOP_DB: f64 = 80.0;
const LAG: usize = 1;

fn wide(count: usize) -> f64 {
    f64::from(u32::try_from(count).expect("a short test signal"))
}

fn frames(y: &[f32]) -> Vec<Vec<f64>> {
    let pad = WINDOW / 2;
    let mut padded = vec![0.0; pad];
    padded.extend(y.iter().map(|x| f64::from(*x)));
    padded.extend(vec![0.0; pad]);
    let n_frames = 1 + (padded.len() - WINDOW) / HOP;
    let window: Vec<f64> =
        (0..WINDOW).map(|n| 0.5 - 0.5 * (TAU * wide(n) / wide(WINDOW)).cos()).collect();
    (0..n_frames)
        .map(|t| {
            padded[t * HOP..t * HOP + WINDOW].iter().zip(&window).map(|(x, w)| x * w).collect()
        })
        .collect()
}

pub(crate) fn magnitude_stft(y: &[f32]) -> Vec<Vec<f64>> {
    frames(y)
        .iter()
        .map(|frame| {
            (0..=WINDOW / 2)
                .map(|k| {
                    let (mut re, mut im) = (0.0, 0.0);
                    for (n, x) in frame.iter().enumerate() {
                        let angle = TAU * wide(k * n % WINDOW) / wide(WINDOW);
                        re += x * angle.cos();
                        im -= x * angle.sin();
                    }
                    re.hypot(im)
                })
                .collect()
        })
        .collect()
}

pub(crate) fn amplitude_to_db(s: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let mut log_spec: Vec<Vec<f64>> =
        s.iter().map(|frame| frame.iter().map(|x| 20.0 * x.max(AMIN).log10()).collect()).collect();
    let most = log_spec.iter().flatten().fold(f64::NEG_INFINITY, |a, b| a.max(*b));
    for x in log_spec.iter_mut().flatten() {
        *x = x.max(most - TOP_DB);
    }
    log_spec
}

pub(crate) fn onset_strength(s: &[Vec<f64>]) -> Vec<f64> {
    let onset_env: Vec<f64> = (LAG..s.len())
        .map(|t| {
            let rises: f64 = s[t].iter().zip(&s[t - LAG]).map(|(a, b)| (a - b).max(0.0)).sum();
            rises / wide(s[t].len())
        })
        .collect();
    let pad_width = LAG + WINDOW / (2 * HOP);
    let mut padded = vec![0.0; pad_width];
    padded.extend(onset_env);
    padded.truncate(s.len());
    padded
}

pub(crate) fn normalize(onset_envelope: &[f64]) -> Vec<f64> {
    let lowest = onset_envelope.iter().copied().fold(f64::INFINITY, f64::min);
    let shifted: Vec<f64> = onset_envelope.iter().map(|x| x - lowest).collect();
    let highest = shifted.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    shifted.iter().map(|x| x / (highest + f64::MIN_POSITIVE)).collect()
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / wide(x.len())
}

pub(crate) struct PeakPick {
    pub(crate) pre_max: usize,
    pub(crate) post_max: usize,
    pub(crate) pre_avg: usize,
    pub(crate) post_avg: usize,
    pub(crate) delta: f64,
    pub(crate) wait: usize,
}

#[expect(clippy::float_cmp, reason = "numpy's exact comparison, transcribed")]
pub(crate) fn peak_pick(x: &[f64], p: &PeakPick) -> Vec<usize> {
    let mut peaks = vec![false; x.len()];
    let max_of =
        |from: usize, to: usize| x[from..to].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    peaks[0] = x[0] >= max_of(0, p.post_max.min(x.len()));
    peaks[0] &= x[0] >= mean(&x[..p.post_avg.min(x.len())]) + p.delta;
    let mut n = if peaks[0] { p.wait + 1 } else { 1 };
    while n < x.len() {
        let maxn = max_of(n.saturating_sub(p.pre_max), (n + p.post_max).min(x.len()));
        peaks[n] = x[n] == maxn;
        if !peaks[n] {
            n += 1;
            continue;
        }
        let avgn = mean(&x[n.saturating_sub(p.pre_avg)..(n + p.post_avg).min(x.len())]);
        peaks[n] &= x[n] >= avgn + p.delta;
        if !peaks[n] {
            n += 1;
            continue;
        }
        n += p.wait + 1;
    }
    peaks.iter().enumerate().filter_map(|(n, peak)| peak.then_some(n)).collect()
}

pub(crate) fn rms(y: &[f32]) -> Vec<f64> {
    frames_unwindowed(y)
        .iter()
        .map(|frame| (frame.iter().map(|x| x * x).sum::<f64>() / wide(WINDOW)).sqrt())
        .collect()
}

fn frames_unwindowed(y: &[f32]) -> Vec<Vec<f64>> {
    let pad = WINDOW / 2;
    let mut padded = vec![0.0; pad];
    padded.extend(y.iter().map(|x| f64::from(*x)));
    padded.extend(vec![0.0; pad]);
    let n_frames = 1 + (padded.len() - WINDOW) / HOP;
    (0..n_frames).map(|t| padded[t * HOP..t * HOP + WINDOW].to_vec()).collect()
}

pub(crate) fn onset_backtrack(events: &[usize], energy: &[f64]) -> Vec<usize> {
    let mut minima = vec![0];
    for i in 1..energy.len().saturating_sub(1) {
        if energy[i] <= energy[i - 1] && energy[i] < energy[i + 1] {
            minima.push(i);
        }
    }
    events
        .iter()
        .map(|event| minima.iter().copied().filter(|minimum| minimum <= event).max().unwrap_or(0))
        .collect()
}

pub(crate) fn onset_detect(y: &[f32], p: &PeakPick) -> (Vec<usize>, Vec<usize>) {
    let envelope = normalize(&onset_strength(&amplitude_to_db(&magnitude_stft(y))));
    let onsets = peak_pick(&envelope, p);
    let backtracked = onset_backtrack(&onsets, &rms(y));
    (onsets, backtracked)
}
