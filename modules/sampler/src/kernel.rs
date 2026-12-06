use alloc::boxed::Box;
use alloc::vec::Vec;

use lp_dsp::math;
use lp_module::Sample;

pub(crate) const ZERO_CROSSINGS: usize = 16;
const STRETCHED_CROSSINGS: usize = 12;
const WIDELY_STRETCHED_CROSSINGS: usize = 10;
const WIDE_STRETCH: f64 = 1.5;
const KAISER_BETA: f64 = 8.0;
const BESSEL_TERMS: u32 = 40;
const POINTS_PER_CROSSING: usize = 512;
const LANES: usize = 8;
const MOST_TAPS: usize = 4 * ZERO_CROSSINGS + LANES;
const UNSTRETCHED_PHASES: usize = 256;
const STRETCHED_PHASES: usize = 64;
const STRETCHES_PER_OCTAVE: usize = 8;
pub(crate) const WIDEST_STRETCH: f32 = 2.0;

fn bessel_i0(x: f64) -> f64 {
    let quarter_square = x * x / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..=BESSEL_TERMS {
        term *= quarter_square / f64::from(k * k);
        sum += term;
    }
    sum
}

#[expect(clippy::cast_precision_loss, reason = "a count of a few thousand at most")]
fn wide(count: usize) -> f64 {
    count as f64
}

#[expect(clippy::cast_possible_truncation, reason = "a kernel value between -1 and 1")]
fn narrowed(value: f64) -> f32 {
    value as f32
}

fn windowed_sinc(crossings: usize, point: usize) -> f64 {
    if point == 0 {
        return 1.0;
    }
    if point.is_multiple_of(POINTS_PER_CROSSING) {
        return 0.0;
    }
    let distance = wide(point) / wide(POINTS_PER_CROSSING);
    let across = distance / wide(crossings);
    if across >= 1.0 {
        return 0.0;
    }
    let angle = core::f64::consts::PI * distance;
    let window = bessel_i0(KAISER_BETA * math::wide::sqrt(1.0 - across * across));
    math::wide::sin(angle) / angle * window / bessel_i0(KAISER_BETA)
}

fn curve(crossings: usize) -> Vec<f64> {
    (0..=crossings * POINTS_PER_CROSSING + 1).map(|point| windowed_sinc(crossings, point)).collect()
}

fn curve_at(curve: &[f64], distance: f64) -> f64 {
    let scaled = distance.abs() * wide(POINTS_PER_CROSSING);
    let below = math::wide::floor(scaled);
    let along = scaled - below;
    let index = math::to_usize(narrowed(below));
    match (curve.get(index), curve.get(index + 1)) {
        (Some(here), Some(next)) => here + along * (next - here),
        _ => 0.0,
    }
}

#[derive(Clone)]
struct Bank {
    phases: usize,
    taps: usize,
    back: i64,
    rows: Box<[f32]>,
}

impl Bank {
    fn new(crossings: usize, stretch: f64, phases: usize) -> Self {
        let curve = curve(crossings);
        let curve = curve.as_slice();
        let cutoff = stretch.recip();
        let reach = math::to_usize(narrowed(wide(crossings) * stretch)) + 1;
        let taps = (2 * reach).next_multiple_of(LANES).min(MOST_TAPS);
        let back = reach - 1;
        let rows = (0..=phases)
            .flat_map(|phase| {
                let fraction = wide(phase) / wide(phases);
                (0..taps).map(move |tap| {
                    let offset = wide(tap) - wide(back);
                    narrowed(curve_at(curve, (offset - fraction) * cutoff))
                })
            })
            .collect();
        Self { phases, taps, back: i64::try_from(back).unwrap_or(0), rows }
    }

    fn row(&self, phase: usize) -> &[f32] {
        self.rows.get(phase * self.taps..(phase + 1) * self.taps).unwrap_or(&[])
    }
}

#[derive(Clone)]
pub(crate) struct Kernel {
    banks: Box<[Bank]>,
}

fn lane_sum(values: &[f32]) -> f32 {
    let mut lanes = [0.0_f32; LANES];
    for chunk in values.as_chunks::<LANES>().0 {
        for (lane, value) in lanes.iter_mut().zip(chunk) {
            *lane += value;
        }
    }
    lanes.iter().sum()
}

