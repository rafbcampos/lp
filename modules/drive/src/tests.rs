extern crate std;

use std::collections::BTreeMap;
use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::{Block, Effect, Init, ParamBlock, ParamId, Status, Stereo, StoredValues};

use super::Drive;
use crate::console::{self, Console};
use crate::numbers::narrow;
use crate::reference::{Mackity, ToTape9, Tube2};
use crate::tape::{self, SEEDS, Tape};
use crate::tube::{self, Tube};

const FS: f32 = 48_000.0;
const SECOND: usize = 48_000;
const TAPE: f32 = 0.0;
const TUBE: f32 = 0.5;
const CONSOLE: f32 = 1.0;

struct Rig {
    effect: Drive,
    params: Vec<f32>,
    status: Status,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Drive::build(&Init::at(FS)),
            params: Drive::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Drive::DESCRIPTOR.params.iter().position(|param| param.help == help);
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

    fn mono(&mut self, input: &[f32]) -> Vec<f32> {
        self.run(input, input).0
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

fn music(frames: usize) -> Vec<f32> {
    let chord = [110.0, 164.8, 220.0, 277.2];
    (0..frames)
        .map(|frame| {
            let time = math::from_usize(frame) / FS;
            let swell = 0.6 + 0.4 * math::sin(math::TAU * 0.7 * time);
            chord
                .iter()
                .map(|hz| {
                    let turns = time * hz;
                    let saw = 2.0 * (turns - math::floor(turns)) - 1.0;
                    0.12 * swell * saw
                })
                .sum()
        })
        .collect()
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Drive::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Drive::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Type", "Drive", "Tone", "Output"]);
}

fn stereo_input() -> (Vec<f32>, Vec<f32>) {
    let mut left = music(2 * SECOND);
    let right = noise(2 * SECOND, 4, 0.4);
    for (x, loud) in left.iter_mut().zip(sine(3.0, 1.0, 2 * SECOND)) {
        *x *= 1.0 + 3.0 * loud.abs();
    }
    (left, right)
}

fn compare(port: &(Vec<f32>, Vec<f32>), upstream: &(Vec<f32>, Vec<f32>), what: &str) {
    let loudest = peak(&upstream.0).max(peak(&upstream.1));
    let differs = port
        .0
        .iter()
        .zip(&upstream.0)
        .chain(port.1.iter().zip(&upstream.1))
        .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
    assert!(loudest > 0.05, "{what} is heard");
    assert!(differs <= 1.0e-5 * loudest, "{what}: {differs} of {loudest}");
}

fn in_sub_blocks(
    input: &(Vec<f32>, Vec<f32>),
    mut frame: impl FnMut(f64, f64) -> (f64, f64),
) -> (Vec<f32>, Vec<f32>) {
    input
        .0
        .iter()
        .zip(&input.1)
        .map(|(l, r)| {
            let (l, r) = frame(f64::from(*l), f64::from(*r));
            (narrow(l), narrow(r))
        })
        .unzip()
}

fn upstream(
    input: &(Vec<f32>, Vec<f32>),
    mut process: impl FnMut(&[f32], &[f32], &mut [f32], &mut [f32]),
) -> (Vec<f32>, Vec<f32>) {
    let (mut left, mut right) = (vec![0.0; input.0.len()], vec![0.0; input.1.len()]);
    for (((l, r), out_l), out_r) in input
        .0
        .chunks(512)
        .zip(input.1.chunks(512))
        .zip(left.chunks_mut(512))
        .zip(right.chunks_mut(512))
    {
        process(l, r, out_l, out_r);
    }
    (left, right)
}

#[test]
fn the_tape_port_follows_the_upstream_loop_sample_for_sample() {
    let input = stereo_input();
    let cases = [
        tape::Controls::DEFAULT,
        tape::Controls { input: 0.9, output: 0.7, ..tape::Controls::DEFAULT },
        tape::Controls { input: 0.3, tilt: 0.9, shape: 0.2, ..tape::Controls::DEFAULT },
        tape::Controls { bias: 0.2, flutter: 0.9, flutter_speed: 0.8, ..tape::Controls::DEFAULT },
        tape::Controls {
            bias: 0.85,
            head_bump: 1.0,
            head_frequency: 0.1,
            input: 0.7,
            ..tape::Controls::DEFAULT
        },
    ];
    for rate in [48_000.0, 96_000.0] {
        for controls in cases {
            let float = |x: f64| f64::from(narrow(x));
            let controls = tape::Controls {
                input: float(controls.input),
                tilt: float(controls.tilt),
                shape: float(controls.shape),
                flutter: float(controls.flutter),
                flutter_speed: float(controls.flutter_speed),
                bias: float(controls.bias),
                head_bump: float(controls.head_bump),
                head_frequency: float(controls.head_frequency),
                output: float(controls.output),
            };
            let k = tape::Coefficients::new(&controls, rate);
            let mut port = Tape::default();
            let ours = in_sub_blocks(&input, |l, r| port.frame(&k, l, r));
            let mut reference = ToTape9::new(SEEDS[0], SEEDS[1]);
            (reference.a, reference.b, reference.c) =
                (narrow(controls.input), narrow(controls.tilt), narrow(controls.shape));
            (reference.d, reference.e, reference.f) =
                (narrow(controls.flutter), narrow(controls.flutter_speed), narrow(controls.bias));
            (reference.g, reference.h, reference.i) = (
                narrow(controls.head_bump),
                narrow(controls.head_frequency),
                narrow(controls.output),
            );
            let theirs =
                upstream(&input, |l, r, ol, or| reference.process_replacing(rate, l, r, ol, or));
            compare(&ours, &theirs, &std::format!("{controls:?} at {rate}"));
        }
    }
}

#[test]
fn the_tube_port_follows_the_upstream_loop_sample_for_sample() {
    let input = stereo_input();
    for rate in [48_000.0, 96_000.0] {
        for (input_pad, amount) in [(0.5, 0.5), (1.0, 0.0), (0.7, 1.0), (1.0, 0.85)] {
            let controls = tube::Controls { input: input_pad, tube: amount };
            let k = tube::Coefficients::new(&controls, rate);
            let mut port = Tube::default();
            let ours = in_sub_blocks(&input, |l, r| port.frame(&k, l, r));
            let mut reference = Tube2::new(SEEDS[0], SEEDS[1]);
            (reference.a, reference.b) = (narrow(input_pad), narrow(amount));
            let theirs =
                upstream(&input, |l, r, ol, or| reference.process_replacing(rate, l, r, ol, or));
            compare(&ours, &theirs, &std::format!("{controls:?} at {rate}"));
        }
    }
}

#[test]
fn the_console_port_follows_the_upstream_loop_sample_for_sample() {
    let input = stereo_input();
    for rate in [48_000.0, 96_000.0] {
        for (trim, pad) in [(0.1, 1.0), (0.3, 0.8), (0.05, 1.0), (0.6, 0.5)] {
            let controls = console::Controls { in_trim: trim, out_pad: pad };
            let k = console::Coefficients::new(&controls, rate);
            let mut port = Console::default();
            let ours = in_sub_blocks(&input, |l, r| port.frame(&k, l, r));
            let mut reference = Mackity::new(SEEDS[0], SEEDS[1]);
            (reference.a, reference.b) = (narrow(trim), narrow(pad));
            let theirs =
                upstream(&input, |l, r, ol, or| reference.process_replacing(rate, l, r, ol, or));
            compare(&ours, &theirs, &std::format!("{controls:?} at {rate}"));
        }
    }
}

pub(crate) fn inharmonic_db(signal: &[f32], hz: f32) -> f32 {
    let window = &signal[..8_192];
    let bins: Vec<f32> = (1..512).map(|bin| math::from_usize(bin) * FS / 1_024.0).collect();
    let near_harmonic = |at: f32| {
        let ratio = at / hz;
        (ratio - math::floor(ratio + 0.5)).abs() * hz < 120.0
    };
    let power = |at: f32| math::exp(level_at(window, at) * core::f32::consts::LN_10 / 10.0);
    let stray: f32 = bins.iter().filter(|at| !near_harmonic(**at)).map(|at| power(*at)).sum();
    10.0 * math::log10(stray.max(1.0e-20)) - level_at(window, hz)
}

#[test]
fn turning_drive_changes_the_colour_but_keeps_the_level_within_three_decibels() {
    let input = music(2 * SECOND);
    let dry = db(rms(&input[SECOND / 2..]));
    for kind in [TAPE, TUBE, CONSOLE] {
        let crest = |drive| {
            let out = Rig::with(&[("type", kind), ("drive", drive)]).mono(&input);
            let level = db(rms(&out[SECOND / 2..]));
            assert!((level - dry).abs() < 3.0, "type {kind} drive {drive}: {level} against {dry}");
            peak(&out[SECOND / 2..]) / rms(&out[SECOND / 2..])
        };
        let crests: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0].map(crest).to_vec();
        assert!(crests[4] < 0.9 * crests[0], "type {kind} gets denser: {crests:?}");
    }
}

#[test]
fn a_quiet_sound_passes_almost_unchanged_at_the_lowest_drive() {
    for kind in [TAPE, TUBE, CONSOLE] {
        let out = Rig::with(&[("type", kind), ("drive", 0.0)]).mono(&sine(440.0, 0.05, SECOND));
        let tail = &out[SECOND / 2..];
        let gain = level_at(tail, 440.0) - db(0.05);
        let third = level_at(tail, 1_320.0) - level_at(tail, 440.0);
        assert!(gain.abs() < 1.5 && third < -50.0, "type {kind}: {gain} dB, third {third} dB");
    }
}

#[test]
fn the_tube_leans_on_even_harmonics_and_the_desk_on_odd_ones() {
    let harmonics = |kind| {
        let out = Rig::with(&[("type", kind), ("drive", 0.8)]).mono(&sine(220.0, 0.5, SECOND));
        let tail = &out[SECOND / 2..];
        (
            level_at(tail, 440.0) - level_at(tail, 220.0),
            level_at(tail, 660.0) - level_at(tail, 220.0),
        )
    };
    let (tube_second, _) = harmonics(TUBE);
    let (desk_second, desk_third) = harmonics(CONSOLE);
    assert!(tube_second > desk_second + 20.0, "{tube_second} {desk_second}");
    assert!(desk_third > desk_second + 20.0, "{desk_second} {desk_third}");
}

#[test]
fn the_oversampled_types_keep_folded_harmonics_far_below_the_note() {
    for kind in [TUBE, CONSOLE] {
        let out = Rig::with(&[("type", kind), ("drive", 1.0)]).mono(&sine(7_117.0, 0.5, SECOND));
        let stray = inharmonic_db(&out[SECOND / 2..], 7_117.0);
        assert!(stray < -40.0, "type {kind}: {stray} dB");
    }
}

#[test]
fn tone_cuts_highs_and_output_is_in_decibels() {
    let level = |help, value, hz| {
        let mut rig = Rig::with(&[("drive", 0.0), (help, value)]);
        level_at(&rig.mono(&sine(hz, 0.05, SECOND))[SECOND / 2..], hz)
    };
    assert!(level("tone", 0.0, 8_000.0) < level("tone", 1.0, 8_000.0) - 20.0);
    let step = level("output", 1.0, 1_000.0) - level("output", 2.0 / 3.0, 1_000.0);
    assert!((step - 12.0).abs() < 0.2, "{step}");
}

#[test]
fn silence_in_gives_silence_out() {
    let mut rig = Rig::with(&[]);
    let out = rig.mono(&vec![0.0; SECOND]);
    assert_eq!(peak(&out), 0.0);
    assert_eq!(rig.status, Status::Silent);
}

#[test]
fn ends_in_exact_silence_and_a_reset_forgets_everything() {
    for kind in [TAPE, TUBE, CONSOLE] {
        let mut rig = Rig::with(&[("type", kind), ("drive", 1.0)]);
        rig.mono(&noise(9_600, 5, 1.0));
        rig.mono(&[0.0; 16]);
        let Status::Tail(announced) = rig.status else { panic!("a tail, not {:?}", rig.status) };
        let mut waited = 16;
        while rig.status != Status::Silent {
            rig.mono(&[0.0; 16]);
            waited += 16;
            assert!(
                waited <= usize::try_from(announced).expect("frames"),
                "type {kind} outlasts its tail"
            );
        }
        assert_eq!(peak(&rig.mono(&[0.0; 480])), 0.0);
        let input = music(9_600);
        let fresh = Rig::with(&[("type", kind)]).mono(&input);
        let mut used = Rig::with(&[("type", kind)]);
        used.mono(&noise(SECOND, 3, 0.8));
        used.effect.reset();
        assert_eq!(used.mono(&input), fresh, "type {kind}");
    }
}

#[test]
fn the_same_input_gives_the_same_output() {
    let input = music(SECOND);
    let mut one = Rig::with(&[]);
    let mut other = Rig::with(&[]);
    assert_eq!(one.mono(&input), other.mono(&input));
}

#[test]
fn changing_the_type_while_sounding_does_not_click() {
    let steepest =
        |signal: &[f32]| signal.windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0, f32::max);
    let input = sine(110.0, 0.4, SECOND);
    for (from, to) in [(TAPE, TUBE), (TUBE, CONSOLE), (CONSOLE, TAPE)] {
        let mut rig = Rig::with(&[("type", from), ("drive", 0.7)]);
        let before = rig.mono(&input[..SECOND / 2]);
        rig.set("type", to);
        let after = rig.mono(&input[SECOND / 2..]);
        let settled = steepest(&before[SECOND / 4..]).max(steepest(&after[SECOND / 4..]));
        let joined = [&before[SECOND / 2 - 480..], &after[..4_800]].concat();
        assert!(steepest(&joined) < 1.3 * settled, "{from} to {to}");
    }
}

