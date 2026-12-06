extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_dsp::pitch::note_to_hz;
use lp_module::{Block, Init, NoteOn, ParamBlock, Source, Status, Stereo};
use mi_plaits_dsp::resources::fm::LUT_FM_FREQUENCY_QUANTIZER;

use super::Fm;
use crate::params::{plateaus, ratio_position_of};

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;
const ENGINE_SMOOTHING: f32 = 0.2;

const RATIO: usize = 0;
const AMOUNT: usize = 1;
const FEEDBACK: usize = 2;
const SUB: usize = 3;
const CHAOS: usize = 4;
const TOUCH: usize = 5;
const WIDTH: usize = 6;

struct Player {
    shared: <Fm as Source>::Shared,
    voice: <Fm as Source>::Voice,
    params: Vec<f32>,
    status: Status,
}

impl Player {
    fn new(changes: &[(usize, f32)]) -> Self {
        let mut params: Vec<f32> = Fm::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        Self {
            shared: Fm::build(&Init::at(FS)),
            voice: <Fm as Source>::Voice::default(),
            params,
            status: Status::Silent,
        }
    }

    fn note(&mut self, pitch: f32, velocity: f32, legato: bool) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        let note = NoteOn { pitch, velocity, accent: 0.0, legato, seed: 3 };
        Fm::note_on(&mut self.voice, &self.shared, &note, &params);
    }

    fn render(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &self.params, end: &self.params };
            Fm::update(&mut self.shared, &ctx, &params);
            self.status =
                Fm::render(&mut self.voice, &self.shared, &ctx, &params, &mut Stereo { l, r });
        }
        (left, right)
    }
}

impl Player {
    fn turn(&mut self, index: usize, to: f32, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let start = self.params.clone();
            self.params[index] += (to - self.params[index]) * ENGINE_SMOOTHING;
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &start, end: &self.params };
            Fm::render(&mut self.voice, &self.shared, &ctx, &params, &mut Stereo { l, r });
        }
        (left, right)
    }
}

fn played(changes: &[(usize, f32)], pitch: f32, frames: usize) -> Vec<f32> {
    let mut player = Player::new(changes);
    player.note(pitch, 1.0, false);
    player.render(frames).0
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    math::sqrt(signal.iter().map(|x| x * x).sum::<f32>() / math::from_usize(signal.len()))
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

fn harmonic_share(signal: &[f32], hz: f32) -> f32 {
    let mut harmonic_power = 0.0;
    let mut harmonic = hz;
    while harmonic < FS / 2.0 {
        let a = amplitude(signal, harmonic);
        harmonic_power += a * a / 2.0;
        harmonic += hz;
    }
    let total = rms(signal);
    harmonic_power / (total * total)
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Fm::DESCRIPTOR.check(), Ok(()));
}

#[test]
fn every_parameter_has_its_own_help_key() {
    let keys: std::collections::BTreeSet<_> =
        Fm::DESCRIPTOR.params.iter().map(|p| p.help).collect();
    assert_eq!(keys.len(), Fm::DESCRIPTOR.params.len());
}

#[test]
fn every_ratio_position_lands_in_the_middle_of_a_flat_stretch_of_the_ratio_table() {
    for index in plateaus() {
        let here = LUT_FM_FREQUENCY_QUANTIZER[index];
        assert_eq!(LUT_FM_FREQUENCY_QUANTIZER[index - 1].to_bits(), here.to_bits(), "{index}");
        assert_eq!(LUT_FM_FREQUENCY_QUANTIZER[index + 1].to_bits(), here.to_bits(), "{index}");
    }
    let labels = Fm::DESCRIPTOR.params[RATIO].labels;
    for (index, label) in plateaus().zip(labels) {
        let ratio = math::exp2(LUT_FM_FREQUENCY_QUANTIZER[index] / 12.0);
        let named: f32 = label.split(' ').next().and_then(|n| n.parse().ok()).expect("a number");
        let above = ratio / named - 1.0;
        let close = if label.ends_with("beating") {
            (0.008..0.02).contains(&above)
        } else {
            above.abs() < 0.007
        };
        assert!(close, "{label} is {ratio}");
    }
}

