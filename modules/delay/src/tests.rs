extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_module::{Block, Effect, Init, ParamBlock, ParamId, Status, Stereo, StoredValues};

use super::Delay;
use crate::reference::{Parameters, Reference};
use crate::tape::{Coefficients, Controls, Tape};

const FS: f32 = 48_000.0;
const SECOND: usize = 48_000;
const SUB_BLOCK: usize = 16;

const TIME: usize = 0;
const FEEDBACK: usize = 1;
const TONE: usize = 2;
const WOBBLE: usize = 3;
const PING_PONG: usize = 4;

const EIGHTH: f32 = 0.5;
const QUARTER: f32 = 0.8;

struct Rig {
    delay: Delay,
    params: Vec<f32>,
    tempo_cbpm: u32,
    status: Status,
}

impl Rig {
    fn clean(changes: &[(usize, f32)]) -> Self {
        let mut params: Vec<f32> = Delay::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        let steady = [(TONE, 1.0), (WOBBLE, 0.0), (PING_PONG, 0.0)];
        for &(index, value) in steady.iter().chain(changes) {
            params[index] = value;
        }
        Self {
            delay: Delay::build(&Init::at(FS)),
            params,
            tempo_cbpm: 12_000,
            status: Status::Active,
        }
    }

    fn run(&mut self, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (left.to_vec(), right.to_vec());
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx =
                Block { frames: l.len(), tempo_cbpm: self.tempo_cbpm, tick: 0, playing: true };
            let params = ParamBlock { start: &self.params, end: &self.params };
            self.status = self.delay.process(&ctx, &params, &mut Stereo { l, r }, None);
        }
        (left, right)
    }

    fn impulse(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let input = bump(frames);
        self.run(&input, &input)
    }

    fn silence(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        self.run(&vec![0.0; frames], &vec![0.0; frames])
    }

    fn sine(&mut self, frames: usize) -> Vec<f32> {
        let input = sine(220.0, frames);
        self.run(&input, &input).0
    }
}

const BUMP_FRAMES: usize = 33;
const BUMP_PEAK: usize = 16;

fn bump(frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|frame| {
            let turns = math::from_usize(frame + 1) / math::from_usize(BUMP_FRAMES + 1);
            if frame < BUMP_FRAMES { 0.25 * (1.0 - math::cos(math::TAU * turns)) } else { 0.0 }
        })
        .collect()
}

fn sine(hz: f32, frames: usize) -> Vec<f32> {
    let mut phasor = Phasor::default();
    (0..frames).map(|_| 0.5 * math::sin(math::TAU * phasor.tick(hz / FS))).collect()
}

fn noise(frames: usize, seed: u32, level: f32) -> Vec<f32> {
    let mut noise = Noise::new(seed);
    (0..frames).map(|_| level * noise.bipolar()).collect()
}

fn burst(sounding: usize, frames: usize) -> Vec<f32> {
    let mut input = noise(sounding, 7, 0.5);
    input.resize(frames, 0.0);
    input
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    let power: f32 = signal.iter().map(|x| x * x).sum();
    (power / math::from_usize(signal.len().max(1))).sqrt()
}

fn loudest(signal: &[f32]) -> usize {
    let mut best = 0;
    for (index, x) in signal.iter().enumerate() {
        if x.abs() > signal[best].abs() {
            best = index;
        }
    }
    best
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

fn centroid_hz(signal: &[f32]) -> f32 {
    let bins: Vec<(f32, f32)> = (1..=60_u16)
        .map(|bin| {
            let hz = 200.0 * f32::from(bin);
            let a = amplitude(signal, hz);
            (hz, a * a)
        })
        .collect();
    let power: f32 = bins.iter().map(|(_, power)| power).sum();
    bins.iter().map(|(hz, power)| hz * power).sum::<f32>() / power
}

fn largest_step(signal: &[f32]) -> f32 {
    signal.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0_f32, f32::max)
}

fn echo_frames(ticks: usize, tempo_cbpm: u32) -> usize {
    ticks * 300_000 / usize::try_from(tempo_cbpm).expect("a tempo")
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Delay::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Delay::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Time", "Repeats", "Tone", "Wobble"]);
}

