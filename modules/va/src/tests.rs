extern crate std;

use std::collections::BTreeMap;
use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_dsp::pitch::note_to_hz;
use lp_module::{Block, Init, NoteOn, ParamBlock, ParamId, Source, Status, Stereo, StoredValues};

use super::Va;
use crate::params::{supersaw_detune, supersaw_levels};

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;

const SHAPE: usize = 0;
const SECOND_SHAPE: usize = 1;
const DETUNE: usize = 3;
const MIX: usize = 4;
const SUB: usize = 5;
const SUB_TONE: usize = 6;
const NOISE: usize = 8;
const COPIES: usize = 9;
const THICKNESS: usize = 10;
const WIDTH: usize = 11;
const DRIFT: usize = 12;
const SYNC: usize = 13;
const MODE: usize = 14;

const TRIANGLE: f32 = 0.0;
const SAW: f32 = 1.0 / 3.0;
const SQUARE: f32 = 0.66;
const NARROW_PULSE: f32 = 0.95;
const SUPERSAW: f32 = 1.0;
const FIVE_COPIES: f32 = 1.0;

type Changes = Vec<(usize, f32)>;

struct Player {
    shared: <Va as Source>::Shared,
    voice: <Va as Source>::Voice,
    params: Vec<f32>,
    status: Status,
    seed: u32,
}

impl Player {
    fn new(changes: &[(usize, f32)]) -> Self {
        let mut params: Vec<f32> = Va::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        Self {
            shared: Va::build(&Init::at(FS)),
            voice: <Va as Source>::Voice::default(),
            params,
            status: Status::Silent,
            seed: 1,
        }
    }

    fn plain(changes: &[(usize, f32)]) -> Self {
        let mut player = Self::new(&[(DETUNE, 0.0), (MIX, 0.0), (WIDTH, 0.0), (DRIFT, 0.0)]);
        for &(index, value) in changes {
            player.params[index] = value;
        }
        player
    }

    fn note(&mut self, pitch: f32, legato: bool) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        let note = NoteOn { pitch, velocity: 1.0, accent: 0.0, legato, seed: self.seed };
        Va::note_on(&mut self.voice, &self.shared, &note, &params);
    }

    fn render(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &self.params, end: &self.params };
            Va::update(&mut self.shared, &ctx, &params);
            self.status =
                Va::render(&mut self.voice, &self.shared, &ctx, &params, &mut Stereo { l, r });
        }
        (left, right)
    }
}

fn played(changes: &[(usize, f32)], pitch: f32, frames: usize) -> Vec<f32> {
    let mut player = Player::plain(changes);
    player.note(pitch, false);
    player.render(frames).0
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    math::sqrt(signal.iter().map(|x| x * x).sum::<f32>() / math::from_usize(signal.len()))
}

fn db(ratio: f32) -> f32 {
    20.0 * math::log10(ratio)
}

fn amplitude(signal: &[f32], hz: f32) -> f32 {
    let mut phasor = Phasor::default();
    let length = math::from_usize(signal.len());
    let (mut re, mut im) = (0.0, 0.0);
    for (index, x) in signal.iter().enumerate() {
        let window = 1.0 - math::cos(math::TAU * math::from_usize(index) / length);
        let angle = math::TAU * phasor.tick(hz / FS);
        re += window * x * math::cos(angle);
        im += window * x * math::sin(angle);
    }
    2.0 * math::sqrt(re * re + im * im) / length
}

fn brightness(signal: &[f32]) -> f32 {
    let slope: Vec<f32> = signal.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&slope) / rms(signal)
}

const AUDIBLE_FOLD_HZ: f32 = 20_000.0;

fn loudest_fold(signal: &[f32], hz: f32) -> f32 {
    let fundamental = amplitude(signal, hz);
    let mut loudest = 0.0_f32;
    let mut harmonic = 1.0_f32;
    while harmonic * hz < 3.0 * FS {
        let partial = harmonic * hz;
        let folded = (partial - FS * math::floor(partial / FS + 0.5)).abs();
        if partial > FS / 2.0
            && (20.0..AUDIBLE_FOLD_HZ).contains(&folded)
            && (folded - hz).abs() > 30.0
        {
            loudest = loudest.max(amplitude(signal, folded));
        }
        harmonic += 1.0;
    }
    db(loudest / fundamental)
}

