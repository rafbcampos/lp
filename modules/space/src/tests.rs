extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::{Block, Effect, Init, ParamBlock, Status, Stereo};

use super::Space;
use crate::params::{LONGEST_DECAY_SECONDS, Settings};
use crate::reference::{Parameters, Reference};
use crate::wash::{Coefficients, Controls, Wash};

const FS: usize = 48_000;
const WINDOW: usize = 4_800;

struct Rig {
    effect: Space,
    params: Vec<f32>,
    status: Status,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Space::build(&Init::at(48_000.0)),
            params: Space::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Space::DESCRIPTOR.params.iter().position(|param| param.help == help);
        self.params[index.expect("a parameter")] = value;
    }

    fn settings(&self) -> Settings {
        Settings::read(&self.params).expect("settings")
    }

    fn run(&mut self, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (left.to_vec(), right.to_vec());
        for (l, r) in left.chunks_mut(16).zip(right.chunks_mut(16)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: true };
            let params = ParamBlock { start: &self.params, end: &self.params };
            self.status = self.effect.process(&ctx, &params, &mut Stereo { l, r }, None);
        }
        (left, right)
    }

    fn mono(&mut self, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
        self.run(input, input)
    }
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    let power: f32 = signal.iter().map(|x| x * x).sum();
    (power / math::from_usize(signal.len().max(1))).sqrt()
}

fn db(level: f32) -> f32 {
    20.0 * level.max(1.0e-12).log10()
}

fn impulse(frames: usize) -> Vec<f32> {
    let mut input = vec![0.0; frames];
    input[0] = 1.0;
    input
}

fn noise(frames: usize, seed: u32) -> Vec<f32> {
    let mut noise = Noise::new(seed);
    (0..frames).map(|_| 0.5 * noise.bipolar()).collect()
}

fn burst(sounding: usize, frames: usize) -> Vec<f32> {
    let mut input = noise(sounding, 7);
    input.resize(frames, 0.0);
    input
}

fn sine(hz: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|frame| {
            let turns = math::from_usize(frame) * hz / 48_000.0;
            0.5 * math::sin(math::TAU * (turns - math::floor(turns)))
        })
        .collect()
}

fn envelope(signal: &[f32]) -> Vec<f32> {
    envelope_in(signal, WINDOW)
}

fn envelope_in(signal: &[f32], window: usize) -> Vec<f32> {
    signal.chunks(window).map(|window| db(rms(window))).collect()
}

fn loudest_window(levels: &[f32]) -> (usize, f32) {
    let found = levels.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1));
    found.expect("a loudest window")
}

fn decay_seconds(signal: &[f32], from_db: f32, to_db: f32) -> f32 {
    let levels = envelope(signal);
    let (start, loudest) = loudest_window(&levels);
    let points: Vec<(f32, f32)> = levels
        .iter()
        .enumerate()
        .skip(start)
        .filter(|(_, level)| **level < loudest - from_db && **level > loudest - to_db)
        .map(|(index, level)| (math::from_usize(index * WINDOW) / 48_000.0, *level))
        .collect();
    assert!(points.len() >= 4, "too few points to measure a decay: {levels:?}");
    let count = math::from_usize(points.len());
    let mean_t = points.iter().map(|point| point.0).sum::<f32>() / count;
    let mean_db = points.iter().map(|point| point.1).sum::<f32>() / count;
    let covariance: f32 = points.iter().map(|(t, l)| (t - mean_t) * (l - mean_db)).sum();
    let variance: f32 = points.iter().map(|(t, _)| (t - mean_t) * (t - mean_t)).sum();
    -60.0 / (covariance / variance)
}

fn brightness(signal: &[f32]) -> f32 {
    let changes: Vec<f32> = signal.windows(2).map(|pair| pair[1] - pair[0]).collect();
    rms(&changes) / rms(signal)
}

fn correlation(left: &[f32], right: &[f32]) -> f32 {
    let both: f32 = left.iter().zip(right).map(|(l, r)| l * r).sum();
    let l: f32 = left.iter().map(|l| l * l).sum();
    let r: f32 = right.iter().map(|r| r * r).sum();
    both / (l * r).sqrt()
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Space::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Space::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Size", "Sustain", "Drift", "Tone"]);
}

