// The clipper is ClipOnly2 by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see crates/lp-engine/PROVENANCE.md.

use lp_dsp::math;

use crate::frames::Pair;
use crate::instrument::SAMPLE_RATE;

const LOUDEST_INPUT: f32 = 4.0;
const REFCLIP: f64 = 0.954_992_585_9;
const HARDNESS: f64 = 0.739_085_1;
const SOFTNESS: f64 = 0.260_914_8;
const ENTRY: f64 = 0.705_820_8;
const HOLD: f64 = 0.249_171_7;

pub(crate) const CEILING: f32 = 0.891_250_9;
const THREE_DECIBELS: f32 = 1.412_537_5;
const GUARD: f32 = 0.954_992_6 * THREE_DECIBELS;
const GUARD_RELEASE_SECONDS: f32 = 0.05;
const WINDOW_FRAMES: u16 = 1_200;
const WINDOWS_REMEMBERED: usize = 64;
const SUSTAIN_ATTACK_SECONDS: f32 = 0.08;
const SUSTAIN_RELEASE_SECONDS: f32 = 0.6;
const AT_REST: f32 = 1.0e-6;

#[expect(
    clippy::cast_possible_truncation,
    reason = "the clipped sample leaves as an f32, as upstream"
)]
fn narrow(x: f64) -> f32 {
    x as f32
}

#[derive(Debug, Default, Clone, Copy)]
struct ClipSide {
    last: f64,
    was_positive: bool,
    was_negative: bool,
}

impl ClipSide {
    fn process(&mut self, x: f32) -> f32 {
        let mut input = x.clamp(-LOUDEST_INPUT, LOUDEST_INPUT);
        if self.was_positive {
            self.last = if f64::from(input) < self.last {
                ENTRY + f64::from(input) * SOFTNESS
            } else {
                HOLD + self.last * HARDNESS
            };
        }
        self.was_positive = f64::from(input) > REFCLIP;
        if self.was_positive {
            input = narrow(ENTRY + self.last * SOFTNESS);
        }
        if self.was_negative {
            self.last = if f64::from(input) > self.last {
                -ENTRY + f64::from(input) * SOFTNESS
            } else {
                -HOLD + self.last * HARDNESS
            };
        }
        self.was_negative = f64::from(input) < -REFCLIP;
        if self.was_negative {
            input = narrow(-ENTRY + self.last * SOFTNESS);
        }
        self.last = f64::from(input);
        input
    }
}

fn keep_for(seconds: f32) -> f32 {
    math::exp(-1.0 / (seconds * SAMPLE_RATE))
}

fn settled(excess: f32) -> f32 {
    if excess < AT_REST { 0.0 } else { excess }
}

#[derive(Debug)]
struct RecurringPeak {
    windows: [f32; WINDOWS_REMEMBERED],
    next: usize,
    current: f32,
    frames: u16,
    loudest: f32,
    second_loudest: f32,
}

impl Default for RecurringPeak {
    fn default() -> Self {
        Self {
            windows: [0.0; WINDOWS_REMEMBERED],
            next: 0,
            current: 0.0,
            frames: 0,
            loudest: 0.0,
            second_loudest: 0.0,
        }
    }
}

impl RecurringPeak {
    fn follow(&mut self, level: f32) -> f32 {
        self.current = self.current.max(level);
        if self.current == 0.0 && self.loudest == 0.0 {
            self.frames = 0;
            return 0.0;
        }
        self.frames += 1;
        if self.frames == WINDOW_FRAMES {
            if let Some(window) = self.windows.get_mut(self.next) {
                *window = self.current;
            }
            self.next = (self.next + 1) % WINDOWS_REMEMBERED;
            self.current = 0.0;
            self.frames = 0;
            (self.loudest, self.second_loudest) = self.two_loudest();
        }
        self.second_loudest
    }

    fn two_loudest(&self) -> (f32, f32) {
        self.windows.iter().fold((0.0, 0.0), |(loudest, second), peak| {
            if *peak > loudest { (*peak, loudest) } else { (loudest, second.max(*peak)) }
        })
    }
}