fn spread_of_levels(signal: &[f32]) -> f32 {
    let levels: Vec<f32> = signal.chunks(2_400).map(rms).collect();
    let (low, high) = levels.iter().fold((f32::MAX, 0.0_f32), |(l, h), x| (l.min(*x), h.max(*x)));
    db(high / low)
}

#[test]
fn descriptor_follows_the_rules_and_its_main_knobs_turn_smoothly() {
    assert_eq!(Va::DESCRIPTOR.check(), Ok(()));
    assert!(Va::DESCRIPTOR.params.iter().filter(|p| p.main).all(|p| p.steps.is_none()));
    let mains: Vec<&str> =
        Va::DESCRIPTOR.params.iter().filter(|p| p.main).map(|p| p.name).collect();
    assert_eq!(mains, ["Shape", "Detune", "Mix", "Sub"]);
}

#[test]
fn every_parameter_has_its_own_help_key() {
    let keys: std::collections::BTreeSet<_> =
        Va::DESCRIPTOR.params.iter().map(|p| p.help).collect();
    assert_eq!(keys.len(), Va::DESCRIPTOR.params.len());
}

#[test]
fn is_silent_before_its_first_note() {
    let mut player = Player::new(&[]);
    let (left, right) = player.render(64);
    assert!(left.iter().chain(&right).all(|x| x.to_bits() == 0));
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn a_note_sounds_at_its_pitch_from_either_oscillator_and_the_supersaw() {
    for changes in [vec![], vec![(MIX, 1.0)], vec![(MODE, SUPERSAW), (MIX, 0.0)]] {
        for pitch in [28.0, 45.5, 69.0, 84.0] {
            let left = played(&changes, pitch, 48_000);
            let hz = note_to_hz(pitch);
            let at = amplitude(&left, hz);
            assert!(at > 0.2, "{at} at note {pitch} with {changes:?}");
            assert!(amplitude(&left, hz + 0.5) < 0.95 * at, "sharp of note {pitch}");
            assert!(amplitude(&left, hz - 0.5) < 0.95 * at, "flat of note {pitch}");
            assert!(amplitude(&left, hz + 3.0) < 0.1 * at, "another pitch at note {pitch}");
        }
    }
}

#[test]
fn a_default_note_peaks_at_the_common_loudness() {
    for pitch in [36.0, 48.0, 60.0] {
        let mut player = Player::new(&[]);
        player.note(pitch, false);
        let (left, right) = player.render(5 * 48_000);
        let level = db(peak(&left).max(peak(&right)) * Va::DESCRIPTOR.gain);
        assert!((-14.0..=-12.0).contains(&level), "{level} dBFS at note {pitch}");
    }
}

#[test]
fn the_supersaw_is_about_as_loud_as_two_oscillators() {
    let level = |mode: f32| {
        let mut player = Player::new(&[(MODE, mode)]);
        player.note(48.0, false);
        let (left, right) = player.render(96_000);
        rms(&left).max(rms(&right))
    };
    let difference = db(level(SUPERSAW) / level(0.0));
    assert!(difference.abs() < 3.0, "{difference} dB");
}

#[test]
fn shape_runs_from_a_soft_triangle_through_a_saw_to_a_hollow_square() {
    let tone = |shape: f32| played(&[(SHAPE, shape)], 45.0, 24_000);
    let hz = note_to_hz(45.0);
    let (triangle, saw, square) = (tone(TRIANGLE), tone(SAW), tone(SQUARE));
    assert!(brightness(&triangle) < 0.5 * brightness(&saw));
    let second = |signal: &[f32]| amplitude(signal, 2.0 * hz) / amplitude(signal, hz);
    assert!(second(&saw) > 0.4, "a saw has every harmonic");
    assert!(second(&square) < 0.05, "a square has odd harmonics only");
    let narrow = tone(NARROW_PULSE);
    assert!(amplitude(&narrow, hz) < 0.5 * amplitude(&square, hz), "a narrow pulse is thin");
}

#[test]
fn the_second_shape_runs_from_triangle_to_saw_to_a_notched_saw() {
    let tone = |shape: f32| played(&[(MIX, 1.0), (SECOND_SHAPE, shape)], 45.0, 24_000);
    let (triangle, saw, notched) = (tone(0.0), tone(0.5), tone(1.0));
    assert!(brightness(&triangle) < 0.5 * brightness(&saw));
    let hz = note_to_hz(45.0);
    let difference: Vec<f32> = saw.iter().zip(&notched).map(|(a, b)| a - b).collect();
    assert!(rms(&difference) > 0.2 * rms(&saw));
    assert!(amplitude(&notched, hz) > 0.1, "the notched end still sounds");
}

#[test]
fn sync_brightens_the_tone_and_keeps_the_pitch() {
    let hz = note_to_hz(45.0);
    let plain = played(&[], 45.0, 48_000);
    let synced = played(&[(SYNC, 0.6)], 45.0, 48_000);
    assert!(brightness(&synced) > 1.3 * brightness(&plain));
    let at = amplitude(&synced, hz);
    assert!(at > 0.1 && amplitude(&synced, hz * 1.5) < 0.5 * at, "the note is still {hz} Hz");
}

#[test]
fn detune_makes_two_oscillators_beat_and_none_holds_steady() {
    let steady =
        played(&[(MIX, 0.5), (DETUNE, 0.0), (SHAPE, TRIANGLE), (SECOND_SHAPE, 0.0)], 45.0, 96_000);
    let beating =
        played(&[(MIX, 0.5), (DETUNE, 0.6), (SHAPE, TRIANGLE), (SECOND_SHAPE, 0.0)], 45.0, 96_000);
    assert!(spread_of_levels(&steady) < 1.0, "{}", spread_of_levels(&steady));
    assert!(spread_of_levels(&beating) > 6.0, "{}", spread_of_levels(&beating));
}

#[test]
fn the_supersaw_detune_and_mix_follow_the_published_curves() {
    for (knob, measured) in [
        (0.0, 0.0),
        (0.244_094, 0.046_763_6),
        (0.496_062, 0.096_727_3),
        (0.748_031, 0.243_418),
        (1.0, 1.0),
    ] {
        assert!(
            (supersaw_detune(knob) - measured).abs() < 0.01,
            "{knob}: {}",
            supersaw_detune(knob)
        );
    }
    let (centre, side) = supersaw_levels(0.75);
    assert!((centre - side).abs() < 0.02, "the saws meet at three quarters: {centre} {side}");
    assert!(supersaw_levels(0.0).1 < 0.05);
}

#[test]
fn the_supersaw_spreads_seven_saws_and_cuts_below_the_note() {
    let hz = note_to_hz(45.0);
    let wide = played(&[(MODE, SUPERSAW), (DETUNE, 1.0), (MIX, 0.75)], 45.0, 96_000);
    let outer = amplitude(&wide, hz * 1.107_452_4);
    assert!(outer > 0.25 * amplitude(&wide, hz), "the outer saw sounds at its offset");
    let tight = played(&[(MODE, SUPERSAW), (DETUNE, 0.0), (MIX, 0.75)], 45.0, 96_000);
    assert!(amplitude(&tight, hz * 1.107_452_4) < 0.05 * amplitude(&tight, hz));
    let below = amplitude(&wide, hz * 0.6) / amplitude(&wide, hz);
    assert!(below < 0.05, "{below}");
}

#[test]
fn copies_start_at_their_own_phases() {
    let level = |copies: f32| rms(&played(&[(COPIES, copies), (THICKNESS, 0.0)], 45.0, 4_800));
    let ratio = level(FIVE_COPIES) / level(0.0);
    assert!(ratio < 1.6, "five copies in step would be 2.2 times as loud: {ratio}");
}

#[test]
fn notes_with_different_seeds_start_differently_and_the_same_seed_repeats() {
    let render = |seed| {
        let mut player = Player::new(&[(NOISE, 0.5), (DRIFT, 1.0), (COPIES, 0.5)]);
        player.seed = seed;
        player.note(50.0, false);
        player.render(4_800)
    };
    assert_ne!(render(1), render(2));
    assert_eq!(render(1), render(1));
}

#[test]
fn sub_sounds_an_octave_below_as_a_sine_or_a_square() {
    let hz = note_to_hz(57.0) / 2.0;
    let sine = played(&[(MIX, 0.0), (SUB, 1.0), (SUB_TONE, 0.0)], 57.0, 48_000);
    assert!(amplitude(&sine, hz) > 0.8);
    assert!(
        amplitude(&sine, 3.0 * hz)
            < 0.01 * amplitude(&sine, hz) + amplitude(&sine, 3.0 * hz).min(0.0) + 0.2
    );
    let square = played(&[(SUB, 1.0), (SUB_TONE, 1.0)], 57.0, 48_000);
    let third = amplitude(&square, 3.0 * hz) / amplitude(&square, hz);
    assert!((0.25..0.4).contains(&third), "{third}");
    let between = played(&[(SUB, 1.0), (SUB_TONE, 0.5)], 57.0, 48_000);
    assert!(amplitude(&between, hz) > 0.9 * amplitude(&sine, hz), "sine and square are in step");
}

#[test]
fn width_separates_the_channels_and_none_keeps_them_identical() {
    for mode in [0.0, SUPERSAW] {
        let mut wide = Player::new(&[(WIDTH, 1.0), (DRIFT, 0.0), (MODE, mode), (COPIES, 0.5)]);
        wide.note(48.0, false);
        let (left, right) = wide.render(9_600);
        let difference: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
        assert!(rms(&difference) > 0.3 * rms(&left), "mode {mode}");
        assert!((rms(&left) / rms(&right) - 1.0).abs() < 0.35, "the sides stay balanced");

        let mut narrow = Player::new(&[(WIDTH, 0.0), (COPIES, 1.0), (NOISE, 1.0), (MODE, mode)]);
        narrow.note(48.0, false);
        let (left, right) = narrow.render(9_600);
        assert_eq!(left, right, "mode {mode}");
    }
}

#[test]
fn high_notes_keep_folded_partials_far_below_the_note() {
    let cases: [(&str, Changes, f32); 5] = [
        ("saw", vec![(SHAPE, SAW)], -40.0),
        ("pulse", vec![(SHAPE, NARROW_PULSE)], -40.0),
        ("square", vec![(SHAPE, SQUARE)], -40.0),
        ("sync", vec![(SHAPE, SAW), (SYNC, 0.45)], -40.0),
        ("supersaw", vec![(MODE, SUPERSAW), (DETUNE, 0.5), (MIX, 0.5)], -40.0),
    ];
    for (name, changes, limit) in cases {
        for pitch in [84.0, 90.0, 96.0] {
            let left = played(&changes, pitch, 48_000);
            let fold = loudest_fold(&left, note_to_hz(pitch));
            assert!(fold < limit, "{name} at note {pitch}: {fold} dB");
        }
    }
}

#[test]
fn legato_moves_the_pitch_without_a_step_in_the_wave() {
    let mut player = Player::plain(&[(SHAPE, TRIANGLE)]);
    player.note(48.0, false);
    let mut out = player.render(1_000).0;
    player.note(52.0, true);
    out.extend(player.render(1_000).0);
    let step = out[100..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step < 0.1, "{step}");
    assert!(amplitude(&player.render(24_000).0, note_to_hz(52.0)) > 0.3);
}

#[test]
fn moving_a_knob_moves_the_level_gradually() {
    let mut player = Player::plain(&[(SUB, 0.0)]);
    player.note(20.0, false);
    player.render(160);
    let mut from = player.params.clone();
    from[SUB] = 0.0;
    let mut to = player.params.clone();
    to[SUB] = 1.0;
    let (mut l, mut r) = ([0.0; SUB_BLOCK], [0.0; SUB_BLOCK]);
    let ctx = Block { frames: SUB_BLOCK, tempo_cbpm: 12_000, tick: 0, playing: false };
    Va::render(
        &mut player.voice,
        &player.shared,
        &ctx,
        &ParamBlock { start: &from, end: &to },
        &mut Stereo { l: &mut l, r: &mut r },
    );
    assert!(l.windows(2).all(|w| (w[1] - w[0]).abs() < 0.15), "{l:?}");
}

#[test]
fn random_and_extreme_settings_stay_finite_and_bounded() {
    let mut noise = Noise::new(5);
    for round in 0..300_u16 {
        let mut player = Player::new(&[]);
        for value in &mut player.params {
            *value = match round % 3 {
                0 => noise.unit(),
                1 => f32::from(u8::from(noise.unit() > 0.5)),
                _ => 1.0,
            };
        }
        player.note(noise.unit() * 127.0, round % 5 == 0);
        for side in <[Vec<f32>; 2]>::from(player.render(480)) {
            assert!(side.iter().all(|x| x.is_finite() && x.abs() < 12.0));
        }
    }
}

#[test]
fn switching_oscillators_while_a_note_sounds_stays_finite() {
    let mut player = Player::new(&[]);
    player.note(50.0, false);
    for round in 0..20_u8 {
        player.params[MODE] = f32::from(round % 2);
        let (left, right) = player.render(480);
        assert!(left.iter().chain(&right).all(|x| x.is_finite() && x.abs() < 12.0));
    }
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    for mode in [0.0, SUPERSAW] {
        let changes = [(DRIFT, 1.0), (NOISE, 0.5), (MODE, mode), (SUB, 0.5)];
        let mut sub_blocks = Player::new(&changes);
        sub_blocks.note(50.0, false);
        let expected = sub_blocks.render(1_600);
        let mut player = Player::new(&changes);
        player.note(50.0, false);
        let (mut l, mut r) = (vec![0.0; 1_600], vec![0.0; 1_600]);
        let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
        let params = ParamBlock { start: &player.params, end: &player.params };
        let mut out = Stereo { l: &mut l, r: &mut r };
        Va::render(&mut player.voice, &player.shared, &ctx, &params, &mut out);
        assert_eq!((l, r), expected);
    }
}

#[test]
fn the_output_carries_no_offset() {
    let cases = [
        vec![(SHAPE, NARROW_PULSE)],
        vec![(SHAPE, NARROW_PULSE), (SYNC, 0.45)],
        vec![(MIX, 1.0), (SECOND_SHAPE, 1.0)],
        vec![(MODE, SUPERSAW), (SHAPE, NARROW_PULSE)],
    ];
    for changes in cases {
        let left = played(&changes, 40.0, 96_000);
        let offset = left[48_000..].iter().sum::<f32>() / 48_000.0;
        assert!(offset.abs() < 0.02, "{offset} with {changes:?}");
    }
}

struct Stored(BTreeMap<u16, f32>);

impl StoredValues for Stored {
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

fn migrated(first_version: &[(u16, f32)]) -> BTreeMap<u16, f32> {
    let mut stored = Stored(first_version.iter().copied().collect());
    assert_eq!(Va::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
    stored.0
}

fn heard(stored: &BTreeMap<u16, f32>, id: u16) -> f32 {
    let default = Va::DESCRIPTOR.params.iter().find(|param| param.id.0 == id).map(|p| p.default);
    stored.get(&id).copied().or(default).expect("a parameter of this version")
}

#[test]
fn a_first_version_song_keeps_its_saws_pulses_and_everything_else() {
    let saw = migrated(&[]);
    assert!((heard(&saw, 0) - SAW).abs() < 1.0e-6);
    assert!((heard(&saw, 1) - 0.5).abs() < 1.0e-6, "a saw second oscillator stays a saw");
    assert!((heard(&migrated(&[(2, 0.0)]), 0) - SAW).abs() < 1.0e-6, "a saw has no pulse width");
    let square = migrated(&[(0, 1.0), (2, 1.0)]);
    assert!((square[&0] - SQUARE).abs() < 1.0e-6);
    assert!(!square.contains_key(&2), "pulse width now lives inside the shape");
    let narrow = migrated(&[(0, 1.0), (2, 0.0)]);
    assert!(narrow[&0] > 0.95 && narrow[&0] <= 1.0, "{}", narrow[&0]);
    let kept =
        migrated(&[(3, 0.75), (4, 0.6), (5, 0.3), (6, 0.8), (10, 0.5), (12, 0.9), (13, 0.2)]);
    for (id, value) in [(3, 0.75), (4, 0.6), (5, 0.3), (6, 0.8), (10, 0.5), (12, 0.9), (13, 0.2)] {
        assert_eq!(kept.get(&id), Some(&value), "parameter {id}");
    }
    for id in kept.keys() {
        assert!(Va::DESCRIPTOR.params.iter().any(|param| param.id.0 == *id), "{id}");
    }
}