fn port_output(controls: &Controls, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let coefficients = Coefficients::new(controls);
    let mut wash = Wash::new();
    let (mut left, mut right) = (left.to_vec(), right.to_vec());
    let mut lengths = (1..=16).cycle();
    let mut done = 0;
    while done < left.len() {
        let frames = lengths.next().unwrap_or(16).min(left.len() - done);
        let l = &mut left[done..done + frames];
        let r = &mut right[done..done + frames];
        wash.process(&coefficients, &mut Stereo { l, r });
        done += frames;
    }
    (left, right)
}

fn upstream_output(controls: &Controls, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let parameters = Parameters {
        a: controls.replace,
        b: controls.brightness,
        c: controls.detune,
        d: controls.derez,
        e: controls.bigness,
    };
    let mut reference = Reference::new(0x2545_F491, 0x1357_9BDF);
    let (mut out_left, mut out_right) = (vec![0.0; left.len()], vec![0.0; right.len()]);
    for (((l, r), out_l), out_r) in left
        .chunks(512)
        .zip(right.chunks(512))
        .zip(out_left.chunks_mut(512))
        .zip(out_right.chunks_mut(512))
    {
        reference.process_replacing(parameters, l, r, out_l, out_r);
    }
    (out_left, out_right)
}

#[test]
fn the_port_follows_the_upstream_loop_sample_for_sample() {
    let defaults =
        Controls { replace: 0.5, brightness: 0.5, detune: 0.5, derez: 1.0, bigness: 1.0 };
    let cases = [
        defaults,
        Controls { replace: 1.0, bigness: 0.0, brightness: 1.0, ..defaults },
        Controls { replace: 0.05, bigness: 0.3, detune: 0.7, ..defaults },
        Controls { derez: 0.3, brightness: 0.25, detune: 0.0, ..defaults },
        Controls { derez: 0.2, replace: 0.2, bigness: 0.6, detune: 1.0, ..defaults },
    ];
    let left = burst(9_600, 3 * FS);
    let right: Vec<f32> = noise(9_600, 11).into_iter().chain(vec![0.0; 3 * FS - 9_600]).collect();
    for controls in cases {
        let (port_l, port_r) = port_output(&controls, &left, &right);
        let (up_l, up_r) = upstream_output(&controls, &left, &right);
        let loudest = peak(&up_l).max(peak(&up_r));
        let differs = port_l
            .iter()
            .zip(&up_l)
            .chain(port_r.iter().zip(&up_r))
            .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
        assert!(loudest > 1.0e-3, "{controls:?} is heard");
        assert!(differs <= 2.0e-5 * loudest, "{controls:?}: {differs} of {loudest}");
    }
}

#[test]
fn an_impulse_leaves_a_long_smooth_decaying_wide_tail() {
    let mut rig = Rig::with(&[]);
    let (left, right) = rig.mono(&impulse(8 * FS));
    let levels = envelope_in(&left, 2 * WINDOW);
    let (top, loudest) = loudest_window(&levels);
    assert!(top <= 5, "the wash builds within a second, at window {top}");
    assert!(levels[levels.len() - 1] > loudest - 50.0, "still heard after 8 s: {levels:?}");
    let falling = levels[top..].windows(4).all(|run| run[3] < run[0] + 1.0);
    assert!(falling, "the tail falls without swelling again: {levels:?}");
    let jumps = levels[top..].windows(2).all(|pair| (pair[1] - pair[0]).abs() < 3.0);
    assert!(jumps, "the tail falls smoothly: {levels:?}");
    let tail = FS..8 * FS;
    let together = correlation(&left[tail.clone()], &right[tail]);
    assert!(together.abs() < 0.3, "the sides are different: {together}");
}

#[test]
fn sustain_sets_how_long_the_tail_lasts() {
    let measure = |sustain| {
        let mut rig = Rig::with(&[("sustain", sustain), ("size", 0.5)]);
        let (left, _) = rig.mono(&burst(4_800, 24 * FS));
        (decay_seconds(&left, 6.0, 40.0), rig.settings().decay_seconds)
    };
    let measured: Vec<(f32, f32)> = [0.0, 0.35, 0.7, 1.0].map(measure).to_vec();
    assert!(measured.windows(2).all(|pair| pair[1].0 > 1.5 * pair[0].0), "{measured:?}");
    for (heard, promised) in &measured {
        assert!(
            (0.6 * promised..1.6 * promised).contains(heard),
            "heard {heard} s, promised {promised} s"
        );
    }
    let longest = measured[3].1;
    assert!((longest - LONGEST_DECAY_SECONDS).abs() < 0.01);
}

