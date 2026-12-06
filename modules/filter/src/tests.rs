extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::{Block, Effect, Init, ParamBlock, Status, Stereo};

use super::Filter;

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;

struct Rig {
    effect: Filter,
    params: Vec<f32>,
    status: Status,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Filter::build(&Init::at(FS)),
            params: Filter::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Filter::DESCRIPTOR.params.iter().position(|param| param.help == help);
        self.params[index.expect("a parameter")] = value;
    }

    fn run(&mut self, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (left.to_vec(), right.to_vec());
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: true };
            let params = ParamBlock { start: &self.params, end: &self.params };
            self.status = self.effect.process(&ctx, &params, &mut Stereo { l, r }, None);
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

fn sine(hz: f32, level: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|frame| {
            let turns = math::from_usize(frame) * hz / FS;
            level * math::sin(math::TAU * (turns - math::floor(turns)))
        })
        .collect()
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Filter::DESCRIPTOR.check(), Ok(()));
}

#[test]
fn stays_bounded_at_every_extreme() {
    let mut noise = Noise::new(5);
    let input: Vec<f32> = (0..4_800).map(|_| noise.bipolar()).collect();
    for corner in 0..1_u32 << Filter::DESCRIPTOR.params.len() {
        let mut rig = Rig::with(&[]);
        for (index, value) in rig.params.iter_mut().enumerate() {
            *value = if corner >> index & 1 == 1 { 1.0 } else { 0.0 };
        }
        let out = rig.mono(&input);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() < 90.0), "{:?}", rig.params);
    }
}

#[test]
fn ends_in_exact_silence_and_a_reset_forgets_everything() {
    let mut rig = Rig::with(&[]);
    rig.mono(&sine(200.0, 0.8, 4_800));
    rig.effect.reset();
    assert_eq!(peak(&rig.mono(&vec![0.0; 4_800])), 0.0, "after a reset");
    rig.mono(&sine(200.0, 0.8, 4_800));
    let mut waited = 0;
    while rig.status != Status::Silent && waited < 480_000 {
        rig.mono(&[0.0; 480]);
        waited += 480;
    }
    assert_eq!(rig.status, Status::Silent);
    assert_eq!(peak(&rig.mono(&[0.0; 480])), 0.0);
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
    let level = 2.0 * math::sqrt(re * re + im * im) / math::from_usize(signal.len());
    20.0 * math::log10(level.max(1.0e-9))
}

const LOW: f32 = 0.0;
const HIGH: f32 = 0.25;
const BAND: f32 = 0.5;
const NOTCH: f32 = 0.75;
const LADDER: f32 = 1.0;
const ONE_KILOHERTZ: f32 = 0.566_3;

fn gain(changes: &[(&str, f32)], hz: f32) -> f32 {
    let mut rig = Rig::with(&[("cutoff", ONE_KILOHERTZ), ("resonance", 0.0), ("slope", 0.0)]);
    for (help, value) in changes {
        rig.set(help, *value);
    }
    let out = rig.mono(&sine(hz, 0.05, 38_400))[19_200..].to_vec();
    level_at(&out, hz) - level_at(&sine(hz, 0.05, 19_200), hz)
}

#[test]
fn each_type_keeps_its_own_part_of_the_sound() {
    let at = |kind, hz| gain(&[("type", kind)], hz);
    assert!(at(LOW, 100.0).abs() < 0.2 && at(LOW, 8_000.0) < -30.0);
    assert!(at(HIGH, 100.0) < -35.0 && at(HIGH, 10_000.0).abs() < 0.3);
    assert!(at(BAND, 1_000.0).abs() < 0.3 && at(BAND, 100.0) < -10.0 && at(BAND, 10_000.0) < -10.0);
    assert!(at(NOTCH, 1_000.0) < -25.0 && at(NOTCH, 100.0).abs() < 0.5);
}

#[test]
fn the_steeper_slope_cuts_twice_as_much_per_octave() {
    for (kind, near, far) in [(LOW, 4_000.0, 8_000.0), (HIGH, 250.0, 125.0)] {
        let fall = |slope| {
            let set = [("type", kind), ("slope", slope)];
            gain(&set, near) - gain(&set, far)
        };
        assert!((10.5..14.0).contains(&fall(0.0)), "{}", fall(0.0));
        assert!((21.0..28.0).contains(&fall(1.0)), "{}", fall(1.0));
    }
}

