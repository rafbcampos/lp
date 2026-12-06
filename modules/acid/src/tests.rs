extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_dsp::pitch::note_to_hz;
use lp_module::{Block, Flags, Init, NoteOn, ParamBlock, Source, Status, Stereo};

use super::Acid;

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;

const CUTOFF: usize = 0;
const RESONANCE: usize = 1;
const SWEEP: usize = 2;
const DECAY: usize = 3;
const ACCENT: usize = 4;
const WAVE: usize = 5;
const SLIDE: usize = 6;

const PLAIN: f32 = 0.6;
const ACCENTED: f32 = 1.0;

struct Player {
    shared: <Acid as Source>::Shared,
    voice: <Acid as Source>::Voice,
    params: Vec<f32>,
    status: Status,
}

impl Player {
    fn new(changes: &[(usize, f32)]) -> Self {
        let mut params: Vec<f32> = Acid::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        Self {
            shared: Acid::build(&Init::at(FS)),
            voice: <Acid as Source>::Voice::default(),
            params,
            status: Status::Silent,
        }
    }

    fn note(&mut self, pitch: f32, velocity: f32, legato: bool) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        let note = NoteOn { pitch, velocity, accent: 0.0, legato, seed: 1 };
        Acid::note_on(&mut self.voice, &self.shared, &note, &params);
    }

    fn release(&mut self) {
        Acid::note_off(&mut self.voice);
    }

    fn render(&mut self, frames: usize) -> Vec<f32> {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &self.params, end: &self.params };
            Acid::update(&mut self.shared, &ctx, &params);
            self.status =
                Acid::render(&mut self.voice, &self.shared, &ctx, &params, &mut Stereo { l, r });
        }
        assert_eq!(left, right, "the voice is mono");
        left
    }
}

fn played(changes: &[(usize, f32)], pitch: f32, velocity: f32, frames: usize) -> Vec<f32> {
    let mut player = Player::new(changes);
    player.note(pitch, velocity, false);
    player.render(frames)
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    math::sqrt(signal.iter().map(|x| x * x).sum::<f32>() / math::from_usize(signal.len().max(1)))
}

fn decibels(ratio: f32) -> f32 {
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
    let slope: f32 = signal.windows(2).map(|pair| (pair[1] - pair[0]).powi(2)).sum();
    let level: f32 = signal.iter().map(|x| x * x).sum();
    math::sqrt(slope / level.max(f32::MIN_POSITIVE)) * FS / math::TAU
}

fn band_share(signal: &[f32], low: f32, high: f32, fundamental: f32) -> f32 {
    let mut inside = 0.0;
    let mut total = 0.0;
    let mut hz = fundamental;
    while hz < 6_000.0 {
        let power = amplitude(signal, hz).powi(2);
        total += power;
        if (low..high).contains(&hz) {
            inside += power;
        }
        hz += fundamental;
    }
    inside / total
}

fn period_estimate(signal: &[f32], shortest: usize, longest: usize) -> f32 {
    let score = |lag: usize| {
        let pairs = signal.len() - lag;
        signal.iter().zip(&signal[lag..]).map(|(a, b)| a * b).sum::<f32>() / math::from_usize(pairs)
    };
    let scores: Vec<(usize, f32)> = (shortest..=longest).map(|lag| (lag, score(lag))).collect();
    let best = scores.iter().fold(f32::MIN, |best, (_, score)| best.max(*score));
    let first_peak =
        scores.iter().find(|(_, score)| *score >= 0.9 * best).map_or(shortest, |(lag, _)| *lag);
    let refined = scores.iter().filter(|(lag, _)| lag.abs_diff(first_peak) < shortest / 4).fold(
        (first_peak, f32::MIN),
        |best, &(lag, score)| if score > best.1 { (lag, score) } else { best },
    );
    FS / math::from_usize(refined.0)
}