#[test]
fn tone_sets_how_bright_the_tail_is() {
    let measure = |tone| {
        let mut rig = Rig::with(&[("tone", tone)]);
        let (left, _) = rig.mono(&burst(9_600, 3 * FS));
        brightness(&left[FS..])
    };
    let measured = [0.0, 0.33, 0.66, 1.0].map(measure);
    assert!(measured.windows(2).all(|pair| pair[1] > 1.3 * pair[0]), "{measured:?}");
}

#[test]
fn size_sets_how_late_the_first_echoes_come() {
    let arrival = |size| {
        let mut rig = Rig::with(&[("size", size), ("drift", 0.0)]);
        first_echo(&rig.mono(&impulse(FS)).0)
    };
    let measured = [0.0, 0.5, 1.0].map(arrival);
    assert!(measured.windows(2).all(|pair| pair[1] > pair[0] * 3 / 2), "{measured:?}");
}

fn first_echo(signal: &[f32]) -> usize {
    let loudest = peak(signal);
    signal.iter().position(|x| x.abs() > 0.1 * loudest).expect("an echo")
}

fn crossing_spread(signal: &[f32]) -> f32 {
    let crossings: Vec<usize> = signal
        .windows(2)
        .enumerate()
        .filter(|(_, p)| p[0] < 0.0 && p[1] >= 0.0)
        .map(|(i, _)| i)
        .collect();
    let periods: Vec<f32> = crossings.windows(2).map(|p| math::from_usize(p[1] - p[0])).collect();
    let mean = periods.iter().sum::<f32>() / math::from_usize(periods.len());
    let spread = periods.iter().map(|p| (p - mean) * (p - mean)).sum::<f32>();
    (spread / math::from_usize(periods.len())).sqrt()
}

#[test]
fn drift_bends_the_pitch_of_the_wash() {
    let measure = |drift| {
        let mut rig = Rig::with(&[("drift", drift), ("tone", 1.0), ("sustain", 0.0)]);
        let (left, _) = rig.mono(&sine(220.0, 6 * FS));
        crossing_spread(&left[2 * FS..])
    };
    let measured = [0.0, 0.5, 1.0].map(measure);
    assert!(measured[0] < 0.6, "{measured:?}");
    assert!(measured[1] > measured[0] && measured[2] > 2.0 * measured[1], "{measured:?}");
}

#[test]
fn lofi_darkens_the_wash_and_stretches_it() {
    let measure = |lofi| {
        let mut rig = Rig::with(&[("lofi", lofi), ("size", 0.4)]);
        let (left, _) = rig.mono(&burst(4_800, 4 * FS));
        rig.effect.reset();
        (brightness(&left[FS / 2..]), first_echo(&rig.mono(&impulse(FS)).0))
    };
    let measured = [0.0, 0.5, 1.0].map(measure);
    assert!(measured.windows(2).all(|pair| pair[1].0 < pair[0].0), "{measured:?}");
    assert!(measured.windows(2).all(|pair| pair[1].1 > pair[0].1), "{measured:?}");
}

#[test]
fn silence_in_gives_silence_out() {
    let mut rig = Rig::with(&[]);
    let (left, right) = rig.mono(&vec![0.0; FS]);
    assert_eq!(peak(&left).max(peak(&right)), 0.0);
    assert_eq!(rig.status, Status::Silent);
}

