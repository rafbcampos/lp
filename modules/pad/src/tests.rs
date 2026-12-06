extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_module::{Block, Flags, Init, NoteOn, ParamBlock, Source, Status, Stereo};

use super::Pad;
use crate::ensemble::{Ensemble, Lfo};

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;

const STOPS: usize = 0;
const BRIGHTNESS: usize = 1;
const ENSEMBLE: usize = 2;
const MOTION: usize = 3;
const MIDDLE_C: f32 = 60.0;

struct Instrument {
    shared: <Pad as Source>::Shared,
    voices: Vec<<Pad as Source>::Voice>,
    params: Vec<f32>,
    statuses: Vec<Status>,
    post: Status,
}

impl Instrument {
    fn new(voices: usize, changes: &[(usize, f32)]) -> Self {
        let mut params: Vec<f32> = Pad::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        Self {
            shared: Pad::build(&Init::at(FS)),
            voices: (0..voices).map(|_| <Pad as Source>::Voice::default()).collect(),
            params,
            statuses: vec![Status::Silent; voices],
            post: Status::Silent,
        }
    }

    fn press(&mut self, voice: usize, pitch: f32, legato: bool) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        let note = NoteOn { pitch, velocity: 0.8, accent: 0.0, legato, seed: 1 };
        Pad::note_on(&mut self.voices[voice], &self.shared, &note, &params);
    }

    fn render_with(&mut self, frames: usize, post: bool) -> (Vec<f32>, Vec<f32>) {
        let mut sum = (vec![0.0; frames], vec![0.0; frames]);
        for start in (0..frames).step_by(SUB_BLOCK) {
            let end = (start + SUB_BLOCK).min(frames);
            let ctx = Block { frames: end - start, tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &self.params, end: &self.params };
            Pad::update(&mut self.shared, &ctx, &params);
            for (voice, status) in self.voices.iter_mut().zip(self.statuses.iter_mut()) {
                let (mut l, mut r) = ([0.0; SUB_BLOCK], [0.0; SUB_BLOCK]);
                let mut out = Stereo { l: &mut l[..end - start], r: &mut r[..end - start] };
                *status = Pad::render(voice, &self.shared, &ctx, &params, &mut out);
                sum.0[start..end].iter_mut().zip(&l).for_each(|(a, b)| *a += b);
                sum.1[start..end].iter_mut().zip(&r).for_each(|(a, b)| *a += b);
            }
            if post {
                let mut io = Stereo { l: &mut sum.0[start..end], r: &mut sum.1[start..end] };
                self.post = Pad::post(&mut self.shared, &ctx, &params, &mut io);
            }
        }
        sum
    }

    fn render(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        self.render_with(frames, true)
    }

    fn render_dry(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        self.render_with(frames, false)
    }
}

fn play(changes: &[(usize, f32)], pitch: f32, frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut instrument = Instrument::new(1, changes);
    instrument.press(0, pitch, false);
    instrument.render(frames)
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    math::sqrt(signal.iter().map(|x| x * x).sum::<f32>() / math::from_usize(signal.len()))
}