#[test]
fn resonance_lifts_the_cutoff_and_moves_with_it() {
    for slope in [0.0, 1.0] {
        let at = |resonance| gain(&[("resonance", resonance), ("slope", slope)], 1_000.0);
        assert!(at(0.8) > at(0.0) + 12.0, "{} {}", at(0.8), at(0.0));
    }
    assert!(gain(&[("cutoff", 0.7), ("resonance", 0.8)], 1_000.0) < 6.0);
}

#[test]
fn drive_saturates_only_when_it_is_up() {
    let third = |drive| {
        let mut rig = Rig::with(&[("cutoff", 1.0), ("resonance", 0.0), ("drive", drive)]);
        let out = rig.mono(&sine(500.0, 0.6, 19_200))[9_600..].to_vec();
        level_at(&out, 1_500.0) - level_at(&out, 500.0)
    };
    assert!(third(0.0) < -70.0 && third(0.8) > -30.0, "{} {}", third(0.0), third(0.8));
}

#[test]
fn changing_the_type_or_slope_while_sounding_does_not_click() {
    let input = sine(100.0, 0.5, 4_800);
    for (help, value) in [("type", HIGH), ("type", NOTCH), ("type", LADDER), ("slope", 0.0)] {
        let mut rig = Rig::with(&[("cutoff", ONE_KILOHERTZ)]);
        rig.mono(&input);
        rig.set(help, value);
        let after = rig.mono(&input);
        let steepest = after.windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0, f32::max);
        assert!(steepest < 0.02, "{help} {steepest}");
    }
}

#[test]
fn the_ladder_cuts_twenty_four_db_per_octave_whatever_the_slope() {
    for slope in [0.0, 1.0] {
        let set = [("type", LADDER), ("slope", slope)];
        let fall = gain(&set, 4_000.0) - gain(&set, 8_000.0);
        assert!((21.0..28.0).contains(&fall), "{fall}");
        assert!(gain(&set, 100.0).abs() < 0.5);
    }
}

#[test]
fn the_ladder_rings_at_full_resonance_but_falls_silent_when_the_input_stops() {
    let ringing = gain(&[("type", LADDER), ("resonance", 1.0)], 1_000.0);
    assert!(ringing > 10.0, "{ringing}");
    let mut rig = Rig::with(&[("type", LADDER), ("resonance", 1.0), ("drive", 1.0)]);
    rig.mono(&sine(300.0, 0.8, 4_800));
    let mut waited = 0;
    while rig.status != Status::Silent && waited < 480_000 {
        rig.mono(&[0.0; 480]);
        waited += 480;
    }
    assert_eq!(rig.status, Status::Silent);
}

#[test]
fn drive_growls_the_ladder_too() {
    let third = |drive| {
        let set = [("type", LADDER), ("cutoff", 1.0), ("resonance", 0.0), ("drive", drive)];
        let mut rig = Rig::with(&set);
        let out = rig.mono(&sine(500.0, 0.6, 19_200))[9_600..].to_vec();
        level_at(&out, 1_500.0) - level_at(&out, 500.0)
    };
    assert!(third(0.8) > third(0.0) + 10.0, "{} {}", third(0.0), third(0.8));
}

#[test]
fn each_side_is_filtered_on_its_own() {
    let mut rig = Rig::with(&[("type", LADDER), ("resonance", 0.6)]);
    let left = sine(200.0, 0.5, 4_800);
    let (out_left, out_right) = rig.run(&left, &vec![0.0; 4_800]);
    assert!(peak(&out_left) > 0.1);
    assert_eq!(peak(&out_right), 0.0);
}

struct Stored(std::collections::BTreeMap<u16, f32>);

impl lp_module::StoredValues for Stored {
    fn get(&self, id: lp_module::ParamId) -> Option<f32> {
        self.0.get(&id.0).copied()
    }

    fn set(&mut self, id: lp_module::ParamId, value: f32) {
        self.0.insert(id.0, value);
    }

    fn remove(&mut self, id: lp_module::ParamId) {
        self.0.remove(&id.0);
    }
}

#[test]
fn a_first_version_type_keeps_its_meaning() {
    for (stored, position) in [(0.0, 0), (1.0 / 3.0, 1), (2.0 / 3.0, 2), (1.0, 3)] {
        let mut values = Stored([(0, stored), (2, 0.4)].into_iter().collect());
        assert_eq!(Filter::DESCRIPTOR.migrate(1, &mut values), Ok(()));
        let migrated = values.0[&0];
        assert_eq!(Filter::DESCRIPTOR.params[0].position(migrated), position, "{stored}");
        assert_eq!(values.0.get(&2), Some(&0.4));
    }
}
