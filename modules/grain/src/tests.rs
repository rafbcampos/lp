extern crate std;

use std::ops::Range;
use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::{Block, Effect, Init, MAX_SUB_BLOCK, ParamBlock, Status, Stereo};

use super::Grain;
use crate::fx::{Reverb, ReverbSettings};
use crate::params;
use crate::player::Normalization;
use crate::processor::{Controls, Processor};
use crate::rate::Rate;
use crate::reference::{Format, GranularProcessor, K_MAX_BLOCK_SIZE, Parameters};

const FS: usize = 48_000;
const RATE: f32 = 48_000.0;
const UPSTREAM_FS: usize = 32_000;
const UPSTREAM: Rate = Rate { sample_rate: 32_000.0, buffer_frames: 32_696 };

struct Rig {
    effect: Grain,
    params: Vec<f32>,
    status: Status,
    playing: bool,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Grain::build(&Init::at(RATE)),
            params: Grain::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
            playing: true,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Grain::DESCRIPTOR.params.iter().position(|param| param.help == help);
        self.params[index.expect("a parameter")] = value;
    }

    fn run(&mut self, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (left.to_vec(), right.to_vec());
        for (l, r) in left.chunks_mut(16).zip(right.chunks_mut(16)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: self.playing };
            let params = ParamBlock { start: &self.params, end: &self.params };
            self.status = self.effect.process(&ctx, &params, &mut Stereo { l, r }, None);
        }
        (left, right)
    }

    fn mono(&mut self, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
        self.run(input, input)
    }

    fn silence(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        self.mono(&vec![0.0; frames])
    }
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    let power: f32 = signal.iter().map(|x| x * x).sum();
    (power / math::from_usize(signal.len().max(1))).sqrt()
}

fn sine(hz: f32, frames: usize, rate: f32, level: f32) -> Vec<f32> {
    (0..frames)
        .map(|frame| {
            let turns = math::from_usize(frame) * hz / rate;
            level * math::sin(math::TAU * (turns - math::floor(turns)))
        })
        .collect()
}

fn noise(frames: usize, seed: u32, level: f32) -> Vec<f32> {
    let mut noise = Noise::new(seed);
    (0..frames).map(|_| level * noise.bipolar()).collect()
}

fn music(frames: usize, rate: f32) -> Vec<f32> {
    let beat = math::to_usize(rate / 4.0);
    let mut hits = noise(frames, 11, 0.4);
    for (frame, x) in hits.iter_mut().enumerate() {
        *x *= math::exp(-math::from_usize(frame % beat) / (rate * 0.01));
    }
    let low = sine(110.0, frames, rate, 0.25);
    let high = sine(659.0, frames, rate, 0.15);
    hits.iter().zip(&low).zip(&high).map(|((a, b), c)| a + b + c).collect()
}

fn amplitude(signal: &[f32], hz: f32, rate: f32) -> f32 {
    let length = math::from_usize(signal.len());
    let step = f64::from(hz / rate);
    let (mut re, mut im) = (0.0_f64, 0.0_f64);
    for (index, x) in signal.iter().enumerate() {
        let at = math::from_usize(index);
        let window = f64::from(1.0 - math::cos(math::TAU * at / length));
        let turns = step * f64::from(at);
        let angle = std::f64::consts::TAU * (turns - turns.floor());
        re += window * f64::from(*x) * angle.cos();
        im += window * f64::from(*x) * angle.sin();
    }
    #[expect(clippy::cast_possible_truncation, reason = "an audio level back in f32")]
    let level = (2.0 * (re * re + im * im).sqrt()) as f32;
    level / length
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Grain::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Grain::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Position", "Size", "Density", "Texture"]);
    let names: Vec<&str> = Grain::DESCRIPTOR.params.iter().map(|param| param.name).collect();
    assert_eq!(
        names,
        [
            "Position", "Size", "Density", "Texture", "Pitch", "Freeze", "Spread", "Feedback",
            "Reverb"
        ]
    );
}

