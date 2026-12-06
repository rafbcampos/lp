extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::{Block, Effect, Init, ParamBlock, Status, Stereo};

use super::Resonator;
use crate::modal::Patch;
use crate::params::Settings;
use crate::part::{Gate, Model, Part, Performance, note_frequency};
use crate::reference::{K_MAX_BLOCK_SIZE, Knobs, Reference, ReferenceModel, ReferencePatch};

const FS: usize = 48_000;
const RATE: f32 = 48_000.0;
const PLATE: f32 = 0.0;
const STRINGS: f32 = 0.5;
const ONE_STRING: f32 = 1.0;
const MODELS: [f32; 3] = [PLATE, STRINGS, ONE_STRING];
const HARMONIC: f32 = 0.25;

struct Rig {
    effect: Resonator,
    params: Vec<f32>,
    status: Status,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Resonator::build(&Init::at(RATE)),
            params: Resonator::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Resonator::DESCRIPTOR.params.iter().position(|param| param.help == help);
        self.params[index.expect("a parameter")] = value;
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

fn note_value(midi: f32) -> f32 {
    (midi - 24.0) / 48.0
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    let power: f32 = signal.iter().map(|x| x * x).sum();
    (power / math::from_usize(signal.len().max(1))).sqrt()
}

fn impulse(frames: usize) -> Vec<f32> {
    let mut input = vec![0.0; frames];
    input[0] = 0.5;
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

fn amplitude(signal: &[f32], hz: f32) -> f32 {
    let length = math::from_usize(signal.len());
    let step = hz / RATE;
    let (mut re, mut im) = (0.0_f64, 0.0_f64);
    for (index, x) in signal.iter().enumerate() {
        let at = math::from_usize(index);
        let window = f64::from(1.0 - math::cos(math::TAU * at / length));
        let turns = f64::from(step) * f64::from(at);
        let angle = std::f64::consts::TAU * (turns - turns.floor());
        re += window * f64::from(*x) * angle.cos();
        im += window * f64::from(*x) * angle.sin();
    }
    #[expect(clippy::cast_possible_truncation, reason = "an audio level back in f32")]
    let level = (2.0 * (re * re + im * im).sqrt()) as f32;
    level / length
}

fn cents(ratio: f32) -> f32 {
    1200.0 * math::log2(ratio)
}

fn strongest_between(signal: &[f32], low_hz: f32, high_hz: f32) -> f32 {
    let steps = math::to_usize(cents(high_hz / low_hz) / 2.0);
    (0..=steps)
        .map(|step| low_hz * math::exp2(math::from_usize(step) * 2.0 / 1200.0))
        .map(|hz| (hz, amplitude(signal, hz)))
        .fold((low_hz, 0.0), |best, found| if found.1 > best.1 { found } else { best })
        .0
}

fn envelope_db(signal: &[f32], window: usize) -> Vec<f32> {
    signal.chunks(window).map(|chunk| 20.0 * rms(chunk).max(1.0e-12).log10()).collect()
}

fn ring_seconds(signal: &[f32]) -> f32 {
    let window = 240;
    let levels = envelope_db(signal, window);
    let (top, loudest) = levels
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a loudest window");
    let below = levels.iter().skip(top).position(|level| *level < loudest - 60.0);
    let windows = below.unwrap_or(levels.len() - top);
    math::from_usize(windows * window) / RATE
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
    assert_eq!(Resonator::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Resonator::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Note", "Structure", "Brightness", "Damping"]);
}

#[test]
fn every_note_position_is_named_and_lands_on_its_pitch() {
    let note = &Resonator::DESCRIPTOR.params[1];
    for (position, name) in note.labels.iter().enumerate() {
        let value = math::from_usize(position) / 48.0;
        let mut values: Vec<f32> = Resonator::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        values[1] = value;
        let settings = Settings::read(&values).expect("settings");
        let midi = settings.performance.note;
        let names = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
        let octave = math::to_usize(midi) / 12 - 1;
        let expected = std::format!("{}{octave}", names[math::to_usize(midi) % 12]);
        assert_eq!(*name, expected);
    }
}

struct Case {
    model: Model,
    reference: ReferenceModel,
    note: f32,
    chord_control: f32,
    patch: Patch,
}

fn port_output(
    case: &Case,
    input: &[f32],
    mut lengths: impl Iterator<Item = usize>,
) -> (Vec<f32>, Vec<f32>) {
    let mut part = Part::new();
    let mut gate = Gate::default();
    let performance = Performance {
        model: case.model,
        note: case.note,
        chord_control: case.chord_control,
        patch: case.patch,
    };
    let (mut left, mut right) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    let mut done = 0;
    while done < input.len() {
        let frames = lengths.next().unwrap_or(16).min(input.len() - done);
        let mut block = input[done..done + frames].to_vec();
        gate.process(&mut block);
        part.process(
            &performance,
            1.0,
            &mut block,
            &mut left[done..done + frames],
            &mut right[done..done + frames],
        );
        done += frames;
    }
    (left, right)
}

fn upstream_output(case: &Case, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let mut reference = Reference::new();
    let patch = ReferencePatch {
        structure: case.patch.structure,
        brightness: case.patch.brightness,
        damping: case.patch.damping,
        position: case.patch.position,
    };
    let (mut left, mut right) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    for ((block, l), r) in input
        .chunks(K_MAX_BLOCK_SIZE)
        .zip(left.chunks_mut(K_MAX_BLOCK_SIZE))
        .zip(right.chunks_mut(K_MAX_BLOCK_SIZE))
    {
        let knobs = Knobs {
            model: case.reference,
            tonic: case.note,
            structure_knob: case.chord_control,
            patch,
        };
        reference.fill_buffer(&knobs, block, l, r);
    }
    (left, right)
}

#[test]
fn the_port_follows_the_upstream_loop_sample_for_sample() {
    let patch = Patch { structure: 0.5, brightness: 0.5, damping: 0.5, position: 0.2 };
    let cases = [
        Case {
            model: Model::Modal,
            reference: ReferenceModel::Modal,
            note: 48.0,
            chord_control: 0.5,
            patch,
        },
        Case {
            model: Model::Modal,
            reference: ReferenceModel::Modal,
            note: 30.0,
            chord_control: 0.0,
            patch: Patch { structure: 0.95, brightness: 1.0, damping: 0.8, position: 0.0 },
        },
        Case {
            model: Model::Strings,
            reference: ReferenceModel::SympatheticStringQuantized,
            note: 40.0,
            chord_control: 0.62,
            patch,
        },
        Case {
            model: Model::Strings,
            reference: ReferenceModel::SympatheticStringQuantized,
            note: 24.0,
            chord_control: 1.0,
            patch: Patch { structure: 0.0, brightness: 0.1, damping: 0.8, position: 0.3 },
        },
        Case {
            model: Model::String,
            reference: ReferenceModel::String,
            note: 55.0,
            chord_control: 0.3,
            patch,
        },
        Case {
            model: Model::String,
            reference: ReferenceModel::String,
            note: 36.0,
            chord_control: 0.1,
            patch: Patch { structure: 0.05, brightness: 0.9, damping: 0.7, position: 0.1 },
        },
        Case {
            model: Model::String,
            reference: ReferenceModel::String,
            note: 60.0,
            chord_control: 0.9,
            patch: Patch { structure: 0.95, brightness: 0.3, damping: 0.6, position: 0.25 },
        },
    ];
    let mut input = vec![0.0; 96];
    input.extend(burst(4_800, FS / 2));
    for case in cases {
        let (up_l, up_r) = upstream_output(&case, &input);
        let loudest = peak(&up_l).max(peak(&up_r));
        assert!(loudest > 1.0e-3, "{:?} is heard", case.model);
        let differs = |(port_l, port_r): (Vec<f32>, Vec<f32>)| {
            port_l
                .iter()
                .zip(&up_l)
                .chain(port_r.iter().zip(&up_r))
                .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()))
                / loudest
        };
        let same_blocks = differs(port_output(&case, &input, core::iter::repeat(K_MAX_BLOCK_SIZE)));
        assert!(same_blocks <= 1.0e-6, "{:?} {:?}: {same_blocks}", case.model, case.patch);
        let our_blocks = differs(port_output(&case, &input, (1..=16).cycle()));
        assert!(our_blocks <= 1.0e-3, "{:?} {:?}: {our_blocks}", case.model, case.patch);
    }
}

fn lowest_partial(model: f32, midi: f32) -> f32 {
    let mut rig = Rig::with(&[
        ("model", model),
        ("note", note_value(midi)),
        ("structure", HARMONIC),
        ("damping", 0.75),
        ("brightness", 0.6),
    ]);
    let (left, right) = rig.mono(&impulse(FS));
    let sum: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l + r).skip(FS / 10).collect();
    let expected = note_frequency(midi);
    let hz = expected * RATE;
    let found = strongest_between(&sum, hz * 0.8, hz * 1.25);
    let below = amplitude(&sum, hz * 0.5).max(amplitude(&sum, hz * 0.7));
    assert!(below < 0.1 * amplitude(&sum, found), "nothing rings below the note at {midi}");
    found
}

