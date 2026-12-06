extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_module::{Block, Effect, Init, ParamBlock, ParamId, Status, Stereo, StoredValues};

use super::Reverb;
use crate::params::{LONGEST_DECAY_SECONDS, Settings, scale_for};
use crate::reference::{Parameters, Reference};
use crate::room::{Coefficients, Controls, Room, SEEDS};

const FS: usize = 48_000;
const WINDOW: usize = 4_800;

struct Rig {
    effect: Reverb,
    params: Vec<f32>,
    status: Status,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Reverb::build(&Init::at(48_000.0)),
            params: Reverb::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Reverb::DESCRIPTOR.params.iter().position(|param| param.help == help);
        self.params[index.expect("a parameter")] = value;
    }

    fn settings(&self) -> Settings {
        let scale = crate::params::scale_for(&self.params).expect("a size");
        Settings::read(&self.params, scale).expect("settings")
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

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    let power: f32 = signal.iter().map(|x| x * x).sum();
    (power / math::from_usize(signal.len().max(1))).sqrt()
}

fn db(level: f32) -> f32 {
    20.0 * level.max(1.0e-12).log10()
}

fn impulse(frames: usize) -> Vec<f32> {
    let mut input = vec![0.0; frames];
    input[0] = 1.0;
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

fn envelope(signal: &[f32]) -> Vec<f32> {
    signal.chunks(WINDOW).map(|window| db(rms(window))).collect()
}

fn loudest_window(levels: &[f32]) -> (usize, f32) {
    let found = levels.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1));
    found.expect("a loudest window")
}

fn decay_seconds(signal: &[f32], from_db: f32, to_db: f32) -> f32 {
    let levels = envelope(signal);
    let (start, loudest) = loudest_window(&levels);
    let points: Vec<(f32, f32)> = levels
        .iter()
        .enumerate()
        .skip(start)
        .filter(|(_, level)| **level < loudest - from_db && **level > loudest - to_db)
        .map(|(index, level)| (math::from_usize(index * WINDOW) / 48_000.0, *level))
        .collect();
    assert!(points.len() >= 3, "too few points to measure a decay: {levels:?}");
    let count = math::from_usize(points.len());
    let mean_t = points.iter().map(|point| point.0).sum::<f32>() / count;
    let mean_db = points.iter().map(|point| point.1).sum::<f32>() / count;
    let covariance: f32 = points.iter().map(|(t, l)| (t - mean_t) * (l - mean_db)).sum();
    let variance: f32 = points.iter().map(|(t, _)| (t - mean_t) * (t - mean_t)).sum();
    -60.0 / (covariance / variance)
}

fn correlation(left: &[f32], right: &[f32]) -> f32 {
    let both: f32 = left.iter().zip(right).map(|(l, r)| l * r).sum();
    let l: f32 = left.iter().map(|l| l * l).sum();
    let r: f32 = right.iter().map(|r| r * r).sum();
    both / (l * r).sqrt()
}

fn port_output(controls: &Controls, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let coefficients = Coefficients::new(controls);
    let mut room = Room::new();
    let (mut left, mut right) = (left.to_vec(), right.to_vec());
    let mut lengths = (1..=16).cycle();
    let mut done = 0;
    while done < left.len() {
        let frames = lengths.next().unwrap_or(16).min(left.len() - done);
        let l = &mut left[done..done + frames];
        let r = &mut right[done..done + frames];
        room.process(&coefficients, &mut Stereo { l, r });
        done += frames;
    }
    (left, right)
}

fn upstream_output(controls: &Controls, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let parameters =
        Parameters { a: controls.size, b: controls.sustain, c: controls.mulch, d: 1.0 };
    let mut reference = Reference::new(SEEDS[0], SEEDS[1]);
    let (mut out_left, mut out_right) = (vec![0.0; left.len()], vec![0.0; right.len()]);
    for (((l, r), out_l), out_r) in left
        .chunks(512)
        .zip(right.chunks(512))
        .zip(out_left.chunks_mut(512))
        .zip(out_right.chunks_mut(512))
    {
        reference.process_replacing(parameters, l, r, out_l, out_r);
    }
    (out_left, out_right)
}