impl Kernel {
    pub(crate) fn new() -> Self {
        let unstretched = Bank::new(ZERO_CROSSINGS, 1.0, UNSTRETCHED_PHASES);
        let stretched = (1..=STRETCHES_PER_OCTAVE).map(|step| {
            let stretch = 1.0 + wide(step) / wide(STRETCHES_PER_OCTAVE);
            let crossings = if stretch < WIDE_STRETCH {
                STRETCHED_CROSSINGS
            } else {
                WIDELY_STRETCHED_CROSSINGS
            };
            Bank::new(crossings, stretch, STRETCHED_PHASES)
        });
        Self { banks: core::iter::once(unstretched).chain(stretched).collect() }
    }

    fn bank(&self, rate: f32) -> Option<&Bank> {
        let step = if rate > 1.0 {
            let past_one =
                (rate.min(WIDEST_STRETCH) - 1.0) * math::from_usize(STRETCHES_PER_OCTAVE);
            let below = math::to_usize(past_one);
            let step = if math::from_usize(below) < past_one { below + 1 } else { below };
            step.clamp(1, STRETCHES_PER_OCTAVE)
        } else {
            0
        };
        self.banks.get(step)
    }

    pub(crate) fn read(&self, sample: &Sample, whole: i64, fraction: f32, rate: f32) -> (f32, f32) {
        let Some(bank) = self.bank(rate) else { return (0.0, 0.0) };
        let scaled = fraction * math::from_usize(bank.phases);
        let phase = math::to_usize(scaled).min(bank.phases - 1);
        let along = scaled - math::from_usize(phase);
        let mut weights = [0.0_f32; MOST_TAPS];
        let used = weights.get_mut(..bank.taps).unwrap_or(&mut []);
        for ((weight, here), next) in used.iter_mut().zip(bank.row(phase)).zip(bank.row(phase + 1))
        {
            *weight = here + along * (next - here);
        }
        let total = lane_sum(used);
        if total == 0.0 {
            return (0.0, 0.0);
        }
        let first = whole - bank.back;
        let frames = i64::try_from(sample.frames()).unwrap_or(0);
        let inside = first >= 0
            && i64::try_from(bank.taps).is_ok_and(|taps| first.saturating_add(taps) <= frames);
        let gain = total.recip();
        let pcm = sample.interleaved();
        let start = usize::try_from(first).unwrap_or(0);
        if sample.channels() == 2 {
            let (mut left, mut right) = ([0.0_f32; LANES], [0.0_f32; LANES]);
            if inside {
                let heard = pcm.get(2 * start..2 * (start + bank.taps)).unwrap_or(&[]);
                let pairs = heard.as_chunks::<{ 2 * LANES }>().0;
                for (weights, frames) in used.as_chunks::<LANES>().0.iter().zip(pairs) {
                    for (lane, (weight, frame)) in
                        weights.iter().zip(frames.as_chunks::<2>().0).enumerate()
                    {
                        let [l, r] = *frame;
                        if let (Some(left), Some(right)) = (left.get_mut(lane), right.get_mut(lane))
                        {
                            *left += weight * l;
                            *right += weight * r;
                        }
                    }
                }
            } else {
                for ((index, weight), lane) in (first..).zip(used.iter()).zip((0..LANES).cycle()) {
                    let (l, r) = usize::try_from(index).map_or((0.0, 0.0), |at| sample.frame(at));
                    if let (Some(left), Some(right)) = (left.get_mut(lane), right.get_mut(lane)) {
                        *left += weight * l;
                        *right += weight * r;
                    }
                }
            }
            (left.iter().sum::<f32>() * gain, right.iter().sum::<f32>() * gain)
        } else {
            let mut sum = [0.0_f32; LANES];
            if inside {
                let heard = pcm.get(start..start + bank.taps).unwrap_or(&[]);
                for (weights, frames) in
                    used.as_chunks::<LANES>().0.iter().zip(heard.as_chunks::<LANES>().0)
                {
                    for ((lane, weight), frame) in sum.iter_mut().zip(weights).zip(frames) {
                        *lane += weight * frame;
                    }
                }
            } else {
                for ((index, weight), lane) in (first..).zip(used.iter()).zip((0..LANES).cycle()) {
                    let value = usize::try_from(index).map_or(0.0, |at| sample.frame(at).0);
                    if let Some(lane) = sum.get_mut(lane) {
                        *lane += weight * value;
                    }
                }
            }
            let both = sum.iter().sum::<f32>() * gain;
            (both, both)
        }
    }
}