#[test]
fn the_lowest_partial_is_the_note_across_the_range() {
    for model in [PLATE, ONE_STRING] {
        for midi in [24.0, 33.0, 45.0, 57.0, 64.0, 72.0] {
            let hz = note_frequency(midi) * RATE;
            let found = lowest_partial(model, midi);
            let off = cents(found / hz);
            assert!(off.abs() < 6.0, "model {model}, note {midi}: {found} Hz for {hz} Hz");
        }
    }
}

#[test]
fn strings_ring_a_chord_whose_lowest_string_is_an_octave_under_the_note() {
    for midi in [36.0, 48.0, 60.0] {
        let mut rig =
            Rig::with(&[("model", STRINGS), ("note", note_value(midi)), ("damping", 0.7)]);
        let (left, right) = rig.mono(&impulse(FS));
        let sum: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l + r).skip(FS / 10).collect();
        let octave_below = note_frequency(midi - 12.0) * RATE;
        let found = strongest_between(&sum, octave_below * 0.9, octave_below * 1.1);
        assert!(cents(found / octave_below).abs() < 8.0, "{midi}: {found} for {octave_below}");
        assert!(amplitude(&sum, octave_below * 0.7) < 0.1 * amplitude(&sum, found));
    }
}

#[test]
fn damping_lengthens_the_ring() {
    for model in MODELS {
        let measured: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0]
            .iter()
            .map(|damping| {
                let mut rig = Rig::with(&[("model", model), ("damping", *damping)]);
                ring_seconds(&rig.mono(&impulse(30 * FS)).0)
            })
            .collect();
        let longer = measured.windows(2).all(|pair| pair[1] > pair[0]);
        assert!(longer && measured[4] > 1.3 * measured[0], "model {model}: {measured:?}");
        assert!(measured[4] > 1.5, "model {model}: the longest ring is long, {measured:?}");
    }
}