#[test]
fn the_port_follows_the_upstream_loop_sample_for_sample() {
    let defaults = Controls { size: 0.5, sustain: 0.5, mulch: 0.5, spread: 0.0 };
    let cases = [
        defaults,
        Controls { size: 1.0, sustain: 1.0, mulch: 0.0, ..defaults },
        Controls { size: 0.0, sustain: 0.9, mulch: 1.0, ..defaults },
        Controls { size: 0.3, sustain: 0.0, mulch: 0.2, ..defaults },
        Controls { size: 0.8, sustain: 0.97, mulch: 0.7, ..defaults },
    ];
    let left = burst(9_600, 3 * FS);
    let right: Vec<f32> = noise(9_600, 11).into_iter().chain(vec![0.0; 3 * FS - 9_600]).collect();
    for controls in cases {
        let (port_l, port_r) = port_output(&controls, &left, &right);
        let (up_l, up_r) = upstream_output(&controls, &left, &right);
        let loudest = peak(&up_l).max(peak(&up_r));
        let differs = port_l
            .iter()
            .zip(&up_l)
            .chain(port_r.iter().zip(&up_r))
            .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
        assert!(loudest > 1.0e-3, "{controls:?} is heard");
        assert!(differs <= 2.0e-5 * loudest, "{controls:?}: {differs} of {loudest}");
    }
}

