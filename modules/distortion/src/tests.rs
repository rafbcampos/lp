extern crate std;

use std::collections::BTreeMap;
use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::{Block, Effect, Init, ParamBlock, ParamId, Status, Stereo, StoredValues};

use super::Distortion;
use crate::crush::fewer_bits;
use crate::overdrive::{Clipper, Gains};
use crate::params::Shape;
use crate::reference::Warps;
use crate::shaper::{INPUT_LEVEL_AT_NOON, Shaper, fold_parameter};

const FS: f32 = 48_000.0;
const SECOND: usize = 48_000;
const OVERDRIVE: f32 = 0.0;
const FOLD: f32 = 1.0 / 3.0;
const RATE: f32 = 2.0 / 3.0;
const BITS: f32 = 1.0;
const TYPES: [f32; 4] = [OVERDRIVE, FOLD, RATE, BITS];

struct Rig {
    effect: Distortion,
    params: Vec<f32>,
    status: Status,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Distortion::build(&Init::at(FS)),
            params: Distortion::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Distortion::DESCRIPTOR.params.iter().position(|param| param.help == help);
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
                    0.12 * swell * (2.0 * (turns - math::floor(turns)) - 1.0)
                })
                .sum()
        })
        .collect()
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Distortion::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Distortion::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Type", "Amount", "Tone", "Output"]);
    let kinds = Distortion::DESCRIPTOR.params.iter().find(|param| param.help == "type");
    assert_eq!(kinds.map(|param| param.labels), Some(&["Overdrive", "Fold", "Rate", "Bits"][..]));
}

#[test]
fn the_overdrive_clips_exactly_as_the_crate_does_one_sample_at_a_time() {
    let mut upstream = mi_plaits_dsp::fx::overdrive::Overdrive::new();
    let mut clipper = Clipper::default();
    let input = noise(4_800, 21, 3.0);
    for (block, samples) in input.chunks(16).enumerate() {
        let drive = 0.45 + 0.55 * math::from_usize(block % 7) / 6.0;
        let gains = Gains::at(drive);
        for x in samples {
            let mut sample = [*x];
            upstream.process(drive, &mut sample);
            assert_eq!(clipper.process(gains, *x).to_bits(), sample[0].to_bits(), "{drive}");
        }
    }
}

#[test]
fn the_fold_port_follows_the_upstream_loop_sample_for_sample() {
    let input: Vec<f32> = music(SECOND)
        .iter()
        .zip(sine(2.0, 1.0, SECOND))
        .map(|(x, s)| x * (1.0 + 4.0 * s.abs()))
        .collect();
    for amount in [0.0, 0.3, 0.7, 1.0] {
        let mut shaper = Shaper::default();
        shaper.clear(Shape::Fold);
        let (mut left, mut right) = (input.clone(), input.clone());
        let mut lengths = (1..=16).cycle();
        let mut done = 0;
        while done < left.len() {
            let frames = lengths.next().unwrap_or(16).min(left.len() - done);
            shaper.shape(
                Shape::Fold,
                (amount, amount),
                &mut left[done..done + frames],
                &mut right[done..done + frames],
            );
            done += frames;
        }
        let upstream_of = |input: &[f32]| -> Vec<f32> {
            let mut warps = Warps::init();
            input
                .chunks(96)
                .flat_map(|block| warps.process(INPUT_LEVEL_AT_NOON, fold_parameter(amount), block))
                .collect()
        };
        let upstream = upstream_of(&input);
        let resting = upstream_of(&vec![0.0; 960])[959];
        let settled = 960..SECOND;
        let loudest = peak(&upstream[settled.clone()]);
        let differs = left[settled.clone()]
            .iter()
            .zip(&upstream[settled])
            .fold(0.0_f32, |most, (ours, theirs)| most.max((ours + theirs - resting).abs()));
        assert!(loudest > 0.05, "{amount} is heard");
        assert!(differs <= 1.0e-4 * loudest, "{amount}: {differs} of {loudest}");
        assert_eq!(left, right);
    }
}