#[test]
fn brightness_raises_the_spectral_centroid() {
    for model in MODELS {
        let measured: Vec<f32> = [0.0, 0.33, 0.66, 1.0]
            .iter()
            .map(|level| {
                let mut rig = Rig::with(&[("model", model), ("brightness", *level)]);
                let (left, right) = rig.mono(&burst(4_800, FS));
                let sum: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l + r).collect();
                brightness(&sum[..FS / 2])
            })
            .collect();
        let brighter = measured.windows(2).all(|pair| pair[1] > pair[0]);
        assert!(brighter && measured[3] > 3.0 * measured[0], "model {model}: {measured:?}");
    }
}

fn second_partial(signal: &[f32], first: f32) -> f32 {
    let scan: Vec<(f32, f32)> = (0..=math::to_usize(cents(5.0 / 1.5) / 2.0))
        .map(|step| first * 1.5 * math::exp2(math::from_usize(step) * 2.0 / 1200.0))
        .map(|hz| (hz, amplitude(signal, hz)))
        .collect();
    let loudest = scan.iter().fold(0.0_f32, |most, point| most.max(point.1));
    let peak = scan
        .windows(3)
        .find(|run| run[1].1 >= run[0].1 && run[1].1 >= run[2].1 && run[1].1 >= 0.25 * loudest);
    peak.expect("a second partial")[1].0
}

fn second_partial_ratio(structure: f32) -> f32 {
    let midi = 45.0;
    let mut rig = Rig::with(&[
        ("note", note_value(midi)),
        ("structure", structure),
        ("damping", 0.7),
        ("brightness", 0.8),
        ("position", 0.0),
    ]);
    let (left, right) = rig.mono(&impulse(FS));
    let sum: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l + r).skip(FS / 10).collect();
    let hz = note_frequency(midi) * RATE;
    let first = strongest_between(&sum, hz * 0.8, hz * 1.25);
    second_partial(&sum, first) / first
}

#[test]
fn structure_bends_the_plate_from_harmonic_to_bell() {
    let harmonic = second_partial_ratio(HARMONIC);
    assert!((harmonic - 2.0).abs() < 0.02, "harmonic plate: {harmonic}");
    let squeezed = second_partial_ratio(0.0);
    assert!(squeezed < 1.95, "low structure pulls the partials in: {squeezed}");
    let measured = [0.5, 0.75, 0.95].map(second_partial_ratio);
    assert!(measured[0] > 2.02, "{measured:?}");
    assert!(measured.windows(2).all(|pair| pair[1] > pair[0] + 0.05), "{measured:?}");
}