fn port_output(controls: &Controls, a: f32, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let coefficients = Coefficients::new(controls);
    let speed = f64::from(a).powi(4) * 25.0 + 1.0;
    let mut tape = Tape::new(88_200, 0.0);
    let (mut left, mut right) = (left.to_vec(), right.to_vec());
    let mut lengths = (1..=16).cycle();
    let mut done = 0;
    while done < left.len() {
        let frames = lengths.next().unwrap_or(16).min(left.len() - done);
        let l = &mut left[done..done + frames];
        let r = &mut right[done..done + frames];
        let speeds = core::iter::repeat_n(speed, frames);
        let crossings = core::iter::repeat_n(0.0, frames);
        tape.process(&coefficients, speeds, crossings, &mut Stereo { l, r });
        done += frames;
    }
    (left, right)
}

fn upstream_output(
    controls: &Controls,
    a: f32,
    left: &[f32],
    right: &[f32],
) -> (Vec<f32>, Vec<f32>) {
    let parameters = Parameters {
        a,
        b: controls.regen,
        c: controls.frequency,
        d: controls.resonance,
        e: controls.flutter,
        f: 1.0,
    };
    let mut reference = Reference::new(0x2545_F491, 0x1357_9BDF);
    let (mut out_left, mut out_right) = (vec![0.0; left.len()], vec![0.0; right.len()]);
    for (((l, r), out_l), out_r) in
        left.chunks(1).zip(right.chunks(1)).zip(out_left.chunks_mut(1)).zip(out_right.chunks_mut(1))
    {
        reference.process_replacing(parameters, l, r, out_l, out_r);
    }
    (out_left, out_right)
}

#[test]
fn the_tape_follows_the_upstream_loop_sample_for_sample() {
    let defaults = Controls { regen: 0.0, frequency: 0.5, resonance: 0.0, flutter: 0.0 };
    let cases = [
        (1.0, defaults),
        (0.6, Controls { regen: 0.2, ..defaults }),
        (0.3, Controls { regen: 0.3, frequency: 0.3, resonance: 0.6, ..defaults }),
        (0.8, Controls { regen: 0.25, frequency: 0.7, resonance: 0.2, flutter: 0.8 }),
        (0.45, Controls { regen: 0.33, frequency: 0.25, resonance: 0.9, flutter: 1.0 }),
    ];
    let left = burst(9_600, 2 * SECOND);
    let right: Vec<f32> =
        noise(9_600, 11, 0.8).into_iter().chain(vec![0.0; 2 * SECOND - 9_600]).collect();
    for (a, controls) in cases {
        let (port_l, port_r) = port_output(&controls, a, &left, &right);
        let (up_l, up_r) = upstream_output(&controls, a, &left, &right);
        let loudest = peak(&up_l).max(peak(&up_r));
        let differs = port_l
            .iter()
            .zip(&up_l)
            .chain(port_r.iter().zip(&up_r))
            .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
        assert!(loudest > 1.0e-2, "{controls:?} is heard");
        assert!(differs <= 2.0e-5 * loudest, "{a} {controls:?}: {differs} of {loudest}");
    }
}

#[test]
fn the_first_echo_arrives_after_exactly_the_division() {
    for (time, label, ticks) in
        [(0.0, "1/32", 120), (EIGHTH, "1/8", 480), (0.7, "1/8 dotted", 720), (1.0, "1/2", 1920)]
    {
        for tempo_cbpm in [4000, 9600, 12_000, 24_000] {
            let mut rig = Rig::clean(&[(TIME, time), (FEEDBACK, 0.0)]);
            rig.tempo_cbpm = tempo_cbpm;
            let position = Delay::DESCRIPTOR.params[TIME].position(time);
            assert_eq!(Delay::DESCRIPTOR.params[TIME].labels[usize::from(position)], label);
            let expected = echo_frames(ticks, tempo_cbpm);
            let (left, _) = rig.impulse(expected + 2000);
            let onset = left.iter().position(|x| *x != 0.0);
            assert_eq!(onset, Some(expected), "{label} at {tempo_cbpm}");
            let landed = loudest(&left);
            assert!(
                landed.abs_diff(expected + BUMP_PEAK) <= 2,
                "{label} at {tempo_cbpm}: {landed}"
            );
        }
    }
}

