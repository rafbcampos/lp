extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_module::{Block, Flags, Init, NoteOn, ParamBlock, Source, Status, Stereo};

use super::PhysicalModel;

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;

const MODEL: usize = 0;
const MATERIAL: usize = 1;
const BRIGHTNESS: usize = 2;
const DECAY: usize = 3;
const BOW: usize = 4;
const POSITION: usize = 5;
const MAIN: [usize; 4] = [MATERIAL, BRIGHTNESS, DECAY, BOW];

const STRING: f32 = 0.0;
const BAR: f32 = 1.0;
const MODELS: [f32; 2] = [STRING, BAR];
const PLAIN_STRING: f32 = 0.0;
const HARMONIC_BAR: f32 = 0.3;
const MIDDLE_C: f32 = 60.0;

struct Player {
    shared: <PhysicalModel as Source>::Shared,
    voice: <PhysicalModel as Source>::Voice,
    params: Vec<f32>,
    status: Status,
}

impl Player {
    fn new(changes: &[(usize, f32)]) -> Self {
        let mut params: Vec<f32> =
            PhysicalModel::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        Self {
            shared: PhysicalModel::build(&Init::at(FS)),
            voice: <PhysicalModel as Source>::Voice::default(),
            params,
            status: Status::Silent,
        }
    }

    fn strike(&mut self, pitch: f32, velocity: f32, seed: u32) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        let note = NoteOn { pitch, velocity, accent: 0.0, legato: false, seed };
        PhysicalModel::note_on(&mut self.voice, &self.shared, &note, &params);
    }

    fn release(&mut self) {
        PhysicalModel::note_off(&mut self.voice);
    }

    fn render(&mut self, frames: usize) -> Vec<f32> {
        let (mut left, mut right) = (vec![9.0; frames], vec![9.0; frames]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &self.params, end: &self.params };
            PhysicalModel::update(&mut self.shared, &ctx, &params);
            self.status = PhysicalModel::render(
                &mut self.voice,
                &self.shared,
                &ctx,
                &params,
                &mut Stereo { l, r },
            );
        }
        assert_eq!(left, right);
        left
    }
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    math::sqrt(signal.iter().map(|x| x * x).sum::<f32>() / math::from_usize(signal.len()))
}

fn amplitude_at(signal: &[f32], hz: f32) -> f32 {
    let mut phasor = Phasor::default();
    let (mut re, mut im) = (0.0, 0.0);
    for x in signal {
        let angle = math::TAU * phasor.tick(hz / FS);
        re += x * math::cos(angle);
        im += x * math::sin(angle);
    }
    math::sqrt(re * re + im * im)
}

fn strongest_hz(signal: &[f32], low: f32, high: f32) -> f32 {
    let steps = 400_u16;
    (0..=steps)
        .map(|step| low * math::exp2(math::log2(high / low) * f32::from(step) / f32::from(steps)))
        .max_by(|a, b| amplitude_at(signal, *a).total_cmp(&amplitude_at(signal, *b)))
        .unwrap()
}

fn play(changes: &[(usize, f32)], pitch: f32, frames: usize) -> Vec<f32> {
    let mut player = Player::new(changes);
    player.strike(pitch, 0.8, 7);
    player.render(frames)
}

fn centroid(signal: &[f32]) -> f32 {
    let mut weighted = 0.0;
    let mut total = 0.0;
    for k in 1..400_u16 {
        let hz = 50.0 * f32::from(k);
        let amplitude = amplitude_at(signal, hz);
        weighted += hz * amplitude;
        total += amplitude;
    }
    weighted / total
}

fn inharmonicity(signal: &[f32], fundamental: f32) -> f32 {
    let overtone = strongest_hz(signal, fundamental * 1.5, fundamental * 4.5) / fundamental;
    (overtone - overtone.round()).abs()
}

fn length(signal: &[f32]) -> usize {
    let limit = 0.01 * peak(signal);
    signal.iter().rposition(|x| x.abs() > limit).unwrap()
}

#[test]
fn descriptor_follows_the_rules_and_shapes_its_own_loudness_without_being_one_shot() {
    let descriptor = PhysicalModel::DESCRIPTOR;
    assert_eq!(descriptor.check(), Ok(()));
    assert!(descriptor.flags.contains(Flags::SELF_ENVELOPED));
    assert!(!descriptor.flags.contains(Flags::ONE_SHOT));
    let main: Vec<usize> =
        (0..descriptor.params.len()).filter(|index| descriptor.params[*index].main).collect();
    assert_eq!(main, MAIN);
}

