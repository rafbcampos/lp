extern crate std;

use std::collections::BTreeMap;
use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::{Block, Effect, Init, ParamBlock, ParamId, Status, Stereo, StoredValues};

use super::Chorus;
use crate::juno::{Controls, Gains, Juno, OnePole, POST_CUTOFF};
use crate::params::{Mode, Settings};
use crate::reference::Reference;

const FS: f32 = 48_000.0;
const SECOND: usize = 48_000;
const MODE_I: f32 = 0.0;
const MODE_II: f32 = 1.0 / 3.0;
const MODE_BOTH: f32 = 2.0 / 3.0;
const MODE_ENSEMBLE: f32 = 1.0;

struct Rig {
    effect: Chorus,
    params: Vec<f32>,
    status: Status,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Chorus::build(&Init::at(FS)),
            params: Chorus::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Chorus::DESCRIPTOR.params.iter().position(|param| param.help == help);
        self.params[index.expect("a parameter")] = value;
    }

    fn run(&mut self, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (left.to_vec(), right.to_vec());
        let mut lengths = (1..=16).cycle();
        let mut done = 0;
        while done < left.len() {
            let frames = lengths.next().unwrap_or(16).min(left.len() - done);
            let l = &mut left[done..done + frames];
            let r = &mut right[done..done + frames];
            let ctx = Block { frames, tempo_cbpm: 12_000, tick: 0, playing: true };
            let params = ParamBlock { start: &self.params, end: &self.params };
            self.status = self.effect.process(&ctx, &params, &mut Stereo { l, r }, None);
            done += frames;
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
    math::sqrt(power / math::from_usize(signal.len().max(1)))
}

fn db(level: f32) -> f32 {
    20.0 * math::log10(level.max(1.0e-12))
}

fn noise(frames: usize, seed: u32, level: f32) -> Vec<f32> {
    let mut noise = Noise::new(seed);
    (0..frames).map(|_| level * noise.bipolar()).collect()
}

fn sine(hz: f32, level: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|frame| {
            let turns = math::from_usize(frame) * hz / FS;
            level * math::sin(math::TAU * (turns - math::floor(turns)))
        })
        .collect()
}

fn level_at(signal: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0, 0.0);
    for (frame, x) in signal.iter().enumerate() {
        let turns = math::from_usize(frame) * hz / FS;
        let phase = math::TAU * (turns - math::floor(turns));
        let place = math::from_usize(frame) / math::from_usize(signal.len());
        let window = 1.0 - math::cos(math::TAU * place);
        re += window * x * math::cos(phase);
        im += window * x * math::sin(phase);
    }
    db(2.0 * math::sqrt(re * re + im * im) / math::from_usize(signal.len()))
}

fn correlation(left: &[f32], right: &[f32]) -> f32 {
    let both: f32 = left.iter().zip(right).map(|(l, r)| l * r).sum();
    let l: f32 = left.iter().map(|l| l * l).sum();
    let r: f32 = right.iter().map(|r| r * r).sum();
    both / math::sqrt(l * r)
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Chorus::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Chorus::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Mode", "Amount", "Speed", "Tone"]);
}

fn port_output(gains: Gains, tone: f32, input: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut juno = Juno::default();
    let controls = Controls { tone, depth: 1.0, speed: 1.0 };
    let mut out = Vec::with_capacity(input.len());
    let mut lengths = (1..=16).cycle();
    let mut done = 0;
    while done < input.len() {
        let frames = lengths.next().unwrap_or(16).min(input.len() - done);
        juno.tune(controls);
        for &(left, right) in &input[done..done + frames] {
            out.push(juno.frame(left, right, gains));
        }
        done += frames;
    }
    out
}