fn inharmonic_db(signal: &[f32], hz: f32) -> f32 {
    let window = &signal[..8_192];
    let near_harmonic = |at: f32| {
        let ratio = at / hz;
        (ratio - math::floor(ratio + 0.5)).abs() * hz < 120.0
    };
    let power = |at: f32| math::exp(level_at(window, at) * core::f32::consts::LN_10 / 10.0);
    let stray: f32 = (1..512)
        .map(|bin| math::from_usize(bin) * FS / 1_024.0)
        .filter(|at| !near_harmonic(*at))
        .map(power)
        .sum();
    10.0 * math::log10(stray.max(1.0e-20)) - level_at(window, hz)
}

fn settled(changes: &[(&str, f32)], input: &[f32]) -> Vec<f32> {
    Rig::with(changes).mono(input)[SECOND / 2..].to_vec()
}

#[test]
fn every_type_keeps_the_level_within_three_decibels_across_the_amount() {
    let input = music(2 * SECOND);
    let dry = db(rms(&input[SECOND / 2..]));
    for kind in TYPES {
        for step in 0..=10 {
            let amount = math::from_usize(step) / 10.0;
            let level =
                db(rms(&settled(&[("type", kind), ("amount", amount), ("tone", 1.0)], &input)));
            assert!(
                (level - dry).abs() < 3.0,
                "type {kind} amount {amount}: {level} against {dry}"
            );
        }
    }
}

fn harmonic(changes: &[(&str, f32)], number: f32) -> f32 {
    let out = settled(changes, &sine(220.0, 0.1, SECOND));
    level_at(&out, 220.0 * number) - level_at(&out, 220.0)
}

#[test]
fn more_overdrive_brings_up_the_odd_harmonics() {
    let thirds: Vec<f32> = [0.0, 0.3, 0.6, 1.0]
        .map(|amount| harmonic(&[("type", OVERDRIVE), ("amount", amount), ("tone", 1.0)], 3.0))
        .to_vec();
    assert!(thirds.windows(2).all(|pair| pair[1] > pair[0] + 3.0), "{thirds:?}");
    assert!(thirds[0] < -40.0 && thirds[3] > -15.0, "{thirds:?}");
}

#[test]
fn folding_moves_the_energy_from_the_note_to_high_harmonics() {
    let high = |amount| {
        let out = settled(
            &[("type", FOLD), ("amount", amount), ("tone", 1.0)],
            &sine(220.0, 0.3, SECOND),
        );
        let upper: f32 = (5..=15)
            .map(|number| {
                math::exp(
                    level_at(&out, 220.0 * math::from_usize(number)) / 10.0
                        * core::f32::consts::LN_10,
                )
            })
            .sum();
        10.0 * math::log10(upper) - level_at(&out, 220.0)
    };
    let (gentle, deep) = (high(0.0), high(0.8));
    assert!(deep > gentle + 15.0 && deep > -6.0, "{gentle} {deep}");
}

#[test]
fn rate_lowers_the_sample_rate_and_bits_the_resolution_each_on_its_own() {
    let image = |kind, amount| {
        level_at(
            &settled(
                &[("type", kind), ("amount", amount), ("tone", 1.0)],
                &sine(1_000.0, 0.3, SECOND),
            ),
            2_000.0,
        )
    };
    assert!(image(RATE, 0.0) < -80.0 && image(RATE, 1.0) > -40.0);
    assert!(image(BITS, 1.0) < -80.0, "bits leave the sample rate alone: {}", image(BITS, 1.0));
    let error = |kind, amount| {
        let tone = sine(200.0, 0.3, SECOND);
        let out = settled(&[("type", kind), ("amount", amount), ("tone", 1.0)], &tone);
        let error: Vec<f32> = out.iter().zip(&tone[SECOND / 2..]).map(|(o, x)| o - x).collect();
        db(rms(&error)) - db(rms(&tone))
    };
    assert!(
        error(BITS, 1.0) > error(BITS, 0.0) + 15.0,
        "{} {}",
        error(BITS, 0.0),
        error(BITS, 1.0)
    );
    let tone = sine(200.0, 0.3, SECOND);
    let truncated = |steps| {
        let crushed: Vec<f32> = tone.iter().map(|x| fewer_bits(*x, steps)).collect();
        rms(&crushed.iter().zip(&tone).map(|(c, x)| c - x).collect::<Vec<f32>>())
    };
    assert!(truncated(2.0) > 4.0 * truncated(32.0) && truncated(32.0) > 0.0);
}