fn interval_level(structure: f32, semitones: f32) -> f32 {
    let midi = 48.0;
    let mut rig = Rig::with(&[
        ("model", STRINGS),
        ("note", note_value(midi)),
        ("structure", structure),
        ("damping", 0.7),
    ]);
    let (left, right) = rig.mono(&noise(FS / 2, 3));
    let sum: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l + r).collect();
    amplitude(&sum[FS / 4..], note_frequency(midi + semitones) * RATE)
}

#[test]
fn structure_picks_the_chord_the_strings_ring() {
    let octaves = 0.0;
    let minor = 0.3;
    let major = 1.0;
    assert!(interval_level(minor, 3.0) > 4.0 * interval_level(octaves, 3.0));
    assert!(interval_level(minor, 3.0) > 4.0 * interval_level(minor, 4.0));
    assert!(interval_level(major, 4.0) > 4.0 * interval_level(major, 3.0));
    assert!(interval_level(octaves, 12.0) > 4.0 * interval_level(octaves, 7.0));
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
    for model in MODELS {
        for damping in [0.0, 0.5, 1.0] {
            let mut rig = Rig::with(&[("model", model), ("damping", damping)]);
            rig.mono(&noise(9_600, 3));
            rig.mono(&[0.0; 16]);
            let Status::Tail(announced) = rig.status else {
                panic!("a tail, not {:?}", rig.status)
            };
            let announced = usize::try_from(announced).expect("a frame count");
            let mut waited = 0;
            let mut last_heard = 0.0;
            while rig.status != Status::Silent {
                let (left, right) = rig.mono(&vec![0.0; 4_800]);
                last_heard = peak(&left).max(peak(&right));
                waited += 4_800;
                assert!(waited <= announced + 4_800, "{model} {damping}: {waited} > {announced}");
            }
            assert!(last_heard < 1.0e-4, "{model} {damping}: ended while heard, {last_heard}");
            assert!(waited * 4 >= announced, "{model} {damping}: {waited} far under {announced}");
            let (left, right) = rig.mono(&vec![0.0; 4_800]);
            assert_eq!(peak(&left).max(peak(&right)), 0.0);
        }
    }
}

#[test]
fn the_longest_ring_ends_within_a_minute_and_a_half() {
    for model in MODELS {
        let mut rig = Rig::with(&[("model", model), ("damping", 1.0), ("note", 0.0)]);
        rig.mono(&noise(9_600, 3));
        let mut waited = 0;
        while rig.status != Status::Silent {
            rig.mono(&vec![0.0; FS]);
            waited += FS;
            assert!(waited <= 90 * FS, "model {model} rings on past 90 s");
        }
    }
}

#[test]
fn stereo_is_wide_and_the_fundamental_survives_a_mono_sum() {
    for model in MODELS {
        for position in [0.0, 0.5, 1.0] {
            let midi = 45.0;
            let mut rig = Rig::with(&[
                ("model", model),
                ("note", note_value(midi)),
                ("width", 1.0),
                ("position", position),
            ]);
            let (left, right) = rig.mono(&burst(4_800, FS));
            let (left, right) = (&left[FS / 10..], &right[FS / 10..]);
            let sum: Vec<f32> = left.iter().zip(right).map(|(l, r)| l + r).collect();
            let hz = note_frequency(midi) * RATE;
            let louder = amplitude(left, hz).max(amplitude(right, hz));
            assert!(amplitude(&sum, hz) >= 0.95 * louder, "{model} {position}: cancelled");
            if position > 0.0 {
                let together = correlation(left, right);
                assert!(together < 0.9, "{model} {position}: {together}");
            }
        }
    }
}

#[test]
fn width_closes_the_stereo_image_to_mono() {
    let mut rig = Rig::with(&[("width", 0.0)]);
    let (left, right) = rig.mono(&burst(4_800, FS / 2));
    assert!(left.iter().zip(&right).all(|(l, r)| (l - r).abs() < 1.0e-7));
}

#[test]
fn a_reset_forgets_everything() {
    for model in MODELS {
        let input = noise(9_600, 5);
        let mut fresh = Rig::with(&[("model", model)]);
        let first = fresh.mono(&input);
        let mut used = Rig::with(&[("model", model)]);
        used.mono(&noise(48_000, 9));
        used.effect.reset();
        let (left, right) = used.mono(&vec![0.0; 4_800]);
        assert_eq!(peak(&left).max(peak(&right)), 0.0);
        assert_eq!(used.status, Status::Silent);
        assert_eq!(used.mono(&input), first);
    }
}