fn upstream_output(mode: usize, tone: f32, input: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut reference = Reference::modfx_init();
    reference.update_depth_param(1.0);
    let place = math::from_usize(mode) + 0.1 + tone / 1.25;
    reference.update_time_param(place / (3.0 - 0.0001));
    let mut out = vec![(0.0, 0.0); input.len()];
    for (chunk, out) in input.chunks(64).zip(out.chunks_mut(64)) {
        reference.modfx_process(chunk, out);
    }
    out
}

#[test]
fn the_juno_port_follows_the_upstream_loop_sample_for_sample() {
    let left = noise(3 * SECOND, 3, 0.6);
    let right = noise(3 * SECOND, 4, 0.6);
    let input: Vec<(f32, f32)> = left.into_iter().zip(right).collect();
    let both = core::f32::consts::FRAC_1_SQRT_2;
    let modes = [
        (0, Gains { first: 1.0, second: 0.0 }),
        (1, Gains { first: both, second: both }),
        (2, Gains { first: 0.0, second: 1.0 }),
    ];
    for (mode, gains) in modes {
        for tone in [0.0, 0.3, 0.5, 1.0] {
            let port = port_output(gains, tone, &input);
            let upstream = upstream_output(mode, tone, &input);
            let loudest =
                upstream.iter().fold(0.0_f32, |most, (l, r)| most.max(l.abs()).max(r.abs()));
            let differs = port
                .iter()
                .zip(&upstream)
                .fold(0.0_f32, |most, (a, b)| most.max((a.0 - b.0).abs()).max((a.1 - b.1).abs()));
            assert!(loudest > 0.1, "mode {mode} tone {tone} is heard");
            assert!(differs <= 1.0e-4 * loudest, "mode {mode} tone {tone}: {differs} of {loudest}");
        }
    }
}

fn impulse(frames: usize) -> Vec<f32> {
    let mut input = vec![0.0; frames];
    input[0] = 1.0;
    input
}

fn delays(rig: &mut Rig, every: usize, count: usize) -> Vec<f32> {
    (0..count)
        .map(|_| {
            let (left, _) = rig.mono(&impulse(every));
            centroid(&left)
        })
        .collect()
}

fn centroid(signal: &[f32]) -> f32 {
    let weight: f32 = signal.iter().map(|x| x.abs()).sum();
    let place: f32 = signal.iter().enumerate().map(|(at, x)| math::from_usize(at) * x.abs()).sum();
    place / weight
}

fn spread(all: &[f32]) -> f32 {
    all.iter().copied().fold(f32::MIN, f32::max) - all.iter().copied().fold(f32::MAX, f32::min)
}

fn sweeps(all: &[f32]) -> usize {
    let lowest = all.iter().copied().fold(f32::MAX, f32::min);
    let (low, high) = (lowest + 0.25 * spread(all), lowest + 0.75 * spread(all));
    let mut rising = false;
    all.iter().fold(0, |count, delay| {
        if *delay < low {
            rising = true;
        }
        if rising && *delay > high {
            rising = false;
            return count + 1;
        }
        count
    })
}

#[test]
fn modes_one_and_two_sweep_at_the_juno_speeds_and_speed_scales_them() {
    let count = |mode, speed| {
        let mut rig = Rig::with(&[("mode", mode), ("speed", speed), ("tone", 1.0)]);
        sweeps(&delays(&mut rig, 480, 800))
    };
    let near = |found: usize, hz: f32| (math::from_usize(found) - 8.0 * hz).abs() <= 1.0;
    assert!(near(count(MODE_I, 0.5), 0.513), "{}", count(MODE_I, 0.5));
    assert!(near(count(MODE_II, 0.5), 0.863), "{}", count(MODE_II, 0.5));
    assert!(near(count(MODE_I, 1.0), 2.0 * 0.513), "{}", count(MODE_I, 1.0));
    assert!(near(count(MODE_I, 0.0), 0.5 * 0.513), "{}", count(MODE_I, 0.0));
}