#[test]
fn is_silent_before_its_first_note() {
    let mut player = Player::new(&[]);
    let (left, right) = player.render(64);
    assert!(left.iter().chain(&right).all(|x| x.to_bits() == 0));
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn without_modulation_a_note_is_a_sine_at_its_pitch() {
    for pitch in [28.0, 45.5, 69.0, 96.0] {
        let left = played(&[(AMOUNT, 0.0)], pitch, 48_000);
        let hz = note_to_hz(pitch);
        let at = amplitude(&left, hz);
        assert!(at > 0.5, "{at} at note {pitch}");
        assert!(amplitude(&left, hz + 0.5) < 0.95 * at, "sharp of note {pitch}");
        assert!(amplitude(&left, hz - 0.5) < 0.95 * at, "flat of note {pitch}");
        assert!(harmonic_share(&left, hz) > 0.99, "note {pitch}");
    }
}

#[test]
fn more_amount_is_brighter() {
    let levels =
        [0.1, 0.4, 0.7, 1.0].map(|amount| brightness(&played(&[(AMOUNT, amount)], 48.0, 24_000)));
    assert!(levels.windows(2).all(|w| w[1] > w[0] * 1.1), "{levels:?}");
}

#[test]
fn a_whole_ratio_keeps_the_partials_harmonic_and_an_odd_one_does_not() {
    let pitch = 45.0;
    let hz = note_to_hz(pitch);
    let whole = played(&[(RATIO, ratio_position_of("2")), (AMOUNT, 0.6)], pitch, 48_000);
    assert!(harmonic_share(&whole, hz) > 0.99);
    assert!(amplitude(&whole, 3.0 * hz) > 0.05, "the first upper sideband is at 3f");
    let bell = played(&[(RATIO, ratio_position_of("1.41")), (AMOUNT, 0.6)], pitch, 48_000);
    assert!(harmonic_share(&bell, hz) < 0.8);
    assert!(amplitude(&bell, (1.0 + core::f32::consts::SQRT_2) * hz) > 0.05);
}

#[test]
fn feedback_and_chaos_roughen_the_tone() {
    let clean = brightness(&played(&[(AMOUNT, 0.3)], 48.0, 24_000));
    let rough = brightness(&played(&[(AMOUNT, 0.3), (FEEDBACK, 1.0)], 48.0, 24_000));
    let chaotic = played(&[(AMOUNT, 0.6), (CHAOS, 1.0)], 48.0, 48_000);
    assert!(rough > clean * 1.1, "{clean} {rough}");
    assert!(harmonic_share(&chaotic, note_to_hz(48.0)) < 0.5);
}

#[test]
fn sub_adds_the_octave_below() {
    let hz = note_to_hz(57.0);
    let without = played(&[(SUB, 0.0)], 57.0, 24_000);
    let with = played(&[(SUB, 1.0)], 57.0, 24_000);
    assert!(amplitude(&without, hz / 2.0) < 0.01);
    assert!(amplitude(&with, hz / 2.0) > 0.4);
}

#[test]
fn touch_makes_soft_notes_darker_only_when_turned_up() {
    let render = |touch: f32, velocity: f32| {
        let mut player = Player::new(&[(AMOUNT, 0.7), (TOUCH, touch)]);
        player.note(48.0, velocity, false);
        brightness(&player.render(24_000).0)
    };
    assert!(render(1.0, 0.2) < 0.8 * render(1.0, 1.0));
    assert!((render(0.0, 0.2) - render(0.0, 1.0)).abs() < 1.0e-6);
}

#[test]
fn width_separates_the_channels_and_none_keeps_them_identical() {
    let mut narrow = Player::new(&[(WIDTH, 0.0), (SUB, 0.5), (FEEDBACK, 0.5)]);
    narrow.note(48.0, 1.0, false);
    let (left, right) = narrow.render(9_600);
    assert_eq!(left, right);

    let mut wide = Player::new(&[(WIDTH, 1.0)]);
    wide.note(48.0, 1.0, false);
    let (left, right) = wide.render(384_000);
    let difference: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
    assert!(rms(&difference) > 0.3 * rms(&left));
    assert!((rms(&left) / rms(&right) - 1.0).abs() < 0.1, "the sides stay balanced");
}

#[test]
fn a_wide_note_summed_to_mono_holds_its_level() {
    let mut wide = Player::new(&[(WIDTH, 1.0)]);
    wide.note(57.0, 1.0, false);
    let (left, right) = wide.render(4 * 48_000);
    let mono: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l + r).collect();
    let levels: Vec<f32> = mono.chunks(4_800).map(rms).collect();
    let (low, high) = levels
        .iter()
        .fold((f32::MAX, 0.0_f32), |(low, high), level| (low.min(*level), high.max(*level)));
    assert!(20.0 * math::log10(high / low) < 1.5, "{levels:?}");
}

