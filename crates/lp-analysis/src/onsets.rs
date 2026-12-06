use std::f32::consts::TAU;

use realfft::RealFftPlanner;
use realfft::num_complex::Complex;

use crate::audio::{Audio, SAMPLE_RATE};

pub(crate) const WINDOW: usize = 1_024;
pub(crate) const HOP: usize = 256;
const HALF_WINDOW: usize = WINDOW / 2;
const LAG: usize = 1;
const CENTRE_SHIFT: usize = WINDOW / (2 * HOP);
pub(crate) const COMPRESSION: f32 = 100.0;
pub(crate) const FULL_SCALE_SINE_MAGNITUDE: f32 = 256.0;
pub(crate) const PRE_MAX: usize = frames_in(45);
pub(crate) const POST_MAX: usize = 1;
pub(crate) const PRE_AVERAGE: usize = frames_in(100);
pub(crate) const POST_AVERAGE: usize = frames_in(100) + 1;
const DELTA_AT_NO_SENSITIVITY: f32 = 0.3;
const DELTA_AT_FULL_SENSITIVITY: f32 = 0.03;
const ENERGY_BLOCK: usize = 48;
const ENERGY_SPAN: usize = 256;
const ZERO_CROSSING_REACH_BACK: usize = 240;
const ZERO_CROSSING_REACH_AHEAD: usize = 12;

pub const MIN_SLICE_SPACING: u32 = 30 * SAMPLE_RATE / 1_000;