#[test]
fn descriptor_follows_the_rules_shapes_its_own_loudness_and_is_struck_in_place() {
    assert_eq!(Acid::DESCRIPTOR.check(), Ok(()));
    assert!(Acid::DESCRIPTOR.params.iter().filter(|p| p.main).all(|p| p.steps.is_none()));
    let keys: std::collections::BTreeSet<_> =
        Acid::DESCRIPTOR.params.iter().map(|p| p.help).collect();
    assert_eq!(keys.len(), Acid::DESCRIPTOR.params.len());
    assert!(Acid::DESCRIPTOR.flags.contains(Flags::SELF_ENVELOPED));
    assert!(!Acid::DESCRIPTOR.flags.contains(Flags::ONE_SHOT));
    assert!(Acid::DESCRIPTOR.flags.contains(Flags::STRUCK_IN_PLACE));
}

#[test]
fn is_silent_before_its_first_note() {
    let mut player = Player::new(&[]);
    assert!(player.render(64).iter().all(|x| x.to_bits() == 0));
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn a_note_sounds_at_its_pitch() {
    for pitch in [28.0, 40.5, 52.0, 69.0, 84.0] {
        let out = played(&[(CUTOFF, 1.0)], pitch, PLAIN, 24_000);
        let hz = note_to_hz(pitch);
        let at = amplitude(&out, hz);
        assert!(at > 0.02, "{at} at note {pitch}");
        let off = (0.03 * hz).max(5.0);
        assert!(amplitude(&out, hz + off) < 0.5 * at, "sharp of note {pitch}");
        assert!(amplitude(&out, hz - off) < 0.5 * at, "flat of note {pitch}");
    }
}

#[test]
fn tuning_moves_every_note() {
    let low = played(&[(CUTOFF, 1.0), (7, 0.0)], 57.0, PLAIN, 24_000);
    let high = played(&[(CUTOFF, 1.0), (7, 1.0)], 57.0, PLAIN, 24_000);
    assert!(amplitude(&low, 200.0) > 3.0 * amplitude(&low, 220.0));
    assert!(amplitude(&high, 240.0) > 3.0 * amplitude(&high, 220.0));
}

#[test]
fn cutoff_brightens_the_note() {
    let dark = brightness(&played(&[(CUTOFF, 0.0)], 40.0, PLAIN, 12_000));
    let middle = brightness(&played(&[(CUTOFF, 0.5)], 40.0, PLAIN, 12_000));
    let bright = brightness(&played(&[(CUTOFF, 1.0)], 40.0, PLAIN, 12_000));
    assert!(dark < middle && middle < bright, "{dark} {middle} {bright}");
}

#[test]
fn resonance_lifts_the_harmonics_at_the_filter_edge() {
    let still = [(CUTOFF, 0.5), (SWEEP, 0.0)];
    let share = |resonance: f32| {
        let mut player = Player::new(&[still[0], still[1], (RESONANCE, resonance)]);
        player.note(36.0, PLAIN, false);
        player.render(48_000);
        band_share(&player.render(24_000), 600.0, 1_400.0, note_to_hz(36.0))
    };
    let (low, high) = (share(0.0), share(1.0));
    assert!(high > 2.0 * low, "{low} {high}");
}

#[test]
fn sweep_opens_the_start_of_each_note() {
    let start = |sweep: f32| brightness(&played(&[(SWEEP, sweep)], 40.0, PLAIN, 2_400));
    assert!(start(1.0) > 1.5 * start(0.0), "{} {}", start(0.0), start(1.0));
}

#[test]
fn decay_keeps_the_filter_open_longer() {
    let later = |decay: f32| {
        let out = played(&[(SWEEP, 1.0), (DECAY, decay)], 40.0, PLAIN, 36_000);
        brightness(&out[24_000..])
    };
    assert!(later(1.0) > 1.3 * later(0.0), "{} {}", later(0.0), later(1.0));
}

#[test]
fn the_wave_turns_from_saw_to_square() {
    let even_share = |wave: f32| {
        let out = played(&[(CUTOFF, 1.0), (WAVE, wave)], 45.0, PLAIN, 24_000);
        let hz = note_to_hz(45.0);
        amplitude(&out, 2.0 * hz) / amplitude(&out, hz)
    };
    assert!(even_share(0.0) > 0.3, "a saw has even harmonics: {}", even_share(0.0));
    assert!(even_share(1.0) < 0.5 * even_share(0.0), "a square has few: {}", even_share(1.0));
}

#[test]
fn an_accented_note_is_louder_and_opens_the_filter_further() {
    let changes = [(ACCENT, 1.0), (SWEEP, 0.5)];
    let plain = played(&changes, 40.0, PLAIN, 4_800);
    let accented = played(&changes, 40.0, ACCENTED, 4_800);
    assert!(peak(&accented) > 1.5 * peak(&plain), "{} {}", peak(&plain), peak(&accented));
    let opening = 300..2_400;
    let (plain, accented) = (brightness(&plain[opening.clone()]), brightness(&accented[opening]));
    assert!(accented > 1.1 * plain, "{plain} {accented}");
}

#[test]
fn accent_at_zero_makes_an_accented_note_like_any_other_in_its_filter() {
    let changes = [(ACCENT, 0.0), (SWEEP, 0.5)];
    let plain = brightness(&played(&changes, 40.0, PLAIN, 2_400));
    let accented = brightness(&played(&changes, 40.0, ACCENTED, 2_400));
    assert!((accented / plain - 1.0).abs() < 0.1, "{plain} {accented}");
}

#[test]
fn accents_struck_in_place_on_a_released_voice_open_the_filter_further_each_time() {
    let changes = [(ACCENT, 1.0), (SWEEP, 0.5), (RESONANCE, 0.0)];
    let step = 6_000;
    let opening = 400..1_600;
    let mut lone = Player::new(&changes);
    lone.note(40.0, ACCENTED, false);
    let first = lone.render(step);
    let mut player = Player::new(&changes);
    player.note(40.0, ACCENTED, false);
    player.render(step - 600);
    player.release();
    player.render(600);
    player.note(40.0, ACCENTED, false);
    let second = player.render(step);
    let (alone, after) =
        (brightness(&first[opening.clone()]), brightness(&second[opening.clone()]));
    assert!(after > alone * 1.1, "{alone} {after}");
}

#[test]
fn a_slide_glides_the_pitch_without_striking_the_note_again() {
    let changes = [(CUTOFF, 0.3), (SWEEP, 0.0), (SLIDE, 1.0), (WAVE, 0.0)];
    let mut player = Player::new(&changes);
    player.note(33.0, PLAIN, false);
    let before = player.render(9_600);
    player.note(45.0, PLAIN, true);
    let glide = player.render(19_200);
    let (low, high) = (note_to_hz(33.0), note_to_hz(45.0));
    let window = 2_400;
    let pitches: Vec<f32> =
        glide.chunks(window).map(|chunk| period_estimate(chunk, 380, 960)).collect();
    assert!(pitches.windows(2).all(|pair| pair[1] >= pair[0] * 0.98), "{pitches:?}");
    let between = pitches.iter().filter(|hz| (low * 1.15..high * 0.87).contains(*hz)).count();
    assert!(between >= 2, "the pitch jumps instead of gliding: {pitches:?}");
    assert!((pitches[pitches.len() - 1] / high - 1.0).abs() < 0.03, "{pitches:?}");
    let level_before = rms(&before[before.len() - window..]);
    let level_after = rms(&glide[..window]);
    assert!(level_after < 1.3 * level_before, "a slide does not strike the note again");
}

#[test]
fn a_note_that_does_not_slide_starts_at_its_own_pitch() {
    let changes = [(CUTOFF, 0.3), (SWEEP, 0.0), (SLIDE, 1.0), (WAVE, 0.0)];
    let mut player = Player::new(&changes);
    player.note(33.0, PLAIN, false);
    player.render(9_600);
    player.note(45.0, PLAIN, false);
    let start = player.render(2_400);
    let hz = period_estimate(&start, 380, 960);
    assert!((hz / note_to_hz(45.0) - 1.0).abs() < 0.03, "{hz}");
}

#[test]
fn a_released_note_falls_to_exact_silence_and_says_so() {
    let mut player = Player::new(&[]);
    player.note(40.0, ACCENTED, false);
    player.render(4_800);
    player.release();
    let tail = player.render(48_000);
    assert_eq!(player.status, Status::Silent);
    assert!(tail[tail.len() - 4_800..].iter().all(|x| x.to_bits() == 0));
}

#[test]
fn a_note_ends_within_moments_of_its_release() {
    let mut player = Player::new(&[]);
    player.note(40.0, PLAIN, false);
    let held = player.render(4_800);
    player.release();
    let tail = player.render(4_800);
    assert!(rms(&tail[480..960]) < 0.1 * rms(&held[3_800..]));
}

#[test]
fn high_notes_keep_aliasing_down() {
    for pitch in [96.0_f32, 108.0] {
        let out = played(&[(CUTOFF, 1.0), (SWEEP, 1.0), (WAVE, 0.0)], pitch, PLAIN, 48_000);
        let hz = note_to_hz(pitch);
        let fundamental = amplitude(&out, hz);
        let mut harmonic = 2.0;
        while hz * harmonic < FS {
            let reflected = FS - hz * harmonic;
            if hz * harmonic > FS / 2.0
                && (reflected / hz).fract().min(1.0 - (reflected / hz).fract()) > 0.05
            {
                let db = decibels(amplitude(&out, reflected) / fundamental);
                assert!(
                    db < -60.0,
                    "note {pitch}: harmonic {harmonic} folds to {reflected} Hz at {db} dB"
                );
            }
            harmonic += 1.0;
        }
    }
}

#[test]
fn every_resonance_sits_at_a_similar_level() {
    let level = |resonance: f32| {
        rms(&played(&[(RESONANCE, resonance), (CUTOFF, 1.0)], 45.0, PLAIN, 24_000))
    };
    let levels: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0].map(level).to_vec();
    let loudest = levels.iter().fold(0.0_f32, |a, b| a.max(*b));
    let quietest = levels.iter().fold(f32::MAX, |a, b| a.min(*b));
    assert!(decibels(loudest / quietest) < 4.0, "{levels:?}");
}