#[test]
fn amount_sets_how_far_the_delay_sweeps_and_full_juno_depth_is_at_one_hundred_percent() {
    let measure = |amount| {
        let mut rig = Rig::with(&[("amount", amount), ("tone", 1.0)]);
        spread(&delays(&mut rig, 480, 200)) / 48.0
    };
    let (least, juno, most) = (measure(0.0), measure(0.6), measure(1.0));
    let upstream_ms = (5.15 - 1.54) * 0.98;
    assert!((juno - upstream_ms).abs() < 0.25, "{juno} ms against {upstream_ms} ms");
    assert!((least / juno - 0.25).abs() < 0.05, "{least} {juno}");
    assert!((most / juno - 1.5).abs() < 0.1, "{most} {juno}");
}

#[test]
fn tone_darkens_the_copies() {
    let level = |tone| {
        let mut rig = Rig::with(&[("tone", tone)]);
        let (left, _) = rig.mono(&sine(9_000.0, 0.2, 2 * SECOND));
        level_at(&left[SECOND..], 9_000.0)
    };
    let (dark, middle, bright) = (level(0.0), level(0.5), level(1.0));
    assert!(dark < middle - 6.0 && middle < bright - 1.0, "{dark} {middle} {bright}");
}

#[test]
fn the_juno_modes_turn_a_mono_sound_wide() {
    for mode in [MODE_I, MODE_II, MODE_BOTH] {
        let mut rig = Rig::with(&[("mode", mode)]);
        let (left, right) = rig.mono(&sine(440.0, 0.4, 3 * SECOND));
        let together = correlation(&left[SECOND..], &right[SECOND..]);
        assert!(together < 0.97, "mode {mode}: {together}");
    }
}

#[test]
fn the_ensemble_keeps_a_mono_sound_centred_and_spreads_a_one_sided_one() {
    let mut rig = Rig::with(&[("mode", MODE_ENSEMBLE)]);
    let tone = sine(440.0, 0.4, 2 * SECOND);
    let (left, right) = rig.mono(&tone);
    assert!(correlation(&left[SECOND..], &right[SECOND..]) > 0.999);
    rig.effect.reset();
    let (left, right) = rig.run(&tone, &vec![0.0; 2 * SECOND]);
    let (heard_l, heard_r) = (rms(&left[SECOND..]), rms(&right[SECOND..]));
    assert!(heard_r > 0.3 * heard_l, "{heard_l} {heard_r}");
}

#[test]
fn full_wet_sits_at_the_level_of_the_dry_sound() {
    let input = noise(2 * SECOND, 9, 0.25);
    for mode in [MODE_I, MODE_II, MODE_BOTH, MODE_ENSEMBLE] {
        let mut rig = Rig::with(&[("mode", mode), ("tone", 1.0)]);
        let (left, right) = rig.mono(&input);
        let wet = db(rms(&left[SECOND / 2..]).max(rms(&right[SECOND / 2..])));
        let dry = db(rms(&input[SECOND / 2..]));
        assert!((wet - dry).abs() < 3.0, "mode {mode}: {wet} against {dry}");
    }
}

const BASS_SAFE: [(&str, f32); 4] =
    [("mode", MODE_I), ("amount", 0.2), ("speed", 0.5), ("tone", 0.5)];
const BASS_SAFE_WET: f32 = 0.3;

#[test]
fn the_bass_safe_setting_keeps_lows_whole_in_mono() {
    let mut rig = Rig::with(&BASS_SAFE);
    let dry = sine(55.0, 0.5, 4 * SECOND);
    let (left, right) = rig.mono(&dry);
    let side = |wet: &[f32]| -> Vec<f32> {
        dry.iter().zip(wet).map(|(d, w)| d * (1.0 - BASS_SAFE_WET) + w * BASS_SAFE_WET).collect()
    };
    let (out_l, out_r) = (side(&left), side(&right));
    let mono: Vec<f32> = out_l.iter().zip(&out_r).map(|(l, r)| (l + r) * 0.5).collect();
    for start in (SECOND..4 * SECOND - 4_800).step_by(4_800) {
        let window = start..start + 4_800;
        let stereo = f32::midpoint(
            level_at(&out_l[window.clone()], 55.0),
            level_at(&out_r[window.clone()], 55.0),
        );
        let folded = level_at(&mono[window], 55.0);
        assert!(folded > stereo - 0.5, "{folded} against {stereo}");
    }
}