#[derive(Debug, Clone, Copy)]
struct Case {
    controls: Controls,
    freeze_between: Option<(usize, usize)>,
}

fn quantised(signal: &[f32]) -> Vec<i16> {
    #[expect(clippy::cast_possible_truncation, reason = "a codec sample, rounded and in range")]
    let sample = |x: &f32| (x.clamp(-1.0, 0.999) * 32_768.0).round() as i16;
    signal.iter().map(sample).collect()
}

fn upstream_output(case: &Case, input: &[i16], format: Format) -> (Vec<f32>, Vec<f32>) {
    let mut reference = GranularProcessor::new(format);
    let frames = input.len();
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    let mut interleaved = vec![0_i16; 2 * K_MAX_BLOCK_SIZE];
    let mut out = vec![0.0; 2 * K_MAX_BLOCK_SIZE];
    for start in (0..frames).step_by(K_MAX_BLOCK_SIZE) {
        let size = K_MAX_BLOCK_SIZE.min(frames - start);
        for i in 0..size {
            interleaved[2 * i] = input[start + i];
            interleaved[2 * i + 1] = input[start + i];
        }
        let c = case.controls;
        let frozen = case.freeze_between.is_some_and(|(from, to)| (from..to).contains(&start));
        let parameters: &mut Parameters = &mut reference.parameters;
        parameters.position = c.position;
        parameters.size = c.size;
        parameters.pitch = c.pitch;
        parameters.density = c.density;
        parameters.texture = c.texture;
        parameters.stereo_spread = c.stereo_spread;
        parameters.feedback = c.feedback;
        parameters.reverb = c.reverb;
        parameters.freeze = c.freeze || frozen;
        reference.process(&interleaved, &mut out, size);
        for i in 0..size {
            left[start + i] = out[2 * i];
            right[start + i] = out[2 * i + 1];
        }
    }
    (left, right)
}

fn upstream_blocks(frames: usize) -> Vec<Range<usize>> {
    (0..frames)
        .step_by(K_MAX_BLOCK_SIZE)
        .map(|start| start..frames.min(start + K_MAX_BLOCK_SIZE))
        .collect()
}

fn engine_blocks(frames: usize) -> Vec<Range<usize>> {
    let mut blocks = Vec::new();
    let mut lengths = (1..=MAX_SUB_BLOCK).cycle();
    let mut start = 0;
    while let Some(length) = lengths.next().filter(|_| start < frames) {
        blocks.push(start..frames.min(start + length));
        start += length;
    }
    blocks
}

fn port_output(case: &Case, input: &[i16], blocks: &[Range<usize>]) -> (Vec<f32>, Vec<f32>) {
    let mut processor = Processor::new(UPSTREAM, Normalization::Upstream);
    let frames = input.len();
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    for Range { start, end } in blocks.iter().cloned() {
        for i in start..end {
            left[i] = f32::from(input[i]) / 32_768.0;
            right[i] = left[i];
        }
        let upstream_block = start - start % K_MAX_BLOCK_SIZE;
        let frozen =
            case.freeze_between.is_some_and(|(from, to)| (from..to).contains(&upstream_block));
        let controls = Controls { freeze: case.controls.freeze || frozen, ..case.controls };
        processor.process(&controls, &mut left[start..end], &mut right[start..end]);
    }
    (left, right)
}

fn controls(changes: impl FnOnce(&mut Controls)) -> Controls {
    let mut controls = Controls {
        position: 0.3,
        size: 0.5,
        pitch: 0.0,
        density: 0.25,
        texture: 0.5,
        stereo_spread: 0.5,
        feedback: 0.0,
        reverb: 0.0,
        freeze: false,
    };
    changes(&mut controls);
    controls
}