pub(crate) const fn frames_in(milliseconds: usize) -> usize {
    milliseconds * SAMPLE_RATE as usize / 1_000 / HOP
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onset {
    pub frame: u32,
    pub peak: u32,
    pub strength: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Onsets {
    candidates: Vec<Onset>,
}

impl Onsets {
    #[must_use]
    pub fn new(mut candidates: Vec<Onset>) -> Self {
        candidates.sort_by(|a, b| a.frame.cmp(&b.frame).then(b.strength.total_cmp(&a.strength)));
        candidates.dedup_by_key(|onset| onset.frame);
        Self { candidates }
    }

    #[must_use]
    pub fn candidates(&self) -> &[Onset] {
        &self.candidates
    }

    #[must_use]
    pub fn slices(&self, sensitivity: f32, limit: usize) -> Vec<u32> {
        let needed = delta(sensitivity);
        let mut strongest_first: Vec<&Onset> =
            self.candidates.iter().filter(|onset| onset.strength >= needed).collect();
        strongest_first
            .sort_by(|a, b| b.strength.total_cmp(&a.strength).then(a.frame.cmp(&b.frame)));

        let mut taken = vec![(0_u32, 0_u32)];
        for onset in strongest_first {
            if taken.len() >= limit {
                break;
            }
            let apart = |(frame, peak): &(u32, u32)| {
                frame.abs_diff(onset.frame) >= MIN_SLICE_SPACING
                    && peak.abs_diff(onset.peak) >= MIN_SLICE_SPACING
            };
            if taken.iter().all(apart) {
                taken.push((onset.frame, onset.peak));
            }
        }
        taken.truncate(limit);
        let mut slices: Vec<u32> = taken.into_iter().map(|(frame, _)| frame).collect();
        slices.sort_unstable();
        slices
    }
}

fn delta(sensitivity: f32) -> f32 {
    let range = DELTA_AT_FULL_SENSITIVITY / DELTA_AT_NO_SENSITIVITY;
    DELTA_AT_NO_SENSITIVITY * range.powf(sensitivity.clamp(0.0, 1.0))
}

#[must_use]
pub fn detect_onsets(audio: &Audio) -> Onsets {
    let Some(signal) = levelled_mono_sum(audio) else {
        return Onsets::default();
    };
    let envelope = normalised(onset_strength(&signal));
    let energy = Energy::of(&signal);
    let candidates = peaks(&envelope)
        .into_iter()
        .filter_map(|(hop, strength)| {
            let peak = (hop * HOP).min(signal.len().saturating_sub(1));
            let frame = nearest_zero_crossing(&signal, energy.backtracked(peak));
            Some(Onset {
                frame: u32::try_from(frame).ok()?,
                peak: u32::try_from(peak).ok()?,
                strength,
            })
        })
        .collect();
    Onsets::new(candidates)
}

fn levelled_mono_sum(audio: &Audio) -> Option<Vec<f32>> {
    let mut signal: Vec<f32> = audio
        .frames()
        .map(|frame| frame.iter().copied().filter(|sample| sample.is_finite()).sum())
        .collect();
    let peak = signal.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    if !(peak > 0.0 && peak.is_finite()) {
        return None;
    }
    let gain = peak.recip();
    for sample in &mut signal {
        *sample *= gain;
    }
    Some(signal)
}

#[expect(clippy::cast_precision_loss, reason = "a count no larger than the window")]
fn count_as_f32(count: usize) -> f32 {
    count as f32
}

pub(crate) fn periodic_hann() -> Vec<f32> {
    let step = TAU / count_as_f32(WINDOW);
    (0..WINDOW).map(|index| 0.5 - 0.5 * (step * count_as_f32(index)).cos()).collect()
}

pub(crate) fn frame_count(samples: usize) -> usize {
    1 + samples / HOP
}

pub(crate) fn compressed_spectra(signal: &[f32]) -> Vec<Vec<f32>> {
    let transform = RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW);
    let window = periodic_hann();
    let mut windowed = transform.make_input_vec();
    let mut spectrum = transform.make_output_vec();
    let mut scratch = transform.make_scratch_vec();
    let spectra: Vec<Vec<f32>> = (0..frame_count(signal.len()))
        .map(|frame| {
            let centre = frame * HOP;
            windowed.fill(0.0);
            for (offset, (target, weight)) in windowed.iter_mut().zip(&window).enumerate() {
                let at = (centre + offset).checked_sub(HALF_WINDOW);
                if let Some(sample) = at.and_then(|at| signal.get(at)) {
                    *target = sample * weight;
                }
            }
            if transform.process_with_scratch(&mut windowed, &mut spectrum, &mut scratch).is_err() {
                spectrum.fill(Complex::default());
            }
            spectrum
                .iter()
                .map(|bin| (COMPRESSION * bin.norm() / FULL_SCALE_SINE_MAGNITUDE).ln_1p())
                .collect()
        })
        .collect();
    spectra
}

const BINS_WEIGHED_LIKE_THE_LOWEST: usize = 4;

fn weights_falling_with_the_root_of_the_bin(bins: usize) -> Vec<f32> {
    let shares: Vec<f32> = (0..bins)
        .map(|bin| {
            if bin == 0 {
                0.0
            } else {
                count_as_f32(bin + BINS_WEIGHED_LIKE_THE_LOWEST).sqrt().recip()
            }
        })
        .collect();
    let total: f32 = shares.iter().sum();
    shares.into_iter().map(|share| share / total).collect()
}

pub(crate) fn onset_strength(signal: &[f32]) -> Vec<f32> {
    let spectra = compressed_spectra(signal);
    let weights = weights_falling_with_the_root_of_the_bin(WINDOW / 2 + 1);
    let silence = vec![0.0; WINDOW / 2 + 1];
    let heard_after_silence = std::iter::repeat_n(&silence, LAG).chain(&spectra);
    let differences = heard_after_silence.zip(&spectra).map(|(before, now)| {
        now.iter()
            .zip(before)
            .zip(&weights)
            .map(|((now, before), weight)| (now - before).max(0.0) * weight)
            .sum::<f32>()
    });
    std::iter::repeat_n(0.0, CENTRE_SHIFT).chain(differences).take(spectra.len()).collect()
}

pub(crate) fn normalised(mut envelope: Vec<f32>) -> Vec<f32> {
    let lowest = envelope.iter().copied().fold(f32::INFINITY, f32::min);
    for value in &mut envelope {
        *value -= lowest;
    }
    let highest = envelope.iter().copied().fold(0.0, f32::max);
    let scale = (highest + f32::MIN_POSITIVE).recip();
    for value in &mut envelope {
        *value *= scale;
    }
    envelope
}

fn median(values: &[f32], scratch: &mut Vec<f32>) -> f32 {
    scratch.clear();
    scratch.extend_from_slice(values);
    let middle = scratch.len() / 2;
    *scratch.select_nth_unstable_by(middle, f32::total_cmp).1
}

pub(crate) fn peaks(envelope: &[f32]) -> Vec<(usize, f32)> {
    let mut scratch = Vec::with_capacity(PRE_AVERAGE + POST_AVERAGE);
    let around = |hop: usize, before: usize, after: usize| {
        &envelope[hop.saturating_sub(before)..envelope.len().min(hop + after)]
    };
    (0..envelope.len())
        .filter_map(|hop| {
            let value = envelope[hop];
            let highest = around(hop, PRE_MAX, POST_MAX).iter().copied().fold(0.0, f32::max);
            if value <= 0.0 || value < highest {
                return None;
            }
            let strength = value - median(around(hop, PRE_AVERAGE, POST_AVERAGE), &mut scratch);
            (strength > 0.0).then_some((hop, strength))
        })
        .collect()
}

struct Energy {
    blocks: Vec<f64>,
}

impl Energy {
    fn of(signal: &[f32]) -> Self {
        let blocks = (0..signal.len().div_ceil(ENERGY_BLOCK))
            .map(|block| {
                let centre = block * ENERGY_BLOCK + ENERGY_BLOCK / 2;
                let from = centre.saturating_sub(ENERGY_SPAN / 2);
                let heard =
                    &signal[from.min(signal.len())..signal.len().min(centre + ENERGY_SPAN / 2)];
                heard.iter().map(|sample| f64::from(sample * sample)).sum::<f64>()
            })
            .collect();
        Self { blocks }
    }

    fn backtracked(&self, frame: usize) -> usize {
        let last = (frame / ENERGY_BLOCK).min(self.blocks.len().saturating_sub(1));
        let first = last.saturating_sub(WINDOW / ENERGY_BLOCK);
        let loudest = (first..=last)
            .max_by(|a, b| self.blocks[*a].total_cmp(&self.blocks[*b]).then(b.cmp(a)))
            .unwrap_or(last);
        let is_minimum = |block: usize| {
            let (Some(before), Some(here), Some(after)) =
                (self.blocks.get(block - 1), self.blocks.get(block), self.blocks.get(block + 1))
            else {
                return false;
            };
            here <= before && here < after
        };
        let earliest = (frame.saturating_sub(WINDOW / 2 + HOP) / ENERGY_BLOCK).min(loudest);
        let preceding = (earliest.max(1)..=loudest).rev().find(|block| is_minimum(*block));
        let quietest = preceding.unwrap_or_else(|| {
            (earliest..=loudest)
                .min_by(|a, b| self.blocks[*a].total_cmp(&self.blocks[*b]).then(b.cmp(a)))
                .unwrap_or(earliest)
        });
        quietest * ENERGY_BLOCK + ENERGY_BLOCK / 2
    }
}

fn nearest_zero_crossing(signal: &[f32], frame: usize) -> usize {
    let crosses = |at: &usize| *at == 0 || signal[at - 1] * signal[*at] <= 0.0;
    let back = (frame.saturating_sub(ZERO_CROSSING_REACH_BACK)..=frame).rev().find(crosses);
    let ahead = (frame..signal.len().min(frame + ZERO_CROSSING_REACH_AHEAD + 1)).find(crosses);
    match (back, ahead) {
        (Some(back), Some(ahead)) if ahead - frame < frame - back => ahead,
        (Some(back), _) => back,
        (None, Some(ahead)) => ahead,
        (None, None) => frame,
    }
}