#[test]
fn the_bit_reduction_never_exceeds_the_sound_it_is_given() {
    for amount in [0.0, 0.25, 0.5, 0.75, 1.0] {
        for level in [0.99, 0.5, 0.05] {
            let input: Vec<f32> = music(SECOND).iter().map(|x| x / 0.45 * level).collect();
            let left = bits_of(&input, amount);
            let within =
                left.iter().zip(&input).all(|(out, x)| out.abs() <= x.abs() && out * x >= 0.0);
            assert!(within, "{amount} at {level}");
        }
    }
    for x in [0.999_f32, -0.73, 0.5, 1.0e-30, 3.0] {
        for steps in [1.0, 1.7, 2.0, 8.0, 256.0] {
            let crushed = fewer_bits(x, steps);
            assert!(crushed.abs() <= x.abs() && crushed * x >= 0.0, "{x} {steps}: {crushed}");
        }
    }
}

#[test]
fn rate_and_bits_move_the_level_smoothly_along_the_amount() {
    let input = music(2 * SECOND);
    for kind in [RATE, BITS] {
        let levels: Vec<f32> = (0..=40)
            .map(|step| {
                db(rms(&settled(
                    &[("type", kind), ("amount", math::from_usize(step) / 40.0), ("tone", 1.0)],
                    &input,
                )))
            })
            .collect();
        let smooth = levels.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.75);
        assert!(smooth, "type {kind}: {levels:?}");
    }
}

#[test]
fn rate_and_bits_keep_quiet_notes_alive_at_the_top() {
    for kind in [RATE, BITS] {
        for level in [1.0e-2, 1.0e-3] {
            let out = settled(
                &[("type", kind), ("amount", 1.0), ("tone", 1.0)],
                &sine(300.0, level, SECOND),
            );
            let heard = level_at(&out, 300.0);
            assert!((heard - db(level)).abs() < 3.0, "type {kind} {level}: {heard} dB");
        }
    }
}

fn bits_of(input: &[f32], amount: f32) -> Vec<f32> {
    let mut shaper = Shaper::default();
    shaper.clear(Shape::Bits);
    let (mut left, mut right) = (input.to_vec(), input.to_vec());
    for (l, r) in left.chunks_mut(16).zip(right.chunks_mut(16)) {
        shaper.process(Shape::Bits, (amount, amount), l, r);
    }
    left
}

#[test]
fn bits_act_along_the_whole_amount_at_the_levels_tracks_have() {
    for (name, take) in lp_dsp::program::all() {
        let grit: Vec<f32> = (0..=10)
            .map(|step| {
                residual_db(&take.samples, &bits_of(&take.samples, math::from_usize(step) / 10.0))
            })
            .collect();
        assert!(grit[1] > -42.0 && grit[10] > -22.0, "{name}: {grit:?}");
        let growing = grit.windows(2).all(|pair| pair[1] > pair[0] + 1.0);
        assert!(growing, "{name}: every tenth of the knob adds grit, {grit:?}");
    }
}

fn folded(hz: f32) -> f32 {
    let nyquist = FS / 2.0;
    if hz > nyquist { FS - hz } else { hz }
}

#[test]
fn rate_acts_along_the_whole_amount_at_the_levels_tracks_have() {
    let tone_hz = 500.0;
    for step in 0..=10 {
        let amount = math::from_usize(step) / 10.0;
        let out = settled(
            &[("type", RATE), ("amount", amount), ("tone", 1.0)],
            &sine(tone_hz, 0.1, SECOND),
        );
        let image = folded(crate::shaper::rate_of(amount) * FS - tone_hz);
        let heard = level_at(&out, image) - level_at(&out, tone_hz);
        assert!(heard > -40.0, "{amount}: the image at {image} Hz is {heard} dB");
    }
    for (name, take) in lp_dsp::program::all() {
        let at = |amount: f32| {
            Rig::with(&[("type", RATE), ("amount", amount), ("tone", 1.0)]).mono(&take.samples)
        };
        let distortion = residual_db(&at(0.0), &at(0.2));
        assert!(distortion > -40.0, "{name}: {distortion} dB by a fifth of the knob");
    }
}