fn largest_difference(port: &(Vec<f32>, Vec<f32>), upstream: &(Vec<f32>, Vec<f32>)) -> f32 {
    let loudest = peak(&upstream.0).max(peak(&upstream.1));
    assert!(loudest > 0.05, "the upstream loop is heard: {loudest}");
    port.0
        .iter()
        .zip(&upstream.0)
        .chain(port.1.iter().zip(&upstream.1))
        .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()))
        / loudest
}

fn cases() -> [Case; 6] {
    [
        Case { controls: controls(|_| {}), freeze_between: None },
        Case {
            controls: controls(|c| {
                c.density = 0.85;
                c.texture = 0.3;
                c.pitch = 7.0;
                c.stereo_spread = 1.0;
                c.size = 0.2;
            }),
            freeze_between: None,
        },
        Case {
            controls: controls(|c| {
                c.density = 0.05;
                c.texture = 0.9;
                c.pitch = -12.0;
                c.size = 0.9;
                c.position = 0.8;
            }),
            freeze_between: None,
        },
        Case {
            controls: controls(|c| {
                c.density = 0.7;
                c.feedback = 0.7;
                c.pitch = 12.0;
                c.size = 0.4;
                c.texture = 0.1;
            }),
            freeze_between: None,
        },
        Case {
            controls: controls(|c| {
                c.density = 0.3;
                c.feedback = 0.5;
                c.size = 1.0;
                c.position = 1.0;
            }),
            freeze_between: Some((38_400, 64_000)),
        },
        Case {
            controls: controls(|c| {
                c.density = 0.95;
                c.reverb = 0.8;
                c.pitch = 24.0;
                c.size = 0.0;
                c.position = 0.0;
                c.texture = 0.0;
            }),
            freeze_between: None,
        },
    ]
}

#[test]
fn the_port_follows_the_upstream_loop_sample_for_sample() {
    let input = quantised(&music(3 * UPSTREAM_FS, 32_000.0));
    for case in cases() {
        let port = port_output(&case, &input, &upstream_blocks(input.len()));
        let upstream = upstream_output(&case, &input, Format::ThirtyTwoBit);
        let difference = largest_difference(&port, &upstream);
        assert!(difference < 5.0e-4, "{case:?}: {difference}");
    }
}

fn loudness_envelope(signal: &[f32]) -> Vec<f32> {
    signal.chunks(UPSTREAM_FS / 2).map(|window| db(rms(window))).collect()
}

fn db(level: f32) -> f32 {
    20.0 * math::log10(level.max(1.0e-6))
}

#[test]
fn in_the_engine_s_sub_blocks_the_port_sounds_as_the_upstream_loop_does() {
    let input = quantised(&music(3 * UPSTREAM_FS, 32_000.0));
    for case in cases() {
        let port = port_output(&case, &input, &engine_blocks(input.len()));
        let upstream = upstream_output(&case, &input, Format::ThirtyTwoBit);
        for (ours, theirs) in [(&port.0, &upstream.0), (&port.1, &upstream.1)] {
            let overall = db(rms(ours)) - db(rms(theirs));
            assert!(overall.abs() < 0.5, "{case:?}: {overall} dB overall");
            let apart = loudness_envelope(ours)
                .iter()
                .zip(loudness_envelope(theirs))
                .fold(0.0_f32, |most, (ours, theirs)| most.max((ours - theirs).abs()));
            assert!(apart < 2.0, "{case:?}: {apart} dB in a half second");
        }
    }
}

#[test]
fn the_lossy_reverb_memory_upstream_used_only_adds_its_quantisation() {
    let input = quantised(&music(3 * UPSTREAM_FS, 32_000.0));
    let case = Case {
        controls: controls(|c| {
            c.reverb = 1.0;
            c.density = 0.8;
        }),
        freeze_between: None,
    };
    let exact = upstream_output(&case, &input, Format::ThirtyTwoBit);
    let lossy = upstream_output(&case, &input, Format::TwelveBit);
    let port = port_output(&case, &input, &upstream_blocks(input.len()));
    let ours = largest_difference(&port, &exact);
    let theirs = largest_difference(&lossy, &exact);
    assert!(ours < 5.0e-4, "{ours}");
    assert!(theirs < 1.0e-2, "{theirs}");
}