#[test]
fn the_ensemble_mode_is_the_string_machine_ensemble_and_ignores_speed() {
    let left = noise(SECOND, 21, 0.4);
    let right = noise(SECOND, 22, 0.4);
    let run = |speed| {
        let mut rig = Rig::with(&[("mode", MODE_ENSEMBLE), ("tone", 1.0), ("speed", speed)]);
        rig.run(&left, &right)
    };
    let (fast, slow) = (run(1.0), run(0.0));
    assert_eq!(fast, slow);
    let depth = Settings::read(&Rig::with(&[("mode", MODE_ENSEMBLE)]).params)
        .expect("settings")
        .ensemble_depth;
    let mut upstream = mi_plaits_dsp::fx::ensemble::Ensemble::new();
    upstream.init();
    upstream.set_amount(1.0);
    upstream.set_depth(depth);
    let (mut up_l, mut up_r) = (left.clone(), right.clone());
    for (l, r) in up_l.chunks_mut(16).zip(up_r.chunks_mut(16)) {
        upstream.process(l, r);
    }
    let mut open = OnePole::default();
    open.set_cutoff(POST_CUTOFF, 1.0);
    let wet_l: Vec<f32> =
        up_l.iter().zip(&left).map(|(out, dry)| open.process(out - 0.5 * dry)).collect();
    let differs = fast.0.iter().zip(&wet_l).fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
    assert!(differs < 1.0e-5 * peak(&wet_l), "{differs}");
    assert!(up_r.iter().any(|x| *x != 0.0));
}

#[test]
fn silence_in_gives_silence_out() {
    let mut rig = Rig::with(&[]);
    let (left, right) = rig.mono(&vec![0.0; SECOND]);
    assert_eq!(peak(&left).max(peak(&right)), 0.0);
    assert_eq!(rig.status, Status::Silent);
}

#[test]
fn ends_in_exact_silence_on_time_and_a_reset_forgets_everything() {
    for mode in [MODE_I, MODE_ENSEMBLE] {
        let mut rig = Rig::with(&[("mode", mode), ("amount", 1.0)]);
        rig.mono(&sine(200.0, 0.8, 4_800));
        rig.mono(&[0.0; 16]);
        let Status::Tail(announced) = rig.status else { panic!("a tail, not {:?}", rig.status) };
        let mut waited = 0;
        while rig.status != Status::Silent {
            rig.mono(&[0.0; 16]);
            waited += 16;
            assert!(waited <= usize::try_from(announced).expect("frames"), "longer than announced");
        }
        let (left, right) = rig.mono(&[0.0; 480]);
        assert_eq!(peak(&left).max(peak(&right)), 0.0);
    }
    let input = noise(9_600, 5, 0.5);
    let mut fresh = Rig::with(&[]);
    let first = fresh.mono(&input);
    let mut used = Rig::with(&[]);
    used.mono(&noise(48_000, 9, 0.5));
    used.effect.reset();
    assert_eq!(used.mono(&input), first);
}

#[test]
fn the_same_input_gives_the_same_output() {
    let input = noise(SECOND, 8, 0.5);
    let mut one = Rig::with(&[("mode", MODE_BOTH)]);
    let mut other = Rig::with(&[("mode", MODE_BOTH)]);
    assert_eq!(one.mono(&input), other.mono(&input));
}