#[test]
fn every_repeat_lands_on_the_beat_grid_at_every_tempo() {
    for tempo_cbpm in [7_000, 9_000, 12_000, 13_337, 17_500] {
        let mut rig = Rig::clean(&[(TIME, 0.7), (FEEDBACK, 0.8)]);
        rig.tempo_cbpm = tempo_cbpm;
        let tempo = math::from_usize(usize::try_from(tempo_cbpm).expect("a tempo"));
        let gap = 720.0 * 6.25 * FS / tempo;
        let (left, _) = rig.impulse(math::to_usize(gap * 4.5));
        for repeat in 1..=4_usize {
            let due = math::to_usize(math::floor(gap * math::from_usize(repeat)));
            let window = &left[due - 200..due + 400];
            let onset = window.iter().position(|x| x.abs() > 0.02 * peak(window));
            let late = onset.map(|onset| onset + due - 200).and_then(|at| at.checked_sub(due));
            assert!(
                late.is_some_and(|late| late <= 2 * repeat),
                "repeat {repeat} at {tempo_cbpm}: due at {due}, {late:?} frames late"
            );
        }
    }
}

#[test]
fn each_repeat_is_darker_and_no_louder_than_the_last() {
    for tone in [0.2, 0.5, 0.8] {
        let mut rig = Rig::clean(&[(TIME, EIGHTH), (FEEDBACK, 0.9), (TONE, tone)]);
        let (left, _) = rig.run(&burst(2_400, 5 * 12_000 + 2_400), &vec![0.0; 5 * 12_000 + 2_400]);
        let repeats: Vec<(f32, f32)> = (1..=4_usize)
            .map(|repeat| {
                let window = &left[repeat * 12_000..repeat * 12_000 + 2_400];
                (centroid_hz(window), rms(window))
            })
            .collect();
        for pair in repeats.windows(2) {
            assert!(pair[1].0 < pair[0].0, "tone {tone}: brighter again {repeats:?}");
            assert!(pair[1].1 <= pair[0].1, "tone {tone}: louder again {repeats:?}");
        }
    }
}

#[test]
fn tone_takes_the_echoes_from_worn_and_dark_to_new_and_bright() {
    let measure = |tone| {
        let mut rig = Rig::clean(&[(TIME, EIGHTH), (FEEDBACK, 0.5), (TONE, tone)]);
        let (left, _) = rig.run(&burst(2_400, 3 * 12_000), &vec![0.0; 3 * 12_000]);
        centroid_hz(&left[12_000..14_400])
    };
    let measured = [0.0, 0.33, 0.66, 1.0].map(measure);
    assert!(measured.windows(2).all(|pair| pair[1] > 1.1 * pair[0]), "{measured:?}");
}

#[test]
fn more_repeats_ring_for_longer() {
    let ringing = |repeats| {
        let mut rig = Rig::clean(&[(TIME, 0.2), (FEEDBACK, repeats)]);
        let (left, _) = rig.run(&burst(1_200, 12 * SECOND), &vec![0.0; 12 * SECOND]);
        let first = peak(&left[..SECOND / 4]);
        let last_heard = left.iter().rposition(|x| x.abs() > 1.0e-3 * first).unwrap_or(0);
        math::from_usize(last_heard) / FS
    };
    let measured = [0.2, 0.4, 0.6, 0.8, 0.95].map(ringing);
    assert!(measured.windows(2).all(|pair| pair[1] > 1.2 * pair[0]), "{measured:?}");
}

fn pitch_spread(signal: &[f32]) -> f32 {
    let crossings: Vec<f32> = signal
        .windows(2)
        .enumerate()
        .filter(|(_, p)| p[0] < 0.0 && p[1] >= 0.0)
        .map(|(i, p)| math::from_usize(i) + p[0] / (p[0] - p[1]))
        .collect();
    let periods: Vec<f32> = crossings.windows(2).map(|p| p[1] - p[0]).collect();
    let mean = periods.iter().sum::<f32>() / math::from_usize(periods.len());
    let spread = periods.iter().map(|p| (p - mean) * (p - mean)).sum::<f32>();
    (spread / math::from_usize(periods.len())).sqrt()
}