fn dc_controls(size: f32) -> Controls {
    controls(|c| {
        c.size = size;
        c.position = 0.0;
        c.texture = 0.0;
        c.stereo_spread = 0.0;
        c.density = params::upstream_density(0.499);
    })
}

fn grain_lengths(rate: Rate, size: f32) -> Vec<usize> {
    let mut processor = Processor::new(rate, Normalization::InPhaseAtUnison);
    let controls = dc_controls(size);
    let second = math::to_usize(rate.sample_rate);
    let mut runs = Vec::new();
    let mut run = 0;
    for frame in (0..5 * second).step_by(16) {
        let (mut left, mut right) = ([0.5; 16], [0.5; 16]);
        processor.process(&controls, &mut left, &mut right);
        for x in left {
            if x.abs() > 1.0e-6 {
                run += 1;
            } else if run > 0 {
                if frame > 2 * second {
                    runs.push(run);
                }
                run = 0;
            }
        }
    }
    runs
}

fn median(mut values: Vec<usize>) -> usize {
    values.sort_unstable();
    values[values.len() / 2]
}

#[test]
fn size_sets_how_long_each_grain_lasts_in_seconds_at_both_rates() {
    let mut previous = 0.0;
    for (size, upstream_frames) in
        [(0.0, 1_024.0), (0.25, 2_048.0), (0.5, 4_096.0), (0.75, 8_192.0)]
    {
        let ours = math::from_usize(median(grain_lengths(Rate::OURS, size))) / RATE;
        let theirs = math::from_usize(median(grain_lengths(UPSTREAM, size))) / 32_000.0;
        let expected = upstream_frames / 32_000.0;
        assert!((ours / expected - 1.0).abs() < 0.01, "size {size}: {ours} s for {expected} s");
        assert!((ours / theirs - 1.0).abs() < 0.002, "size {size}: {ours} s against {theirs} s");
        assert!(ours > previous * 1.9, "size {size}: {ours} s after {previous} s");
        previous = ours;
    }
}

fn mean_sounding_grains(knob: f32) -> f32 {
    let mut processor = Processor::new(Rate::OURS, Normalization::InPhaseAtUnison);
    let controls = controls(|c| {
        c.size = 0.3;
        c.density = params::upstream_density(knob);
    });
    let input = music(4 * FS, RATE);
    let mut counted = 0;
    let mut blocks = 0;
    for (index, chunk) in input.chunks(16).enumerate() {
        let (mut left, mut right) = (chunk.to_vec(), chunk.to_vec());
        processor.process(&controls, &mut left, &mut right);
        if index * 16 > FS {
            counted += processor.sounding_grains();
            blocks += 1;
        }
    }
    math::from_usize(counted) / math::from_usize(blocks)
}

#[test]
fn density_adds_grains_away_from_the_centre_on_both_sides() {
    let regular = [0.49, 0.4, 0.25, 0.0].map(mean_sounding_grains);
    let random = [0.51, 0.6, 0.75, 1.0].map(mean_sounding_grains);
    for counts in [regular, random] {
        assert!(counts[0] >= 0.5, "the centre still plays grains: {counts:?}");
        assert!(counts.windows(2).all(|pair| pair[1] > pair[0] * 1.3), "{counts:?}");
        assert!(counts[3] > 20.0, "the far ends make a dense cloud: {counts:?}");
    }
}