#[test]
fn is_silent_before_its_first_note() {
    let mut player = Player::new(&[]);
    assert!(player.render(64).iter().all(|x| x.to_bits() == 0));
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn a_plain_string_and_a_harmonic_bar_sound_at_the_pitch_of_the_note() {
    for (model, material, cents) in [(STRING, PLAIN_STRING, 20.0), (BAR, HARMONIC_BAR, 5.0)] {
        for pitch in [36.0, 48.0, 60.0, 72.0, 84.0, 96.0] {
            let signal = play(&[(MODEL, model), (MATERIAL, material), (DECAY, 0.8)], pitch, 24_000);
            let hz = lp_dsp::pitch::note_to_hz(pitch);
            let found = strongest_hz(&signal[4800..], hz * 0.8, hz * 1.25);
            let off = 1200.0 * (found / hz).log2();
            assert!(off.abs() <= cents, "model {model} note {pitch}: {off} cents");
        }
    }
}

#[test]
fn material_pulls_the_overtones_away_from_whole_multiples() {
    for (model, harmonic) in [(STRING, PLAIN_STRING), (BAR, HARMONIC_BAR)] {
        let hz = lp_dsp::pitch::note_to_hz(MIDDLE_C);
        let at = |material: f32| {
            let signal =
                play(&[(MODEL, model), (MATERIAL, material), (DECAY, 0.8)], MIDDLE_C, 24_000);
            let fundamental = strongest_hz(&signal[4800..], hz * 0.6, hz * 1.25);
            inharmonicity(&signal[4800..], fundamental)
        };
        assert!(at(harmonic) < 0.01, "model {model}: {}", at(harmonic));
        assert!(
            at(1.0) > at(harmonic) + 0.05,
            "model {model}: {} against {}",
            at(1.0),
            at(harmonic)
        );
    }
}

#[test]
fn brightness_raises_the_centre_of_the_spectrum() {
    for model in MODELS {
        let at = |brightness: f32| {
            centroid(&play(&[(MODEL, model), (BRIGHTNESS, brightness)], MIDDLE_C, 9_600)[..4800])
        };
        assert!(at(0.9) > 1.3 * at(0.1), "model {model}: {} against {}", at(0.9), at(0.1));
        assert!(at(0.5) > at(0.1), "model {model}");
    }
}

#[test]
fn decay_lengthens_the_ring() {
    for model in MODELS {
        let at =
            |decay: f32| length(&play(&[(MODEL, model), (DECAY, decay)], MIDDLE_C, 48_000 * 12));
        assert!(at(1.0) > 2 * at(0.5), "model {model}");
        assert!(at(0.5) > 2 * at(0.0), "model {model}");
    }
}

#[test]
fn the_bow_keeps_a_held_note_sounding_and_stops_when_it_is_let_go() {
    for model in MODELS {
        let mut bowed = Player::new(&[(MODEL, model), (DECAY, 0.2), (BOW, 1.0)]);
        bowed.strike(MIDDLE_C, 0.8, 3);
        let held = bowed.render(48_000 * 2);
        let plucked = play(&[(MODEL, model), (DECAY, 0.2)], MIDDLE_C, 48_000 * 2);
        let late = 48_000 * 3 / 2..48_000 * 2;
        assert!(rms(&held[late.clone()]) > 0.1 * rms(&held[..4800]), "model {model}");
        assert!(rms(&held[late.clone()]) > 20.0 * rms(&plucked[late]), "model {model}");
        bowed.release();
        bowed.render(48_000 * 4);
        assert_eq!(bowed.status, Status::Silent, "model {model}");
    }
}

#[test]
fn note_off_lets_an_unbowed_note_ring_on_untouched() {
    for model in MODELS {
        let mut held = Player::new(&[(MODEL, model), (DECAY, 0.6)]);
        held.strike(MIDDLE_C, 0.8, 3);
        let mut released = Player::new(&[(MODEL, model), (DECAY, 0.6)]);
        released.strike(MIDDLE_C, 0.8, 3);
        assert_eq!(held.render(4800), released.render(4800));
        released.release();
        let after = released.render(9600);
        assert_eq!(held.render(9600), after, "model {model}");
        assert!(rms(&after) > 0.01, "model {model}");
    }
}

#[test]
fn position_moves_the_strike_along_the_bar() {
    let at = |position: f32| play(&[(MODEL, BAR), (POSITION, position)], MIDDLE_C, 9_600);
    let (end, middle) = (at(0.0), at(1.0));
    let hz = lp_dsp::pitch::note_to_hz(MIDDLE_C);
    let second = |signal: &[f32]| amplitude_at(signal, 2.0 * hz) / amplitude_at(signal, hz);
    assert!(second(&end) > 3.0 * second(&middle), "{} against {}", second(&end), second(&middle));
}

#[test]
fn every_model_dies_to_exact_silence_even_at_full_decay() {
    for model in MODELS {
        for pitch in [28.0, MIDDLE_C, 100.0] {
            let mut player = Player::new(&[(MODEL, model), (DECAY, 1.0)]);
            player.strike(pitch, 1.0, 1);
            player.render(4800);
            assert_eq!(player.status, Status::Active);
            player.render(48_000 * 60);
            assert_eq!(player.status, Status::Silent, "model {model} note {pitch}");
            assert!(player.render(4800).iter().all(|x| x.to_bits() == 0));
        }
    }
}

#[test]
fn it_never_drops_out_audibly_when_it_ends() {
    for model in MODELS {
        let signal = play(&[(MODEL, model), (DECAY, 0.3)], MIDDLE_C, 48_000 * 20);
        let last = signal.iter().rposition(|x| *x != 0.0).unwrap();
        assert!(peak(&signal[last.saturating_sub(64)..=last]) < 1.0e-4, "model {model}");
    }
}

#[test]
fn both_models_meet_at_one_loudness_without_the_strike_towering_over_the_pluck() {
    let measure = |model: f32| {
        let signal = play(&[(MODEL, model)], MIDDLE_C, 48_000);
        let gain = PhysicalModel::DESCRIPTOR.gain;
        (20.0 * math::log10(rms(&signal[..24_000]) * gain), peak(&signal) * gain)
    };
    let ((string, string_peak), (bar, bar_peak)) = (measure(STRING), measure(BAR));
    assert!((string - bar).abs() < 4.0, "string {string} dB, bar {bar} dB");
    assert!(bar_peak < 3.0 * string_peak, "string {string_peak}, bar {bar_peak}");
    assert!((-28.0..=-18.0).contains(&string), "a pluck averages under a held tone: {string} dB");
}

#[test]
fn the_same_note_renders_the_same_and_each_pluck_differs() {
    let render = |seed: u32| {
        let mut player = Player::new(&[(MODEL, STRING), (BOW, 0.5)]);
        player.strike(MIDDLE_C, 0.8, seed);
        player.render(9_600)
    };
    assert_eq!(render(1), render(1));
    assert_ne!(render(1), render(2));
}

#[test]
fn the_model_of_a_sounding_note_does_not_change_under_it() {
    let mut player = Player::new(&[(MODEL, STRING)]);
    player.strike(MIDDLE_C, 0.8, 1);
    let mut turned = Player::new(&[(MODEL, STRING)]);
    turned.strike(MIDDLE_C, 0.8, 1);
    turned.params[MODEL] = BAR;
    assert_eq!(player.render(4800), turned.render(4800));
}

#[test]
fn legato_moves_the_pitch_without_striking_again() {
    let mut player = Player::new(&[(MODEL, STRING), (DECAY, 0.8)]);
    player.strike(MIDDLE_C, 0.8, 1);
    player.render(9_600);
    let params = ParamBlock { start: &player.params, end: &player.params };
    let note = NoteOn { pitch: 67.0, velocity: 0.8, accent: 0.0, legato: true, seed: 9 };
    PhysicalModel::note_on(&mut player.voice, &player.shared, &note, &params);
    let moved = player.render(24_000);
    let hz = lp_dsp::pitch::note_to_hz(67.0);
    let found = strongest_hz(&moved[9_600..], hz * 0.8, hz * 1.25);
    assert!((1200.0 * (found / hz).log2()).abs() < 25.0, "{found} Hz");
    assert!(peak(&moved[..480]) < 1.5 * peak(&moved[480..4800]));
}

#[test]
fn reset_to_a_fresh_voice_forgets_the_last_note() {
    let mut player = Player::new(&[(BOW, 1.0)]);
    player.strike(MIDDLE_C, 0.8, 1);
    player.render(4800);
    player.voice = <PhysicalModel as Source>::Voice::default();
    assert!(player.render(480).iter().all(|x| x.to_bits() == 0));
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn random_and_extreme_settings_stay_finite_and_bounded() {
    let mut noise = Noise::new(13);
    for round in 0..400_u16 {
        let mut player = Player::new(&[]);
        for value in &mut player.params {
            *value =
                if round % 2 == 0 { noise.unit() } else { f32::from(u8::from(noise.unit() > 0.5)) };
        }
        player.strike(noise.unit() * 127.0, noise.unit(), u32::from(round));
        let signal = player.render(4800);
        assert!(
            signal.iter().all(|x| x.is_finite() && x.abs() < 4.0),
            "{} with {:?}",
            peak(&signal),
            player.params
        );
    }
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    for model in MODELS {
        let expected = play(&[(MODEL, model), (BOW, 0.4)], MIDDLE_C, 1_600);
        let mut player = Player::new(&[(MODEL, model), (BOW, 0.4)]);
        player.strike(MIDDLE_C, 0.8, 7);
        let (mut l, mut r) = (vec![0.0; 1_600], vec![0.0; 1_600]);
        let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
        let params = ParamBlock { start: &player.params, end: &player.params };
        let mut out = Stereo { l: &mut l, r: &mut r };
        PhysicalModel::render(&mut player.voice, &player.shared, &ctx, &params, &mut out);
        assert_eq!(l, expected, "model {model}");
    }
}