#[derive(Debug)]
pub(crate) struct Limiter {
    left: ClipSide,
    right: ClipSide,
    recurring: RecurringPeak,
    guard: f32,
    sustained: f32,
    guard_keep: f32,
    sustain_attack_keep: f32,
    sustain_release_keep: f32,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            left: ClipSide::default(),
            right: ClipSide::default(),
            recurring: RecurringPeak::default(),
            guard: 0.0,
            sustained: 0.0,
            guard_keep: keep_for(GUARD_RELEASE_SECONDS),
            sustain_attack_keep: keep_for(SUSTAIN_ATTACK_SECONDS),
            sustain_release_keep: keep_for(SUSTAIN_RELEASE_SECONDS),
        }
    }
}

impl Limiter {
    pub(crate) fn process(&mut self, io: &mut Pair) {
        for (left, right) in io.left.iter_mut().zip(io.right.iter_mut()) {
            let excess = self.follow(left.abs().max(right.abs()));
            if excess > 0.0 {
                let gain = 1.0 / (1.0 + excess);
                *left *= gain;
                *right *= gain;
            }
            *left = self.left.process(*left);
            *right = self.right.process(*right);
        }
    }

    fn follow(&mut self, level: f32) -> f32 {
        let over_guard = (level / GUARD - 1.0).max(0.0);
        self.guard = settled(over_guard.max(self.guard * self.guard_keep));
        let over = (self.recurring.follow(level) / CEILING - 1.0).max(0.0);
        let keep = if over > self.sustained {
            self.sustain_attack_keep
        } else {
            self.sustain_release_keep
        };
        self.sustained = settled(keep * self.sustained + (1.0 - keep) * over);
        self.guard.max(self.sustained)
    }

    #[cfg(test)]
    fn excess(&self) -> f32 {
        self.guard.max(self.sustained)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec;
    use std::vec::Vec;

    use lp_dsp::noise::Noise;

    use super::*;
    use crate::SUB_BLOCK;
    use crate::clip_reference::{Frame, Reference};
    use crate::frames::SILENT;

    fn limit(limiter: &mut Limiter, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut out_l, mut out_r) = (Vec::new(), Vec::new());
        for (l, r) in left.chunks(SUB_BLOCK).zip(right.chunks(SUB_BLOCK)) {
            let mut pair = Pair { left: SILENT, right: SILENT };
            pair.left[..l.len()].copy_from_slice(l);
            pair.right[..r.len()].copy_from_slice(r);
            limiter.process(&mut pair);
            out_l.extend_from_slice(&pair.left[..l.len()]);
            out_r.extend_from_slice(&pair.right[..r.len()]);
        }
        (out_l, out_r)
    }

    fn mono(limiter: &mut Limiter, signal: &[f32]) -> Vec<f32> {
        limit(limiter, signal, signal).0
    }

    fn peak(signal: &[f32]) -> f32 {
        signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
    }

    fn noise(level: f32, frames: usize, seed: u32) -> Vec<f32> {
        let mut noise = Noise::new(seed);
        (0..frames).map(|_| level * noise.bipolar()).collect()
    }

    fn kicks(level: f32, bpm: usize, beats: usize) -> Vec<f32> {
        let beat = 48_000 * 60 / bpm;
        let mut hiss = Noise::new(9);
        (0..beat * beats)
            .map(|frame| {
                let t = math::from_usize(frame % beat) / SAMPLE_RATE;
                let kick = math::exp(-t * 12.0) * math::sin(math::TAU * 50.0 * t);
                let bed = 0.25 * hiss.bipolar();
                level * (kick + bed)
            })
            .collect()
    }

    fn kick_heavy(level: f32, beats: usize) -> Vec<f32> {
        kicks(level, 120, beats)
    }

    fn decibels(gain: f32) -> f32 {
        20.0 * math::log10(gain)
    }