fn amplitude(signal: &[f32], hz: f32) -> f32 {
    let mut phasor = Phasor::default();
    let length = math::from_usize(signal.len());
    let (mut re, mut im) = (0.0, 0.0);
    for (index, x) in signal.iter().enumerate() {
        let window = 1.0 - math::cos(math::TAU * math::from_usize(index) / length);
        let angle = math::TAU * phasor.tick(hz / 48_000.0);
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

fn first_echo(signal: &[f32]) -> usize {
    let loudest = peak(signal);
    signal.iter().position(|x| x.abs() > 0.1 * loudest).expect("an echo")
}

fn largest_step(signal: &[f32]) -> f32 {
    signal.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
}

fn sine(hz: f32, frames: usize) -> Vec<f32> {
    let mut phasor = Phasor::default();
    (0..frames).map(|_| 0.25 * math::sin(math::TAU * phasor.tick(hz / 48_000.0))).collect()
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Reverb::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Reverb::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Size", "Decay", "Tone", "Pre-delay"]);
}

#[test]
fn decay_sets_how_long_the_tail_lasts() {
    let measure = |decay| {
        let mut rig = Rig::with(&[("decay", decay)]);
        let (left, _) = rig.mono(&burst(4_800, 12 * FS));
        (decay_seconds(&left, 6.0, 46.0), rig.settings().decay_seconds)
    };
    let measured: Vec<(f32, f32)> = [0.2, 0.4, 0.6, 0.8].map(measure).to_vec();
    assert!(measured.windows(2).all(|pair| pair[1].0 > 1.4 * pair[0].0), "{measured:?}");
    for (heard, promised) in &measured {
        assert!(
            (0.6 * promised..1.5 * promised).contains(heard),
            "heard {heard} s, promised {promised} s"
        );
    }
    let longest = Rig::with(&[("decay", 1.0)]).settings().decay_seconds;
    assert!((longest - LONGEST_DECAY_SECONDS).abs() < 0.01);
}

#[test]
fn a_bigger_room_answers_later_and_rings_longer_at_the_shortest_decay() {
    let measure = |size| {
        let mut rig = Rig::with(&[("size", size), ("decay", 0.0), ("predelay", 0.0)]);
        let (left, _) = rig.mono(&impulse(FS));
        (first_echo(&left), rig.settings().decay_seconds)
    };
    let measured = [0.0, 0.5, 1.0].map(measure);
    assert!(measured.windows(2).all(|pair| pair[1].0 > 2 * pair[0].0), "{measured:?}");
    assert!(measured.windows(2).all(|pair| pair[1].1 > 1.5 * pair[0].1), "{measured:?}");
}

#[test]
fn tone_moves_the_tail_from_dark_to_bright() {
    let measure = |tone| {
        let mut rig = Rig::with(&[("tone", tone)]);
        let (left, _) = rig.mono(&burst(4_800, 2 * FS));
        centroid_hz(&left[FS / 4..FS])
    };
    let measured = [0.0, 0.33, 0.66, 1.0].map(measure);
    assert!(measured.windows(2).all(|pair| pair[1] > 1.15 * pair[0]), "{measured:?}");
    assert!(measured[0] > 600.0 && measured[3] < 5_000.0, "{measured:?}");
}

#[test]
fn predelay_holds_the_reverb_back() {
    let onset = |predelay| {
        let mut rig = Rig::with(&[("predelay", predelay)]);
        let (left, _) = rig.mono(&impulse(FS));
        left.iter().position(|x| x.abs() > 1.0e-6).expect("an onset")
    };
    let difference = onset(1.0) - onset(0.0);
    assert!(difference.abs_diff(12_000) < 2, "{difference} frames");
}

#[test]
fn a_centred_sound_spreads_into_a_wide_tail_and_a_one_sided_one_reaches_both_sides() {
    let input = burst(4_800, 3 * FS);
    let (left, right) = Rig::with(&[]).mono(&input);
    let together = correlation(&left[4_800..], &right[4_800..]);
    assert!(together.abs() < 0.3, "the sides differ: {together}");
    assert!((rms(&left) / rms(&right) - 1.0).abs() < 0.2, "both sides are as loud");
    let (left, right) = Rig::with(&[]).run(&input, &vec![0.0; 3 * FS]);
    assert!(rms(&right[FS / 2..]) > 0.5 * rms(&left[FS / 2..]), "the tail crosses over");
}

#[test]
fn the_tail_is_dense_and_does_not_ring_on_one_pitch() {
    for size in [0.0, 0.5, 1.0] {
        let mut rig = Rig::with(&[("size", size), ("decay", 0.6), ("tone", 0.8)]);
        let (left, _) = rig.mono(&burst(4_800, 3 * FS));
        let tail = &left[FS / 4..FS];
        let gaps: usize = tail
            .chunks(960)
            .map(|window| window.iter().filter(|x| x.abs() < 0.02 * rms(window)).count())
            .sum();
        assert!(gaps < tail.len() / 25, "size {size}: {gaps} gaps");
        let bins: Vec<f32> =
            (0..300_u16).map(|bin| amplitude(tail, 300.0 + f32::from(bin))).collect();
        let strongest = bins.iter().fold(0.0_f32, |most, a| most.max(*a));
        let ringing = strongest / rms(&bins);
        assert!(ringing < 6.0, "size {size}: {ringing} times the average");
    }
}

#[test]
fn the_tail_is_about_as_loud_as_the_sound_that_feeds_it() {
    let input = noise(4 * FS, 8);
    let (left, right) = Rig::with(&[]).mono(&input);
    for side in [&left, &right] {
        let level = db(rms(&side[FS..]) / rms(&input[FS..]));
        assert!((-3.0..3.0).contains(&level), "{level} dB");
    }
}

#[test]
fn turning_size_while_it_rings_does_not_click() {
    let mut rig = Rig::with(&[("decay", 0.7)]);
    let tone = sine(200.0, 2 * FS);
    let steady = largest_step(&rig.mono(&tone).0[FS..]);
    rig.set("size", 1.0);
    let turning = largest_step(&rig.mono(&tone[..FS]).0);
    rig.set("size", 0.0);
    let back = largest_step(&rig.mono(&tone[..FS]).0);
    assert!(turning < 3.0 * steady && back < 3.0 * steady, "{turning} {back} against {steady}");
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
    let cases = [(0.0, 0.0, 0.0), (0.5, 0.5, 1.0), (1.0, 1.0, 0.3), (0.8, 0.0, 0.0)];
    for (decay, size, predelay) in cases {
        let mut rig = Rig::with(&[("decay", decay), ("size", size), ("predelay", predelay)]);
        rig.mono(&noise(9_600, 3));
        rig.mono(&[0.0; 16]);
        let Status::Tail(announced) = rig.status else { panic!("a tail, not {:?}", rig.status) };
        let announced_frames = usize::try_from(announced).expect("a frame count");
        let mut waited = 0;
        let mut last_heard = 0.0;
        while rig.status != Status::Silent {
            let (left, right) = rig.mono(&vec![0.0; 4_800]);
            last_heard = peak(&left).max(peak(&right));
            waited += 4_800;
            assert!(waited * 4 <= announced_frames * 5, "{decay} {size}: longer than announced");
        }
        assert!(last_heard < 1.0e-4, "it ended while still heard: {last_heard}");
        assert!(waited * 3 >= announced_frames, "{decay} {size}: far shorter than announced");
        let (left, right) = rig.mono(&vec![0.0; 4_800]);
        assert_eq!(peak(&left).max(peak(&right)), 0.0);
    }
}

#[test]
fn stays_awake_through_the_predelay() {
    let mut rig = Rig::with(&[("predelay", 1.0)]);
    rig.mono(&impulse(16));
    rig.mono(&vec![0.0; 11_000]);
    assert!(matches!(rig.status, Status::Tail(_)));
    assert!(peak(&rig.mono(&vec![0.0; 12_000]).0) > 1.0e-4);
}

#[test]
fn a_reset_forgets_everything() {
    let input = noise(9_600, 5);
    let mut fresh = Rig::with(&[]);
    let first = fresh.mono(&input);
    let mut used = Rig::with(&[]);
    used.mono(&noise(48_000, 9));
    used.effect.reset();
    let (left, right) = used.mono(&vec![0.0; 4_800]);
    assert_eq!(peak(&left).max(peak(&right)), 0.0);
    assert_eq!(used.status, Status::Silent);
    assert_eq!(used.mono(&input), first);
}

#[test]
fn the_same_input_gives_the_same_output() {
    let input = burst(4_800, 2 * FS);
    let mut one = Rig::with(&[("decay", 0.9)]);
    let mut other = Rig::with(&[("decay", 0.9)]);
    assert_eq!(one.mono(&input), other.mono(&input));
}

#[test]
fn stays_finite_and_bounded_at_every_corner() {
    let input: Vec<f32> = noise(9_600, 2).iter().map(|x| 2.0 * x).collect();
    for corner in 0..1_u32 << Reverb::DESCRIPTOR.params.len() {
        let mut rig = Rig::with(&[]);
        for (index, value) in rig.params.iter_mut().enumerate() {
            *value = if corner >> index & 1 == 1 { 1.0 } else { 0.0 };
        }
        let (left, right) = rig.mono(&input);
        let (tail_l, tail_r) = rig.mono(&vec![0.0; FS]);
        let all = left.iter().chain(&right).chain(&tail_l).chain(&tail_r);
        assert!(all.clone().all(|x| x.is_finite()), "{:?}", rig.params);
        assert!(peak(&left).max(peak(&tail_l)) < 4.0, "{:?}", rig.params);
    }
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    let input = noise(2_000, 9);
    let expected = Rig::with(&[]).mono(&input);
    let mut rig = Rig::with(&[]);
    let (mut left, mut right) = (input.clone(), input.clone());
    for (l, r) in left.chunks_mut(160).zip(right.chunks_mut(160)) {
        let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: true };
        let params = ParamBlock { start: &rig.params, end: &rig.params };
        rig.effect.process(&ctx, &params, &mut Stereo { l, r }, None);
    }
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

fn first_version_decay_seconds(decay: f32) -> f32 {
    math::exponential(decay, 0.2, 20.0)
}

fn migrated_decay_seconds(stored: &Stored) -> f32 {
    let value = |id: u16| {
        let param = Reverb::DESCRIPTOR.params.iter().find(|param| param.id.0 == id);
        stored.0.get(&id).copied().unwrap_or(param.expect("a parameter").default)
    };
    let values: Vec<f32> =
        Reverb::DESCRIPTOR.params.iter().map(|param| value(param.id.0)).collect();
    let scale = scale_for(&values).expect("a size");
    Settings::read(&values, scale).expect("settings").decay_seconds
}

#[test]
fn a_plate_song_keeps_its_size_predelay_and_darkness_and_rings_as_long() {
    let plate = [
        (0, 0.08),
        (1, 0.65),
        (2, 0.9),
        (3, 0.55),
        (4, 0.42),
        (5, 0.7),
        (6, 0.5),
        (7, 0.45),
        (8, 1.0),
    ];
    let mut stored = Stored(plate.into_iter().collect());
    assert_eq!(Reverb::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
    let ids: Vec<u16> = stored.0.keys().copied().collect();
    assert_eq!(ids, [0, 3, 4, 9]);
    for (id, expected) in [(0, 0.08), (3, 0.55), (9, 0.3)] {
        let value = stored.0[&id];
        assert!((value - expected).abs() < 1.0e-6, "{id}: {value}");
    }
    let (wanted, heard) = (first_version_decay_seconds(0.42), migrated_decay_seconds(&stored));
    assert!((heard / wanted - 1.0).abs() < 0.01, "{heard} s for {wanted} s");

    let mut defaults = Stored(std::collections::BTreeMap::new());
    assert_eq!(Reverb::DESCRIPTOR.migrate(1, &mut defaults), Ok(()));
    let heard = migrated_decay_seconds(&defaults);
    assert!((heard / first_version_decay_seconds(0.5) - 1.0).abs() < 0.01, "{heard} s");
    assert!((defaults.0[&3] - 0.6).abs() < 1.0e-6 && (defaults.0[&9] - 0.6).abs() < 1.0e-6);
}

#[test]
fn a_plate_decay_beyond_the_new_range_lands_on_its_nearest_end() {
    for size in [0.2, 0.55, 1.0] {
        let mut longest = Stored([(3, size), (4, 1.0)].into_iter().collect());
        assert_eq!(Reverb::DESCRIPTOR.migrate(1, &mut longest), Ok(()));
        assert!((longest.0[&4] - 1.0).abs() < 1.0e-6, "{size}");
        assert!((migrated_decay_seconds(&longest) - LONGEST_DECAY_SECONDS).abs() < 0.05);
        let mut shortest = Stored([(3, size), (4, 0.0)].into_iter().collect());
        assert_eq!(Reverb::DESCRIPTOR.migrate(1, &mut shortest), Ok(()));
        let heard = migrated_decay_seconds(&shortest);
        assert!(shortest.0[&4] < 1.0e-6 || (heard / 0.2 - 1.0).abs() < 0.01, "{size}: {heard}");
    }
}

#[test]
fn turning_the_size_moves_no_line_more_than_two_cells_in_a_sub_block() {
    let mut rig = Rig::with(&[]);
    let mut previous: Option<Coefficients> = None;
    let mut frames = (1..=16).cycle();
    for size in [0.0, 1.0, 0.0, 0.7] {
        rig.set("size", size);
        let target = crate::params::scale_for(&rig.params).expect("a size");
        for _ in 0..20_000 {
            let scale = rig.effect.glide_scale(target, frames.next().unwrap_or(16));
            let settings = Settings::read(&rig.params, scale).expect("settings");
            let now = Coefficients::new(&settings.controls);
            if let Some(before) = previous {
                let lines = before.lengths.iter().flatten().zip(now.lengths.iter().flatten());
                for (was, is) in lines {
                    assert!(was.left.abs_diff(is.left) <= 2, "{was:?} to {is:?}");
                    assert!(was.right.abs_diff(is.right) <= 2, "{was:?} to {is:?}");
                }
            }
            previous = Some(now);
        }
    }
}