fn correlation(l: &[f32], r: &[f32]) -> f32 {
    let dot: f32 = l.iter().zip(r).map(|(a, b)| a * b).sum();
    dot / math::sqrt(l.iter().map(|x| x * x).sum::<f32>() * r.iter().map(|x| x * x).sum::<f32>())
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

fn centroid(signal: &[f32], fundamental: f32) -> f32 {
    let mut weighted = 0.0;
    let mut total = 0.0;
    for k in 1..=40_u8 {
        let hz = fundamental * f32::from(k);
        let amplitude = amplitude_at(signal, hz);
        weighted += hz * amplitude;
        total += amplitude;
    }
    weighted / total
}

fn mono(signal: &(Vec<f32>, Vec<f32>)) -> Vec<f32> {
    signal.0.iter().zip(&signal.1).map(|(l, r)| l + r).collect()
}

#[test]
fn descriptor_follows_the_rules_and_leaves_loudness_to_the_shell() {
    assert_eq!(Pad::DESCRIPTOR.check(), Ok(()));
    assert_eq!(Pad::DESCRIPTOR.flags, Flags::NONE);
    assert!(Pad::DESCRIPTOR.params.iter().all(|param| param.main));
}

#[test]
fn is_silent_before_its_first_note() {
    let mut instrument = Instrument::new(1, &[]);
    let (l, r) = instrument.render(64);
    assert!(l.iter().chain(&r).all(|x| x.to_bits() == 0));
    assert_eq!(instrument.statuses[0], Status::Silent);
}

#[test]
fn every_note_sounds_at_its_pitch() {
    for pitch in [28.0, 40.0, 52.0, 64.0, 76.0, 88.0, 100.0] {
        let signal = mono(&play(&[(STOPS, 0.0), (ENSEMBLE, 0.0)], pitch, 24_000));
        let hz = lp_dsp::pitch::note_to_hz(pitch);
        let found = strongest_hz(&signal[4800..], hz * 0.9, hz * 1.1);
        let cents = 1200.0 * (found / hz).log2();
        assert!(cents.abs() <= 6.0, "note {pitch}: {cents} cents");
    }
}

#[test]
fn stops_turn_the_sawtooth_into_a_hollow_square() {
    let hz = lp_dsp::pitch::note_to_hz(48.0);
    let second_over_first = |stops: f32| {
        let signal =
            mono(&play(&[(STOPS, stops), (ENSEMBLE, 0.0), (BRIGHTNESS, 1.0)], 48.0, 24_000));
        amplitude_at(&signal[4800..], 2.0 * hz) / amplitude_at(&signal[4800..], hz)
    };
    assert!(second_over_first(0.0) > 0.3, "{}", second_over_first(0.0));
    assert!(second_over_first(1.0) < 0.2 * second_over_first(0.0), "{}", second_over_first(1.0));
}

#[test]
fn brightness_raises_the_centre_of_the_spectrum() {
    for pitch in [36.0, MIDDLE_C] {
        let hz = lp_dsp::pitch::note_to_hz(pitch) * 0.998;
        let at = |brightness: f32| {
            let signal = mono(&play(&[(BRIGHTNESS, brightness), (ENSEMBLE, 0.0)], pitch, 9_600));
            centroid(&signal[4800..], hz)
        };
        assert!(at(0.4) > 1.5 * at(0.0), "note {pitch}: {} against {}", at(0.4), at(0.0));
        assert!(at(0.8) > 1.2 * at(0.4), "note {pitch}: {} against {}", at(0.8), at(0.4));
    }
}

#[test]
fn the_ensemble_spreads_the_sound_across_both_sides() {
    let at = |ensemble: f32| {
        let (l, r) = play(&[(ENSEMBLE, ensemble)], MIDDLE_C, 48_000);
        correlation(&l[4800..], &r[4800..])
    };
    assert!(at(0.0) > 0.99, "{}", at(0.0));
    assert!(at(1.0) < at(0.0) - 0.1, "{}", at(1.0));
}

#[test]
fn motion_deepens_the_wobble_of_the_ensemble() {
    let wobble = |motion: f32| {
        let (l, _) = play(&[(ENSEMBLE, 1.0), (MOTION, motion)], MIDDLE_C, 96_000);
        let levels: Vec<f32> = l[9_600..].chunks(1_200).map(rms).collect();
        let mean = levels.iter().sum::<f32>() / math::from_usize(levels.len());
        let spread = levels.iter().map(|level| (level - mean).abs()).sum::<f32>();
        spread / math::from_usize(levels.len()) / mean
    };
    assert!(wobble(1.0) > 1.2 * wobble(0.0), "{} against {}", wobble(1.0), wobble(0.0));
}

#[test]
fn neighbouring_notes_lean_to_opposite_sides() {
    let lean = |pitch: f32| {
        let (l, r) = play(&[(ENSEMBLE, 0.0)], pitch, 9_600);
        rms(&l) / rms(&r)
    };
    assert!(lean(MIDDLE_C) > 1.5);
    assert!(lean(MIDDLE_C + 1.0) < 1.0 / 1.5);
}

#[test]
fn one_ensemble_runs_on_the_sum_of_the_voices() {
    let changes = [(ENSEMBLE, 1.0), (MOTION, 1.0)];
    let mut wet = Instrument::new(2, &changes);
    wet.press(0, MIDDLE_C, false);
    let mut first = wet.render(4_000);
    wet.press(1, 67.0, false);
    let second = wet.render(20_000);
    first.0.extend(second.0);
    first.1.extend(second.1);

    let mut dry = Instrument::new(2, &changes);
    dry.press(0, MIDDLE_C, false);
    let mut sum = dry.render_dry(4_000);
    dry.press(1, 67.0, false);
    let later = dry.render_dry(20_000);
    sum.0.extend(later.0);
    sum.1.extend(later.1);
    let mut one = Ensemble::default();
    let depth = crate::params::Settings::read(&wet.params).unwrap().depth;
    for (index, (l, r)) in sum.0.chunks_mut(SUB_BLOCK).zip(sum.1.chunks_mut(SUB_BLOCK)).enumerate()
    {
        one.process(Lfo::default().advanced(index * SUB_BLOCK), 1.0, depth, l, r);
    }
    assert!(math::identical(&first.0, &sum.0) && math::identical(&first.1, &sum.1));
}

#[test]
fn the_ensemble_is_the_crates_ensemble_bit_for_bit_while_it_runs_without_a_pause() {
    let mut noise = Noise::new(5);
    let frames = 48_000;
    let left: Vec<f32> = (0..frames).map(|_| noise.unit() - 0.5).collect();
    let right: Vec<f32> = (0..frames).map(|_| noise.unit() - 0.5).collect();
    let (mut ours_l, mut ours_r) = (left.clone(), right.clone());
    let (mut theirs_l, mut theirs_r) = (left, right);
    let mut ours = Ensemble::default();
    let mut theirs = mi_plaits_dsp::fx::ensemble::Ensemble::new();
    theirs.init();
    let mut lfo = Lfo::default();
    let pieces = ours_l
        .chunks_mut(SUB_BLOCK)
        .zip(ours_r.chunks_mut(SUB_BLOCK))
        .zip(theirs_l.chunks_mut(SUB_BLOCK).zip(theirs_r.chunks_mut(SUB_BLOCK)));
    for (index, ((our_l, our_r), (their_l, their_r))) in pieces.enumerate() {
        let along = math::from_usize(index) * math::from_usize(SUB_BLOCK) / FS;
        let (amount, depth) = (along.fract(), 0.35 + 0.65 * (1.0 - along.fract()));
        ours.process(lfo, amount, depth, our_l, our_r);
        lfo = lfo.advanced(our_l.len());
        theirs.set_amount(amount);
        theirs.set_depth(depth);
        theirs.process(their_l, their_r);
    }
    assert!(math::identical(&ours_l, &theirs_l) && math::identical(&ours_r, &theirs_r));
}

#[test]
fn without_the_ensemble_the_voices_pass_the_post_stage_untouched() {
    let mut instrument = Instrument::new(3, &[(ENSEMBLE, 0.0), (MOTION, 1.0)]);
    for (voice, pitch) in [48.0, MIDDLE_C, 67.0].into_iter().enumerate() {
        instrument.press(voice, pitch, false);
    }
    let mut twin = Instrument::new(3, &[(ENSEMBLE, 0.0), (MOTION, 1.0)]);
    for (voice, pitch) in [48.0, MIDDLE_C, 67.0].into_iter().enumerate() {
        twin.press(voice, pitch, false);
    }
    let (through, dry) = (instrument.render(9_600), twin.render_dry(9_600));
    assert!(math::identical(&through.0, &dry.0) && math::identical(&through.1, &dry.1));
}

#[test]
fn the_ensemble_rings_on_after_the_voices_stop_then_reports_exact_silence() {
    let mut instrument = Instrument::new(1, &[(ENSEMBLE, 1.0), (MOTION, 1.0)]);
    instrument.press(0, MIDDLE_C, false);
    instrument.render(9_600);
    assert_eq!(instrument.post, Status::Active);
    instrument.voices[0] = <Pad as Source>::Voice::default();
    let mut tail = Vec::new();
    let mut statuses = Vec::new();
    for _ in 0..64 {
        let (l, r) = instrument.render(SUB_BLOCK);
        tail.push(peak(&l).max(peak(&r)));
        statuses.push(instrument.post);
    }
    assert!(tail[..4].iter().all(|level| *level > 1.0e-4), "{tail:?}");
    let silent_from = statuses.iter().position(|status| *status == Status::Silent).unwrap();
    assert!(statuses[..silent_from].iter().all(|status| matches!(status, Status::Tail(_))));
    assert!(tail[silent_from..].iter().all(|level| *level == 0.0), "{tail:?}");
    assert!(silent_from * SUB_BLOCK <= 1_024, "{silent_from}");
}

#[test]
fn a_held_note_keeps_sounding_and_legato_moves_it() {
    let mut instrument = Instrument::new(1, &[(ENSEMBLE, 0.0)]);
    instrument.press(0, MIDDLE_C, false);
    let held = mono(&instrument.render(96_000));
    assert!(rms(&held[86_400..]) > 0.8 * rms(&held[4_800..14_400]));
    assert_eq!(instrument.statuses[0], Status::Active);
    instrument.press(0, 67.0, true);
    let moved = mono(&instrument.render(24_000));
    let hz = lp_dsp::pitch::note_to_hz(67.0);
    let found = strongest_hz(&moved[4800..], hz * 0.9, hz * 1.1);
    assert!((1200.0 * (found / hz).log2()).abs() < 6.0);
}

#[test]
fn the_level_sits_with_the_other_engines_and_the_top_notes_fade() {
    let level = |pitch: f32| rms(&mono(&play(&[], pitch, 24_000))) * Pad::DESCRIPTOR.gain;
    let db = 20.0 * math::log10(level(MIDDLE_C));
    assert!((-24.0..=-14.0).contains(&db), "{db} dB");
    assert!(level(127.0) < 0.5 * level(MIDDLE_C));
}

#[test]
fn the_same_notes_render_the_same() {
    assert_eq!(play(&[], MIDDLE_C, 4_800), play(&[], MIDDLE_C, 4_800));
}

#[test]
fn random_and_extreme_settings_stay_finite_and_bounded() {
    let mut noise = Noise::new(5);
    for round in 0..300_u16 {
        let mut instrument = Instrument::new(1, &[]);
        for value in &mut instrument.params {
            *value =
                if round % 2 == 0 { noise.unit() } else { f32::from(u8::from(noise.unit() > 0.5)) };
        }
        instrument.press(0, noise.unit() * 127.0, false);
        let (l, r) = instrument.render(2_400);
        assert!(
            l.iter().chain(&r).all(|x| x.is_finite() && x.abs() < 2.0),
            "{:?}",
            instrument.params
        );
    }
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    let mut reference = Instrument::new(1, &[]);
    reference.press(0, MIDDLE_C, false);
    let expected = reference.render_dry(1_600);
    let mut instrument = Instrument::new(1, &[]);
    instrument.press(0, MIDDLE_C, false);
    let (mut l, mut r) = (vec![0.0; 1_600], vec![0.0; 1_600]);
    let ctx = Block { frames: SUB_BLOCK, tempo_cbpm: 12_000, tick: 0, playing: false };
    let params = ParamBlock { start: &instrument.params, end: &instrument.params };
    Pad::update(&mut instrument.shared, &ctx, &params);
    let mut out = Stereo { l: &mut l, r: &mut r };
    Pad::render(&mut instrument.voices[0], &instrument.shared, &ctx, &params, &mut out);
    assert_eq!((l, r), expected);
}