fn onsets(knob: f32) -> Vec<usize> {
    let mut processor = Processor::new(Rate::OURS, Normalization::InPhaseAtUnison);
    let controls = controls(|c| {
        c.size = 0.0;
        c.texture = 0.0;
        c.position = 0.0;
        c.density = params::upstream_density(knob);
    });
    let mut starts = Vec::new();
    let mut sounding = false;
    for frame in (0..4 * FS).step_by(16) {
        let (mut left, mut right) = ([0.5; 16], [0.5; 16]);
        processor.process(&controls, &mut left, &mut right);
        for (offset, x) in left.iter().enumerate() {
            let now = x.abs() > 1.0e-6;
            if now && !sounding && frame > FS {
                starts.push(frame + offset);
            }
            sounding = now;
        }
    }
    starts
}

#[test]
fn left_of_centre_grains_come_evenly_and_right_of_centre_at_random() {
    let gaps =
        |starts: Vec<usize>| -> Vec<usize> { starts.windows(2).map(|w| w[1] - w[0]).collect() };
    let regular = gaps(onsets(0.49));
    let random = gaps(onsets(0.51));
    assert!(regular.len() > 20 && random.len() > 20, "{} {}", regular.len(), random.len());
    let spread = |gaps: &[usize]| {
        let low = gaps.iter().min().copied().unwrap_or(0);
        let high = gaps.iter().max().copied().unwrap_or(0);
        math::from_usize(high) / math::from_usize(low.max(1))
    };
    assert!(spread(&regular) < 1.05, "regular gaps: {regular:?}");
    assert!(spread(&random) > 2.0, "random gaps: {random:?}");
}

fn pitch_value(semitones: f32) -> f32 {
    (semitones + 24.0) / 48.0
}

fn centre_of_band(signal: &[f32], centre_hz: f32) -> f32 {
    let points: Vec<(f32, f32)> = (0..=120)
        .map(|step| centre_hz * (1.0 + (math::from_usize(step) - 60.0) / 1200.0))
        .map(|hz| (hz, amplitude(signal, hz, RATE).powi(2)))
        .collect();
    let power: f32 = points.iter().map(|point| point.1).sum();
    points.iter().map(|(hz, p)| hz * p).sum::<f32>() / power
}

#[test]
fn pitch_transposes_the_grains_by_its_semitones() {
    for semitones in [-24.0, -12.0, -5.0, 0.0, 7.0, 12.0, 24.0] {
        let mut rig = Rig::with(&[
            ("pitch", pitch_value(semitones)),
            ("reverb", 0.0),
            ("spread", 0.0),
            ("density", 0.9),
            ("size", 0.8),
        ]);
        let (left, _) = rig.mono(&sine(440.0, 6 * FS, RATE, 0.3));
        let heard = &left[2 * FS..];
        let expected = 440.0 * math::exp2(semitones / 12.0);
        let found = centre_of_band(heard, expected);
        let cents = 1200.0 * math::log2(found / expected);
        assert!(cents.abs() < 10.0, "{semitones}: {found} Hz for {expected} Hz");
        let at_pitch = amplitude(heard, expected, RATE);
        assert!(at_pitch > 0.03, "{semitones}: {at_pitch}");
        if semitones != 0.0 {
            let original = amplitude(heard, 440.0, RATE);
            assert!(original < 0.1 * at_pitch, "{semitones}: 440 Hz remains");
        }
    }
}

#[test]
fn every_pitch_step_is_a_whole_semitone() {
    for step in 0..49_u16 {
        let value = f32::from(step) / 48.0;
        let mut values: Vec<f32> = Grain::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        values[4] = value;
        let controls = params::read(&values).expect("controls");
        assert_eq!(controls.pitch, f32::from(step) - 24.0);
    }
}