#[test]
fn harmonics_above_hearing_do_not_fold_back_in_overdrive_and_fold() {
    for (kind, amount) in [(OVERDRIVE, 1.0), (OVERDRIVE, 0.5), (FOLD, 0.3), (FOLD, 1.0)] {
        let out = settled(
            &[("type", kind), ("amount", amount), ("tone", 1.0)],
            &sine(5_117.0, 0.3, SECOND),
        );
        let stray = inharmonic_db(&out, 5_117.0);
        assert!(stray < -30.0, "type {kind} amount {amount}: {stray}");
    }
}

#[test]
fn tone_cuts_highs_and_output_is_in_decibels() {
    let level = |help, value, hz| {
        level_at(
            &settled(&[("type", RATE), ("amount", 0.0), (help, value)], &sine(hz, 0.1, SECOND)),
            hz,
        )
    };
    assert!(level("tone", 0.0, 6_000.0) < level("tone", 1.0, 6_000.0) - 20.0);
    let step = level("output", 1.0, 500.0) - level("output", 2.0 / 3.0, 500.0);
    assert!((step - 12.0).abs() < 0.2, "{step}");
}

#[test]
fn silence_in_gives_silence_out() {
    for kind in TYPES {
        let mut rig = Rig::with(&[("type", kind), ("amount", 1.0)]);
        let out = rig.mono(&vec![0.0; SECOND]);
        assert_eq!(peak(&out), 0.0);
        assert_eq!(rig.status, Status::Silent);
    }
}