#[test]
fn turning_width_up_while_a_note_sounds_does_not_click() {
    let mut player = Player::new(&[(WIDTH, 0.0)]);
    player.note(48.0, 1.0, false);
    let mut right = player.render(1_008).1;
    right.extend(player.turn(WIDTH, 1.0, 1_008).1);
    let step = right.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    let usual = right[..1_000].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step < 1.5 * usual, "{step} against {usual}");
}

#[test]
fn high_notes_at_full_amount_keep_aliasing_down() {
    for ratio in ["1", "3"] {
        for pitch in [84.0, 96.0, 108.0] {
            let changes = [(AMOUNT, 1.0), (RATIO, ratio_position_of(ratio))];
            let left = played(&changes, pitch, 48_000);
            let share = harmonic_share(&left, note_to_hz(pitch));
            assert!(share > 0.999, "{share} harmonic at note {pitch}, ratio {ratio}");
        }
    }
}

#[test]
fn a_default_note_peaks_at_the_common_loudness() {
    for pitch in [36.0, 48.0, 60.0] {
        let left = played(&[], pitch, 48_000);
        let db = 20.0 * math::log10(peak(&left) * Fm::DESCRIPTOR.gain);
        assert!((-14.0..=-12.0).contains(&db), "{db} dBFS at note {pitch}");
    }
}

#[test]
fn legato_moves_the_pitch_without_restarting() {
    let mut player = Player::new(&[(AMOUNT, 0.0)]);
    player.note(48.0, 1.0, false);
    let mut out = player.render(1_000).0;
    player.note(52.0, 1.0, true);
    out.extend(player.render(1_000).0);
    let step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step < 0.05, "{step}");
    assert!(amplitude(&player.render(24_000).0, note_to_hz(52.0)) > 0.5);
}

#[test]
fn a_fresh_note_restarts_the_cycle() {
    let mut player = Player::new(&[(FEEDBACK, 0.6), (WIDTH, 0.5)]);
    player.note(45.0, 1.0, false);
    let first = player.render(500);
    player.note(45.0, 1.0, false);
    assert_eq!(player.render(500), first);
}

#[test]
fn a_turned_amount_glides_from_where_it_was() {
    let render_block = |to_amount: f32| {
        let mut player = Player::new(&[(AMOUNT, 0.0)]);
        player.note(40.0, 1.0, false);
        player.render(160);
        let mut to = player.params.clone();
        to[AMOUNT] = to_amount;
        let (mut l, mut r) = ([0.0; SUB_BLOCK], [0.0; SUB_BLOCK]);
        let ctx = Block { frames: SUB_BLOCK, tempo_cbpm: 12_000, tick: 0, playing: false };
        let params = ParamBlock { start: &player.params, end: &to };
        Fm::render(
            &mut player.voice,
            &player.shared,
            &ctx,
            &params,
            &mut Stereo { l: &mut l, r: &mut r },
        );
        l
    };
    let held = render_block(0.0);
    let turned = render_block(0.3);
    assert!(turned.windows(2).all(|w| (w[1] - w[0]).abs() < 0.1), "{turned:?}");
    assert!((turned[15] - held[15]).abs() > 0.05, "the turn is heard by the end of the block");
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
        player.note(noise.unit() * 127.0, noise.unit(), round % 5 == 0);
        for side in <[Vec<f32>; 2]>::from(player.render(480)) {
            assert!(side.iter().all(|x| x.is_finite() && x.abs() < 4.0));
        }
    }
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    let changes = [(FEEDBACK, 0.7), (WIDTH, 0.6), (SUB, 0.5)];
    let mut sub_blocks = Player::new(&changes);
    sub_blocks.note(50.0, 1.0, false);
    let expected = sub_blocks.render(1_600);
    let mut player = Player::new(&changes);
    player.note(50.0, 1.0, false);
    let (mut l, mut r) = (vec![0.0; 1_600], vec![0.0; 1_600]);
    let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
    let params = ParamBlock { start: &player.params, end: &player.params };
    let mut out = Stereo { l: &mut l, r: &mut r };
    Fm::render(&mut player.voice, &player.shared, &ctx, &params, &mut out);
    assert_eq!((l, r), expected);
}