#[test]
fn the_same_input_gives_the_same_output() {
    let input = burst(4_800, FS);
    let mut one = Rig::with(&[("model", ONE_STRING), ("structure", 1.0)]);
    let mut other = Rig::with(&[("model", ONE_STRING), ("structure", 1.0)]);
    assert_eq!(one.mono(&input), other.mono(&input));
}

#[test]
fn stays_finite_and_below_full_scale_at_every_corner() {
    let input = noise(9_600, 2);
    for corner in 0..1_u32 << Resonator::DESCRIPTOR.params.len() {
        let mut rig = Rig::with(&[]);
        for (index, value) in rig.params.iter_mut().enumerate() {
            *value = if corner >> index & 1 == 1 { 1.0 } else { 0.0 };
        }
        let (left, right) = rig.mono(&input);
        let (tail_l, tail_r) = rig.mono(&vec![0.0; FS / 2]);
        let all = left.iter().chain(&right).chain(&tail_l).chain(&tail_r);
        assert!(all.clone().all(|x| x.is_finite()), "{:?}", rig.params);
        let loudest = peak(&left).max(peak(&right)).max(peak(&tail_l)).max(peak(&tail_r));
        assert!(loudest < 1.0, "{:?}: {loudest}", rig.params);
    }
}

#[test]
fn a_held_tone_at_the_note_stays_below_full_scale() {
    for model in MODELS {
        let midi = 48.0;
        let hz = note_frequency(midi) * RATE;
        let tone: Vec<f32> = (0..2 * FS)
            .map(|frame| {
                let turns = math::from_usize(frame) * hz / RATE;
                0.9 * math::sin(math::TAU * (turns - math::floor(turns)))
            })
            .collect();
        let mut rig = Rig::with(&[("model", model), ("note", note_value(midi)), ("damping", 1.0)]);
        let (left, right) = rig.mono(&tone);
        assert!(peak(&left).max(peak(&right)) < 1.0, "model {model}");
    }
}

fn struck_until_exact_silence(mut ring: impl FnMut(&[f32], &mut [f32], &mut [f32])) -> usize {
    let block = 16;
    let mut struck = [0.0; 16];
    struck[0] = 1.0;
    let silence = [0.0; 16];
    let mut silent_frames = 0;
    for frame in (0..120 * FS).step_by(block) {
        let input = if frame == 0 { &struck } else { &silence };
        let (mut odd, mut even) = ([0.0; 16], [0.0; 16]);
        ring(input, &mut odd, &mut even);
        silent_frames = if odd.iter().chain(&even).all(|x| x.to_bits() == 0) {
            silent_frames + block
        } else {
            0
        };
        if silent_frames >= FS {
            return frame;
        }
    }
    usize::MAX
}

#[test]
fn a_struck_plate_falls_to_exact_silence_inside_its_filters() {
    let patch = Patch { structure: HARMONIC, brightness: 0.8, damping: 0.4, position: 0.3 };
    let mut plate = crate::modal::Modal::new();
    let frequency = note_frequency(36.0);
    let ended = struck_until_exact_silence(|input, odd, even| {
        plate.process(frequency, &patch, input, odd, even);
    });
    assert!(ended < 60 * FS, "the plate still holds sound after {ended} frames");
}

#[test]
fn a_struck_string_falls_to_exact_silence_inside_its_loop() {
    for dispersion in [0.0, 0.5, -0.5] {
        let strike = crate::string::Strike {
            frequency: note_frequency(40.0),
            dispersion,
            brightness: 0.7,
            damping: 0.5,
            position: 0.3,
        };
        let mut string = crate::string::String::new();
        string.init(dispersion != 0.0);
        let mut random = crate::units::Random::default();
        let ended = struck_until_exact_silence(|input, out, aux| {
            string.process(&strike, &mut random, input, out, aux);
        });
        assert!(ended < 60 * FS, "dispersion {dispersion}: still sounding after {ended} frames");
    }
}

#[test]
fn fully_wet_every_model_sits_near_the_loudness_of_what_feeds_it() {
    for model in MODELS {
        let mut louder = Vec::new();
        for (name, take) in lp_dsp::program::all() {
            let (left, right) = Rig::with(&[("model", model)]).mono(&take.samples);
            let wet = take.loudness_db(&left).max(take.loudness_db(&right));
            louder.push((name, wet - take.loudness_db(&take.samples)));
        }
        let mean = louder.iter().map(|(_, db)| db).sum::<f32>() / 3.0;
        assert!(mean.abs() < 1.5, "model {model}: {louder:?}");
        assert!(louder.iter().all(|(_, db)| db.abs() < 9.0), "model {model}: {louder:?}");
    }
}