#[test]
fn a_default_note_peaks_at_the_common_loudness() {
    for pitch in [36.0, 48.0, 60.0] {
        let out = played(&[], pitch, PLAIN, 24_000);
        let db = decibels(peak(&out) * Acid::DESCRIPTOR.gain);
        assert!((-17.5..=-11.0).contains(&db), "{db} dBFS at note {pitch}");
    }
}

#[test]
fn random_and_extreme_settings_stay_finite_and_bounded() {
    let mut noise = Noise::new(9);
    for round in 0..200_u16 {
        let mut player = Player::new(&[]);
        for value in &mut player.params {
            *value = match round % 3 {
                0 => noise.unit(),
                1 => f32::from(u8::from(noise.unit() > 0.5)),
                _ => 1.0,
            };
        }
        player.note(noise.unit() * 127.0, noise.unit(), false);
        player.note(noise.unit() * 127.0, noise.unit(), round % 2 == 0);
        let out = player.render(2_400);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() < 8.0), "round {round}");
    }
}

#[test]
fn the_same_note_on_a_fresh_voice_sounds_the_same() {
    let first = played(&[(SWEEP, 0.7)], 41.0, ACCENTED, 4_800);
    let again = played(&[(SWEEP, 0.7)], 41.0, ACCENTED, 4_800);
    assert_eq!(first, again);
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    let expected = played(&[], 50.0, PLAIN, 1_600);
    let mut player = Player::new(&[]);
    player.note(50.0, PLAIN, false);
    let (mut l, mut r) = (vec![0.0; 1_600], vec![0.0; 1_600]);
    let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
    let params = ParamBlock { start: &player.params, end: &player.params };
    Acid::render(
        &mut player.voice,
        &player.shared,
        &ctx,
        &params,
        &mut Stereo { l: &mut l, r: &mut r },
    );
    assert_eq!(l, expected);
}