#[test]
fn freeze_stops_recording_and_unfreezing_resumes_it() {
    let mut rig = Rig::with(&[("position", 0.0), ("size", 0.3), ("reverb", 0.0)]);
    rig.mono(&sine(300.0, 2 * FS, RATE, 0.3));
    rig.set("freeze", 1.0);
    let (frozen, _) = rig.mono(&sine(1_000.0, 2 * FS, RATE, 0.3));
    let frozen = &frozen[FS..];
    assert!(amplitude(frozen, 300.0, RATE) > 10.0 * amplitude(frozen, 1_000.0, RATE));
    assert!(rms(frozen) > 0.05);
    rig.set("freeze", 0.0);
    let (resumed, _) = rig.mono(&sine(1_000.0, 2 * FS, RATE, 0.3));
    let resumed = &resumed[FS..];
    assert!(amplitude(resumed, 1_000.0, RATE) > 10.0 * amplitude(resumed, 300.0, RATE));
}

#[test]
fn a_frozen_cloud_plays_on_while_the_song_plays() {
    let mut rig = Rig::with(&[("reverb", 0.0)]);
    rig.mono(&music(2 * FS, RATE));
    rig.set("freeze", 1.0);
    let (left, right) = rig.silence(10 * FS);
    assert!(rms(&left[9 * FS..]).min(rms(&right[9 * FS..])) > 0.02);
    assert_eq!(rig.status, Status::Active);
}

#[test]
fn once_the_song_stops_a_frozen_cloud_fades_and_ends_when_it_said() {
    for (feedback, reverb) in [(0.0, 0.0), (1.0, 1.0)] {
        let mut rig = Rig::with(&[("feedback", feedback), ("reverb", reverb)]);
        rig.mono(&music(2 * FS, RATE));
        rig.set("freeze", 1.0);
        rig.silence(FS);
        rig.playing = false;
        let (left, _) = rig.silence(16);
        assert!(peak(&left) > 0.0);
        let Status::Tail(announced) = rig.status else { panic!("a tail, not {:?}", rig.status) };
        let announced = usize::try_from(announced).expect("frames");
        let (held, _) = rig.silence(FS);
        assert!(rms(&held) > 0.02, "it keeps playing for a while after the stop");
        let mut waited = FS + 16;
        let mut last = 1.0;
        while rig.status != Status::Silent {
            let (left, right) = rig.silence(4_800);
            last = peak(&left).max(peak(&right));
            waited += 4_800;
            assert!(waited <= announced + 4_800, "{waited} > {announced}");
        }
        assert!(last < 0.05, "it fades rather than stops: {last}");
        assert!(waited * 10 >= announced * 9, "it ended near its word: {waited} of {announced}");
        let (left, right) = rig.silence(4_800);
        assert_eq!(peak(&left).max(peak(&right)), 0.0);
    }
}

#[test]
fn an_unfrozen_cloud_announces_a_tail_and_ends_within_it() {
    for reverb in [0.0, 0.5] {
        let mut rig = Rig::with(&[("reverb", reverb)]);
        rig.mono(&music(FS, RATE));
        rig.silence(16);
        let Status::Tail(announced) = rig.status else { panic!("a tail, not {:?}", rig.status) };
        let announced = usize::try_from(announced).expect("frames");
        let mut waited = 16;
        let mut last = 1.0;
        while rig.status != Status::Silent {
            let (left, right) = rig.silence(4_800);
            last = peak(&left).max(peak(&right));
            waited += 4_800;
            assert!(waited <= announced + 4_800, "reverb {reverb}: {waited} > {announced}");
        }
        assert!(last < 1.0e-4, "reverb {reverb}: ended while heard, {last}");
        assert!(waited * 4 >= announced, "reverb {reverb}: {waited} far under {announced}");
    }
}

#[test]
fn silence_in_gives_silence_out() {
    let mut rig = Rig::with(&[]);
    let (left, right) = rig.silence(FS);
    assert_eq!(peak(&left).max(peak(&right)), 0.0);
    assert_eq!(rig.status, Status::Silent);
}

#[test]
fn the_same_input_gives_the_same_cloud() {
    let input = music(2 * FS, RATE);
    let changes = [("density", 0.8), ("spread", 1.0), ("feedback", 0.4)];
    let mut one = Rig::with(&changes);
    let mut other = Rig::with(&changes);
    let first = one.mono(&input);
    assert_eq!(first, other.mono(&input));
    one.effect.reset();
    assert_eq!(one.mono(&input), first);
}