#[test]
fn ends_in_exact_silence_on_time_and_a_reset_forgets_everything() {
    for kind in TYPES {
        let mut rig = Rig::with(&[("type", kind), ("amount", 1.0)]);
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
    assert_eq!(
        Rig::with(&[("type", FOLD)]).mono(&input),
        Rig::with(&[("type", FOLD)]).mono(&input)
    );
}

#[test]
fn changing_the_type_while_sounding_does_not_click() {
    let steepest =
        |signal: &[f32]| signal.windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0, f32::max);
    let input = sine(110.0, 0.3, SECOND);
    for (from, to) in [(OVERDRIVE, FOLD), (FOLD, RATE), (RATE, BITS), (BITS, OVERDRIVE)] {
        let mut rig = Rig::with(&[("type", from), ("amount", 0.5)]);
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
    let mut random = Noise::new(13);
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
        assert!(peak(&left).max(peak(&right)) < 8.0, "{:?}: {}", rig.params, peak(&left));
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
fn a_first_version_distortion_opens_with_its_type_amount_tone_and_level_carried_over() {
    let first = [(0, 0.5), (1, 0.55), (2, 0.75), (3, 0.55), (4, 0.2), (5, 0.5)];
    let mut stored = Values(first.into_iter().collect());
    assert_eq!(Distortion::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
    assert_eq!(stored.0, [(0, FOLD), (1, 0.55), (2, 0.75), (3, 0.55)].into_iter().collect());
    let mut defaults = Values(BTreeMap::new());
    assert_eq!(Distortion::DESCRIPTOR.migrate(1, &mut defaults), Ok(()));
    assert_eq!(defaults.0, [(3, 0.6)].into_iter().collect());
}

fn residual_db(clean: &[f32], driven: &[f32]) -> f32 {
    let along: f32 = clean.iter().zip(driven).map(|(c, d)| c * d).sum();
    let power: f32 = clean.iter().map(|c| c * c).sum();
    let scale = along / power.max(1.0e-20);
    let left: f32 = clean.iter().zip(driven).map(|(c, d)| (d - scale * c).powi(2)).sum();
    10.0 * math::log10((left / (scale * scale * power).max(1.0e-20)).max(1.0e-20))
}

#[test]
fn overdrive_acts_along_the_whole_amount_at_the_levels_tracks_have_without_a_jump_in_loudness() {
    let at = |take: &lp_dsp::program::Take, amount: f32| {
        Rig::with(&[("type", OVERDRIVE), ("amount", amount), ("tone", 1.0)]).mono(&take.samples)
    };
    for (name, take) in lp_dsp::program::all() {
        let dry = take.loudness_db(&take.samples);
        let clean = at(&take, 0.0);
        let steps: Vec<(f32, f32)> = (1..=10)
            .map(|step| {
                let out = at(&take, math::from_usize(step) / 10.0);
                (residual_db(&clean, &out), take.loudness_db(&out) - dry)
            })
            .collect();
        let (distortion, loudness): (Vec<f32>, Vec<f32>) = steps.into_iter().unzip();
        assert!(distortion[2] > -40.0 && distortion[9] > -12.0, "{name}: {distortion:?}");
        let growing = distortion.windows(2).all(|pair| pair[1] > pair[0] + 0.5);
        assert!(growing, "{name}: every tenth of the knob adds distortion, {distortion:?}");
        let near = loudness.iter().all(|db| db.abs() < 3.5);
        let smooth = loudness.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 1.0);
        assert!(near && smooth, "{name}: {loudness:?}");
    }
}

fn second_version(kind: f32, amount: f32) -> Values {
    let mut stored = Values([(0, kind), (1, amount), (2, 0.6), (3, 0.7)].into_iter().collect());
    assert_eq!(Distortion::DESCRIPTOR.migrate(2, &mut stored), Ok(()));
    stored
}

#[test]
fn a_second_version_distortion_keeps_its_type_and_a_crush_opens_as_the_rate_it_had() {
    for (kind, now) in [(0.0, OVERDRIVE), (0.5, FOLD)] {
        let stored = second_version(kind, 0.4);
        assert_eq!(stored.0, [(0, now), (1, 0.4), (2, 0.6), (3, 0.7)].into_iter().collect());
    }
    for amount in [0.0, 0.3, 0.75, 1.0] {
        let stored = second_version(1.0, amount);
        assert!((stored.0[&0] - RATE).abs() < 1.0e-6, "{amount}");
        let second_version_rate = math::exp2(-4.0 * amount);
        let kept = crate::shaper::rate_of(stored.0[&1]);
        let nearest = second_version_rate.min(crate::shaper::rate_of(0.0));
        assert!((kept - nearest).abs() < 1.0e-6, "{amount}: {kept} for {second_version_rate}");
        assert_eq!((stored.0[&2], stored.0[&3]), (0.6, 0.7));
    }
    let mut untouched = Values(BTreeMap::new());
    assert_eq!(Distortion::DESCRIPTOR.migrate(2, &mut untouched), Ok(()));
    assert!(untouched.0.is_empty());
}

fn loudness_along_the_amount(kind: f32, take: &lp_dsp::program::Take) -> Vec<f32> {
    let dry = take.loudness_db(&take.samples);
    (0..=10)
        .map(|step| {
            let amount = math::from_usize(step) / 10.0;
            let out =
                Rig::with(&[("type", kind), ("amount", amount), ("tone", 1.0)]).mono(&take.samples);
            take.loudness_db(&out) - dry
        })
        .collect()
}

#[test]
fn overdrive_and_fold_keep_the_loudness_of_drums_a_bass_and_chords_along_the_whole_amount() {
    for (kind, (name, take)) in [OVERDRIVE, FOLD]
        .into_iter()
        .flat_map(|kind| lp_dsp::program::all().map(|part| (kind, part)))
    {
        let loudness = loudness_along_the_amount(kind, &take);
        let near = loudness.iter().all(|db| db.abs() < 1.0);
        let smooth = loudness.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.75);
        assert!(near && smooth, "type {kind} on {name}: {loudness:?}");
    }
}

fn loudest_moment_db(signal: &[f32]) -> f32 {
    signal.chunks(240).map(|moment| db(rms(moment))).fold(f32::MIN, f32::max)
}

#[test]
fn a_note_out_of_silence_is_no_louder_at_its_start_than_once_it_has_settled() {
    for kind in TYPES {
        for amount in [0.0, 0.5, 1.0] {
            for level in [0.03, 0.3] {
                let input = [vec![0.0; 4_800], sine(110.0, level, SECOND)].concat();
                let out =
                    Rig::with(&[("type", kind), ("amount", amount), ("tone", 1.0)]).mono(&input);
                let start = loudest_moment_db(&out[4_800..4_800 + 2_400]);
                let settled = loudest_moment_db(&out[4_800 + SECOND / 2..]);
                assert!(
                    start < settled + 1.0,
                    "type {kind} amount {amount} level {level}: {start} then {settled}"
                );
            }
        }
    }
}