#[test]
fn turning_the_cutoff_within_a_sub_block_moves_smoothly() {
    let mut player = Player::new(&[(CUTOFF, 0.0)]);
    player.note(40.0, PLAIN, false);
    player.render(4_800);
    let mut to = player.params.clone();
    to[CUTOFF] = 1.0;
    let (mut l, mut r) = ([0.0; SUB_BLOCK], [0.0; SUB_BLOCK]);
    let ctx = Block { frames: SUB_BLOCK, tempo_cbpm: 12_000, tick: 0, playing: false };
    let params = ParamBlock { start: &player.params, end: &to };
    Acid::render(
        &mut player.voice,
        &player.shared,
        &ctx,
        &params,
        &mut Stereo { l: &mut l, r: &mut r },
    );
    assert!(l.windows(2).all(|w| (w[1] - w[0]).abs() < 0.2), "{l:?}");
}

#[derive(Debug, Clone, Copy)]
enum Played {
    Struck(u8, bool),
    Slid(u8, bool),
    Released,
}

const LINE: [(usize, Played); 10] = [
    (0, Played::Struck(36, true)),
    (2_400, Played::Released),
    (3_008, Played::Struck(36, true)),
    (5_408, Played::Released),
    (6_000, Played::Struck(48, false)),
    (8_400, Played::Slid(43, true)),
    (12_000, Played::Released),
    (12_480, Played::Struck(40, false)),
    (15_008, Played::Released),
    (15_136, Played::Struck(41, true)),
];