    fn sine(level: f32, hertz: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|frame| {
                level * math::sin(math::TAU * hertz * math::from_usize(frame) / SAMPLE_RATE)
            })
            .collect()
    }

    fn distortion_beside_the_tone(signal: &[f32], hertz: f32) -> f32 {
        let phase = |frame: usize| math::TAU * hertz * math::from_usize(frame) / SAMPLE_RATE;
        let frames = math::from_usize(signal.len());
        let (mut sine_part, mut cosine_part) = (0.0, 0.0);
        for (frame, x) in signal.iter().enumerate() {
            sine_part += x * math::sin(phase(frame));
            cosine_part += x * math::cos(phase(frame));
        }
        let (a, b) = (2.0 * sine_part / frames, 2.0 * cosine_part / frames);
        let residue: f32 = signal
            .iter()
            .enumerate()
            .map(|(frame, x)| {
                let rest = x - a * math::sin(phase(frame)) - b * math::cos(phase(frame));
                rest * rest
            })
            .sum();
        math::sqrt(residue / frames) / math::sqrt(f32::midpoint(a * a, b * b))
    }

    #[test]
    fn a_mix_under_the_ceiling_passes_untouched_to_the_bit() {
        let left = noise(CEILING * 0.999, 96_000, 1);
        let right = noise(0.5, 96_000, 2);
        let (out_l, out_r) = limit(&mut Limiter::default(), &left, &right);
        assert!(math::identical(&out_l, &left) && math::identical(&out_r, &right));
    }

    #[test]
    fn nothing_hostile_gets_past_full_scale() {
        let square: Vec<f32> =
            (0..48_000).map(|frame| if frame / 55 % 2 == 0 { 1.0 } else { -1.0 }).collect();
        let loud_square: Vec<f32> = square.iter().map(|x| x * 8.0).collect();
        let mut impulses = vec![0.0; 48_000];
        for frame in (100..48_000).step_by(997) {
            impulses[frame] = if frame % 2 == 0 { 20.0 } else { -1.5 };
        }
        let mut alternating = vec![0.0; 48_000];
        for (frame, x) in alternating.iter_mut().enumerate().skip(50) {
            *x = if frame % 2 == 0 { 1e6 } else { -1e6 };
        }
        let mut step = vec![0.0; 1_000];
        step.extend(vec![3.0; 47_000]);
        let mut signals = vec![square, loud_square, impulses, alternating, step];
        signals.extend(
            [(1.2, 3), (2.0, 4), (6.0, 5), (40.0, 6)]
                .map(|(level, seed)| noise(level, 48_000, seed)),
        );
        signals.extend([1.0, 4.0].map(|level| kick_heavy(level, 4)));
        signals.extend([30.0, 3_000.0].map(|hertz| sine(16.0, hertz, 48_000)));
        for signal in signals {
            let loudest = peak(&mono(&mut Limiter::default(), &signal));
            assert!(loudest < 1.0, "{loudest}");
        }
    }

    #[test]
    fn a_mix_is_limited_the_same_however_long_the_silence_before_it() {
        let mix = kicks(2.0, 95, 8);
        let reference = mono(&mut Limiter::default(), &mix);
        for silence in [16, 704, 1_200, 30_000] {
            let mut late = vec![0.0; silence];
            late.extend_from_slice(&mix);
            let heard = mono(&mut Limiter::default(), &late);
            assert!(
                math::identical(&heard[silence..], &reference),
                "after {silence} silent frames"
            );
        }
    }

    #[test]
    fn a_sample_comes_out_on_the_frame_it_went_in() {
        for level in [0.5, 0.95, 3.0] {
            let mut impulse = vec![0.0; 64];
            impulse[7] = level;
            let out = mono(&mut Limiter::default(), &impulse);
            assert!(out[..7].iter().all(|x| *x == 0.0), "{out:?}");
            assert!(out[7] > 0.4, "{level} came out as {}", out[7]);
        }
    }

    #[test]
    fn a_steady_overload_is_turned_down_to_the_ceiling_not_squared_off() {
        for hertz in [50.0, 100.0, 1_000.0] {
            let out = mono(&mut Limiter::default(), &sine(4.0, hertz, 96_000));
            let settled = &out[48_000..];
            let distortion = distortion_beside_the_tone(settled, hertz);
            assert!(distortion < 0.002, "{hertz} Hz: {} % beside the tone", distortion * 100.0);
            let from_ceiling = decibels(peak(settled) / CEILING);
            assert!(
                from_ceiling.abs() < 0.1,
                "{hertz} Hz peaks {from_ceiling} dB from the ceiling"
            );
        }
    }

    #[test]
    fn the_clipper_is_the_upstream_loop_without_its_one_sample_delay() {
        let left = noise(1.6, 48_000, 4);
        let right: Vec<f32> = (0..48_000)
            .map(|frame| 1.3 * math::sin(math::TAU * math::from_usize(frame) / 37.0))
            .collect();
        let mut reference = Reference::default();
        let (mut ref_l, mut ref_r) =
            (vec![Frame::default(); 48_000], vec![Frame::default(); 48_000]);
        for (((l, r), ol), or) in left
            .chunks(512)
            .zip(right.chunks(512))
            .zip(ref_l.chunks_mut(512))
            .zip(ref_r.chunks_mut(512))
        {
            reference.process_replacing(f64::from(SAMPLE_RATE), l, r, ol, or);
        }
        let (mut ours_l, mut ours_r) = (ClipSide::default(), ClipSide::default());
        let mut passed_one_frame_later = 0;
        for frame in 0..48_000 - 1 {
            let inputs = [left[frame], right[frame]];
            let ours = [ours_l.process(inputs[0]), ours_r.process(inputs[1])];
            let now = [ref_l[frame], ref_r[frame]];
            let next = [ref_l[frame + 1], ref_r[frame + 1]];
            for side in 0..2 {
                assert_eq!(ours[side].to_bits(), now[side].processed.to_bits(), "at {frame}");
                if inputs[side].abs() < 0.95 {
                    assert_eq!(ours[side].to_bits(), inputs[side].to_bits(), "at {frame}");
                    assert_eq!(next[side].out.to_bits(), ours[side].to_bits(), "at {frame}");
                    passed_one_frame_later += 1;
                }
            }
        }
        assert!(passed_one_frame_later > 10_000);
    }

    #[test]
    fn its_envelope_comes_to_exact_rest_without_subnormals() {
        let mut limiter = Limiter::default();
        mono(&mut limiter, &kick_heavy(3.0, 2));
        let mut frames = 0;
        while limiter.excess() > 0.0 {
            limiter.follow(0.0);
            let both = [limiter.guard, limiter.sustained];
            assert!(both.iter().all(|x| *x == 0.0 || x.is_normal()), "{both:?}");
            frames += 1;
            assert!(frames < 960_000, "it rests within twenty seconds");
        }
        assert_eq!(limiter.excess().to_bits(), 0.0_f32.to_bits());
    }

    fn recovery_frames(burst: usize, level: f32) -> usize {
        let mut limiter = Limiter::default();
        mono(&mut limiter, &vec![level; burst]);
        let mut frames = 0;
        while limiter.excess() > 0.005 {
            limiter.follow(0.0);
            frames += 1;
        }
        frames
    }

    #[test]
    fn a_lone_peak_is_let_go_quickly_and_a_long_overload_slowly() {
        for (level, within) in [(CEILING * 1.06, 7_200), (2.0, 12_000)] {
            let after_peak = recovery_frames(16, level);
            let after_overload = recovery_frames(96_000, level);
            assert!(
                after_peak * 4 < after_overload,
                "{level}: {after_peak} frames, then {after_overload}"
            );
            assert!(after_peak < within, "a peak of {level} is forgotten in {after_peak} frames");
        }
    }

    #[test]
    fn a_driven_kick_heavy_mix_is_turned_down_without_pumping_more_than_the_clipper_first_master() {
        for (level, bpm) in [(0.95, 120), (0.95, 75), (2.0, 120), (2.0, 174)] {
            let mut limiter = Limiter::default();
            let signal = kicks(level, bpm, bpm / 3);
            let (mut gains, mut out) = (Vec::new(), Vec::new());
            for chunk in signal.chunks(SUB_BLOCK) {
                out.extend(mono(&mut limiter, chunk));
                gains.push(decibels(1.0 / (1.0 + limiter.excess())));
            }
            let settled = &gains[gains.len() / 2..];
            let deepest = settled.iter().copied().fold(0.0_f32, f32::min);
            let lightest = settled.iter().copied().fold(f32::MIN, f32::max);
            assert!(deepest < -0.5, "{level} at {bpm}: turned down by only {deepest} dB");
            assert!(
                lightest - deepest <= 0.6,
                "{level} at {bpm}: the gain swings {deepest} to {lightest} dB"
            );
            let loudest = peak(&out[out.len() / 2..]);
            assert!(
                loudest < narrow(REFCLIP),
                "{level} at {bpm}: the clipper still works, peak {loudest}"
            );
        }
    }
}