#[test]
fn wobble_bends_the_pitch_of_the_echoes() {
    let measure = |wobble| {
        let mut rig = Rig::clean(&[(TIME, EIGHTH), (FEEDBACK, 0.0), (WOBBLE, wobble)]);
        let quiet: Vec<f32> = sine(220.0, 6 * SECOND).iter().map(|x| 0.3 * x).collect();
        let (echoed, _) = rig.run(&quiet, &quiet);
        pitch_spread(&echoed[SECOND..])
    };
    let measured = [0.0, 0.35, 0.7, 1.0].map(measure);
    assert!(measured[0] < 0.05, "{measured:?}");
    assert!(measured.windows(2).all(|pair| pair[1] > 1.2 * pair[0]), "{measured:?}");
}

#[test]
fn ping_pong_alternates_sides_and_without_it_each_side_keeps_its_own() {
    let mut rig = Rig::clean(&[(TIME, EIGHTH), (FEEDBACK, 0.8), (PING_PONG, 1.0)]);
    let (left, right) = rig.impulse(48_000);
    for echo in 1..=3_usize {
        let window = echo * 12_000 - 500..echo * 12_000 + 1500;
        let (l, r) = (peak(&left[window.clone()]), peak(&right[window]));
        let (loud, quiet) = if echo % 2 == 1 { (l, r) } else { (r, l) };
        assert!(loud > 0.05 && quiet < 0.01 * loud, "echo {echo}: {l} {r}");
    }
    let mut rig = Rig::clean(&[(TIME, EIGHTH), (FEEDBACK, 0.8)]);
    let (left, right) = rig.run(&bump(48_000), &vec![0.0; 48_000]);
    assert!(peak(&left) > 0.2 && peak(&right) == 0.0);
}

#[test]
fn the_top_of_the_repeats_knob_holds_for_half_a_minute_without_a_blast() {
    for (time, ping_pong) in [(0.0, 0.0), (0.5, 1.0), (0.9, 0.5)] {
        let mut rig = Rig::clean(&[
            (TIME, time),
            (FEEDBACK, 1.0),
            (TONE, 0.6),
            (WOBBLE, 0.5),
            (PING_PONG, ping_pong),
        ]);
        let input = noise(30 * SECOND, 2, 0.5);
        let (left, right) = rig.run(&input, &input);
        let loudest = peak(&left).max(peak(&right));
        assert!(loudest < 1.6, "{time}: {loudest}");
        let early = rms(&left[5 * SECOND..10 * SECOND]);
        let late = rms(&left[25 * SECOND..30 * SECOND]);
        assert!(late < 1.5 * early, "{time}: it keeps building, {early} then {late}");
        rig.silence(SECOND);
        let after = rms(&rig.silence(SECOND).0);
        rig.silence(30 * SECOND);
        assert!(rms(&rig.silence(SECOND).0) < 0.5 * after, "{time}: it never dies away");
    }
}

#[test]
fn changing_tempo_or_division_does_not_click() {
    let mut rig = Rig::clean(&[(TIME, EIGHTH), (FEEDBACK, 0.0)]);
    rig.sine(48_000);
    let steady = largest_step(&rig.sine(24_000));
    rig.tempo_cbpm = 13_337;
    let after_tempo = largest_step(&rig.sine(24_000));
    rig.params[TIME] = QUARTER;
    let after_division = largest_step(&rig.sine(24_000)[..20_000]);
    assert!(after_tempo < 1.6 * steady, "{after_tempo} against {steady}");
    assert!(after_division < 1.6 * steady, "{after_division} against {steady}");
}

#[test]
fn a_new_division_takes_hold_after_the_change() {
    let mut rig = Rig::clean(&[(TIME, EIGHTH), (FEEDBACK, 0.0)]);
    rig.sine(24_000);
    rig.params[TIME] = QUARTER;
    rig.silence(60_000);
    rig.delay.reset();
    assert!(loudest(&rig.impulse(30_000).0).abs_diff(24_000 + BUMP_PEAK) <= 2);
}