#[test]
fn stays_finite_and_bounded_for_every_setting() {
    let input = noise(9_600, 2, 1.0);
    let mut random = Noise::new(31);
    for corner in 0..48_u32 {
        let mut rig = Rig::with(&[]);
        for (index, value) in rig.params.iter_mut().enumerate() {
            *value = if corner < 16 {
                if corner >> index & 1 == 1 { 1.0 } else { 0.0 }
            } else {
                0.5 + 0.5 * random.bipolar()
            };
        }
        let (left, right) = rig.run(&input, &input);
        assert!(left.iter().chain(&right).all(|x| x.is_finite()), "{:?}", rig.params);
        assert!(peak(&left).max(peak(&right)) < 6.0, "{:?}: {}", rig.params, peak(&left));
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

fn tape_input_db(drive: f32) -> f64 {
    let input = crate::saturator::tape_controls(drive).input;
    40.0 * (2.0 * input).log10()
}

fn first_version_drive_db(drive: f32) -> f64 {
    36.0 * f64::from(drive)
}

#[test]
fn a_first_version_drive_opens_with_its_tone_and_level_and_the_same_push_into_the_tape() {
    let mut stored =
        Values([(0, 0.15), (1, 0.35), (2, 0.7), (3, 0.64), (4, 0.45)].into_iter().collect());
    assert_eq!(Drive::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
    let ids: Vec<u16> = stored.0.keys().copied().collect();
    assert_eq!(ids, [0, 2, 3]);
    assert_eq!((stored.0[&2], stored.0[&3]), (0.7, 0.64));
    let pushed = tape_input_db(stored.0[&0]);
    assert!((pushed - first_version_drive_db(0.15)).abs() < 0.05, "{pushed} dB");

    let mut defaults = Values(BTreeMap::new());
    assert_eq!(Drive::DESCRIPTOR.migrate(1, &mut defaults), Ok(()));
    assert_eq!((defaults.0[&0], defaults.0[&2]), (1.0, 0.9));
}

#[test]
fn a_first_version_drive_keeps_its_push_wherever_the_tape_reaches_and_the_nearest_end_elsewhere() {
    let (least, most) = (tape_input_db(0.0), tape_input_db(1.0));
    for step in 0..=36 {
        let first = f32::from(u8::try_from(step).expect("a step")) / 36.0;
        let mut stored = Values([(0, first)].into_iter().collect());
        assert_eq!(Drive::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
        let pushed = tape_input_db(stored.0[&0]);
        let wanted = first_version_drive_db(first).clamp(least, most);
        assert!((pushed - wanted).abs() < 0.05, "{first}: {pushed} dB for {wanted} dB");
    }
}