#[test]
fn a_reset_forgets_the_recording() {
    let input = music(FS, RATE);
    let mut fresh = Rig::with(&[]);
    let first = fresh.mono(&input);
    let mut used = Rig::with(&[]);
    used.mono(&noise(2 * FS, 9, 0.5));
    used.set("freeze", 1.0);
    used.effect.reset();
    let (left, right) = used.silence(FS);
    assert_eq!(peak(&left).max(peak(&right)), 0.0);
    assert_eq!(used.status, Status::Silent);
    used.set("freeze", 0.0);
    assert_eq!(used.mono(&input), first);
}

fn balance_swing_db(spread: f32) -> f32 {
    let mut rig =
        Rig::with(&[("spread", spread), ("reverb", 0.0), ("density", 0.55), ("size", 0.0)]);
    let (left, right) = rig.mono(&noise(4 * FS, 5, 0.3));
    let balances: Vec<f32> = left[FS..]
        .chunks(480)
        .zip(right[FS..].chunks(480))
        .filter(|(l, r)| rms(l).min(rms(r)) > 1.0e-3)
        .map(|(l, r)| 20.0 * (rms(l) / rms(r)).log10())
        .collect();
    let mean = balances.iter().sum::<f32>() / math::from_usize(balances.len());
    let variance = balances.iter().map(|b| (b - mean) * (b - mean)).sum::<f32>()
        / math::from_usize(balances.len());
    variance.sqrt()
}

#[test]
fn spread_scatters_grains_between_the_sides() {
    let centred = balance_swing_db(0.0);
    let scattered = balance_swing_db(1.0);
    assert!(centred < 0.01, "{centred}");
    assert!(scattered > 3.0, "{scattered}");
}

#[test]
fn the_wet_cloud_sits_near_the_level_of_the_dry_sound() {
    let level = |input: &[f32], density: f32, semitones: f32| {
        let mut rig = Rig::with(&[("density", density), ("pitch", pitch_value(semitones))]);
        let (left, right) = rig.mono(input);
        let wet = rms(&left[FS..]).max(rms(&right[FS..]));
        20.0 * (wet / rms(&input[FS..])).log10()
    };
    for input in [music(4 * FS, RATE), noise(4 * FS, 3, 0.3)] {
        for density in [0.0, 0.1, 0.25, 0.4, 0.49, 0.51, 0.6, 0.75, 0.9, 1.0] {
            let db = level(&input, density, 0.0);
            assert!((-6.0..3.0).contains(&db), "density {density}: {db} dB");
        }
        for density in [0.6, 0.8, 1.0] {
            for semitones in [-12.0, 7.0, 12.0] {
                let db = level(&input, density, semitones);
                assert!((-6.0..3.0).contains(&db), "density {density}, {semitones}: {db} dB");
            }
        }
    }
}

#[test]
fn stays_finite_and_within_full_scale_at_every_corner() {
    let input = noise(4_800, 2, 0.8);
    for corner in 0..1_u32 << Grain::DESCRIPTOR.params.len() {
        let mut rig = Rig::with(&[]);
        for (index, value) in rig.params.iter_mut().enumerate() {
            *value = if corner >> index & 1 == 1 { 1.0 } else { 0.0 };
        }
        let (left, right) = rig.mono(&input);
        let (tail_l, tail_r) = rig.silence(9_600);
        let all = left.iter().chain(&right).chain(&tail_l).chain(&tail_r);
        assert!(all.clone().all(|x| x.is_finite() && x.abs() <= 1.0), "{:?}", rig.params);
    }
}