#[test]
fn the_output_carries_no_offset() {
    for ratio in ["0.5", "1", "2"] {
        let changes = [(RATIO, ratio_position_of(ratio)), (AMOUNT, 0.6), (SUB, 1.0)];
        let mut player = Player::new(&changes);
        player.note(40.0, 1.0, false);
        let (left, right) = player.render(96_000);
        for side in [&left[48_000..], &right[48_000..]] {
            let offset = amplitude(side, 0.0) / 2.0;
            assert!(offset.abs() < 0.002, "{offset} at ratio {ratio}");
        }
    }
}

#[test]
fn a_voice_is_small_plain_data() {
    assert!(core::mem::size_of::<<Fm as Source>::Voice>() <= 128);
}

struct Patch {
    ratio: &'static str,
    amount: f32,
    feedback: f32,
    chaos: f32,
    sub: f32,
}

const FIRST_BLOCK: usize = 1;

fn our_voice(patch: &Patch, note: f32, frames: usize) -> Vec<f32> {
    let mut player = Player::new(&[
        (RATIO, ratio_position_of(patch.ratio)),
        (AMOUNT, patch.amount),
        (FEEDBACK, patch.feedback),
        (CHAOS, patch.chaos),
        (SUB, patch.sub),
        (TOUCH, 0.0),
        (WIDTH, 0.0),
    ]);
    player.note(note, 1.0, false);
    let mut out = player.render(FIRST_BLOCK).0;
    out.extend(player.render(frames - FIRST_BLOCK).0);
    out
}

fn the_crates_engine(patch: &Patch, note: f32, frames: usize) -> Vec<f32> {
    use mi_plaits_dsp::engine::fm_engine::FmEngine;
    use mi_plaits_dsp::engine::{Engine, EngineParameters};
    let settings = crate::params::Settings::read(
        &Player::new(&[(RATIO, ratio_position_of(patch.ratio))]).params,
    )
    .expect("every parameter");
    let morph = if patch.chaos > 0.0 {
        f32::midpoint(1.0, -patch.chaos)
    } else {
        f32::midpoint(1.0, patch.feedback)
    };
    let parameters = EngineParameters {
        note,
        timbre: patch.amount,
        morph,
        harmonics: settings.ratio_position,
        a0_normalized: crate::voice::A0_HZ / FS,
        ..EngineParameters::default()
    };
    let mut engine = FmEngine::new();
    engine.init(FS);
    let (mut carrier, mut sub) = (vec![0.0; frames], vec![0.0; frames]);
    let mut enveloped = false;
    let (first, rest) = carrier.split_at_mut(FIRST_BLOCK);
    let (first_sub, rest_sub) = sub.split_at_mut(FIRST_BLOCK);
    engine.render(&parameters, first, first_sub, &mut enveloped);
    for (out, aux) in rest.chunks_mut(SUB_BLOCK).zip(rest_sub.chunks_mut(SUB_BLOCK)) {
        engine.render(&parameters, out, aux, &mut enveloped);
    }
    let (mut previous_in, mut previous_out) = (0.0, 0.0);
    carrier
        .iter()
        .zip(&sub)
        .map(|(carrier, sub)| {
            let x = carrier + sub * patch.sub;
            let y = x - previous_in + 0.9995 * previous_out;
            (previous_in, previous_out) = (x, y);
            y
        })
        .collect()
}

#[test]
fn the_voice_is_the_crates_fm_engine_where_their_controls_meet() {
    let patches = [
        Patch { ratio: "1", amount: 0.5, feedback: 0.0, chaos: 0.0, sub: 0.0 },
        Patch { ratio: "2", amount: 1.0, feedback: 0.5, chaos: 0.0, sub: 0.0 },
        Patch { ratio: "1.75", amount: 0.75, feedback: 0.25, chaos: 0.0, sub: 1.0 },
        Patch { ratio: "1.41", amount: 0.25, feedback: 0.0, chaos: 0.5, sub: 0.5 },
        Patch { ratio: "1", amount: 1.0, feedback: 0.0, chaos: 1.0, sub: 0.0 },
    ];
    for patch in &patches {
        for pitch in [48.0, 57.0] {
            let ours = our_voice(patch, pitch, 24_000);
            let theirs = the_crates_engine(patch, pitch, 24_000);
            assert!(peak(&theirs) > 0.1);
            assert!(math::identical(&ours, &theirs), "{} at note {pitch}", patch.ratio);
        }
    }
}