#[test]
fn the_tail_it_announces_ends_in_silence_on_time() {
    for (sustain, size) in [(0.0, 0.0), (0.4, 1.0), (1.0, 0.2)] {
        let mut rig = Rig::with(&[("sustain", sustain), ("size", size)]);
        rig.mono(&noise(9_600, 3));
        rig.mono(&[0.0; 16]);
        let Status::Tail(announced) = rig.status else { panic!("a tail, not {:?}", rig.status) };
        let announced_frames = usize::try_from(announced).expect("a frame count");
        let mut waited = 0;
        let mut last_heard = 0.0;
        while rig.status != Status::Silent {
            let (left, right) = rig.mono(&vec![0.0; 4_800]);
            last_heard = peak(&left).max(peak(&right));
            waited += 4_800;
            assert!(waited * 4 <= announced_frames * 5, "{sustain} {size}: longer than announced");
        }
        assert!(last_heard < 1.0e-4, "it ended while still heard: {last_heard}");
        assert!(waited * 2 >= announced_frames, "{sustain} {size}: far shorter than announced");
        let (left, right) = rig.mono(&vec![0.0; 4_800]);
        assert_eq!(peak(&left).max(peak(&right)), 0.0);
    }
}

#[test]
fn the_longest_tail_ends_within_two_minutes_and_a_half() {
    let mut rig = Rig::with(&[("sustain", 1.0), ("size", 1.0), ("lofi", 1.0)]);
    rig.mono(&noise(9_600, 3));
    let mut waited = 0;
    while rig.status != Status::Silent {
        rig.mono(&vec![0.0; 48_000]);
        waited += 48_000;
        assert!(waited <= 150 * FS, "the longest tail outlasts two and a half minutes");
    }
}

#[test]
fn a_reset_forgets_everything() {
    let input = noise(9_600, 5);
    let mut fresh = Rig::with(&[]);
    let first = fresh.mono(&input);
    let mut used = Rig::with(&[]);
    used.mono(&noise(48_000, 9));
    used.effect.reset();
    let (left, right) = used.mono(&vec![0.0; 4_800]);
    assert_eq!(peak(&left).max(peak(&right)), 0.0);
    assert_eq!(used.status, Status::Silent);
    assert_eq!(used.mono(&input), first);
}

#[test]
fn the_same_input_gives_the_same_output() {
    let input = burst(4_800, 2 * FS);
    let mut one = Rig::with(&[("drift", 1.0)]);
    let mut other = Rig::with(&[("drift", 1.0)]);
    assert_eq!(one.mono(&input), other.mono(&input));
}

#[test]
fn stays_finite_and_bounded_at_every_corner() {
    let input = noise(9_600, 2);
    for corner in 0..1_u32 << Space::DESCRIPTOR.params.len() {
        let mut rig = Rig::with(&[]);
        for (index, value) in rig.params.iter_mut().enumerate() {
            *value = if corner >> index & 1 == 1 { 1.0 } else { 0.0 };
        }
        let (left, right) = rig.mono(&input);
        let (tail_l, tail_r) = rig.mono(&vec![0.0; FS]);
        let all = left.iter().chain(&right).chain(&tail_l).chain(&tail_r);
        assert!(all.clone().all(|x| x.is_finite()), "{:?}", rig.params);
        assert!(peak(&left).max(peak(&tail_l)) < 4.0, "{:?}", rig.params);
    }
}

#[test]
fn a_mono_sound_comes_out_on_both_sides_and_a_one_sided_sound_stays_wide() {
    let mut rig = Rig::with(&[]);
    let input = burst(4_800, 2 * FS);
    let (left, right) = rig.run(&input, &vec![0.0; 2 * FS]);
    assert!(rms(&right[FS / 2..]) > 0.3 * rms(&left[FS / 2..]), "the wash crosses over");
}

#[test]
fn fully_wet_the_wash_sits_near_the_loudness_of_what_feeds_it() {
    let send_wash = [("size", 0.85), ("sustain", 0.4), ("drift", 0.6), ("tone", 0.45)];
    for settings in [&[][..], &send_wash] {
        let mut louder = Vec::new();
        for (name, take) in lp_dsp::program::all() {
            let (left, right) = Rig::with(settings).mono(&take.samples);
            let wet = take.loudness_db(&left).max(take.loudness_db(&right));
            louder.push((name, wet - take.loudness_db(&take.samples)));
        }
        let mean = louder.iter().map(|(_, db)| db).sum::<f32>() / 3.0;
        assert!(mean.abs() < 1.5, "{settings:?}: {louder:?}");
        assert!(louder.iter().all(|(_, db)| db.abs() < 4.0), "{settings:?}: {louder:?}");
    }
}