#[test]
fn feedback_at_full_with_shifted_grains_stays_bounded_for_thirty_seconds() {
    for semitones in [24.0, 12.0, -24.0] {
        let mut rig = Rig::with(&[
            ("feedback", 1.0),
            ("pitch", pitch_value(semitones)),
            ("density", 1.0),
            ("size", 0.0),
            ("texture", 1.0),
            ("reverb", 1.0),
        ]);
        let (left, right) = rig.mono(&music(FS, RATE));
        let mut loudest = peak(&left).max(peak(&right));
        for _ in 0..29 {
            let (left, right) = rig.silence(FS);
            assert!(left.iter().chain(&right).all(|x| x.is_finite()), "{semitones}");
            loudest = loudest.max(peak(&left)).max(peak(&right));
        }
        assert!(loudest <= 1.0, "{semitones}: {loudest}");
    }
}

fn decay_seconds(rate: Rate, time: f32) -> f32 {
    let mut reverb = Reverb::new(rate);
    let settings = ReverbSettings {
        amount: 1.0,
        input_gain: 0.2,
        time,
        diffusion: 0.7,
        lp: rate.per_sample(0.8),
    };
    let frames = math::to_usize(rate.sample_rate * 6.0);
    let window = math::to_usize(rate.sample_rate / 100.0);
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    left[0] = 1.0;
    for (l, r) in left.chunks_mut(16).zip(right.chunks_mut(16)) {
        reverb.process(&settings, l, r);
    }
    let levels: Vec<f32> = left.chunks(window).map(rms).collect();
    let loudest = levels.iter().copied().fold(0.0, f32::max);
    let last_loud = levels.iter().rposition(|level| *level > loudest * 0.001).unwrap_or(0);
    math::from_usize(last_loud * window) / rate.sample_rate
}

#[test]
fn the_reverb_rings_as_long_in_seconds_at_both_rates() {
    for time in [0.5, 0.8, 0.95] {
        let ours = decay_seconds(Rate::OURS, time);
        let theirs = decay_seconds(UPSTREAM, time);
        assert!(ours > 0.2, "{time}: {ours}");
        assert!((ours / theirs - 1.0).abs() < 0.05, "{time}: {ours} s against {theirs} s");
    }
}

struct Fall {
    ended_at: Option<usize>,
    subnormals: usize,
}

fn struck_until_exact_silence(mut ring: impl FnMut(&mut [f32], &mut [f32])) -> Fall {
    let mut fall = Fall { ended_at: None, subnormals: 0 };
    let mut silent_frames = 0;
    for frame in (0..120 * FS).step_by(16) {
        let (mut left, mut right) = ([0.0; 16], [0.0; 16]);
        if frame == 0 {
            (left[0], right[0]) = (1.0, 0.5);
        }
        ring(&mut left, &mut right);
        fall.subnormals += left.iter().chain(&right).filter(|x| x.is_subnormal()).count();
        silent_frames = if left.iter().chain(&right).all(|x| x.to_bits() == 0) {
            silent_frames + 16
        } else {
            0
        };
        if silent_frames >= FS {
            fall.ended_at = Some(frame);
            return fall;
        }
    }
    fall
}

#[test]
fn the_reverb_and_the_diffuser_fall_to_exact_silence_without_subnormals() {
    let mut reverb = Reverb::new(Rate::OURS);
    let settings = ReverbSettings {
        amount: 1.0,
        input_gain: 0.2,
        time: 0.8,
        diffusion: 0.7,
        lp: Rate::OURS.per_sample(0.8),
    };
    let mut diffuser = crate::fx::Diffuser::new(Rate::OURS);
    diffuser.set_amount(1.0);
    let falls = [
        (
            "reverb",
            struck_until_exact_silence(|left, right| reverb.process(&settings, left, right)),
        ),
        ("diffuser", struck_until_exact_silence(|left, right| diffuser.process(left, right))),
    ];
    for (name, fall) in falls {
        assert!(fall.ended_at.is_some(), "the {name} never falls silent");
        assert_eq!(fall.subnormals, 0, "the {name} passes through subnormals");
    }
}