const LINE_LENGTH: usize = 20_000;

fn velocity_of(accented: bool) -> f32 {
    if accented { ACCENTED } else { PLAIN }
}

fn port_line(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut player = Player::new(changes);
    let mut out = Vec::new();
    for (index, (at, played)) in LINE.iter().enumerate() {
        match *played {
            Played::Struck(pitch, accented) => {
                player.note(f32::from(pitch), velocity_of(accented), false);
            }
            Played::Slid(pitch, accented) => {
                player.note(f32::from(pitch), velocity_of(accented), true);
            }
            Played::Released => player.release(),
        }
        let until = LINE.get(index + 1).map_or(LINE_LENGTH, |(next, _)| *next);
        out.extend(player.render(until - at));
    }
    out
}

fn upstream_line(changes: &[(usize, f32)]) -> Vec<f32> {
    let player = Player::new(changes);
    let settings = crate::params::Settings::read(&player.params).expect("every parameter");
    let mut synth = crate::reference::Open303::new();
    synth.set_sample_rate(f64::from(FS));
    synth.set_volume(0.0);
    synth.set_tuning(f64::from(settings.tuning_hz));
    synth.set_cutoff(f64::from(settings.cutoff_hz));
    synth.set_resonance(f64::from(settings.resonance_percent));
    synth.set_env_mod(f64::from(settings.env_mod_percent));
    synth.set_decay(f64::from(settings.decay_ms));
    synth.set_accent(100.0 * f64::from(settings.accent));
    synth.set_waveform(f64::from(settings.waveform));
    synth.set_slide_time(f64::from(settings.slide_ms));
    let mut out = Vec::new();
    for (index, (at, played)) in LINE.iter().enumerate() {
        match *played {
            Played::Struck(pitch, accented) => synth.trigger_note(i32::from(pitch), accented),
            Played::Slid(pitch, accented) => synth.slide_to_note(i32::from(pitch), accented),
            Played::Released => synth.release_note(),
        }
        let until = LINE.get(index + 1).map_or(LINE_LENGTH, |(next, _)| *next);
        out.extend((*at..until).map(|_| float(synth.get_sample())));
    }
    out
}

#[expect(clippy::cast_possible_truncation, reason = "the plug-in's float output")]
fn float(x: f64) -> f32 {
    x as f32
}

#[test]
fn the_port_follows_the_upstream_loop_sample_for_sample() {
    let cases: [&[(usize, f32)]; 4] = [
        &[],
        &[(CUTOFF, 0.3), (RESONANCE, 1.0), (SWEEP, 0.8), (DECAY, 0.2), (ACCENT, 1.0), (WAVE, 0.0)],
        &[(CUTOFF, 1.0), (RESONANCE, 0.0), (SWEEP, 0.0), (ACCENT, 0.0), (WAVE, 1.0), (SLIDE, 0.0)],
        &[(CUTOFF, 0.6), (RESONANCE, 0.7), (SWEEP, 1.0), (DECAY, 1.0), (ACCENT, 0.7), (SLIDE, 1.0)],
    ];
    for changes in cases {
        let port = port_line(changes);
        let upstream = upstream_line(changes);
        let loudest = peak(&upstream);
        let (worst, at) =
            port.iter().zip(&upstream).enumerate().fold((0.0_f32, 0), |most, (at, (a, b))| {
                if (a - b).abs() > most.0 { ((a - b).abs(), at) } else { most }
            });
        assert!(loudest > 0.05, "{changes:?} is heard");
        assert!(worst <= 2.0e-5 * loudest, "{changes:?}: {worst} of {loudest} at frame {at}");
    }
}