#[test]
fn rings_out_to_exact_silence_within_the_tail_it_reports() {
    let mut rig = Rig::clean(&[(TIME, EIGHTH), (FEEDBACK, 0.6), (PING_PONG, 1.0), (WOBBLE, 0.5)]);
    rig.impulse(48);
    rig.silence(16);
    let Status::Tail(frames) = rig.status else { panic!("{:?}", rig.status) };
    rig.silence(usize::try_from(frames).expect("frames"));
    assert_eq!(rig.status, Status::Silent);
    let (left, right) = rig.silence(48_000);
    assert!(left.iter().chain(&right).all(|x| x.to_bits() == 0));
}

#[test]
fn stays_awake_while_an_echo_is_still_on_its_way() {
    let mut rig = Rig::clean(&[(TIME, 1.0), (FEEDBACK, 0.0)]);
    rig.tempo_cbpm = 4000;
    rig.impulse(48);
    rig.silence(140_000);
    assert!(matches!(rig.status, Status::Tail(_)));
    assert!(peak(&rig.silence(8000).0) > 0.3);
}

#[test]
fn a_fresh_delay_is_silent_until_it_hears_something() {
    let mut rig = Rig::clean(&[]);
    rig.silence(16);
    assert_eq!(rig.status, Status::Silent);
    rig.impulse(48);
    assert_eq!(rig.status, Status::Active);
}

#[test]
fn reset_forgets_every_echo() {
    let mut rig = Rig::clean(&[(FEEDBACK, 1.0)]);
    rig.impulse(48_000);
    rig.delay.reset();
    let (left, right) = rig.silence(96_000);
    assert!(left.iter().chain(&right).all(|x| x.to_bits() == 0));
}

#[test]
fn the_same_input_gives_the_same_output() {
    let input = burst(4_800, 2 * SECOND);
    let mut one = Rig::clean(&[(WOBBLE, 1.0), (FEEDBACK, 0.7)]);
    let mut other = Rig::clean(&[(WOBBLE, 1.0), (FEEDBACK, 0.7)]);
    assert_eq!(one.run(&input, &input), other.run(&input, &input));
}

#[test]
fn random_and_extreme_settings_stay_finite_and_bounded() {
    let mut noise = Noise::new(11);
    for round in 0..60_u16 {
        let mut rig = Rig::clean(&[]);
        for value in &mut rig.params {
            *value =
                if round % 2 == 0 { noise.unit() } else { f32::from(u8::from(noise.unit() > 0.5)) };
        }
        rig.tempo_cbpm = 4000 + 200 * u32::from(round);
        let input: Vec<f32> = (0..24_000).map(|_| noise.bipolar()).collect();
        let (left, right) = rig.run(&input, &input);
        assert!(left.iter().chain(&right).all(|x| x.is_finite() && x.abs() < 4.0));
    }
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    let input = noise(30_000, 9, 1.0);
    let mut sub_blocks = Rig::clean(&[(WOBBLE, 1.0)]);
    let expected = sub_blocks.run(&input, &input);
    let mut rig = Rig::clean(&[(WOBBLE, 1.0)]);
    let (mut left, mut right) = (input.clone(), input.clone());
    for (l, r) in left.chunks_mut(160).zip(right.chunks_mut(160)) {
        let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: true };
        let params = ParamBlock { start: &rig.params, end: &rig.params };
        rig.delay.process(&ctx, &params, &mut Stereo { l, r }, None);
    }
    assert!(peak(&expected.0[25_000..]) > 0.01, "echoes are in the comparison");
    assert_eq!((left, right), expected);
}

struct Stored(std::collections::BTreeMap<u16, f32>);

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

#[test]
fn a_song_from_the_filtered_echo_keeps_its_time_repeats_tone_wobble_and_ping_pong() {
    let first = [(0, 0.7), (1, 0.5), (2, 1.0), (3, 0.6), (4, 0.66), (5, 0.2), (6, 0.1)];
    let mut stored = Stored(first.into_iter().collect());
    assert_eq!(Delay::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
    let migrated: Vec<(u16, f32)> = stored.0.into_iter().collect();
    let expected = [(0, 0.7), (1, 0.5 * 0.95 / 0.98), (2, 1.0), (3, 0.6), (6, 0.1)];
    assert_eq!(migrated.len(), expected.len(), "{migrated:?}");
    for ((id, value), (expected_id, expected_value)) in migrated.iter().zip(expected) {
        assert_eq!(*id, expected_id);
        assert!((value - expected_value).abs() < 1.0e-6, "{id}: {value}");
    }
}