#[test]
fn changing_the_mode_while_sounding_does_not_click() {
    let bend = |samples: &[f32]| {
        samples.windows(3).fold(0.0_f32, |most, w| most.max((w[2] - 2.0 * w[1] + w[0]).abs()))
    };
    let modes = [MODE_I, MODE_II, MODE_BOTH, MODE_ENSEMBLE];
    for (from, to) in modes.iter().flat_map(|from| modes.map(|to| (*from, to))) {
        let tone = sine(200.0, 0.5, 2 * SECOND);
        let settled = |mode| bend(&Rig::with(&[("mode", mode)]).mono(&tone).0[SECOND / 2..]);
        let settled = settled(from).max(settled(to));
        let mut rig = Rig::with(&[("mode", from)]);
        let (before, after) = tone.split_at(SECOND);
        let (before, _) = rig.mono(before);
        rig.set("mode", to);
        let (after, _) = rig.mono(after);
        let joined = [&before[SECOND - 480..], &after[..4_800]].concat();
        assert!(bend(&joined) < 1.5 * settled, "{from} to {to}: {} {settled}", bend(&joined));
    }
}

#[test]
fn stays_finite_and_bounded_for_every_setting() {
    let input = noise(9_600, 2, 1.0);
    let mut random = Noise::new(77);
    for corner in 0..64_u32 {
        let mut rig = Rig::with(&[]);
        for (index, value) in rig.params.iter_mut().enumerate() {
            *value = if corner < 16 {
                if corner >> index & 1 == 1 { 1.0 } else { 0.0 }
            } else {
                0.5 + 0.5 * random.bipolar()
            };
        }
        let (left, right) = rig.mono(&input);
        assert!(left.iter().chain(&right).all(|x| x.is_finite()), "{:?}", rig.params);
        assert!(peak(&left).max(peak(&right)) < 2.0, "{:?}", rig.params);
    }
}

struct Values(BTreeMap<u16, f32>);

impl StoredValues for Values {
    fn get(&self, id: ParamId) -> Option<f32> {
        self.0.get(&id.0).copied()
    }

    fn set(&mut self, id: ParamId, value: f32) {
        self.0.insert(id.0, value);
    }

    fn remove(&mut self, id: ParamId) {
        self.0.remove(&id.0);
    }
}

#[test]
fn a_first_version_chorus_opens_with_its_rate_depth_and_tone_carried_over() {
    let first = [(0, 0.45), (1, 0.4), (2, 1.0), (3, 0.3), (4, 0.5), (5, 0.6), (6, 0.85)];
    let mut values = Values(first.into_iter().collect());
    assert_eq!(Chorus::DESCRIPTOR.migrate(1, &mut values), Ok(()));
    let ids: Vec<u16> = values.0.keys().copied().collect();
    assert_eq!(ids, [0, 1, 6]);
    let settings = Settings::read(&[
        values.0.get(&7).copied().unwrap_or(Chorus::DESCRIPTOR.params[0].default),
        values.0[&1],
        values.0[&0],
        values.0[&6],
    ])
    .expect("settings");
    assert_eq!(settings.mode, Mode::One);
    let old_hz = math::exponential(0.45, 0.05, 8.0);
    assert!((settings.controls.speed * 0.513 - old_hz).abs() < 0.01, "{:?}", settings.controls);
    assert!((values.0[&1] - 0.4).abs() < 1.0e-6);
    let old_tone_hz = math::exponential(0.85, 400.0, 18_000.0);
    let cutoff = 6_000.0 + 17_500.0 * settings.controls.tone * settings.controls.tone;
    assert!((cutoff - old_tone_hz).abs() < 10.0, "{cutoff} {old_tone_hz}");
    let mut extreme = Values([(0, 1.0), (6, 0.0)].into_iter().collect());
    assert_eq!(Chorus::DESCRIPTOR.migrate(1, &mut extreme), Ok(()));
    assert!((0.0..=1.0).contains(&extreme.0[&0]) && (0.0..=1.0).contains(&extreme.0[&6]));
}
